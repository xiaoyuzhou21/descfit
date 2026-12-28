# descfit

> 📦 **Merged into pipefit**: everything descfit did is now [`pipefit describe`](https://github.com/xiaoyuzhou21/pipefit#describe-skillmcp-listing-visibility-bill-descfit-merged-in) (`pipefit describe check/scan/simulate/mcp/stress`, MCP tools `describe_*`). This repo is archived to preserve history; descfit 0.1.0 on crates.io stays but will not be updated — please switch to `cargo install pipefit`.

> 🛠️ **维护模式**：本项目仍可用，欢迎提 issue；后续只修真 bug 与安全问题，不再加新功能。
> **Maintenance mode:** still usable and issues are welcome; only real bug and security fixes from here, no new features.

**Installed a skill / MCP server but it never triggers?** descfit simulates,
offline, the listing Claude Code / Codex actually see — which skill
descriptions are truncated, reduced to name-only, or omitted entirely, which
trigger words fell past the cut, and what your MCP tool definitions cost you
every turn.

[中文说明](README.zh-CN.md)

```console
$ descfit check --path examples --lang en
descfit bill — 2 skill(s) found (rules 2026-12 public docs, visibility simulation)
claude-code listing (context 200k, budget ~2000 est. tokens, used ~369):
  2 visible · 0 truncated · 0 shortened · 0 name-only · 0 omitted  (of 2 skills)
codex listing (context 200k, budget ~4000 est. tokens, used ~282):
  1 visible · 1 truncated · 0 shortened · 0 name-only · 0 omitted  (of 2 skills)
  [truncated] pdf-tools                    1024/1372 chars  lost: invoice reconciliation, …
MCP: 2 configured server(s), 2 enabled
  docs                     [claude-project    ] remote URL (redacted), https
  filesystem               [claude-project    ] npx (3 args, values redacted)
  tool-definition bill: ~20 tools × ~400 tok ≈ 8000 est. tokens/turn (range 4000–16000;
  ESTIMATE from config only — run with --probe to measure tools/list)
verdict: 1 degradation(s): descriptions truncated/shortened or missing, …
```

With 160 installed skills (~383-char descriptions, 200k context) the same
check shows the failure direction people report: Claude Code keeps 14
descriptions and drops 146 to name-only; Codex shortens all 160.


**No command line?** Grab the [desktop app](https://github.com/xiaoyuzhou21/descfit/releases/tag/app-v0.1.0): one-click scan of your skills/MCP bill (macOS .dmg for both archs / Windows setup.exe / Linux .deb + AppImage, unsigned — see release notes for first-open steps). The tar.gz/zip below is the CLI build for terminals and AI agents.

## Why

Skill triggering depends on a *listing* the agent builds from every installed
skill's name + description, under a hard budget. Publicly documented rules
(captured 2026-12):

| | Claude Code | Codex |
|---|---|---|
| Per-skill cap | `description` + `when_to_use` truncated at **1536 chars** | entry capped at **1024 chars** |
| Listing budget | ~**1% of context**; overflow drops descriptions (least-used first) | ~**2% of context** (8000 chars if window unknown); shorten first, then omit |

MCP tool definitions are re-sent every turn; a few servers can cost tens of
thousands of tokens per turn before you type anything. Generic skill linters
check one file at a time — descfit simulates the **whole installed set**
against the budget, names the **lost trigger words**, and puts a number on
the **token bill**.

## Commands

```console
descfit [check]              # one-screen bill (both agents)
descfit scan                 # discovered skills + MCP servers
descfit simulate --agent codex --context 200k
descfit mcp                  # MCP bill, estimate from config only
descfit mcp --probe          # spawn stdio servers, measure real tools/list
descfit stress ./my-skill --installed 15,30,60   # author survival test
descfit mcp-serve            # run as an MCP stdio server (read-only tools)
```

Options: `--path <dir>` (repeatable; scan this instead of defaults),
`--include-defaults`, `--mcp-config <file>`, `--agent claude-code|codex|both`,
`--context 200k|1m|unknown`, `--lang zh|en` (interface language; default
follows locale, Chinese when unset/other), `--json`, `--no-fail`,
`--assume-tools/--assume-tokens` (estimate assumptions),
`--filler-chars` (stress). Exit codes: `0` clean/degraded-only, `1`
findings (name-only / omitted / duplicates / malformed-config warnings /
nothing found — an empty scan is never a pass), `2` usage error
(including a nonexistent `--path`) — CI-friendly. Every report carries
its `assumptions` (in `--json`, and as a footer in human output) and an
honest `verdict`: `clean` only when every description is fully visible;
truncation/missing descriptions report `degraded`, never a false pass.

Discovery (read-only): `~/.claude/skills`, `~/.codex/skills`,
`~/.agents/skills`, `./.claude/skills`, `./.codex/skills`, `./skills`, and MCP
configs `.mcp.json`, `~/.claude.json` (incl. per-project), `.cursor/mcp.json`,
`.vscode/mcp.json` (`servers`), Codex `config.toml` (`[mcp_servers.*]`).

`stress` places your skill **last** among synthetic filler skills (worst
case) and reports its status at each installed count plus a survival
ceiling: the most fillers it tolerates before going name-only.

## Safety

- Default mode is **read-only and offline**. Configured MCP commands are
  **never executed** unless you pass `--probe` explicitly (per-server
  timeout, default 5s; remote/url servers are not probed).
- **Secrets are redacted, always**: URL host/path/userinfo/query values,
  command text (only an allowlisted launcher like `npx`/`node` is named),
  arg values, env values and header values are never printed — only
  presence and counts (`url_has_credentials`, `args_count`, …). Probe
  errors report codes/kinds only, never server payloads.
- No security scanning, no trigger-rate claims (see below).

## Honest boundaries

- This is a **visibility simulation** under rules as publicly documented in
  **2026-12**. Agents change these rules without notice. A fully visible
  description can still not trigger; a truncated one sometimes does.
  descfit never guarantees triggering.
- Claude Code really drops *least-used* descriptions first; usage is
  unknowable offline, so descfit drops from the tail of discovery order —
  a pessimistic, reproducible stand-in, stated in the output assumptions.
- Token numbers are estimates (~4 ASCII chars/token, ~1 non-ASCII
  char/token), and the no-probe MCP bill is an explicit assumption
  (default 10 tools/server × 400 tokens/tool, with a range). `--probe`
  measures real `tools/list` payloads.
- Codex shortening is modelled as longest-first halving to a 40-char floor;
  the real algorithm is not fully public.

## Install

macOS / Linux (detects OS/arch, verifies SHA256, installs to `~/.local/bin`):

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/descfit/main/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/descfit/main/install.ps1 | iex
```

> Wary of `curl | sh`? Fair — the scripts are short; read
> [install.sh](install.sh) first, or download your platform's archive
> from [Releases](https://github.com/xiaoyuzhou21/descfit/releases) and
> verify it against `SHA256SUMS.txt` (`sha256sum -c SHA256SUMS.txt`).
> Then run `descfit --version` to verify.

**Let your AI install it** — copy this one sentence to your AI agent:

> Please install descfit for me: download the build for my system from
> the latest Release at https://github.com/xiaoyuzhou21/descfit, verify
> its SHA256, put it on PATH, run `descfit --version` to verify, and tell
> me how to use it (one line: audit why an installed skill/MCP never
> triggers — `descfit check`). Agent-readable steps: [llms.txt](llms.txt).

| Platform | Asset |
|---|---|
| Linux x86_64 | `descfit-v0.1.0-linux-x86_64.tar.gz` |
| Linux arm64 | `descfit-v0.1.0-linux-arm64.tar.gz` |
| macOS Apple Silicon (arm64) | `descfit-v0.1.0-macos-arm64.tar.gz` |
| macOS Intel (x86_64) | `descfit-v0.1.0-macos-x86_64.tar.gz` |
| Windows x86_64 | `descfit-v0.1.0-windows-x86_64.zip` |

Or build from source (zero dependencies, ~0.6 MB binary):

```console
cargo install --git https://github.com/xiaoyuzhou21/descfit
# or from a checkout:
cargo build --release
```

Use as an MCP server: `{"mcpServers": {"descfit": {"command": "descfit", "args": ["mcp-serve"]}}}`
— tools `descfit_check`, `descfit_simulate`, `descfit_scan` (probe is never
exposed over MCP). A ready-made skill is in [`skills/descfit/SKILL.md`](skills/descfit/SKILL.md).

## License

MIT © Alejandro

## MCP Registry

- MCP Registry name: `mcp-name: io.github.xiaoyuzhou21/descfit`
- 作为 MCP 服务器运行 / Run as an MCP server (stdio): `descfit mcp`
