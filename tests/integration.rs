use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_descfit"))
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("descfit-test-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_skill(root: &std::path::Path, name: &str, desc: &str) {
    let d = root.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {desc}\n---\n# {name}\n"),
    )
    .unwrap();
}

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(bin()).args(args).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[test]
fn fixture_160_skills_truncation_direction() {
    // Reproduces the reported failure direction: with ~160 installed skills
    // the Claude Code listing budget (~1% of 200k) cannot hold all
    // descriptions; the tail degrades to name-only.
    let root = tmpdir("160");
    for i in 0..160 {
        write_skill(
            &root,
            &format!("skill-{i:03}"),
            &"useful capability words ".repeat(16),
        );
    }
    let (code, out) = run(&[
        "simulate",
        "--path",
        root.to_str().unwrap(),
        "--agent",
        "claude-code",
        "--context",
        "200k",
        "--json",
    ]);
    assert_eq!(code, 1, "findings should exit 1: {out}");
    assert!(out.contains("\"name_only\""), "{out}");
    assert!(
        !out.contains("\"name_only\":0"),
        "expected name-only > 0: {out}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_one_screen_and_json() {
    let root = tmpdir("check");
    write_skill(&root, "alpha", "Do alpha things. Use when user says alpha.");
    write_skill(&root, "alpha-copy", "dup placeholder");
    // force duplicate name
    std::fs::write(
        root.join("alpha-copy/SKILL.md"),
        "---\nname: alpha\ndescription: duplicate name skill\n---\n",
    )
    .unwrap();
    std::fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{"fs":{"command":"npx","args":["-y","srv"]}}}"#,
    )
    .unwrap();
    let (code, out) = run(&["check", "--path", root.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(out.contains("duplicate skill name 'alpha'"), "{out}");
    assert!(out.contains("ESTIMATE"), "{out}");
    let (code, out) = run(&[
        "check",
        "--path",
        root.to_str().unwrap(),
        "--json",
        "--no-fail",
    ]);
    assert_eq!(code, 0);
    assert!(out.contains("\"skills_found\":2"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn stress_cli() {
    let root = tmpdir("stress");
    write_skill(&root, "mine", &"m".repeat(300));
    let (code, out) = run(&[
        "stress",
        root.join("mine").to_str().unwrap(),
        "--installed",
        "0,60",
    ]);
    assert_eq!(code, 1);
    assert!(out.contains("survival ceiling"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn probe_measures_real_tools_list() {
    // A tiny fake MCP server in python3 (skipped if python3 is absent).
    if Command::new("python3").arg("--version").output().is_err() {
        return;
    }
    let root = tmpdir("probe");
    let server = root.join("fake_mcp.py");
    std::fs::write(
        &server,
        r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    if req.get("method") == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":req["id"],"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}), flush=True)
    elif req.get("method") == "tools/list":
        tools = [{"name":"alpha_tool","description":"does alpha","inputSchema":{"type":"object"}},
                 {"name":"beta_tool","description":"does beta","inputSchema":{"type":"object"}}]
        print(json.dumps({"jsonrpc":"2.0","id":req["id"],"result":{"tools":tools}}), flush=True)
"#,
    )
    .unwrap();
    std::fs::write(
        root.join(".mcp.json"),
        format!(
            r#"{{"mcpServers":{{"fake":{{"command":"python3","args":["{}"]}}}}}}"#,
            server.display()
        ),
    )
    .unwrap();
    // default: no probe, estimate only
    let (_, out) = run(&["mcp", "--path", root.to_str().unwrap()]);
    assert!(out.contains("ESTIMATE"), "{out}");
    // explicit probe
    let (_, out) = run(&["mcp", "--path", root.to_str().unwrap(), "--probe", "--json"]);
    assert!(out.contains("alpha_tool"), "{out}");
    assert!(out.contains("\"total_est_tokens_per_turn\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mcp_serve_handshake_and_tool_call() {
    let root = tmpdir("serve");
    write_skill(&root, "alpha", "Do alpha. Use when alpha.");
    let mut child = Command::new(bin())
        .arg("mcp-serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"descfit_check","arguments":{{"path":"{}"}}}}}}"#,
            root.display()
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("descfit_check"), "{text}");
    assert!(text.contains("listing"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn usage_error_exit_2() {
    let (code, _) = run(&["simulate", "--agent", "banana"]);
    assert_eq!(code, 2);
}
