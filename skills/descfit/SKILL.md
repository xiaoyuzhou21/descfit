---
name: descfit
description: Audit why an installed skill or MCP server never triggers. Use when a skill does not trigger, when checking skill description truncation, listing budget, name-only or omitted skills, lost trigger words, duplicate skill/MCP names, or MCP tool-definition token cost per turn.
---

# descfit

Simulate the skill listing the agent actually sees, offline, before blaming
the description wording.

## Run

```bash
descfit check                 # one-screen bill, Claude Code + Codex
descfit check --path <dir>    # scan a specific skills/config directory
descfit simulate --agent codex --context 200k
descfit mcp                   # MCP bill (estimate from config)
descfit stress <skill-dir> --installed 15,30,60
```

Add `--json` for machine-readable output. Exit 1 means findings
(name-only / omitted / duplicates), 0 clean, 2 usage error.

## Interpret

- `truncated`: description+when_to_use passed the per-skill cap
  (Claude Code 1536 chars, Codex 1024). Move trigger words to the front.
- `name-only` / `omitted`: the listing budget (~1% Claude Code, ~2% Codex
  of context) ran out. Shorten descriptions or uninstall unused skills.
- `lost:` lists trigger words that fell past the cut — front-load those.
- MCP bill without `--probe` is an estimate; only suggest `--probe` with
  the user's explicit OK, since it spawns configured servers.

## Boundaries

Visibility simulation under 2026-12 public rules, not a trigger-rate
guarantee. Read-only and offline by default; never run configured MCP
commands without explicit user approval.
