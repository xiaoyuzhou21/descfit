# descfit

> 📦 **已合并进 pipefit**：descfit 的全部功能现在是 [`pipefit describe`](https://github.com/xiaoyuzhou21/pipefit#describe技能mcp-清单可见性账单原-descfit-并入)（`pipefit describe check/scan/simulate/mcp/stress`，MCP 工具 `describe_*`）。本仓归档保留历史，crates.io 上的 descfit 0.1.0 保留但不再更新——请改用 `cargo install pipefit`。

> 🛠️ **维护模式**：本项目仍可用，欢迎提 issue；后续只修真 bug 与安全问题，不再加新功能。

**装了技能 / MCP 却不触发？** descfit 离线模拟 Claude Code / Codex 实际看到的
技能清单（listing）：哪些描述被截断、只剩名字、被整体省略，哪些触发词掉到了
截断点之后，以及你的 MCP 工具定义每轮要烧多少 token。

[English](README.md)

```console
$ descfit check --path examples
descfit 账单 — 2 个技能 (规则 2026-12 public docs, 可见性模拟)
claude-code 清单 (上下文 200k, 预算 ~2000 估算 token, 已用 ~369):
  2 完整可见 · 0 被截断 · 0 被缩短 · 0 只剩名字 · 0 被省略  (共 2 个技能)
codex 清单 (上下文 200k, 预算 ~4000 估算 token, 已用 ~282):
  1 完整可见 · 1 被截断 · 0 被缩短 · 0 只剩名字 · 0 被省略  (共 2 个技能)
  [truncated] pdf-tools                    1024/1372 字符  丢失触发词: invoice reconciliation, …
MCP: 2 个已配置 server, 2 个启用
  docs                     [claude-project    ] 远程 URL（已脱敏）, https
  filesystem               [claude-project    ] npx (3 个参数，值已脱敏)
  工具定义账单: ~20 个工具 × ~400 tok ≈ 8000 估算 token/轮 (区间 4000–16000; 仅按配置估算 ESTIMATE——加 --probe 实测 tools/list)
结论: 1 处降级（描述被截断/缩短或缺失），触发词可能已掉到截断点后——把触发词前置、缩短描述
```

装 160 个技能（描述约 383 字符、200k 上下文）时，同一检查复现了大家报告的
失效方向：Claude Code 只保住 14 条描述、146 条只剩名字；Codex 把 160 条全部缩短。


**不想用命令行？** 有[桌面 App](https://github.com/xiaoyuzhou21/descfit/releases/tag/app-v0.1.0)：一键扫描本机技能/MCP 账单（macOS 双架构 .dmg / Windows setup.exe / Linux .deb 与 AppImage，未签名，首次打开方式见 Release 说明）。下面的 tar.gz/zip 是命令行版，给终端和 AI agent 用。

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
`--context 200k|1m|unknown`、`--lang zh|en`（界面语言，默认跟随 locale、
未设置/其他时中文）、`--json`、`--no-fail`、
`--assume-tools/--assume-tokens`（估算假设）、`--filler-chars`（stress）。
退出码：`0` 干净/仅降级、`1` 有发现（只剩名字/被省略/重名/配置损坏警告/
什么都没发现——空扫描永不算通过）、`2` 用法错误（含 `--path` 不存在），可进
CI。每份报告都带 `assumptions`（`--json` 里完整列出，人读输出有页脚）和
诚实结论 `verdict`：只有每条描述都完整可见才报 `clean`；截断/缺描述报
`degraded`，不给假安心。

发现范围（只读）：`~/.claude/skills`、`~/.codex/skills`、`~/.agents/skills`、
`./.claude/skills`、`./.codex/skills`、`./skills`，以及 MCP 配置 `.mcp.json`、
`~/.claude.json`（含 per-project）、`.cursor/mcp.json`、`.vscode/mcp.json`
（`servers`）、Codex `config.toml`（`[mcp_servers.*]`）。

`stress` 把你的技能放在合成填充技能的**最后**（最坏情况），报告各安装量下的
存活状态和存活上限（最多容忍多少填充技能才只剩名字）。

## 安全

- 默认**只读、离线**。配置里的 MCP 命令**绝不执行**，除非显式 `--probe`
  （每 server 超时默认 5 秒；远程/url server 不探针）。
- **密钥一律脱敏**：URL 的 host/路径/userinfo/query 值、command 原文（只报
  `npx`/`node` 这类白名单启动器名）、参数值、env 值、header 值永不打印，
  只报存在与计数（如 `url_has_credentials`、`args_count`）。探针错误只报
  错误码/类型，不回显服务端 payload。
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

macOS / Linux（一键：识别系统/架构、校验 SHA256、装到 `~/.local/bin`）：

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/descfit/main/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/descfit/main/install.ps1 | iex
```

> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh)
> 看完再跑，或者到 [Releases](https://github.com/xiaoyuzhou21/descfit/releases)
> 手动下载对应平台的包并核对 `SHA256SUMS.txt`（`sha256sum -c SHA256SUMS.txt`）。
> 装好后运行 `descfit --version` 验证。

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 descfit：从 https://github.com/xiaoyuzhou21/descfit 的最新
> Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行
> `descfit --version` 验证，装好告诉我怎么用（一句话：审计装了技能/MCP
> 却不触发的原因：`descfit check`）。给 agent 看的步骤见 [llms.txt](llms.txt)。

| 平台 | 资产 |
|---|---|
| Linux x86_64 | `descfit-v0.1.0-linux-x86_64.tar.gz` |
| Linux arm64 | `descfit-v0.1.0-linux-arm64.tar.gz` |
| macOS Apple Silicon（arm64） | `descfit-v0.1.0-macos-arm64.tar.gz` |
| macOS Intel（x86_64） | `descfit-v0.1.0-macos-x86_64.tar.gz` |
| Windows x86_64 | `descfit-v0.1.0-windows-x86_64.zip` |

或从源码构建（零依赖，约 0.6 MB）：

```console
cargo install --git https://github.com/xiaoyuzhou21/descfit
# 或本地构建：
cargo build --release
```

作 MCP server：`{"mcpServers": {"descfit": {"command": "descfit", "args": ["mcp-serve"]}}}`
——工具 `descfit_check`、`descfit_simulate`、`descfit_scan`（probe 永不经 MCP 暴露）。
现成技能见 [`skills/descfit/SKILL.md`](skills/descfit/SKILL.md)。

## 许可

MIT © Alejandro
