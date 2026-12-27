//! MCP stdio server mode (`descfit mcp-serve`): expose check/simulate/scan
//! as MCP tools so an agent can audit its own listing. Read-only; probe is
//! never exposed here (no executing configured commands via MCP).

use crate::json::{self, Value};
use crate::{
    assumptions, discover_mcp_servers_with_warnings, discover_skills_with_warnings, simulate,
    Agent, ScanOptions,
};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;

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

fn tools_list() -> Value {
    let schema = |props: Vec<(&str, &str)>| {
        obj(vec![
            ("type", s("object")),
            (
                "properties",
                obj(props
                    .into_iter()
                    .map(|(k, d)| (k, obj(vec![("type", s("string")), ("description", s(d))])))
                    .collect()),
            ),
        ])
    };
    Value::Arr(vec![
        obj(vec![
            ("name", s("descfit_check")),
            (
                "description",
                s("Audit installed skills+MCP: simulate the listing Claude Code/Codex see, report truncated/name-only/omitted skills, lost trigger words, duplicates and the estimated MCP token bill. Read-only, offline."),
            ),
            (
                "inputSchema",
                schema(vec![
                    ("path", "Directory to scan instead of default skill/MCP locations"),
                    ("agent", "claude-code or codex (default claude-code)"),
                    ("context", "Context window, e.g. 200k (default), 1m, unknown"),
                ]),
            ),
        ]),
        obj(vec![
            ("name", s("descfit_simulate")),
            (
                "description",
                s("Simulate one agent's skill listing in detail: per-skill visible/truncated/shortened/name-only/omitted status and lost trigger words."),
            ),
            (
                "inputSchema",
                schema(vec![
                    ("path", "Directory to scan instead of defaults"),
                    ("agent", "claude-code or codex"),
                    ("context", "Context window, e.g. 200k, 1m, unknown"),
                ]),
            ),
        ]),
        obj(vec![
            ("name", s("descfit_scan")),
            (
                "description",
                s("List discovered skills and configured MCP servers (names, paths, dialects) without simulating."),
            ),
            ("inputSchema", schema(vec![("path", "Directory to scan instead of defaults")])),
        ]),
    ])
}

fn run_tool(name: &str, args: &Value) -> Result<String, String> {
    let path = args.get("path").and_then(|v| v.as_str()).map(PathBuf::from);
    let opts = ScanOptions {
        paths: path.into_iter().collect(),
        include_defaults: false,
    };
    let agent = Agent::parse(
        args.get("agent")
            .and_then(|v| v.as_str())
            .unwrap_or("claude-code"),
    )?;
    let context = crate::parse_context(
        args.get("context")
            .and_then(|v| v.as_str())
            .unwrap_or("200k"),
    )?;
    let (skills, skill_warnings) = discover_skills_with_warnings(&opts);
    match name {
        "descfit_scan" => {
            let (servers, mcp_warnings) = discover_mcp_servers_with_warnings(&opts, &[]);
            let mut out = format!("{} skills, {} MCP servers\n", skills.len(), servers.len());
            for sk in &skills {
                out.push_str(&format!(
                    "skill {} ({} chars) {}\n",
                    sk.name,
                    sk.listing_text().chars().count(),
                    sk.path.display()
                ));
            }
            for sv in &servers {
                out.push_str(&format!(
                    "mcp {} [{}] {}\n",
                    sv.name,
                    sv.dialect,
                    sv.config_path.display()
                ));
            }
            for w in skill_warnings.iter().chain(mcp_warnings.iter()) {
                out.push_str(&format!("warning: {w}\n"));
            }
            out.push_str("config secrets are redacted: only names/counts are reported\n");
            Ok(out)
        }
        "descfit_simulate" | "descfit_check" => {
            let sim = simulate(&skills, agent, context);
            let mut out = format!(
                "{} listing: {}/{} est. tokens of budget, {} visible, {} truncated, {} shortened, {} name-only, {} omitted (rules {})\n",
                agent.label(),
                sim.used_tokens,
                sim.budget_tokens,
                sim.count(crate::Status::Visible),
                sim.count(crate::Status::Truncated),
                sim.count(crate::Status::Shortened),
                sim.count(crate::Status::NameOnly),
                sim.count(crate::Status::Omitted),
                crate::RULES_VERSION
            );
            for e in &sim.entries {
                if e.status != crate::Status::Visible {
                    out.push_str(&format!(
                        "{}: {} ({}/{} chars visible) lost triggers: {}\n",
                        e.name,
                        e.status.label(),
                        e.visible_chars,
                        e.full_chars,
                        e.lost_triggers.join(", ")
                    ));
                }
            }
            if name == "descfit_check" {
                let (servers, mcp_warnings) = discover_mcp_servers_with_warnings(&opts, &[]);
                let est = crate::estimate_mcp_bill(&servers, 10, 400);
                out.push_str(&format!(
                    "MCP: {} servers ({} enabled), estimated ~{} tools, ~{} est. tokens/turn (estimate only; run descfit check --probe locally for real numbers)\n",
                    est.servers, est.enabled, est.est_tools, est.est_tokens_per_turn
                ));
                for (n, c) in crate::duplicate_names(skills.iter().map(|x| x.name.as_str())) {
                    out.push_str(&format!("duplicate skill name: {n} x{c}\n"));
                }
                for (n, c) in crate::duplicate_names(servers.iter().map(|x| x.name.as_str())) {
                    out.push_str(&format!("duplicate MCP server name: {n} x{c}\n"));
                }
                for w in &mcp_warnings {
                    out.push_str(&format!("warning: {w}\n"));
                }
            }
            for w in &skill_warnings {
                out.push_str(&format!("warning: {w}\n"));
            }
            out.push_str("assumptions:\n");
            for a in assumptions() {
                out.push_str(&format!("- {a}\n"));
            }
            Ok(out)
        }
        other => Err(format!("unknown tool {other}")),
    }
}

pub fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(req) = json::parse(line) else { continue };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let result: Option<Result<Value, String>> = match method {
            "initialize" => Some(Ok(obj(vec![
                ("protocolVersion", s("2024-11-05")),
                ("capabilities", obj(vec![("tools", obj(vec![]))])),
                (
                    "serverInfo",
                    obj(vec![
                        ("name", s("descfit")),
                        ("version", s(env!("CARGO_PKG_VERSION"))),
                    ]),
                ),
            ]))),
            "ping" => Some(Ok(obj(vec![]))),
            "tools/list" => Some(Ok(obj(vec![("tools", tools_list())]))),
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(Value::Null);
                let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                Some(match run_tool(name, &args) {
                    Ok(text) => Ok(obj(vec![(
                        "content",
                        Value::Arr(vec![obj(vec![("type", s("text")), ("text", s(&text))])]),
                    )])),
                    Err(e) => Ok(obj(vec![
                        (
                            "content",
                            Value::Arr(vec![obj(vec![("type", s("text")), ("text", s(&e))])]),
                        ),
                        ("isError", Value::Bool(true)),
                    ])),
                })
            }
            _ if id.is_none() => None, // notification
            _ => Some(Err(format!("method not found: {method}"))),
        };
        if let (Some(id), Some(result)) = (id, result) {
            let resp = match result {
                Ok(r) => obj(vec![("jsonrpc", s("2.0")), ("id", id), ("result", r)]),
                Err(e) => obj(vec![
                    ("jsonrpc", s("2.0")),
                    ("id", id),
                    (
                        "error",
                        obj(vec![("code", Value::Num(-32601.0)), ("message", s(&e))]),
                    ),
                ]),
            };
            let _ = writeln!(stdout, "{}", resp.to_string_compact());
            let _ = stdout.flush();
        }
    }
    0
}
