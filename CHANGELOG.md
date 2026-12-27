# Changelog

## 0.1.0 — 2026-12-28

First release.

- `check` (default): one-screen bill for Claude Code + Codex — visible /
  truncated / shortened / name-only / omitted counts, worst lost trigger
  words, duplicate skill/server names, MCP token bill.
- `scan`: discover skills (`~/.claude/skills`, `~/.codex/skills`,
  `~/.agents/skills`, project `.claude/.codex/skills`, `--path`) and MCP
  configs (`.mcp.json`, `~/.claude.json` incl. per-project, Cursor, VS Code
  `servers`, Codex `config.toml`). Read-only, offline.
- `simulate --agent claude-code|codex --context 200k`: per-skill listing
  simulation under 2026-12 public rules (Claude 1536-char cap + ~1% budget
  dropping descriptions; Codex 1024-char cap + ~2%/8000-char budget,
  shorten-then-omit), with lost-trigger-word extraction.
- `mcp`: configured-server bill as an explicit estimate; `--probe`
  (explicit only, timed out per server) spawns stdio servers and measures
  real `tools/list` definitions; duplicate tool/server detection.
- `stress <skill> --installed 15,30,60`: author survival test against
  synthetic filler skills (target last, worst case) + survival ceiling.
- `mcp-serve`: MCP stdio server exposing `descfit_check`,
  `descfit_simulate`, `descfit_scan` (read-only; probe never exposed).
- `--json` everywhere (with `assumptions`, `warnings`, honest `verdict`);
  exit codes 0 clean-or-degraded-only / 1 findings (name-only, omitted,
  duplicates, malformed-config warnings, nothing found) / 2 usage error
  (including nonexistent `--path`). Truncation/missing descriptions report
  `degraded`, never a false-clean verdict.
- Secret redaction: URL host/path/userinfo/query values, command text
  (allowlisted launcher names only), arg/env/header values are never
  printed — presence and counts only; probe errors carry codes, not
  payloads. Canary regression tests cover every output mode.
- Chinese interface by default, `--lang zh|en` (follows locale).
- One-line installers `install.sh` / `install.ps1` (SHA256-verified)
  and agent-readable `llms.txt`.
- Zero dependencies; hand-rolled JSON / frontmatter / TOML-subset parsing.
