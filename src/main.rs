use descfit::json::{escape, Value};
use descfit::probe::{duplicate_tools, probe_server, ProbeResult};
use descfit::{
    discover_mcp_servers, discover_skills, duplicate_names, estimate_mcp_bill, parse_context,
    parse_skill_md, simulate, stress, Agent, McpServer, ScanOptions, Simulation, Skill, Status,
    RULES_VERSION,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const HELP: &str = "\
descfit — installed a skill/MCP but it never triggers?
Offline simulator of the listing Claude Code / Codex actually see:
which descriptions are truncated / name-only / omitted, which trigger
words fell past the cut, and what your MCP tool definitions cost per turn.

USAGE:
  descfit [check] [options]        one-screen bill (default command)
  descfit scan [options]           discovered skills + MCP servers
  descfit simulate [options]       per-skill listing simulation
  descfit mcp [options]            MCP server bill (estimate, or --probe)
  descfit stress <skill> [options] author test: survival vs installed count
  descfit mcp-serve                run as an MCP stdio server (read-only)

OPTIONS:
  --path <dir>          scan this dir instead of defaults (repeatable);
                        a dir containing SKILL.md files and/or MCP configs
  --mcp-config <file>   extra MCP config file (repeatable)
  --include-defaults    also scan ~/.claude/skills, ~/.codex/skills,
                        ./.claude/skills, ~/.claude.json, .mcp.json, ...
  --agent <name>        claude-code | codex | both   (default: both for
                        check, claude-code for simulate/stress)
  --context <size>      context window: 200k (default), 1m, 1000000, unknown
  --json                machine-readable output
  --no-fail             always exit 0 (default: exit 1 on name-only /
                        omitted / duplicate findings, 2 on usage errors)
  --probe               mcp/check only: actually spawn configured stdio MCP
                        servers and measure tools/list. OFF by default —
                        descfit never runs configured commands unasked.
  --probe-timeout-ms N  per-server probe timeout (default 5000)
  --assume-tools N      estimate assumption: tools per MCP server (default 10)
  --assume-tokens N     estimate assumption: tokens per tool def (default 400)
  --installed <list>    stress counts, e.g. 15,30,60 (default)
  --filler-chars N      stress filler description length (default 400)
  -h, --help            this help
  -V, --version         version

Simulation rules: public docs, 2026-12 (Claude Code: description+when_to_use
capped at 1536 chars, listing budget ~1% of context, overflow drops
descriptions; Codex: 1024-char entries, ~2% of context / 8000 chars if
unknown, shorten first then omit). Visibility simulation only — not a
trigger-rate guarantee. Read-only and offline except explicit --probe.
";

#[derive(Default)]
struct Args {
    cmd: String,
    positional: Vec<String>,
    paths: Vec<PathBuf>,
    mcp_configs: Vec<PathBuf>,
    include_defaults: bool,
    agent: Option<String>,
    context: Option<u64>,
    context_set: bool,
    json: bool,
    no_fail: bool,
    probe: bool,
    probe_timeout_ms: u64,
    assume_tools: u64,
    assume_tokens: u64,
    installed: Vec<usize>,
    filler_chars: usize,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut a = Args {
        cmd: "check".into(),
        context: Some(200_000),
        probe_timeout_ms: 5000,
        assume_tools: 10,
        assume_tokens: 400,
        installed: vec![15, 30, 60],
        filler_chars: 400,
        ..Default::default()
    };
    let mut i = 0;
    let mut cmd_set = false;
    while i < argv.len() {
        let arg = &argv[i];
        let next = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("descfit {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--path" => a.paths.push(PathBuf::from(next(&mut i)?)),
            "--mcp-config" => a.mcp_configs.push(PathBuf::from(next(&mut i)?)),
            "--include-defaults" => a.include_defaults = true,
            "--agent" => a.agent = Some(next(&mut i)?),
            "--context" => {
                a.context = parse_context(&next(&mut i)?)?;
                a.context_set = true;
            }
            "--json" => a.json = true,
            "--no-fail" => a.no_fail = true,
            "--probe" => a.probe = true,
            "--probe-timeout-ms" => {
                a.probe_timeout_ms = next(&mut i)?
                    .parse()
                    .map_err(|_| "bad --probe-timeout-ms")?
            }
            "--assume-tools" => {
                a.assume_tools = next(&mut i)?.parse().map_err(|_| "bad --assume-tools")?
            }
            "--assume-tokens" => {
                a.assume_tokens = next(&mut i)?.parse().map_err(|_| "bad --assume-tokens")?
            }
            "--installed" => {
                a.installed = next(&mut i)?
                    .split(',')
                    .map(|x| {
                        x.trim()
                            .parse::<usize>()
                            .map_err(|_| "bad --installed list")
                    })
                    .collect::<Result<_, _>>()?;
            }
            "--filler-chars" => {
                a.filler_chars = next(&mut i)?.parse().map_err(|_| "bad --filler-chars")?
            }
            s if s.starts_with('-') => return Err(format!("unknown flag {s} (see --help)")),
            s => {
                if !cmd_set
                    && matches!(
                        s,
                        "check" | "scan" | "simulate" | "mcp" | "stress" | "mcp-serve"
                    )
                {
                    a.cmd = s.to_string();
                    cmd_set = true;
                } else {
                    a.positional.push(s.to_string());
                }
            }
        }
        i += 1;
    }
    let _ = a.context_set;
    Ok(a)
}

fn agents_for(a: &Args, default_both: bool) -> Result<Vec<Agent>, String> {
    match a.agent.as_deref() {
        None if default_both => Ok(vec![Agent::ClaudeCode, Agent::Codex]),
        None => Ok(vec![Agent::ClaudeCode]),
        Some("both") => Ok(vec![Agent::ClaudeCode, Agent::Codex]),
        Some(s) => Ok(vec![Agent::parse(s)?]),
    }
}

fn scan_opts(a: &Args) -> ScanOptions {
    ScanOptions {
        paths: a.paths.clone(),
        include_defaults: a.include_defaults,
    }
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}
fn s(v: &str) -> Value {
    Value::Str(v.to_string())
}
fn n(v: u64) -> Value {
    Value::Num(v as f64)
}

fn sim_json(sim: &Simulation) -> Value {
    obj(vec![
        ("agent", s(sim.agent.label())),
        (
            "context_tokens",
            sim.context_tokens.map(n).unwrap_or(Value::Null),
        ),
        ("budget_est_tokens", n(sim.budget_tokens)),
        ("used_est_tokens", n(sim.used_tokens)),
        (
            "counts",
            obj(vec![
                ("visible", n(sim.count(Status::Visible) as u64)),
                ("truncated", n(sim.count(Status::Truncated) as u64)),
                ("shortened", n(sim.count(Status::Shortened) as u64)),
                ("name_only", n(sim.count(Status::NameOnly) as u64)),
                ("omitted", n(sim.count(Status::Omitted) as u64)),
            ]),
        ),
        (
            "entries",
            Value::Arr(
                sim.entries
                    .iter()
                    .map(|e| {
                        obj(vec![
                            ("name", s(&e.name)),
                            ("status", s(e.status.label())),
                            ("full_chars", n(e.full_chars as u64)),
                            ("visible_chars", n(e.visible_chars as u64)),
                            ("est_tokens", n(e.est_tokens)),
                            (
                                "lost_triggers",
                                Value::Arr(e.lost_triggers.iter().map(|t| s(t)).collect()),
                            ),
                            ("path", s(&e.path.display().to_string())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn servers_json(servers: &[McpServer]) -> Value {
    Value::Arr(
        servers
            .iter()
            .map(|sv| {
                obj(vec![
                    ("name", s(&sv.name)),
                    ("dialect", s(&sv.dialect)),
                    ("config", s(&sv.config_path.display().to_string())),
                    (
                        "command",
                        sv.command
                            .as_deref()
                            .map(|c| s(&basename(c)))
                            .unwrap_or(Value::Null),
                    ),
                    ("args_count", n(sv.args.len() as u64)),
                    ("url", sv.url.as_deref().map(s).unwrap_or(Value::Null)),
                    ("env_keys", n(sv.env_keys as u64)),
                    ("enabled", Value::Bool(sv.enabled)),
                ])
            })
            .collect(),
    )
}

fn basename(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

fn print_sim_human(sim: &Simulation, verbose: bool) {
    println!(
        "{} listing (context {}, budget ~{} est. tokens, used ~{}):",
        sim.agent.label(),
        sim.context_tokens
            .map(|c| format!("{}k", c / 1000))
            .unwrap_or_else(|| "unknown".into()),
        sim.budget_tokens,
        sim.used_tokens
    );
    println!(
        "  {} visible · {} truncated · {} shortened · {} name-only · {} omitted  (of {} skills)",
        sim.count(Status::Visible),
        sim.count(Status::Truncated),
        sim.count(Status::Shortened),
        sim.count(Status::NameOnly),
        sim.count(Status::Omitted),
        sim.entries.len()
    );
    let mut shown = 0usize;
    let hidden_total = sim
        .entries
        .iter()
        .filter(|e| e.status != Status::Visible)
        .count();
    for e in &sim.entries {
        if verbose || (e.status != Status::Visible && shown < 20) {
            shown += 1;
            let lost = if e.lost_triggers.is_empty() {
                String::new()
            } else {
                format!("  lost: {}", e.lost_triggers.join(", "))
            };
            println!(
                "  [{:<9}] {:<28} {}/{} chars{}",
                e.status.label(),
                truncate_label(&e.name, 28),
                e.visible_chars,
                e.full_chars,
                lost
            );
        }
    }
    if !verbose && hidden_total > 20 {
        println!(
            "  … and {} more degraded skill(s) — run `descfit simulate` for the full list",
            hidden_total - 20
        );
    }
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max - 1).collect();
        format!("{t}…")
    }
}

struct McpReport {
    servers: Vec<McpServer>,
    probes: Option<Vec<ProbeResult>>,
}

fn mcp_report(a: &Args) -> McpReport {
    let servers = discover_mcp_servers(&scan_opts(a), &a.mcp_configs);
    let probes = if a.probe {
        eprintln!(
            "descfit: --probe given, spawning {} configured MCP server(s) to ask tools/list (timeout {}ms each)",
            servers.iter().filter(|s| s.enabled).count(),
            a.probe_timeout_ms
        );
        Some(
            servers
                .iter()
                .filter(|s| s.enabled)
                .map(|s| probe_server(s, Duration::from_millis(a.probe_timeout_ms)))
                .collect(),
        )
    } else {
        None
    };
    McpReport { servers, probes }
}

fn mcp_json(a: &Args, r: &McpReport) -> Value {
    let est = estimate_mcp_bill(&r.servers, a.assume_tools, a.assume_tokens);
    let mut pairs = vec![
        ("servers", servers_json(&r.servers)),
        (
            "estimate",
            obj(vec![
                ("enabled_servers", n(est.enabled as u64)),
                ("assumed_tools_per_server", n(est.assumed_tools_per_server)),
                ("assumed_tokens_per_tool", n(est.assumed_tokens_per_tool)),
                ("est_tools", n(est.est_tools)),
                ("est_tokens_per_turn", n(est.est_tokens_per_turn)),
                (
                    "range_tokens_per_turn",
                    Value::Arr(vec![n(est.low_tokens), n(est.high_tokens)]),
                ),
                (
                    "note",
                    s("estimate from config only; --probe measures real tools/list"),
                ),
            ]),
        ),
        (
            "duplicate_servers",
            Value::Arr(
                duplicate_names(r.servers.iter().map(|x| x.name.as_str()))
                    .iter()
                    .map(|(name, c)| obj(vec![("name", s(name)), ("count", n(*c as u64))]))
                    .collect(),
            ),
        ),
    ];
    if let Some(probes) = &r.probes {
        pairs.push((
            "probe",
            obj(vec![
                (
                    "results",
                    Value::Arr(
                        probes
                            .iter()
                            .map(|p| {
                                obj(vec![
                                    ("server", s(&p.server)),
                                    ("ok", Value::Bool(p.ok)),
                                    ("error", p.error.as_deref().map(s).unwrap_or(Value::Null)),
                                    ("tools", Value::Arr(p.tools.iter().map(|t| s(t)).collect())),
                                    ("definition_chars", n(p.definition_chars as u64)),
                                    ("est_tokens_per_turn", n(p.est_tokens)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "total_est_tokens_per_turn",
                    n(probes.iter().map(|p| p.est_tokens).sum()),
                ),
                (
                    "duplicate_tools",
                    Value::Arr(
                        duplicate_tools(probes)
                            .iter()
                            .map(|(t, srvs)| {
                                obj(vec![
                                    ("tool", s(t)),
                                    ("servers", Value::Arr(srvs.iter().map(|x| s(x)).collect())),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
        ));
    }
    obj(pairs)
}

fn print_mcp_human(a: &Args, r: &McpReport) {
    let est = estimate_mcp_bill(&r.servers, a.assume_tools, a.assume_tokens);
    println!(
        "MCP: {} configured server(s), {} enabled",
        est.servers, est.enabled
    );
    for sv in &r.servers {
        println!(
            "  {:<24} [{:<18}] {}{}",
            truncate_label(&sv.name, 24),
            truncate_label(&sv.dialect, 18),
            sv.command
                .as_deref()
                .map(basename)
                .unwrap_or_else(|| sv.url.clone().unwrap_or_default()),
            if sv.enabled { "" } else { " (disabled)" }
        );
    }
    match &r.probes {
        None => println!(
            "  tool-definition bill: ~{} tools × ~{} tok ≈ {} est. tokens/turn (range {}–{}; ESTIMATE from config only — run with --probe to measure tools/list)",
            est.est_tools, est.assumed_tokens_per_tool, est.est_tokens_per_turn, est.low_tokens, est.high_tokens
        ),
        Some(probes) => {
            for p in probes {
                if p.ok {
                    println!(
                        "  probe {:<22} {} tools, {} def chars ≈ {} est. tokens/turn",
                        truncate_label(&p.server, 22),
                        p.tools.len(),
                        p.definition_chars,
                        p.est_tokens
                    );
                } else {
                    println!("  probe {:<22} FAILED: {}", truncate_label(&p.server, 22), p.error.as_deref().unwrap_or("?"));
                }
            }
            println!(
                "  measured total: ~{} est. tokens/turn in tool definitions",
                probes.iter().map(|p| p.est_tokens).sum::<u64>()
            );
            for (t, srvs) in duplicate_tools(probes) {
                println!("  duplicate tool '{t}' from: {}", srvs.join(", "));
            }
        }
    }
    for (name, c) in duplicate_names(r.servers.iter().map(|x| x.name.as_str())) {
        println!("  duplicate MCP server name '{name}' x{c} (later config may shadow earlier)");
    }
}

fn findings_exit(a: &Args, problems: usize) -> ExitCode {
    if problems > 0 && !a.no_fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn run(a: &Args) -> Result<ExitCode, String> {
    match a.cmd.as_str() {
        "mcp-serve" => Ok(ExitCode::from(descfit::mcp_serve::serve() as u8)),
        "scan" => {
            let skills = discover_skills(&scan_opts(a));
            let servers = discover_mcp_servers(&scan_opts(a), &a.mcp_configs);
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        (
                            "skills",
                            Value::Arr(
                                skills
                                    .iter()
                                    .map(|sk| {
                                        obj(vec![
                                            ("name", s(&sk.name)),
                                            (
                                                "listing_chars",
                                                n(sk.listing_text().chars().count() as u64),
                                            ),
                                            (
                                                "missing_description",
                                                Value::Bool(sk.missing_description),
                                            ),
                                            ("path", s(&sk.path.display().to_string())),
                                            ("source_root", s(&sk.source_root)),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        ("mcp_servers", servers_json(&servers)),
                    ])
                    .to_string_compact()
                );
            } else {
                println!("{} skill(s):", skills.len());
                for sk in &skills {
                    println!(
                        "  {:<28} {:>5} chars  {}{}",
                        truncate_label(&sk.name, 28),
                        sk.listing_text().chars().count(),
                        sk.path.display(),
                        if sk.missing_description {
                            "  (no description!)"
                        } else {
                            ""
                        }
                    );
                }
                println!("{} MCP server(s) configured:", servers.len());
                for sv in &servers {
                    println!(
                        "  {:<24} [{}] {}",
                        truncate_label(&sv.name, 24),
                        sv.dialect,
                        sv.config_path.display()
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "simulate" => {
            let skills = discover_skills(&scan_opts(a));
            let sims: Vec<Simulation> = agents_for(a, false)?
                .iter()
                .map(|ag| simulate(&skills, *ag, a.context))
                .collect();
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        (
                            "simulations",
                            Value::Arr(sims.iter().map(sim_json).collect())
                        ),
                    ])
                    .to_string_compact()
                );
            } else {
                for sim in &sims {
                    print_sim_human(sim, true);
                }
                println!(
                    "(visibility simulation, rules {RULES_VERSION}; not a trigger-rate guarantee)"
                );
            }
            Ok(findings_exit(a, sims.iter().map(|x| x.problems()).sum()))
        }
        "mcp" => {
            let r = mcp_report(a);
            if a.json {
                println!(
                    "{}",
                    obj(vec![("rules", s(RULES_VERSION)), ("mcp", mcp_json(a, &r))])
                        .to_string_compact()
                );
            } else {
                print_mcp_human(a, &r);
            }
            let dup = duplicate_names(r.servers.iter().map(|x| x.name.as_str())).len();
            Ok(findings_exit(a, dup))
        }
        "stress" => {
            let target_arg = a.positional.first().ok_or(
                "stress needs a skill: descfit stress <path-to-skill-dir-or-SKILL.md | skill-name>",
            )?;
            let target = load_target_skill(a, target_arg)?;
            let agent = agents_for(a, false)?[0];
            let (rows, ceiling) = stress(&target, &a.installed, a.filler_chars, agent, a.context);
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("skill", s(&target.name)),
                        ("agent", s(agent.label())),
                        ("filler_chars", n(a.filler_chars as u64)),
                        (
                            "assumption",
                            s("target placed last (worst case); fillers are synthetic")
                        ),
                        (
                            "rows",
                            Value::Arr(
                                rows.iter()
                                    .map(|r| {
                                        obj(vec![
                                            ("installed_fillers", n(r.installed as u64)),
                                            ("status", s(r.status.label())),
                                            ("visible_chars", n(r.visible_chars as u64)),
                                            ("full_chars", n(r.full_chars as u64)),
                                            (
                                                "lost_triggers",
                                                Value::Arr(
                                                    r.lost_triggers.iter().map(|t| s(t)).collect(),
                                                ),
                                            ),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "survival_ceiling_fillers",
                            ceiling.map(|c| n(c as u64)).unwrap_or(Value::Null)
                        ),
                    ])
                    .to_string_compact()
                );
            } else {
                println!(
                    "stress '{}' ({} chars) on {}, fillers {} chars each, target last (worst case):",
                    target.name,
                    target.listing_text().chars().count(),
                    agent.label(),
                    a.filler_chars
                );
                for r in &rows {
                    println!(
                        "  {:>4} other skills installed -> {:<9} {}/{} chars visible{}",
                        r.installed,
                        r.status.label(),
                        r.visible_chars,
                        r.full_chars,
                        if r.lost_triggers.is_empty() {
                            String::new()
                        } else {
                            format!("  lost: {}", r.lost_triggers.join(", "))
                        }
                    );
                }
                match ceiling {
                    Some(c) => println!("  survival ceiling: stays more than name-only up to ~{c} such fillers"),
                    None => println!("  survival ceiling: already name-only/omitted with zero fillers (description over cap/budget alone)"),
                }
            }
            Ok(findings_exit(
                a,
                rows.iter().filter(|r| r.status.is_problem()).count(),
            ))
        }
        _ => {
            // check: one-screen bill
            let skills = discover_skills(&scan_opts(a));
            let sims: Vec<Simulation> = agents_for(a, true)?
                .iter()
                .map(|ag| simulate(&skills, *ag, a.context))
                .collect();
            let r = mcp_report(a);
            let dup_skills = duplicate_names(skills.iter().map(|x| x.name.as_str()));
            let dup_servers = duplicate_names(r.servers.iter().map(|x| x.name.as_str()));
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("skills_found", n(skills.len() as u64)),
                        (
                            "duplicate_skills",
                            Value::Arr(
                                dup_skills
                                    .iter()
                                    .map(|(name, c)| obj(vec![
                                        ("name", s(name)),
                                        ("count", n(*c as u64))
                                    ]))
                                    .collect(),
                            ),
                        ),
                        (
                            "simulations",
                            Value::Arr(sims.iter().map(sim_json).collect())
                        ),
                        ("mcp", mcp_json(a, &r)),
                    ])
                    .to_string_compact()
                );
            } else {
                println!("descfit bill — {} skill(s) found (rules {RULES_VERSION}, visibility simulation)", skills.len());
                for sim in &sims {
                    print_sim_human(sim, false);
                }
                for (name, c) in &dup_skills {
                    println!("duplicate skill name '{name}' x{c}");
                }
                print_mcp_human(a, &r);
                let problems: usize = sims.iter().map(|x| x.problems()).sum();
                if skills.is_empty() && r.servers.is_empty() {
                    println!("nothing found — try --path <dir> or --include-defaults");
                } else if problems == 0 && dup_skills.is_empty() && dup_servers.is_empty() {
                    println!(
                        "verdict: every description survives the listing at this context size."
                    );
                } else {
                    println!(
                        "verdict: {} finding(s): skill(s) lose their description in the listing — front-load trigger words, shorten descriptions, or uninstall what you don't use. (Visibility only; triggering also depends on the model.)",
                        problems
                    );
                }
            }
            let problems: usize = sims.iter().map(|x| x.problems()).sum::<usize>()
                + dup_skills.len()
                + dup_servers.len();
            Ok(findings_exit(a, problems))
        }
    }
}

fn load_target_skill(a: &Args, target: &str) -> Result<Skill, String> {
    let p = PathBuf::from(target);
    let file = if p.is_dir() {
        p.join("SKILL.md")
    } else {
        p.clone()
    };
    if file.is_file() {
        let content = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let fallback = file
            .parent()
            .and_then(|x| x.file_name())
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_else(|| "skill".into());
        return Ok(parse_skill_md(&content, &fallback, &file, "stress"));
    }
    // treat as a skill name among discovered skills
    let skills = discover_skills(&scan_opts(a));
    skills
        .into_iter()
        .find(|sk| sk.name.eq_ignore_ascii_case(target))
        .ok_or_else(|| format!("skill '{target}' not found as path or discovered name"))
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&argv).and_then(|a| run(&a)) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("descfit: {e}");
            let _ = escape; // keep import used in all cfgs
            ExitCode::from(2)
        }
    }
}
