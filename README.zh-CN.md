# descfit

**装了技能 / MCP 却不触发？** descfit 离线模拟 Claude Code / Codex 实际看到的
技能清单（listing）：哪些描述被截断、只剩名字、被整体省略，哪些触发词掉到了
截断点之后，以及你的 MCP 工具定义每轮要烧多少 token。

[English](README.md)

```console
$ descfit check --path examples
descfit bill — 2 skill(s) found (rules 2026-12 public docs, visibility simulation)
claude-code listing (context 200k, budget ~2000 est. tokens, used ~369):
  2 visible · 0 truncated · 0 shortened · 0 name-only · 0 omitted  (of 2 skills)
codex listing (context 200k, budget ~4000 est. tokens, used ~282):
  1 visible · 1 truncated · 0 shortened · 0 name-only · 0 omitted  (of 2 skills)
  [truncated] pdf-tools                    1024/1372 chars  lost: invoice reconciliation, …
MCP: 2 configured server(s), 2 enabled
  tool-definition bill: ~20 tools × ~400 tok ≈ 8000 est. tokens/turn（估算，--probe 实测）
```

装 160 个技能（描述约 383 字符、200k 上下文）时，同一检查复现了大家报告的
失效方向：Claude Code 只保住 14 条描述、146 条只剩名字；Codex 把 160 条全部缩短。

## 为什么

技能触发靠 agent 用所有已装技能的 name+description 拼出的清单，而清单有硬预算。
公开文档规则（2026-12 记录）：

| | Claude Code | Codex |
|---|---|---|
| 单条上限 | `description`+`when_to_use` 截断 **1536 字符** | 单条上限 **1024 字符** |
| 清单预算 | 约上下文 **1%**，溢出丢最少用描述 | 约上下文 **2%**（未知窗口 8000 字符），先缩短后省略 |

MCP 工具定义每轮重发，几个 server 就能每轮烧数万 token。通用技能 linter 是
逐文件检查；descfit 做的是**集合级模拟** + **丢失触发词** + **token 账单**。

## 命令

```console
descfit [check]              # 一屏账单（双 agent）
descfit scan                 # 发现的技能 + MCP server
descfit simulate --agent codex --context 200k
descfit mcp                  # MCP 账单（仅配置估算）
descfit mcp --probe          # 启动 stdio server 实测 tools/list
descfit stress ./my-skill --installed 15,30,60   # 作者存活压力测试
descfit mcp-serve            # 作为 MCP stdio server 运行（只读工具）
```

选项：`--path <目录>`（可重复，替代默认扫描）、`--include-defaults`、
`--mcp-config <文件>`、`--agent claude-code|codex|both`、
`--context 200k|1m|unknown`、`--json`、`--no-fail`、
`--assume-tools/--assume-tokens`（估算假设）、`--filler-chars`（stress）。
退出码：`0` 干净、`1` 有发现（只剩名字/被省略/重名）、`2` 用法错误，可进 CI。

发现范围（只读）：`~/.claude/skills`、`~/.codex/skills`、`~/.agents/skills`、
`./.claude/skills`、`./.codex/skills`、`./skills`，以及 MCP 配置 `.mcp.json`、
`~/.claude.json`（含 per-project）、`.cursor/mcp.json`、`.vscode/mcp.json`
（`servers`）、Codex `config.toml`（`[mcp_servers.*]`）。

`stress` 把你的技能放在合成填充技能的**最后**（最坏情况），报告各安装量下的
存活状态和存活上限（最多容忍多少填充技能才只剩名字）。

## 安全

- 默认**只读、离线**。配置里的 MCP 命令**绝不执行**，除非显式 `--probe`
  （每 server 超时默认 5 秒；远程/url server 不探针）。
- 配置里的 env 值和完整参数列表永不打印。
- 不做安全扫描，不宣称触发率。

## 诚实边界

- 这是按 **2026-12 公开文档规则**做的**可见性模拟**。agent 改规则不会通知你。
  描述全可见也可能不触发，被截断也可能触发；descfit 不保证触发。
- Claude Code 真实逻辑是丢最少用的描述；离线无从得知用量，descfit 按发现顺序
  从尾部丢弃——悲观、可复现的替身，假设写明在输出里。
- token 数是估算（ASCII 约 4 字符/token，非 ASCII 约 1 字符/token）；
  无探针的 MCP 账单是明示假设（默认 10 工具/server × 400 token/工具，带区间）。
  `--probe` 实测真实 `tools/list`。
- Codex 缩短建模为最长优先对折、下限 40 字符；真实算法未完全公开。

## 安装

下载 release 二进制（Linux/macOS/Windows，x86_64 + arm64），或：

```console
cargo install --git https://github.com/xiaoyuzhou21/descfit
# 或本地构建：
cargo build --release   # 零依赖，约 0.6 MB
```

作 MCP server：`{"mcpServers": {"descfit": {"command": "descfit", "args": ["mcp-serve"]}}}`
——工具 `descfit_check`、`descfit_simulate`、`descfit_scan`（probe 永不经 MCP 暴露）。
现成技能见 [`skills/descfit/SKILL.md`](skills/descfit/SKILL.md)。

## 许可

MIT © Alejandro
