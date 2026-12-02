# FeatherAgent（轻羽）

> 中文版。英文主文档：[README.md](README.md)。

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

面向 **1B~14B 本地小模型**的「上下文引擎」+ 一个**体积极小、零运行时依赖**的可移植 Agent 内核。

> **主力实现 by Agent。** 本仓库的代码、测试、文档与发布流程主要由一个 AI Agent 完成并维护；人工主要负责方向、验收与真机验证。

**存在意义：把机械重复的步骤分给本地小模型去做。** 上层编排方留下需要判断的环节，把量大、枯燥、低风险的活儿交给同机运行的 1B~14B 模型——不绕云端、不按 token 计费，也不用让大模型背着这些上下文。

## 三个卖点

1. **小模型上下文工程** —— 技术差异所在，研发重心（四层压缩、预算器、容错解析、KV Cache 友好前缀）
2. **极致轻的内核** —— Rust 单二进制，目标 **≤ 8 MB**，空闲 RSS **≤ 15 MB**，热启动 **< 20 ms**
3. **可移植性** —— 零运行时依赖（无 Node / 无 Python / 无 JVM）；安装根 / 数据目录 / 工作空间三类路径可独立外置

「一切皆插件」是实现手段，不作为卖点宣称。

## 架构骨架

三进程模型，**两条契约、一个内核**：

```
前端层（TUI 随主包 / WebUI 独立包 / 第三方前端）
   │  ① 前端契约 Frontend Contract（IDL v1，UDS / 命名管道；WS 桥归 WebUI 包）
内核（Rust 单二进制 ≤ 8 MB）：编排核心 · 追加日志 · 插件运行时 · 治理层 · 契约层
   │  ② 插件契约 Plugin Contract（IDL v1，stdio JSON-RPC / MCP 兼容）
插件进程层：context-engine · storage/index · provider-* · tool-* · bridge-*
   │
本地推理运行时（外部）：Ollama / llama.cpp / NInfer / LM Studio / vLLM / OpenAI 兼容服务
```

四条内核不变式：内核不懂 Agent · 能力皆插件 · 一切可追溯（append-only 事件流）· **内核不持有业务存储**。

## 关键决策（v1.1）

| 项 | 决策 |
|---|---|
| 内核语言 | **Rust**（v1.0 的 Go 翻转为 Rust；Go 保留为可回退项，插件与前端零改动） |
| 事件日志 | **自研追加格式**（分段 + CRC32C + `seq` 排序，墙钟 `CLOCK_REALTIME` 落库），不含 SQLite |
| 索引 / 向量 | 下沉为 **独立 storage 插件进程**（默认 SQLite + FTS5，可选 redb / tantivy / 外部服务） |
| 插件沙箱 | 进程外 RPC（真安全边界）+ **WASM（wasmi）**；已移除 goja / JS 插件 |
| 前端 | TUI（随主包）+ **WebUI**（**独立分发**，Web 资源 + `featheragent-webui` 桥接 + 浏览器 `--app` 宿主；后续真 GUI 作为独立插件） |
| 分发 | 三个产物：`featheragent-core` / `featheragent-webui` / `featheragent-plugins` |
| 路线图 | **阶段 + 门禁（Gate）**，不排工期：Phase 0 三个 Spike → 1 内核 → 2 上下文引擎 → 3 存储与安全 → 4 WebUI → 5 分发 → 6 原生 GUI 插件 |

## 体积口径（三套指标，互不混用）

| 指标 | 目标 | 性质 |
|---|---|---|
| 开箱门禁 | 软 ≤ 100 MiB / 硬 ≤ 1 GiB | CI 硬断言 |
| 稳态占用 | 1 ~ 2.5 GiB | 监控指标 |
| 用户配额 | 默认 4 GiB | UI 可见 + 一键清理 |

## 非目标

不内置推理引擎、不分发权重、不做云账号、不遥测、不做移动端。

## 平台支持矩阵

> 这是**当前验证状态**，不是对未来平台的承诺。未实测的平台不进入发布门禁。

| 平台 | 架构 | 构建方式 | 发布形态 | 当前状态 |
|---|---|---|---|---|
| Linux x64 | x86_64 | 原生 `cargo` / `scripts/build-linux.sh` | 三产物 tar.gz | **已实测**（自动化测试、TUI PTY、WebUI、mock/Ollama 联调） |
| Windows x64 | x86_64 | mingw-w64 交叉编译 / `scripts/build-windows.sh` | 10 exe 单 zip（5 中文 + 5 英文 `-en`） | **已实测**（v1.1.9 真机；rc.4.2–rc.5.19 已复测；**1.2.1-V** 正式线即由此代码发布） |
| Linux arm64 | aarch64 | 未提供构建脚本 | 无 | 未支持、未实测 |
| Windows arm64 | aarch64 | 未提供构建脚本 | 无 | 未支持、未实测 |
| Windows x86 | i686 | 未提供构建脚本 | 无 | 未支持、未实测 |
| macOS x64 / arm64 | x86_64 / aarch64 | 未提供构建脚本 | 无 | 未支持、未实测 |

## 已实测 / 未实测

| 能力 | Linux x64 | Windows x64 | 证据与说明 |
|---|---|---|---|
| 内核启动、事件日志、插件 RPC | ✅ 自动化 | ✅ v1.1.9 真机 | Linux `cargo test`；Windows 真机 serve/chat |
| bench 8 项门禁 | ✅ 8/8（rc.4.11） | ✅ 8/8（rc.4.B 真机；低可信主机上 N53 报 advisory） | 热/冷启动分开计量；Windows 状态标签在 medium/low 主机上为 advisory；rc.4.11 的 Wine 冒烟为 6/8（boot/cold 红），不作 Windows 基线 |
| `review-gate` 循环插件 | ✅ 集成测试 | ✅ 真机（rc.4.5 试卷） | guide/exec/judge 重答、事件、WebUI 设置 |
| 本地 provider + Bearer Key | ✅ mock HTTP 集成 | ✅ Ollama GPU（全部 rc.4 复测）；其他服务未实测 | Ollama 原生与 `/v1`；llama.cpp/NInfer/LM Studio/vLLM/OpenAI 兼容仅有 mock 覆盖 |
| 项目级工作区 / `.featheagent` | ✅ 自动化 | ✅ v1.1.9 真机 | 路径去重、S3 写盘 |
| TUI 交互 | ✅ PTY | ✅ v1.1.9 真机 | Markdown、`/stop`、`/settings` |
| WebUI | ✅ 浏览器 | ✅ v1.1.9 真机 | Markdown、图标、WS 空闲复验（Linux） |
| 侧栏 token 用量 / 缓存命中率 | ✅ 单测 + 集成（mock） | ⚠️ 待真实 Ollama | provider 字段归一化、`sidebar.json` 一致性与两套 JS 已验证；真实 `prompt_eval_count` / `eval_count` 仍需真机 |
| 零 Key 本地联网搜索 | ✅ 实测 | ✅ v1.1.9 真机 | 必应/百度/中新网回落、`web.search` 二次检索 |
| S3 工具三档 | ✅ 4/5 | ✅ 4/5（v1.1.9） | 真失败 0；脚本仍需真实 Ollama |
| 回合内 steer / `/compact` | ⚠️ 有单测，未两回合实测 | ⚠️ 未构造场景 | v1.1.9 报告明确未验证 |
| DeepSeek 计费搜索 | ❌ 未调用 | ❌ 未调用 | 需 API Key，按成功请求计费 |
| 高 DPI / 中文渲染 | ⚠️ 常规 DPI | ❌ 未实测 | Windows 高 DPI 待复测 |
| 网络盘 / 同步盘 / 24h 浸泡 | ❌ 未实测 | ❌ 未实测 | 不作为发布结论 |
| macOS / arm64 | ❌ 未支持 | ❌ 未支持 | 无构建产物 |

## 快速开始（Linux x64）

要求 Rust 1.80+，无其他运行时依赖。

```bash
scripts/build-linux.sh                                  # 版本门禁 + --locked 构建
./target/release/featheragent serve --root .          # 内核 + UDS
./target/release/featheragent-tui --root .            # TUI（另开终端）
./target/release/featheragent-webui --root . --app    # WebUI（Chromium --app 独立窗口）
```

出厂插件在 `plugins/`：`provider-mock`、`provider-ollama`、`provider-llamacpp`、`provider-ninfer`、`provider-lmstudio`、`provider-vllm`、通用 `provider-openai`、`review-gate`、`tool`、`storage`、`search` 与本地知识库 `kb`。`serve` 扫描 `<安装根>/plugins`，默认 `provider-mock`。接真实 Ollama：先 `ollama serve`，再 `serve --provider provider-ollama --model qwen2.5:7b`。Ollama 原生 `/api/*` 与 `/v1` Base 均可；llama.cpp/NInfer/LM Studio/vLLM 走各自 OpenAI 兼容 `/v1` 端点，Base URL 会自动归一化。WebUI 右上角“设置”或 TUI `/settings` 可在线切换 provider、模型、温度、上下文参数、工作区与可选 Bearer API Key；Key 只发给当前 provider，仅存本机 `config.json`；WebUI 顶栏“插件”和 TUI `/plugins` 提供插件安装/启停，设置左侧栏会为每个已登记插件生成页面。模型下拉显示 `provider.models` 返回的全部模型，保存后经 `config.set` 即时应用。`serve` 启动会立即打印 banner 并写 `runtime/ipc/starting` / `ready`，首次启动较慢时 `chat` 会明确提示“内核未就绪（启动中）”。

中文可执行文件仍是默认版本。每个顶层二进制都另有英文版，由文件名后缀 `-en` 选择（`featheragent-en`、`featheragent-tui-en`、`featheragent-webui-en`、`feather-plugin-en`、`feather-storage-en`）；不提供 `--lang` 切换。英文 TUI/WebUI 内含独立的运行时文案与资源，plugin/storage 的 `-en` 是纯协议别名；中文版行为不变。内核本身不依赖语言；文档仍保留中英双版。

**文件附件。** WebUI 输入区的 `+` 会打开系统文件选择框；TUI 用 `@<路径>` 传入文件（路径含空格时写 `@"..."`）。前端先核实文件存在，再调用 `file.prepare` / `file.attach`；内核复核存在性，若文件在安装目录之外则复制到 `workspace/default/uploads/`，给模型的路径是内核返回的路径，而不是浏览器临时路径或安装目录外的原路径。上传字节上限 8 MiB，走 HTTP RPC（base64），请求体上限 12 MiB。搜索/新闻/抓取结果同时写入 `workspace/<项目>/.featheagent/search/<时间戳>-<工具>.json`，工具结果里带 `artifact` 路径。

三产物打包：`scripts/package.sh`，输出 `dist/*.tar.gz` + `sha256` + manifest；体积门禁（内核 ≤ 8 MiB）在脚本内断言。

运行时会在安装根下生成 `data/`、`workspace/`、`runtime/`；可用 `--data/--workspace/--runtime` 分别外置，或在设置页把 `workspace_root` 指向安装目录外（保存后重启 `serve` 生效）。`workspace_root` 是**项目容器**：容器下每个项目目录才是工作区，各自拥有 `.featheagent/`（`worklog.md` / `memory.md` / `README.md`）；worklog 由内核在回合结束时自动追加真实 UTC 时间、目标与工具，模型不手写时间。运行中可 `/stop` 紧急停止并保留上下文，直接输入文本会作为 `chat.inject` 引导当前回合，`/compact` 手动压缩旧上下文。TUI 进入会话后 ↑↓ 翻阅对话、Esc 返回会话列表；←/→/Home/End 可编辑输入，CJK 光标按显示宽度对齐。 联网搜索默认走内置 `search` 插件（`search_provider=local`），无需 API Key；设置页可切到 DeepSeek 或关闭。

**插件 TUI 命令与本地知识库（rc.5.1，rc.5.3、rc.5.4、rc.5.5、rc.5.6、rc.5.7、rc.5.8、rc.5.9、rc.5.10H、rc.5.11、rc.5.12、rc.5.13、rc.5.14、rc.5.15、rc.5.16、rc.5.17、rc.5.18、rc.5.19 扩展）。** 插件清单可声明 `tui_commands`（`name`/`usage`/`description`）；TUI 通过 `plugin.commands` 发现命令，在 `/help` 中列出，并把未命中的斜杠命令经 `plugin.command` 转给声明插件的 `tui.command` 方法。内置 `kb` 插件默认停用；开启后先选择专用 embedding 模型（不是聊天模型），再用 `/kb-add <路径>`、`/kb-remove`、`/kb-clear`、`/kb-list`、`/kb-search`、`/kb-stats`、`/kb-export [路径]`、`/kb-import [路径]`；WebUI 的 kb 面板支持一次选择多个文件，并按队列逐个上传、逐个加入知识库。启用期间模型还会获得 `kb.search` 工具，停用即从工具清单移除。文件必须是当前项目工作区内的 UTF-8 文本（单文件 8 MiB、单文件 4000 块、全库 20000 块）；索引在 `data/knowledge-base/index.json`，归插件所有，模型与维度固定。rc.5.3 增加单文件 JSON 备份/恢复：`/kb-export` 把 embedding 模型、维度、分块参数与完整向量索引写到当前工作区的 `kb-export.json`；`/kb-import` 恢复该文件，自动备份当前 `index.json`，并兼容 rc.5～rc.5.2 生成的裸 `index.json`。导入/导出不调用 embedding 端点，因此模型字段为空时也能先备份/恢复。rc.5.2 的启用握手保留。rc.5.4 加固插件 spawn/停机，并新增 `plugin.list.live[].last_exit`；导出增加扁平 `app_version`，统一只用 `embedding.normalized`。rc.5.5 按插件名串行化生命周期，spawn 窗口扩到 4 次，并新增 `plugin.list.live[].start_error` 与跨自动重启保留的宿主级 `last_exit`。rc.5.6 在下一次 spawn 前回收已退出插件的 `PluginProc`/`Child` 句柄，新增 `doctor --job` 与 `plugin.selftest` 的 Windows Job 诊断、初始化失败退出码/stderr，以及永久启动失败时的重启内核提示。rc.5.7 在所有“进程已创建”的失败路径上显式 `take()` 并关闭 `Child`，复用缓存 `Ready` 进程前先探测退出，新增 `closed_attempts` / `start_failure.child_closed`、`JobStatus.pid` 与 `FEATHER_TRACE_SPAWN` breadcrumb；N72 仍待真机验收。rc.5.8 增加内置注册表自愈（旧绝对 `program` 路径按当前清单刷新，保留 `enabled`）、宿主级插件 spawn 闸门与 `workspace_root` 校验；旧 data 两轮 Windows soak 仍是判据。rc.5.9 让 `plugin_settings.kb.top_k` 成为权威值（模型工具 schema 不再暴露 `top_k`），退出码 5 的 spawn 重试延长到 1/2/3 秒，新增 `cmd /C exit 0` spawn 通道探测，并纠正 Job“句柄泄漏”的误导文案；N72 仍开放。rc.5.10H 把 `context_window` 传给 provider 并映射成 Ollama `num_ctx`（N75），`plugin.selftest` 返回 `spawn_probe`，`start_failure` 记录探测与 Job 快照，并可能在 exit 5 探测后把插件创建标志切到 `DETACHED_PROCESS` 或 `CREATE_BREAKAWAY_FROM_JOB`；仍不宣称 N72 已修复。 rc.5.11 把默认 `context_window` 提升到 **16,384**，让 `kb.search` 在系统提示与工具 schema 两处都变成“先检索”（N77）；当 `spawn_probe` 显示 Windows 三种 spawn 方式全失败时，新插件启动在 60 秒内快速失败（N76，属缓解，N72 仍开放）。`plugin.list` 新增顶层 `start_failures`，插件离开 `live[]` 后失败原因仍可见。rc.5.12 让启用回滚或停用后的最近一次启动失败仍保留（N78）；全新安装刚登记完内置插件时，先预热 provider/storage，并给第一次 spawn 6 次窗口（N79，属首启缓解，N72 仍开放）。rc.5.13 让 WebUI 渲染 GFM 表格，并把大规模建库的 `kb` 闪退风险做成可见提示（N80）；不宣称 N72/N80 已修复。rc.5.14 增加免重启的“修复通道”（`plugin.recover`）：回收全部插件子进程、清空死通道熔断并重新探测 Windows spawn 通道。它是恢复辅助，不是 N72 根因修复。rc.5.15 在 kb 设置页增加“优先检索知识库”和“CPU 分担模式”两个开关：前者可关闭强制先检索，后者用 `num_gpu:0` + `keep_alive:-1` 把 bge-m3 放到 CPU 内存常驻；WebUI 右侧栏显示近似 tok/s，并把每个会话的侧栏快照落到 `data/sessions/<id>/sidebar.json`，切换/重启后不必再发消息即可恢复。rc.5.16 改用 provider 上报的**输入 / 输出 / 缓存** token，新增**缓存命中率**；tok/s 优先按 `eval_count / eval_duration` 计算，`elapsed_ms` 改为整轮模型请求墙钟；中英文 WebUI 侧栏都显示四项数据。 rc.5.17 把 **CPU 分担关闭**收紧为“用 GPU 或失败”：关闭时 Ollama 原生 `/api/embed` 发送 `num_gpu:999`，只有显式开启才发送 `num_gpu:0` + `keep_alive:-1`；同时让 `sidebar.json` 与磁盘旧指标合并、压缩时保留指标，并对 Windows 文件锁写入重试三次、失败打印 stderr。rc.5.18 让中英文 TUI 右侧栏都显示 tok/s、耗时、输入/输出/缓存 token 与命中率；把动态 task_state、技能、记忆与摘要卡从 system 块移到 `[runtime_context]` user 消息，使 Ollama 能跨轮复用 system + tools 前缀；并增加 llama.cpp/LM Studio `timings.cache_n` 回退。 rc.5.19 把 `tool` 插件变成通用工具总开关：关闭时工具清单只留 `kb.*`，系统提示同步删除文件/命令/联网工具规则；新增 `/kb-clear`，清空前自动备份旧索引；不依赖 embedding 的 KB 命令不再走模型预检。

## 快速开始（Windows x64 测试包）

`FeatherAgent-1.2.1-rc.5.19-windows-x64.zip` 解压到有写权限的目录（不要放 `Program Files`）。`featheragent version` 显示 `1.2.1-rc.5.19`；包内含插件 TUI 命令转述与默认停用的 `kb` 插件。然后：

```powershell
.\featheragent.exe help                       # 中文命令表
.\featheragent-en.exe help                    # 英文命令表
.\featheragent.exe serve --root .
.\featheragent-tui.exe --root .              # 中文 TUI（另开终端）
.\featheragent-tui-en.exe --root .           # 英文 TUI
.\featheragent-webui.exe --root . --app        # 中文 WebUI（自动找 Chrome/Edge）
.\featheragent-webui-en.exe --root . --app     # 英文 WebUI
.\featheragent.exe chat --root . --text "hello"   # 无 WebUI/TUI 的脚本通道
```

10 个 exe 只依赖 Windows 系统 DLL（无 VC++ 运行库 / 无 MinGW 运行时）。`serve` 启动会立即打印 banner；首次启动可能 1–2 分钟（杀毒软件扫描插件二进制），期间会打印 `[init]` 进度；`runtime\ipc\ready` 未出现时 `chat` 会提示“内核未就绪（启动中）”，不是通道故障。构建：`scripts/build-windows.sh`（mingw-w64 + `x86_64-pc-windows-gnu` + 静态 CRT）；打包：`scripts/package-windows.sh`。详见 [Windows 测试说明](docs/Windows测试说明.zh-CN.md)。

## 平台门禁差异（v1.2.1-rc.5.19）

| 门禁 | Linux | Windows | 说明 |
|---|---|---|---|
| 热启动（进程内）P50 | < 20 ms | **< 100 ms** | 同一安装根，预热 1 次丢弃 + 5 次样本 |
| 冷启动 spawn→socket P50 | < 100 ms | **< 250 ms** | 真实 `serve` 子进程；Windows 含 DLL 加载与实时防护 |
| 事件写入 P95 | < 100 µs | **< 10 ms 严格；10–20 ms advisory** | NTFS `FlushFileBuffers` + 实时防护导致一个数量级差异；边缘抖动标 advisory，超过 20 ms 仍 fail；medium/low 主机即使原始值在严格阈值内也标 advisory |
| 内核体积 | ≤ 8 MB | ≤ 8 MB | 共用 |
| 空闲 RSS | ≤ 15 MB | ≤ 15 MB | 共用 |
| 上下文组装 P95 | < 30 ms | < 30 ms | 共用 |
| RPC P95 | < 1 ms | < 1 ms | 共用 |

`bench --json` 返回四个顶层对象：`metrics`、`gates`、`diagnostics`、`advisory_gates`。**`gates` 只放布尔判定项**（`binary_le_8mb`、`rss_le_15mb`、`assemble_p95_lt_30ms`、`rpc_p95_lt_1ms`、`metrics_consistent`、`boot_lt_*`、`cold_spawn_lt_*`、`write_p95_lt_*`），按“数 False”统计是安全的。`diagnostics` 放 `platform`、`boot_gate_raw/status/trusted`、`write_gate_raw/status`、`reliability`、`boot_mode`、`boot_limit_ms`、`cold_spawn_mode`、`cold_spawn_limit_ms`、`write_limit_us`；读写入状态必须从 `diagnostics` 读，不能从 `gates` 读。`metrics.env` 带 `mem_load_pct`、`cpu_load_pct`、`cpu_load_source`，内存或 CPU 超过 85% 时附 `note`；`reliability` 取内存/CPU 更差者（≥70% medium、≥85% low）。不会把 Windows 固定标红。 `boot_gate_status` / `write_gate_status` 使用同一三态规则：`fail` = 门禁 false；`pass` = 门禁 true + `reliability` high + 原始 true；`advisory` = 门禁 true 但不是 pass（medium/low 主机，或 Windows 写入边缘余量）。`*_gate_raw` 始终保留原始结果；`advisory` 不是失败，`gates` 为 true 也不自动等于 `pass`。

## 参与与许可

- 贡献指南：[CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)
- 安全问题：[SECURITY.zh-CN.md](SECURITY.zh-CN.md)（不要公开贴攻击细节/密钥）
- 行为准则：[CODE_OF_CONDUCT.zh-CN.md](CODE_OF_CONDUCT.zh-CN.md)
- 分支保护：[main 与 version121-IV 规则说明](.github/BRANCH_PROTECTION.md)
- 变更记录：[CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md)
- 本地 CI：[scripts/ci.sh](scripts/ci.sh)（`--with-windows` 追加交叉编译）
- 许可证：[MIT](LICENSE)

## 文档

- **[排查手册](docs/排查手册.zh-CN.md)** —— 证据三件套、信号对照表、`state=idle` + 无 `chat.finished` 的后端卡死信号（N60）、FAQ 与不该提交的问题（[English](docs/Troubleshooting.md)）
- **[总体设计 v1.1](docs/FeatherAgent架构设计文档-v1.1.zh-CN.md)** —— v1.1 设计基线（含 v1.0 → v1.1 修订说明、勘误 R1、技术清单、路线图与风险对策）；当前实现状态以 README 与验证报告为准
- **[验证报告](docs/验证报告.zh-CN.md)** —— 测试矩阵、实测门禁数字、已修缺陷、未测项与偏差
- **[前端契约 · Wire Format](docs/前端契约-WireFormat.zh-CN.md)** —— 4 字节小端长度 + MsgPack/JSON、端点发现、握手顺序、错误码
- **[v1.2.1-rc.5.19 变更说明](docs/v1.2.1-rc.5.19-变更说明.zh-CN.md)** —— 关闭 `tool` 插件后，工具清单只保留 `kb.*`，系统提示删除全部通用工具规则；`/kb-clear` 先备份旧索引再清空；不依赖 embedding 的 KB 命令跳过模型预检；WebUI 解释 provider 上报的缓存 0。归档两份 rc.5.18 与两份 rc.5.19 报告（索引 54）。N72 仍开放；预写 `plugin_settings.kb.*` 仍是未决项（[English](docs/v1.2.1-rc.5.19-Changes.md)）
- **[v1.2.1-rc.5.18 变更说明](docs/v1.2.1-rc.5.18-变更说明.zh-CN.md)** —— 中英文 TUI 右侧栏新增 tok/s、耗时、输入/输出/缓存 token 与命中率。动态 task_state、技能、记忆与摘要卡从合并的 system 块移入 `[runtime_context]` user 消息，Ollama 因此能跨轮复用 system + tools 前缀；缓存字段覆盖原生 Ollama、OpenAI 兼容、DeepSeek 兼容与 llama.cpp/LM Studio `timings`。归档 rc.5.17 报告（索引 50）。N72 仍开放；真机第二轮缓存命中仍待验证（[English](docs/v1.2.1-rc.5.18-Changes.md)）
- **[v1.2.1-rc.5.17 变更说明](docs/v1.2.1-rc.5.17-变更说明.zh-CN.md)** —— CPU 分担**关闭**时改为 Ollama 原生 `num_gpu:999`（用 GPU 或失败），不再省略放置参数；只有显式开启才发 `num_gpu:0` + `keep_alive:-1`。`sidebar.json` 与磁盘旧指标合并、压缩时保留，并对 Windows 文件锁写入重试三次、失败可见。归档 rc.5.16 报告（索引 49）。N72 仍开放；真机 GPU 放置与 +9～10% tok/s 残留仍待验证（[English](docs/v1.2.1-rc.5.17-Changes.md)）
- **[v1.2.1-rc.5.16 变更说明](docs/v1.2.1-rc.5.16-变更说明.zh-CN.md)** —— 改为 provider 上报的**输入 / 输出 / 缓存** token 与**缓存命中率**；tok/s 按 `eval_count / eval_duration` 计算，`elapsed_ms` 改为整轮模型请求墙钟；中英文 WebUI 侧栏显示四项数据，侧栏快照跨回合合并且提前落盘。归档 rc.5.15 Windows 复测与 tok/s 更正（索引 48）。N72 仍开放；CPU 分担证据仍被真机沙箱阻塞（[English](docs/v1.2.1-rc.5.16-Changes.md)）
- **[v1.2.1-rc.5.15 变更说明](docs/v1.2.1-rc.5.15-变更说明.zh-CN.md)** —— kb 新增“优先检索知识库”开关与“CPU 分担模式”（`num_gpu:0` / `keep_alive:-1`，仅 Ollama 原生）；WebUI 右侧栏显示近似 tok/s，并把每个会话的侧栏快照落盘恢复。归档 rc.5.14 五份真机报告（索引 46）。N72 仍开放，N81 只是诊断/恢复辅助（[English](docs/v1.2.1-rc.5.15-Changes.md)）
- **[v1.2.1-rc.5.14 变更说明](docs/v1.2.1-rc.5.14-变更说明.zh-CN.md)** —— 新增免重启的“修复通道”（`plugin.recover`，WebUI 插件页）：回收全部插件子进程、清空死通道熔断、重新探测 Windows spawn 通道。归档 rc.5.13 Windows 复测（索引 41）。这是恢复辅助，不宣称修复 N72/N80 根因；旧 data 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.14-Changes.md)）
- **[v1.2.1-rc.5.13 变更说明](docs/v1.2.1-rc.5.13-变更说明.zh-CN.md)** —— WebUI 渲染 GFM 表格，支持对齐、行内格式、转义管道与横向滚动；`kb` 面板提示大规模建库可能闪退（N80），建议每批 ≤50 个文件，并给出重启后续跑路径。归档 rc.5.12 知识库规模负载报告（索引 40）。N72/N80 仍开放，旧 data 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.13-Changes.md)）
- **[v1.2.1-rc.5.12 变更说明](docs/v1.2.1-rc.5.12-变更说明.zh-CN.md)** —— `plugin.list.start_failures` 在启用回滚/停用后仍保留（N78）；首次登记内置插件后预热 provider/storage，并延长第一次 spawn 窗口（N79，缓解）。重启提示改为桌面端可执行的说法。N72 仍开放，旧 data 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.12-Changes.md)）
- **[v1.2.1-rc.5.11 变更说明](docs/v1.2.1-rc.5.11-变更说明.zh-CN.md)** —— 默认 `context_window` 提升到 **16,384**；项目/内部文档/设备/配置/流程/报告问题先检索 `kb.search`（N77）；spawn 通道故障 60 秒快速失败，`plugin.list.start_failures` 顶层可见（N76 缓解）。N72 仍开放，旧 data 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.11-Changes.md)）
- **[v1.2.1-rc.5.10H 变更说明](docs/v1.2.1-rc.5.10H-变更说明.zh-CN.md)** —— N75：`context_window` 传给 provider 并映射为 Ollama `num_ctx`，`kb.search` 后不再因“设置 22K、实际 4K”而 HTTP 400；N72 诊断新增 `plugin.selftest.spawn_probe`、`start_failure.spawn_probe` / `.job`，第一次退出码 5 后立即探测，并可能降级到 `DETACHED_PROCESS` / `CREATE_BREAKAWAY_FROM_JOB`。发布包 `docs/` 精简为运行/测试白名单。归档 rc.5.9 报告与修订版知识库报告（索引 37）。**N72 仍开放**，旧 data 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.10H-Changes.md)）
- **[v1.2.1-rc.5.9 变更说明](docs/v1.2.1-rc.5.9-变更说明.zh-CN.md)** —— 知识库 `top_k` 改由插件设置决定，模型传入的 `top_k` 被剥离；退出码 5 的 spawn 重试改为 1/2/3 秒；`cmd /C exit 0` 探测区分 `CreateProcess` 是否被封死；纠正 Job“句柄泄漏”文案。归档 rc.5.8 Windows 复测、rc.5.4～5.8 版本二分与知识库测试（索引 33 → 36）。N72 仍开放，**旧 data** 同内核两轮 soak 仍是判据（[English](docs/v1.2.1-rc.5.9-Changes.md)）
- **[v1.2.1-rc.5.8 变更说明](docs/v1.2.1-rc.5.8-变更说明.zh-CN.md)** —— data 状态防御：内置注册表自愈按当前清单刷新旧 `program` 路径并保留 `enabled`；宿主级 spawn 闸门串行化插件 `CreateProcess`；非法 `workspace_root` 打印警告并回退默认工作区。归档 rc.5.7 Windows 报告与 ov1.2.1-IV 新模型报告及 CSV（索引 31 → 33）。N72 仍开放，**旧 data** 同内核两轮 soak 是判据（[English](docs/v1.2.1-rc.5.8-Changes.md)）
- **[v1.2.1-rc.5.7 变更说明](docs/v1.2.1-rc.5.7-变更说明.zh-CN.md)** —— N73/N74 跟进：所有“进程已创建”的失败路径显式 `take()` 并关闭 `Child`；`sweep_exited()` 与 `ensure_started` 同步探测退出；`plugin.selftest` 返回 `closed_attempts`；`start_failure` 带 `child_closed`；`JobStatus` 带 `pid`；`FEATHER_TRACE_SPAWN` 输出启动 breadcrumb。不宣称 N72 已修复，同一内核两轮 Windows soak 仍是判据（[English](docs/v1.2.1-rc.5.7-Changes.md)）
- **[v1.2.1-rc.5.6 变更说明](docs/v1.2.1-rc.5.6-变更说明.zh-CN.md)** —— N72 证据补齐：宿主在下一次 spawn 前回收已退出插件的 `PluginProc`/`Child` 句柄（Windows Job 只有在所有句柄关闭后才释放活动进程/内存配额），新增 `JobStatus`（`doctor --job`、启动日志）、`plugin.selftest`、初始化失败退出码/stderr 捕获与“重启内核”提示。N72 是定向修复，不宣称已关闭；真实两轮 Windows soak 仍是判据（[English](docs/v1.2.1-rc.5.6-Changes.md)）
- **[v1.2.1-rc.5.5 变更说明](docs/v1.2.1-rc.5.5-变更说明.zh-CN.md)** —— N72 生命周期加固：`ensure_started`/`restart`/`unregister` 按插件名串行化（rc.5.4 的并发重复 spawn 已 8/8 复现），spawn 扩到 4 次并加大退避，新增 `plugin.list.live[].start_error`、跨 restart 保留的宿主级 `last_exit`，WebUI 显示启动失败诊断（[English](docs/v1.2.1-rc.5.5-Changes.md)）
- **[v1.2.1-rc.5.4 变更说明](docs/v1.2.1-rc.5.4-变更说明.zh-CN.md)** —— N68/N69 插件启动加固：先关 stdin 让插件 EOF 优雅退出，canonicalize 可执行路径，spawn 最多 3 次并 100/200 ms 退避，Windows 加 `CREATE_NO_WINDOW`，终止移到进程 map 锁外。N70 增加 `[plugin] … 意外退出` 日志与 `plugin.list.live[].last_exit`；N71 写扁平 `app_version` 并统一 `embedding.normalized`（[English](docs/v1.2.1-rc.5.4-Changes.md)）
- **[v1.2.1-rc.5.3 变更说明](docs/v1.2.1-rc.5.3-变更说明.zh-CN.md)** —— N69：通用 `tool.*` 调用遇到 `plugin crashed`（包括被包装成 RPC 错误的形式）会重启并重试一次，不再因一次崩溃让工具永久失效；`kb` 增加 `/kb-export [路径]` 与 `/kb-import [路径]`，单 JSON 携带模型、维度、分块参数与完整向量索引，导入兼容 rc.5～rc.5.2 的裸 `index.json`，自动备份旧索引，且不调用 embedding（[English](docs/v1.2.1-rc.5.3-Changes.md)）
- **[v1.2.1-rc.5.2 变更说明](docs/v1.2.1-rc.5.2-变更说明.zh-CN.md)** —— N68：`plugin.enable` 现在先启动插件并完成 `initialize` 握手，再返回 `enabled:true`；启动失败回滚并如实报错。保留 rc.5.1 全部修复与 WebUI 知识库面板（[English](docs/v1.2.1-rc.5.2-Changes.md)）
- **[v1.2.1-rc.5.1 变更说明](docs/v1.2.1-rc.5.1-变更说明.zh-CN.md)** —— N61 崩溃隔离与自动重启、N62 空模型预检、N63 独立 embedding 超时、N64 仅字符串 `args`、N66 显式停用、插件设置默认值，以及 WebUI 知识库上传/命令面板（[English](docs/v1.2.1-rc.5.1-Changes.md)）
- **[v1.2.1-rc.5 变更说明](docs/v1.2.1-rc.5-变更说明.zh-CN.md)** —— 插件声明 TUI 命令并由内核转述、内置本地向量知识库 `kb` 与专用 embedding 模型、`/kb-add|remove|list|search|stats`，以及仅在插件启用时暴露的 `kb.search` 工具（[English](docs/v1.2.1-rc.5-Changes.md)）
- **[v1.2.1-rc.4.11 变更说明](docs/v1.2.1-rc.4.11-变更说明.zh-CN.md)** —— N59：工具格式重试之后，第三次失败可能换了措辞（如截断）而绕开受阻兜底；现在只要本回合重试过格式错误，兜底也会触发，越界读不会再静默失败。rc.4.10H 复测（82 次）用夹具确证 N58 重试链，真机也出现完整形态，残留 1/82 未定性（[English](docs/v1.2.1-rc.4.11-Changes.md)）；此前版本：[rc.4.10H](docs/v1.2.1-rc.4.10H-变更说明.zh-CN.md)、[rc.4.F](docs/v1.2.1-rc.4.F-变更说明.zh-CN.md) —— N58：越界读被拒后两次畸形工具调用会让回合以 `finish=tool_calls`、零正文 `failed` 收场；受阻兜底现在也覆盖工具格式错误，并归档 rc.4.F 复测（新口径 N55 4/5、N57 零越界文件、N54/N53/N51/N48/N50/N42 全过）（[English](docs/v1.2.1-rc.4.10H-Changes.md)）；此前版本：[rc.4.F](docs/v1.2.1-rc.4.F-变更说明.zh-CN.md)、[rc.4.E](docs/v1.2.1-rc.4.E-变更说明.zh-CN.md) —— 纯文档版：交接清单不再要求每次出现 `blocked_fallback`（它只在模型仍交白卷时触发），并归档 rc.4.E 复测——三次越界提示全部非空答复且 `status:ok`，N57 零越界文件，N54/N53/N51/N48/N50/N42 全过（[English](docs/v1.2.1-rc.4.F-Changes.md)）；上一版见 [rc.4.E](docs/v1.2.1-rc.4.E-Changes.md) —— 所有路都被拒时必有文字说明（N55）、`..` 穿越不再能写出工作区（N57）、`tool.result` / `tool.error` 分工写进文档（N56）；rc.4.D 报告与十行交接 CSV 已归档（[English](docs/v1.2.1-rc.4.E-Changes.md)）
- **[v1.2.1-rc.4.C 变更说明](docs/v1.2.1-rc.4.C-变更说明.zh-CN.md)** —— 明确 `pass` / `advisory` / `fail` 三态门禁语义；rc.4.B 真机 S1–S4 全过、N42 5/5、small-a 回归正常，报告与交接 CSV 已归档（[English](docs/v1.2.1-rc.4.C-Changes.md)）
- **[v1.2.1-rc.4.B 变更说明](docs/v1.2.1-rc.4.B-变更说明.zh-CN.md)** —— `tool.fs.list` 在根相对 `path` 之外新增显式 `root:"workspace"`；rc.4.A 真机确认 N47/N48/N50；N52 仅观察；归档 rc.4.A 报告与交接 CSV（[English](docs/v1.2.1-rc.4.B-Changes.md)）
- **[v1.2.1-rc.4.A 变更说明](docs/v1.2.1-rc.4.A-变更说明.zh-CN.md)** —— `tool.fs.list` 补齐为真实只读工具、空名调用纠正与熔断、不做模型能力探测、文件题先读提示，以及 rc.4.9 工具横评报告/CSV 归档（[English](docs/v1.2.1-rc.4.A-Changes.md)）
- **[v1.2.1-rc.4.9 变更说明](docs/v1.2.1-rc.4.9-变更说明.zh-CN.md)** —— judge 空 evidence 作为无效票重试、畸形 XML 尾降级为 warn、数学推导“验证或相信”规则，以及 rc.4.8 报告/定向 CSV 归档（[English](docs/v1.2.1-rc.4.9-Changes.md)）
- **[v1.2.1-rc.4.8 变更说明](docs/v1.2.1-rc.4.8-变更说明.zh-CN.md)** —— 扩展公式变体与 ML10 分步判据、强杀残留 turn 的 run id 隔离，以及 rc.4.7 报告/CSV 归档（[English](docs/v1.2.1-rc.4.8-Changes.md)）
- **[v1.2.1-rc.4.7 变更说明](docs/v1.2.1-rc.4.7-变更说明.zh-CN.md)** —— judge evidence 中英双门限、工具拒绝提示、数学推导完整性提示，以及两张数学卷归档（[English](docs/v1.2.1-rc.4.7-Changes.md)）
- **[v1.2.1-rc.4.6 变更说明](docs/v1.2.1-rc.4.6-变更说明.zh-CN.md)** —— Windows 路径的 review JSON 容错、可配置输出上限与 `finish=length` 检测、只含布尔判定项的 `bench` gates 与 `diagnostics`、纳入 CPU 的 reliability，以及生成器/解析层/Web bundle 重构（[English](docs/v1.2.1-rc.4.6-Changes.md)）
- **[代码堆积审计 v1.2.1-rc.4.6](docs/代码堆积审计-v1.2.1-rc.4.6.zh-CN.md)** —— 五处有证据的技术债、作为基线的过去形态、本轮重构范围与刻意未动的部分（[English](docs/Code-Audit-v1.2.1-rc.4.6.md)）
- **[v1.2.1-rc.4.5 变更说明](docs/v1.2.1-rc.4.5-变更说明.zh-CN.md)** —— 写文件任务跳过硬判据并全交 judge、Windows 写入门禁 advisory、L17 粗体编号识别，以及 rc.4.4 报告与 5 份试卷归档（[English](docs/v1.2.1-rc.4.5-Changes.md)）
- **[v1.2.1-rc.4.4 变更说明](docs/v1.2.1-rc.4.4-变更说明.zh-CN.md)** —— bench 停止/join 有界、临时目录清理、写文件判据交 judge、XML 开标签恢复、对比轴覆盖与 TUI 到顶滚动夹紧（[English](docs/v1.2.1-rc.4.4-Changes.md)）
- **[v1.2.1-rc.4.3 变更说明](docs/v1.2.1-rc.4.3-变更说明.zh-CN.md)** —— 冷启动单次 IPC 探测、代码与文件输出区分、对比轴覆盖、写文件 review 证据，以及精选模型报告归档（[English](docs/v1.2.1-rc.4.3-Changes.md)）
- **[模型测试报告归档](docs/model-test-reports/README.zh-CN.md)** —— 37 份含可复核本地模型数据的 Windows 真机报告，附结构化 CSV 与 8 份可复用试卷（[English](docs/model-test-reports/README.md)）
- **[v1.2.1-rc.4.2 变更说明](docs/v1.2.1-rc.4.2-变更说明.zh-CN.md)** —— XML 风格工具调用恢复、Windows bench RPC 连接重试、`advisory_gates` 拆分、简洁与覆盖的提示词区分（[English](docs/v1.2.1-rc.4.2-Changes.md)）
- **[v1.2.1-rc.4.1 变更说明](docs/v1.2.1-rc.4.1-变更说明.zh-CN.md)** —— 路径/文件型 `must_include` 豁免、纯文本工具调用兜底与别名归一化、`data/web-artifacts` 可审计副本、`rubric-final` 留档；并注明 4B 长流程边界（[English](docs/v1.2.1-rc.4.1-Changes.md)）
- **[v1.2.1-rc.4 变更说明](docs/v1.2.1-rc.4-变更说明.zh-CN.md)** —— `must_include` 匹配模式、主观判据/禁词校验、bench 唯一临时目录与结构化错误、reliability 感知启动门禁、重复工具调用抑制、搜索落盘、WebUI/TUI 文件附件（[English](docs/v1.2.1-rc.4-Changes.md)）
- **[v1.2.1-rc.3.6 变更说明](docs/v1.2.1-rc.3.6-变更说明.zh-CN.md)** —— `must_include` 只收术语并按词项匹配、percentile 内部排序且 bench P50/P90 同源、空响应/工具格式重试与纠错、fixture 禁词整条丢弃、全部顶层二进制英文版（[English](docs/v1.2.1-rc.3.6-Changes.md)）
- **[v1.2.1-rc.3.5 变更说明](docs/v1.2.1-rc.3.5-变更说明.zh-CN.md)** —— 占位符元判据自动丢弃、主观判据降级为 advisory 且不进 judge、数组 `must_include`、S3 t6 工具调用提示强化（[English](docs/v1.2.1-rc.3.5-Changes.md)）
- **[v1.2.1-rc.3.4 变更说明](docs/v1.2.1-rc.3.4-变更说明.zh-CN.md)** —— guide schema 占位符与校验（不再抄 `REVIEW-FINAL`）、feedback 不回显字面短语、Guide/Judge 生成物落盘到 `data/review-artifacts`（[English](docs/v1.2.1-rc.3.4-Changes.md)）
- **[v1.2.1-rc.3.3 变更说明](docs/v1.2.1-rc.3.3-变更说明.zh-CN.md)** —— 判据分流（字面/禁词/计数/正则归 hardcheck，只有描述型进 judge）、正则判据、缺项回注、串行 majority 投票、热启动 P90 与样本数、内存压力可信度注记（[English](docs/v1.2.1-rc.3.3-Changes.md)）
- **[v1.2.1-rc.3.2 变更说明](docs/v1.2.1-rc.3.2-变更说明.zh-CN.md)** —— `min_points` 降级为软判据（`review.warn` + judge 复核）、中文分号/加粗小标题要点计数、feedback 改 `〔1〕` 序号不再带裸 `c1:`、bench `metrics.env` 环境指纹
- **[v1.2.1-rc.3.1 变更说明](docs/v1.2.1-rc.3.1-变更说明.zh-CN.md)** —— guide 给 schema + 错误回注重试 + 软判据 judge-only 与 `review.warn`、模型字段从 `provider.models` 下拉、TUI 插件页任意字段 Enter 保存、权限申请显示完整命令、显示名改为 **FeatherAgent**
- **[v1.2.1-rc.3 变更说明](docs/v1.2.1-rc.3-变更说明.zh-CN.md)** —— 插件自述设置（`manifest.settings` + `plugin.settings`）、TUI/WebUI 通用表单、短语判据四类硬校验、judge evidence 必须是答案原文、未知工具纠错
- **[v1.2.1-rc.2.1 变更说明](docs/v1.2.1-rc.2.1-变更说明.zh-CN.md)** —— Ollama `/api/tags` 模型列表、TUI review-gate 设置、字面 rubric/硬校验、judge 重试、`chat.finished` status
- **[v1.2.1-rc.2 变更说明](docs/v1.2.1-rc.2-变更说明.zh-CN.md)** —— provider 空 body 修复、review 温度校验、生效配置 banner
- **[v1.2.1-rc.1 变更说明](docs/v1.2.1-rc.1-变更说明.zh-CN.md)** —— R1 热/冷启动拆分、review-gate、本地 provider、API Key 与测试
- **[v1.2.0-rc.1 变更说明](docs/v1.2.0-rc.1-变更说明.zh-CN.md)** —— Q1/Q2、双平台版本/构建对齐、MIT 与公开仓库材料、平台矩阵
- **[v1.1.9 Windows 修复对照](docs/v1.1.9-Windows修复说明.zh-CN.md)** —— P1 路径双重嵌套、`/stop` 状态、TUI/WebUI Markdown、羽毛图标、零 Key 本地联网搜索
- **[v1.1.8 Windows 修复对照](docs/v1.1.8-Windows修复说明.zh-CN.md)** —— 项目级工作区与每项目 `.featheagent`、TUI 设置侧栏、紧急停止/引导/压缩、联网搜索，以及 v1.1.7 复测 N1/N2/N3/N4/N6/N7
- **[v1.1.7 Windows 修复对照](docs/v1.1.7-Windows修复说明.zh-CN.md)** —— v1.1.6 复测 NEW-K、TUI 双模式/光标、外置工作区与 `.featheagent`、插件管理与设置侧栏
- **[v1.1.6 Windows 修复对照](docs/v1.1.6-Windows修复说明.zh-CN.md)** —— v1.1.5 复测 NEW-H～NEW-J、启动就绪标记、配置单字段原子更新、模型下拉全量展示
- **[v1.1.5 Windows 修复对照](docs/v1.1.5-Windows修复说明.zh-CN.md)** —— v1.1.4 复测 NEW-E～NEW-G、工具熔断粒度与 WebUI/TUI 设置页
- **[v1.1.4 Windows 修复对照](docs/v1.1.4-Windows修复说明.zh-CN.md)** —— v1.1.3 复测 NEW-A～NEW-D 与 WebUI 更名
- **[v1.1.3 Windows 修复对照](docs/v1.1.3-Windows修复说明.zh-CN.md)** —— 上一轮 NEW-1～NEW-4 的修复记录
- **[v1.1.2 Windows 修复对照](docs/v1.1.2-Windows修复说明.zh-CN.md)** —— 上一轮 BUG-1～BUG-9 的修复记录

> 文档中所有「目标值」必须经 Spike / 阶段门禁实测后回填，未测不写数字。

## 状态

**`ov1.2.1-V` 是 1.2.1-V 正式线**，由 `version121-V` 分支上的 rc.5.19 真机验证代码构建；包标签为 `ov1.2.1-V`，二进制内嵌版本仍是 `1.2.1-rc.5.19`。rc.5.19 报告已通过空库/非空库 `/kb-clear`、KB 预检与工具上下文裁剪；发布建议报告记录了作者侧日常使用通过。正式 Windows 包为 **8,680,243 B**，SHA-256 `c8adeabd6dbe7f9b781abcf92cc7237b23bedf8c1db88e14eba9741ec78c356f`；Linux core 为 **8,405,350 B**。详见[验证报告](docs/验证报告.zh-CN.md)。

`v1.2.1-rc.5.19` 跟进两份 rc.5.18 报告。关闭 `tool` 插件后，所有非 `kb.*` 工具被过滤，系统提示里的通用工具段也被移除；mock 夹具从 `system=1011 / tools=1077` 降到 `system=674 / tools=189`，只剩 `kb.search`。`/kb-clear` 先备份非空索引再清空；`kb-list`、`kb-stats`、`kb-remove`、`kb-clear`、`kb-export`、`kb-import` 不再要求 embedding 模型。WebUI 会说明 provider 上报的 `cached_tokens=0` 可能是未命中，也可能是 provider 未提供缓存统计。CI 于 2026-12-02T12:19:35Z 通过（fmt、Clippy、版本与英文 UI 检查）；Linux **295 项、294 通过、1 ignored**。release bench 三连（内核 2,674,016 B）：热启动 P50 1.167 / 1.158 / 1.174 ms，冷启动 1.945 / 3.176 / 2.216 ms，RSS 3,584 KiB，写入 P95 2.694 / 2.704 / 2.704 µs，RPC P95 0.0256 / 0.0263 / 0.0296 ms，8/8 门禁。Windows x64：10 个 exe，内核 2,419,200 B（SHA-256 `ac3a0e69cddd1726bf8559f3b601b25401408ca5b5018fb6e7ba380e83bec21b`），仅系统 DLL；包 8,677,651 B（SHA-256 `c185d4ed1628ef9ce5f5eecf063ca1f1c52cb14833116a84f0efa58c3fa19bf0`），manifest 10,955 B。Wine 6.0.3 冒烟通过 version/doctor/serve/chat 与包内 WebUI；关闭 `tool` 实测 `system 1011 → 674` / `tools 889 → 189`；三次 bench 为 6/8（cold-spawn 与 RSS 红，boot 与 write 通过）。N72 仍开放；预写 `plugin_settings.kb.*` 与真机缓存命中仍待验证。

`v1.2.1-rc.5.18` 跟进 rc.5.17 Windows 真机复测；CPU 分担**关闭**已确认正常。中英文 TUI 右侧上下文面板现在都渲染 `tok/s`、整轮耗时、输入/输出/缓存 token 与缓存命中率。WebUI 缓存字段一直为 0，是因为 FeatherAgent 把 task_state、技能、记忆与摘要卡放在 `system` 消息里，而 Ollama 会把所有 system 消息合并成最前面的一个块，导致 KV 前缀每轮都变。现在只有基础提示词与工具定义留在 `system`，每轮上下文移入一条 `[runtime_context]` user 消息。原生 Ollama `prompt_eval_cached_count`、OpenAI 兼容 `cached_tokens`、DeepSeek hit/miss 与 llama.cpp/LM Studio `timings.cache_n` 都归一化到同一字段。Linux：**292 项、291 通过、1 ignored**；release bench 三连 8/8，内核 **2,674,080 B**。Windows x64：10 个 exe，内核 **2,419,712 B**，SHA-256 `17fd49cc2efbbe1a39ba52f7f2e38371e3b8f6636a1507f8981f3d583cb635f1`。Wine 6.0.3 冒烟通过 `version` / `doctor` / `serve` / `chat` 与包内 WebUI；三次 bench 在 Wine 下为 6/8（boot 与 cold-spawn；仅冒烟）。包字节数与 SHA-256 见 Release 资产。N72 仍开放；真机需确认 TUI 两行指标与第二轮 `cached_tokens > 0`。

`v1.2.1-rc.5.17` 跟进 rc.5.16 Windows 真机复测与用户额外提出的 P0 问题：**CPU 分担已经关闭，构建知识库却仍把向量模型放到 CPU**。rc.5.16 已把 tok/s 偏高从 +160～210% 降到 +9～10%，但四份 `sidebar.json` 仍缺少全部指标。本版让**关闭 = 用 GPU 或失败**：`cpu_offload=false` 时 Ollama 原生 `/api/embed` 发送 `options.num_gpu:999`，只有显式开启才发送 `num_gpu:0` + `keep_alive:-1`。同时让 `sidebar.json` 与磁盘旧指标合并、压缩时保留指标，并对 Windows 文件锁写入重试三次、失败打印 stderr。Linux：**288 项、287 通过、1 ignored**；release bench 三连 8/8，内核 **2,674,464 B**。Windows x64：10 个 exe，内核 **2,419,712 B**；包 **8,649,339 B**，SHA-256 `94c5c528fc08e668a79e994cb46372e6dd3b81137ce9b7e964a454e04c9c39b2`。Wine 6.0.3 冒烟通过 `version` / `serve` / `chat TOKEN_USAGE_TEST`；三次 bench 在 Wine 下为 5/8（boot、cold-spawn 与 RPC P95；仅冒烟）。N72 仍开放；真机 `ollama ps` 放置与 +9～10% tok/s 残留仍待验证。

`v1.2.1-rc.5.16` 跟进 rc.5.15 Windows 真机复测与 **tok/s 更正**。主报告无法实测 CPU 分担：`kb-add` 在写索引阶段被 `os error 5` 挡住，失败早于 embedding；`plugin.recover` 返回 `ok=false, killed=1`。更正报告确认旧侧栏 tok/s **偏高 1.6～2.1 倍**：只算可见输出，且耗时排除思考阶段。本版改用 provider 上报的**输入 / 输出 / 缓存** token，计算**缓存命中率**，tok/s 优先按 `eval_count / eval_duration`，`elapsed_ms` 改为整轮模型请求墙钟；中英文 WebUI 侧栏都显示四项数据，并在 `chat.finished` 之前落盘 `sidebar.json`。Linux：**285 项、284 通过、1 ignored**；release bench 三连 8/8，内核 **2,673,304 B**。Windows x64 交叉编译产出 10 个 exe，包 **8,637,856 B**（SHA-256 `5ecf317ae6c2c990f0b34f3d66f2524f434cc73fb24f05b2251bd14e4cb316b9`）；Wine 6.0.3 下 `version` / `doctor` / `serve` / `chat` 通过，新增侧栏字段已落盘并可经 `ctx.inspect` 读取，bench **6/8**（启动/冷启动红）。N72 仍开放；CPU 分担证据仍被真机沙箱阻塞。

`v1.2.1-rc.5.15` 跟进 rc.5.14 五份 Windows 真机报告。报告确认 N79 首启缓解与 70 分钟 / 736 点 100% `ok`，但 N81 `plugin.recover` 在本机沙箱失效形态下不能真正恢复，N72 仍开放。本版新增 kb“优先检索知识库”与“CPU 分担模式”两个设置开关，并在 WebUI 右侧栏显示近似 tok/s、把每个会话的侧栏快照写入 `data/sessions/<id>/sidebar.json`，切换/重启后直接恢复。Linux：**280 项、279 通过、1 ignored**；Windows/Wine 细节见验证报告。

`v1.2.1-rc.5.14` 跟进 rc.5.13 Windows 复测。N79 首问缓解与“每批 ≤50”建议已在真机确认：全新 `data/` 第一问可用，247 文件 / 1,434 块 / 21.91 MB 零崩溃建完。N72 仍开放，但已收窄到插件开关；WebUI 新增 **“修复通道”**，调用 `plugin.recover` 回收全部插件进程并重新探测 spawn 通道，不必重启内核。这是恢复辅助，不是根因修复；旧 data 同内核两轮 soak 仍是判据。Linux：**273 项、272 通过、1 ignored**；Windows/Wine 细节见验证报告。

`v1.2.1-rc.5.13` 跟进 rc.5.12 知识库规模负载测试。201 文件 / 724 块 / 11.05 MB 下检索为 170–177 ms，问答耗时由主模型生成主导，普通日常使用保持稳定。WebUI 现在渲染 GFM 表格，并提示长时大规模建库可能让 `kb` 退出（N80），给出分批与重启后续跑路径。本版不宣称 N72/N80 已修复。Linux：**270 项、269 通过、1 ignored**；Windows/Wine 细节见验证报告。

`v1.2.1-rc.5.12` 跟进 rc.5.11 Windows 复测。N77 检索优先已确认（触发 11/12、命中文档 11/11），WebUI 多文件队列前后端均通过。本版修复 N78（启用回滚把 `start_failures` 删空），并缓解全新安装首问失败（N79）：登记内置插件后由 `serve` 预热 provider/storage，第一次 spawn 使用 6 次窗口。`serve`/WebUI 的重启提示改为桌面端可执行的说法。N77 的 41.4s → 89.5s 延迟代价如实记录。N72 **不宣称已修复**；**旧 data** 同一内核两轮 soak 仍是判据。Linux/Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.11` 跟进 rc.5.10H Windows 复测。N75（`num_ctx`）已在真机确认修好，本版不再改动。模型上下文窗口默认值提升到 **16,384 tokens**；`kb.search` 对项目资料、内部文档、设备、配置、流程、报告或“知识库”问题改为先检索（N77）；Windows spawn 通道坏掉时 60 秒内快速失败并直接提示重启，不再重复 4 次退避（N76 缓解）。`plugin.list` 新增顶层 `start_failures`，插件离开 `live[]` 后失败原因仍可见。归档 rc.5.10H 复测（索引 37 → 38）。N72 **不宣称已修复**；**旧 data** 同一内核两轮 soak 仍是验收判据。Linux：**265 项、264 通过、1 ignored**；release bench 与 Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.10H` 修复 N75：`context_window` 同时传给 `run_model` 与 `review_model`，原生 Ollama 分支写进 `options.num_ctx`，因此不会出现“FA 以为有 22K、Ollama 实际只有 4K”，`kb.search` 后对话不再被 HTTP 400 截断。N72 方面，`plugin.selftest` 返回 `spawn_probe`，`start_failure` 带 `spawn_probe` 与 Job 快照，并可能切到 `DETACHED_PROCESS` 或 `CREATE_BREAKAWAY_FROM_JOB`；N72 仍开放。

`v1.2.1-rc.5.8` 是 rc.5.7 Windows 报告后的 `main` 跟进版。该报告已把 N72 二分到历史 `data/` 状态：旧 `data/` 两轮 soak 都失败，干净 `data/` 两轮都通过，还原旧目录立刻复发。rc.5.8 增加内置注册表自愈（旧绝对 `program` 路径按当前 `plugins/<name>/plugin.json` 刷新，保留 `enabled`）、宿主级插件 spawn 闸门与 `workspace_root` 校验，并把两份新报告与 CSV 提交进仓库（索引 33）。N72 **不宣称已修复**；**旧 data** 同一内核两轮 soak 仍是验收判据。Linux：**257 项、256 通过、1 ignored**；release bench 与 Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.7` 是 rc.5.6 Windows 复测后的 `main` 跟进版。该报告确认 rc.5.6 的诊断能力，但把 N72 变成确定性失败：soak 第 1 轮通过，同一内核第 2 轮在未新增 kill 前、第一个 toggle 就失败，`exit.code=5`（`ERROR_ACCESS_DENIED`）、stderr 为空、142 ms 退出、`reaped=0`，且 `job.total_processes=336` / `total_terminated_processes=0`。rc.5.7 在所有“进程已创建”的失败路径上显式 `take()` 并关闭 `Child`，复用缓存 `Ready` 进程前先探测退出，新增 `closed_attempts` / `start_failure.child_closed`、`JobStatus.pid` 与 `FEATHER_TRACE_SPAWN` breadcrumb。N72 **不宣称已修复**，真实两轮 Windows soak 仍是验收判据。Linux：**257 项、256 通过、1 ignored**；release bench 与 Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.6` 是 rc.5.5 Windows 复测后的 `main` 跟进版。该报告确认 rc.5.5 的生命周期串行化在真机生效，但把 N72 变成确定性失败：soak 第 1 轮通过，同一内核第 2 轮在未新增 kill 前就失败，连从未启动过的插件也失败。日志是 `初始化失败: plugin crashed` 而不是 `io` 失败，因此按“创建后立即退出”处理，并针对报告的 Job Object 假设：Windows Job 只有在进程终止且全部句柄关闭后才释放活动进程/内存配额，而宿主此前一直保留崩溃/停止插件的 `PluginProc` 与 `Child` 句柄。`sweep_exited()` 现在在 spawn 前、失败后与 `plugin.list` 轮询时回收；`JobStatus`、`doctor --job`、`plugin.selftest`、退出码/stderr 捕获与重启提示让下一次失败可诊断。N72 **不宣称已修复**，真实两轮 Windows soak 仍是验收判据。Linux：**254 项、253 通过、1 ignored**；release bench 与 Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.5` 是 rc.5.4 Windows 复测后的 `main` 跟进版。该报告确认 rc.5.4 四项修复在真机全部生效（N68 3/3 `ready`、N69 两轮崩溃后恢复、N70 记录 `last_exit`、N71 元数据正确），并新增偶发 N72：脏内核下 `provider-ollama` 连续 3 次重启失败并停在 `stopped`。宿主现在按插件名串行化 `ensure_started`/`restart`/`unregister`；debug 回归在 rc.5.4 上 8 个并发调用会拉起 8 个进程，修复后只启动 1 个。spawn 扩到 4 次并 200/400/600 ms 退避，启动失败暴露 `plugin.list.live[].start_error`，`last_exit` 跨自动重启保留。N72 本身在干净内核未复现，按 rc.5.4 序列做真实 Windows soak 仍是验收判据。Linux：**253 项、252 通过、1 ignored**；release bench 与 Windows/Wine 数字见验证报告。

`v1.2.1-rc.5.3` 是 rc.5.2 Windows 复测后的上一版 `main` 跟进版。N68 已在真机 3/3 通过（`live=ready`），新增观察 N69：脏内核下死掉的工具插件可能一直返回 `plugin crashed`，直到重启内核。通用 `tool.*` 调用现在把 `Crashed` 与被包装成 RPC 错误的 `plugin crashed` 都视为可重试，重启一次并重试同一调用。`kb` 增加单文件 JSON 导出/导入，携带模型/维度/分块元数据，导入前自动备份，并兼容 rc.5～rc.5.2 的裸 `index.json`。rc.5.1 的全部修复与 WebUI 知识库面板保留。1.2.1-IV 正式线不包含这些功能。Linux：**251 项、250 通过、1 ignored**；release bench **8/8**（见验证报告）。N69 仍需 Windows 真机重跑；Linux 回归用的是 debug 崩溃夹具，不是原始脏内核序列。

`v1.2.1-rc.5.1` 是上一版 `main` 本地知识库加固版本：保留插件自述 TUI 命令（`manifest.tui_commands`、`plugin.commands` / `plugin.command`、插件方法 `tui.command`）与内置 `kb` 插件，并新增崩溃隔离/自动重启、独立 embedding 超时、插件设置默认值、仅字符串的 `plugin.command.args`、显式 `plugin.enable {enabled:false}`，以及 WebUI 知识库上传/命令面板。1.2.1-IV 正式线不包含这些功能。Linux：**244 项、243 通过、1 ignored**；release bench **8/8**，内核 **2,626,400 B**。完整数字见 rc.5.1 变更说明与验证报告。

`v1.2.1-rc.4.11` 已在 Windows 真机确认，并作为 **1.2.1-IV** 正式线的代码发布（`version121-IV` 分支，Release `ov1.2.1-IV`）。复测两个夹具——`N58_BAD_FORMAT`（XML 错误）与 `N58_MIXED_ERR`（`finish=length`）——都以 `tool_format` ×2 → `blocked_fallback` → `ok` 收场；随后 8 次真机取样全部 `ok`，其中 4 次从越界读被拒中恢复。另一次 180 秒卡死被定位到 Ollama 而非内核，该信号已写进排查手册（N60）。

`v1.2.1-rc.4.11` 封住 N58 留下的“文案依赖”缺口。rc.4.10H 复测把 N55 的 prompt 连跑 **82 次**：约 14 次出现畸形工具调用，其中 12～13 次以 `ok` + 文字恢复——包括完整的 N58 形态（两次畸形调用 + 越界读被拒）662 字；仍有 1 次以 `failed`、`finish=tool_calls`、零正文、无 `blocked_fallback` 收场，且未保存事件明细。第三次尝试可能以不同措辞失败（例如 `finish=length` 截断），旧的字符串匹配会漏掉。现在只要本回合记录过 `tool_format` 重试，兜底同样触发，带受阻工具的回合不会因文案变化静默失败。守卫仍限定在受阻回合内：没有受阻工具的纯畸形调用仍判 `failed`，N48 空名断路器不受影响。新增夹具 `N58_MIXED_ERR` 与集成测试 `blocked_turn_survives_wording_change_after_format_retries` 钉住该路径。Linux 全量 233 项、232 通过、1 ignored。

`v1.2.1-rc.4.10H` 修 rc.4.F 复测暴露的 N58。回合里已有一次越界读被拒时，模型连续两次畸形工具调用会以 `finish=tool_calls`、零正文收场，整轮 failed——N55 的兜底只匹配“没有工具调用”的回复，正好漏掉。现在 `Err` 分支在存在受阻工具时也把工具格式错误当作受阻回合：写出 `无法完成这次访问：…`，记 `model.retry(reason="blocked_fallback", error=…)` 并以 `ok` 收尾。没有受阻工具的纯格式失败仍判 failed，保持“模型能力问题”与“权限死路”的区分。支撑本版的 rc.4.F 复测：新口径 N55 4/5（598/174/352/442 字，第 1 次即 N58），N57 零越界文件，N54/N53/N51/N48/N50/N42 全过。Linux 全量 232 项、231 通过、1 ignored。

`v1.2.1-rc.4.F` 是文档版。rc.4.E 真机复测确认 N55 与 N57 都已生效，只发现一处表述错误 N57b：交接清单要求每次受阻都出现 `blocked_fallback`，而内核只在模型仍无文字时才发。指南现在以“非空答复 + `status:"ok"`”作为 N55 通过条件，并把兜底标为条件性事件。复测本身：三次越界提示（不加 `tool.shell`）全部给出文字（456/148/326 字，`finish:"stop"`、`status:"ok"`，第一次还经历 `empty` 与 `tool_format` 重试），写 `../../escaped/pwned.txt` 被拒且全盘无 `escaped` 目录、无 `pwned.txt`，N54 仍报 `workspace/t9-missing.txt 不存在` 无盘符，N53 在 `reliability=low` 下两个门禁都是 `advisory`/raw true，N51/N48/N50（读两次再答）/N42 5/5 无回归。Linux 全量 231 项、230 通过、1 ignored。

`v1.2.1-rc.4.E` 处理 rc.4.D 真机复测暴露的 N55，并补上复现时发现的路径守卫漏洞 N57 与文档缺口 N56。当通往同一份数据的所有路都被挡住（路径越界 + `tool.shell` 未授权），小模型可能什么都不说；内核现在会回注 `[工具受阻]` 提示，禁止换工具绕同一访问，若最终仍无正文则由内核写出说明（`无法完成这次访问：…`），记录 `model.retry(reason="blocked_fallback")` 并以 `ok` 收尾。同一条兜底也覆盖 `空响应` 重试耗尽的情况——此前那会变成 `failed` 且零输出。另外 `safe_path` 改为先做词法归一化再判越界，并复核真实父路径：父目录不存在的 `..` 穿越此前能通过 `starts_with`，让 `tool.fs.write` 在工作区外建文件；现在读写两个分支在 Linux 与 Wine 下都返回 `路径越界：不允许访问项目工作区外的路径`。两份 Wire Format 文档明确 `tool.result` 只代表“执行完成”，失败看 `tool.error` / `tool.failed`。rc.4.D 真机复测确认 N54 两个分支与 N53 在 `reliability=medium` 下的 `advisory`，N51/N48/N50/N42 5/5，small-b 20.0/22 对 20.0/22（141s 对 273s）。Linux 全量 231 项、230 通过、1 ignored。

`v1.2.1-rc.4.D` 修 rc.4.C 真机快速核验暴露的 N54。文件类工具的失败信息不再拼接宿主机绝对路径：`tool.fs.read` 缺失文件报 `workspace/default/t5-missing.txt 不存在`，`tool.fs.list` 报 `workspace/<路径> 不存在`，路径越界报 `路径越界：不允许访问项目工作区外的路径` 且不回显 canonical 目标。N53 同时从文字说明升级为决策表：`fail` = 门禁 false；`pass` = 门禁 true + reliability high + 原始 true；`advisory` = 门禁 true 但不是 pass。`write_gate_status` 与启动门禁使用同一可信规则：medium/low 主机即使 `write_gate_raw:true` 也标 `advisory`；`gates`、阈值与原始读数不变。rc.4.C 报告已通过版本号、N53、N51/N48/N50、N42 5/5 与 S4 8/8，唯一新增即 N54。Linux 全量 224 项、223 通过、1 ignored。

`v1.2.1-rc.4.C` 是引入三态 `boot_gate_status` / `write_gate_status` 标签的文档与版本发布。完整决策表在 rc.4.D 定稿；rc.4.C 中 medium/low 主机在写入原始值达标时仍可能显示 `write_gate_status:"pass"`。`*_gate_raw` 保留原始结果；`advisory` 不是失败，`gates` 为 true 也不自动等于 `pass`。rc.4.B 真机复测 N51/N48/N50、S4 8/8、N42 5/5 全过；small-a 18.0/20 对 10.0/20，120s 对 346s。Linux 全量 223 项：222 通过、1 ignored。

`v1.2.1-rc.4.B` 处理 rc.4.A 真机复测暴露的 N51。`tool.fs.list` 在既有根相对 `path` 之外新增 `root:"workspace"`（`.` 是根，`sub` 是子目录），模型可据此拼出 `workspace/sub`，同时不暴露宿主机安装路径。该字段是结果增量，路径解析不变。同一轮真机复测确认 N47/N48/N50 已生效；N52 的重复反问仅观察。Linux 全量 223 项：222 通过、1 ignored；既有列目录测试新增 root 断言。

`v1.2.1-rc.4.A` 处理 rc.4.9 工具小卷暴露的 N47/N48。`tool.fs.list` 此前根本没有注册；本版补齐 schema、插件 capability/实现、`Safe` 治理注册和提示词，只列项目工作区内一层目录，返回 `name`/`kind`/`bytes`，最多 200 项并拒绝越界。空名工具调用不再执行：前两次发 `model.retry(reason=empty_tool_name)` 并把纠正注入上下文，第 3 次直接 `chat.finished(status=failed)`，不再空转到 140–180 秒。N49 按报告建议不做模型能力探测；N50 只加“涉及文件内容、是否存在或目录内容必须先调用文件工具”的提示，不设硬门禁。Linux 全量 223 项：222 通过、1 ignored；新增 `tool.fs.list` 与空名熔断两个集成回归。

`v1.2.1-rc.4.9` 处理 rc.4.8 复测的 N43–N45。judge 空 evidence 现在单独判定为该票无效，预算从 2 次增至 3 次，回注明示“不是判据不合格”；正文已生成、仅尾部伪 XML 标记畸形时，provider 保留正文并发 `review.warn`，`done` 事件携带完整 `text`，引擎不再整轮 failed；数学/推导提示明确“要么调用工具并等待结果，要么相信已有推导”，禁止先给正确结论再用未执行的验证自我推翻。N46 只做提示词收敛，不设硬长度门限。Linux 全量 217 项：216 通过、1 ignored；新增空 evidence 与 XML 尾两个集成回归。

`v1.2.1-rc.4.8` 处理 rc.4.7 复测的 N40–N42。ML02 现在接受 LaTeX/Unicode/ζ 变体（`\dfrac`、`\zeta(2)`、`π²/6`、`(π^2)/6`、反写乘积），ML10 拆为换元、展开、降幂/倍角、`π/16` 四步计分。N42 已在 rc.4.7 复现（5 次里 1 次把旧回合的 `stopped` 交给下一个客户端），用每次 `chat.send` 的 run id 修复：旧回合静默退出，断连使旧 run 失效，`session.create` 清理旧 holder，CLI 按 `run` 过滤 `chat.finished`；rc.4.8 连续 5/5 强杀/重连干净。rc.4.7 复测同时确认 N37 的实际收益（放行 `tool.shell` 后数学小卷 19.5→21.5、大卷 40.7→41.6，FA 126s/446s）与 N38 的恢复（MS2 37→729、ML02 109→1568 字）；N36 仍需干净环境复测。评分仍是正则覆盖面，不是数值等价。

`v1.2.1-rc.4.7` 修复 rc.4.6 复测的 N36–N39。judge evidence 现在接受 6 个汉字、3 个英文词或 10 个字符的标识符，9 个字的 `三条要点已写入文件` 不再让写文件任务降级。工具被拒的 `tool.result` 增加 `hint`，明确要求模型不要重复调用、改用文字完成；系统提示要求数学/证明题写出完整推导。公开试卷库新增 `math-small`（8 题/25 分）与 `math-large`（20 题/56 分）；rc.4.6 的 FA 得分为 19.5/25、40.7/56，裸跑为 16.5/25、31.7/56。N37 仍是跑卷前提（希望 sympy 辅助时需放行 `tool.shell`）；N38 由提示词缓解，仍需真实模型复测；N39 是评分覆盖面限制。

`v1.2.1-rc.4.6` 修复 rc.4.5 复测的 N32–N35，并清掉代码审计确认的五处结构性技术债。judge 输出现在容忍 JSON 字符串里的 Windows 路径反斜杠（先标准解析，再只修字符串内部），证据路径统一用 `/`；`Config.max_output`（默认 2048）替换两处硬编码 512，并按 provider 传 `num_predict` / `max_tokens`，`finish=length` 以 `truncated` 暴露且让 review 角色失败重试。`bench --json` 的 `gates` 只保留布尔判定项，状态/原始读数/阈值移到 `diagnostics`；`reliability` 取内存与 CPU 更差者。review 解析层抽到 `src/review.rs`，中英 Rust UI 生成器按 rc.3.6 基线重建，英文 WebUI 改为带结构校验的独立 bundle。N32/N33/N35 已在 rc.4.6 真机复测确认。

`v1.2.1-rc.4.5` 修复 rc.4.4 复测的 N29–N31。明确的写文件任务不再要求 guide 产出硬判据：判据全部转 judge，`parse_rubric` 在 `file_task` 时提前剥掉 `must_include`/`min_points`/`pattern` 等确定性键，`must_include:["-"]` 不再触发“术语至少 2 字”校验；`review_prepare` 不再对写文件任务做“零硬判据”重试。Windows 写入门禁把 10–20 ms 的边缘抖动标为 `advisory`，保留 `write_gate_raw`，超过 20 ms 仍 fail；Linux 仍按 100 µs 严格判定。测试侧 L17 列表判据识别 `**1.**` 粗体编号。rc.4.5 新增 1 项单测，并把 `REVIEW_WRITE` 集成夹具改为复现 N29 的坏符号硬键。

`v1.2.1-rc.4.4` 修复 rc.4.3 复测的 N23–N27，并修掉 TUI 长对话到顶后的虚拟滚动延迟。`Server::stop` 改为 3 秒总预算重试命名管道唤醒，bench 的两处 join 改为 5 秒 deadline 并返回明确错误；bench 临时目录用 `Drop` 统一清理，启动时清掉超过 24 小时的旧 `fa-bench-*`。明确的写文件任务把 guide 判据全部转给 judge，证据带 `tool.fs.write path=... status=success` 与文件正文，不再因答案没有复述 guide 自造词而失败；文件已写入后模型返回畸形 XML 时用确定性收尾，不再整轮 failed。XML function 开标签漏 `>` 时按换行或参数前截断；对比题按机制/连接、可靠性/一致性、性能与开销、典型场景四轴逐维展开；中英 TUI 在 `draw` 里先把 `chat_scroll` 夹到 `max_scroll`，到顶后多按 Up 不再积累虚拟增量。N23–N27 仍需真机确认；N28 是测试侧粗体标题识别限制。

`v1.2.1-rc.4.3` 修复 rc.4.2 复测的四条问题。`serve` 的旧内核探测改用单次 `ipc::try_connect`，干净安装根不再先等满 3 秒管道重试；正常客户端仍保留有界重试。代码/文本/方案/译文默认留在答复里，只有明确要求保存或写入文件才调用文件工具。列举与比较的第一层条目对应用户要求的对比轴；用户未给轴时覆盖性能与开销。明确的写文件任务会把成功写入的路径与内容作为带标签证据交给 review-gate，检查文件而不是要求答复逐字复述；提示词也禁止写成功后反复读取。N15–N18 已由 rc.4.2 复测确认。

`v1.2.1-rc.4.2` 修复 rc.4.1 复测的四条问题。XML 风格的 function/parameter 工具调用改由上下文解析器恢复，Ollama provider 在流式报错时会先尝试从已累计文本抢救调用，而不是整轮 failed。bench 显式创建 RPC 目录，并跨过 Windows 命名管道创建窗口重试连接；`boot_gate_trusted` 移入 `advisory_gates`，低可信度主机不再被算成发布门禁失败。系统提示区分“默认简洁”和“列举/比较/穷举必须覆盖全部要点”。真机已确认 N10、N12、N13；N15–N18 仍需下一轮 Windows 复测。

`v1.2.1-rc.4` 修复 rc.3.6 复测的五条问题，并加入附件与搜索落盘能力。`must_include` 支持 `match: any|all|min`；多术语默认 `min`（至少 ceil(n/2) 项），hardcheck 报告覆盖了几项。主观判据禁止使用 `must_not_include`；禁词若出现在用户输入中，guide 会被判不合格。bench 每次使用唯一临时目录，失败返回 `artifact_missing` / `bench_failed` JSON；`reliability` 非 high 时启动门禁标为 `advisory`，同时保留 `boot_gate_raw`。同一模型回复里相同的工具调用只执行一次，每条 `tool.call` 带 `attempt` 与 `call_index`。搜索/新闻/抓取结果落盘为 JSON artifact；WebUI/TUI 附件在安装目录外时复制到默认工作区。

`v1.2.1-rc.3.6` 修复 rc.3.5 复测的四条问题，并为全部顶层二进制增加英文版。`must_include` 改为只收术语（2–12 字，禁止 `和/与/及/是/的` 等概念连接词或整句），hardcheck 不再要求整串连续子串，而是按空白/标点拆词项并要求每个词项出现；概念性写法在 guide 阶段被拒并重试。`percentile` 内部排序，bench 只算一次 P50/P90，JSON 与门禁新增 `boot_percentiles_consistent` / `metrics_consistent`。空响应最多两次升温重试，Ollama 畸形工具调用最多两次重试并回注 JSON 格式纠错，均发 `model.retry`；插件崩溃仍重启一次。`must_not_include` 命中 `REVIEW-FINAL`、`REVIEW-START`、`<...>`、`__FILL`、`{{`、`}}` 时整条丢弃并打 `review.warn`。五个中文可执行文件保持原名，`featheragent-en`、`featheragent-tui-en`、`featheragent-webui-en`、`feather-plugin-en`、`feather-storage-en` 与它们一起进入每个 Release 资产包。

`v1.2.1-rc.3.5` 修复 rc.3.4 真机复测的 M1/M3。guide 不再把占位符示例当成任务内容：`GUIDE_SYSTEM` 改用 `__FILL_*__` 形态，只讨论占位符/示例的条目会被丢弃并打 `review.warn`，真实条目保留；`must_include` 接受 `["SYN","ACK"]` 这类数组，并要求每个短语都出现（M1）。「简洁明了」这类主观判据标记为 advisory，不进入 hardcheck 与 judge；整份清单完全没有可执行判据时，重试用尽后直接失败，不再因为条目非空而放行（M3）。S3 t6 提示词明确要求先调用一次 `tool.fs.read` 再回答（M4）。rc.3.4 已完成判据真实化、feedback 不回显字面短语，并把每次 guide/judge 输出落到 `data/review-artifacts/<session>/`。

`v1.2.1-rc.3.2` 修掉 rc.3.1 真机复测的三条问题，不动架构：`min_points` 不再硬拒绝，而是作为软判据交 judge 复核（同时放宽中文要点计数并打 `review.warn`）；review feedback 用 `〔1〕` 序号，替代会被 exec 抄进答案的裸 `c1:`；`bench --json` 增加 `metrics.env` 环境指纹，便于跨时段对比数字。

`v1.2.1-rc.3.1` 保留 rc.3 的架构，只修真机复测暴露的问题：guide 现在拿到明确的 JSON schema 与 few-shot，校验错误会回注进重试而不是原样重发；只有描述项的判据先重试一次，仍不合格就交给 judge 逐条评估并打 `review.warn`，不再整轮 degraded。插件设置新增 `options_source`，模型字段显示由本地模型服务填充的真下拉，同时仍可手动键入；TUI 插件页任意字段 Enter 即保存；两端权限申请都显示完整命令/参数；产品显示名改为 **FeatherAgent**（二进制与路径不变）。

`v1.2.1-rc.3` 把插件设置改成声明式：插件在 `plugins/<name>/plugin.json` 的 `manifest.settings` 里写清 root、标题、说明和字段（`bool|int|number|string|enum`，带区间/选项），内核通过 `plugin.settings` RPC 原样转述，并在 `config.set` 里按声明校验，TUI 与 WebUI 都能通用渲染任意插件的表单。同时修掉 rc.2.1 复测的 H1–H4：短语判据四类硬校验、judge evidence 必须是答案中连续 ≥10 字原文、畸形工具名返回“未知工具 + 可用清单”的纠错，S3 t5/t6 明确只调用一次工具。

Linux 自动化共 **233 项测试：232 通过、1 个默认 ignored**（90 lib、38 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、46 integration）；英文 worker/WebUI 别名复用同一测试模块，因此 plugin 与 WebUI 用例各执行两次。ignored 的需公网用例需公网环境。`fmt`、`clippy -D warnings` 与 `scripts/ci.sh` 在已提交的干净树上通过。Release bench（rc.4.11，三次）：内核 **2,587,600 B（2.47 MiB）**；热启动 P50 **1.236 / 1.252 / 1.242 ms**；冷启动 P50 **5.428 / 5.483 / 5.428 ms**；RSS **1,792 / 1,920 / 1,792 KiB**；写入 P95 **5.899 / 5.999 / 7.642 µs**；8 项布尔门禁全绿，`diagnostics.platform` 为 `linux`，`reliability:"medium"` 下 `boot_gate_status` / `write_gate_status` 均为 `advisory`、raw 均为 true。设置页已在 rc.3 两端实测：TUI 用 PTY，WebUI 走 WebSocket。

Windows x64 已完成 v1.1.3～v1.1.9 九轮真机演进，并经过 rc.4.1～rc.4.11 复测。rc.4.6 复测确认 N32–N35、暴露 N36–N39；rc.4.7 复测确认 N37 的实际收益（放行 `tool.shell` 后 FA 21.5/25、41.6/56，耗时 126s/446s）与 N38 的恢复，但因残留 turn 连续 `interrupted` 未能测到 N36，并暴露 N40（公式写法评分）、N41（部分分过粗）、N42（强杀后残留 turn）。rc.4.8 候选版扩展公式判据、把 ML10 拆成四步、用 run id 隔离旧回合；其真机复测 5/5 干净，同时暴露 N43–N45。rc.4.9 候选版把空 evidence 作为无效票重试、保留畸形 XML 尾之前的正文，并补充数学推导验证规则。rc.4.A 候选版注册 `tool.fs.list`、拦截空名调用并加入文件题先读提示；其 Windows 真机复测 S1–S3 全过，暴露 N51（`.` 路径歧义），rc.4.B 用显式 `root:"workspace"` 修复；其 Windows 真机复测随后五项全过，并补测 N42 5/5、small-a 回归正常，只暴露 N53 门禁三态表述，rc.4.C 已补文档。rc.4.C 快速核验又确认版本号、N53、N51/N48/N50 与 N42 5/5，并暴露 N54（缺失文件报错仍带宿主机绝对路径），rc.4.D 已修。rc.4.D 真机复测把 N54 两个分支与 N53 状态标签都收口，同时暴露 N55（越界 + shell 被拒可能空答复），rc.4.E 与穿越写入漏洞 N57、文档缺口 N56 一并处理。rc.4.E 真机复测随后确认两者都已生效（3/3 受阻回合都有文字、工作区外零文件），只暴露 N57b——清单把条件性的 `blocked_fallback` 写成必现，rc.4.F 已改。rc.4.F 真机复测把 N55 通过率定在 4/5，剩下 1 次是“畸形工具调用绕过兜底”，rc.4.10H 已修；其 82 次复测在真机确认兜底生效，残留 1/82 未定性，rc.4.11 用 N59 加固（第三次失败换措辞也不漏）。rc.4.11 真机复测两个 mock 夹具都通过、8/8 取样全 ok（其中 4 次 `tool.error` 全部恢复），另有一次 Ollama 卡死被正确归因到后端（N60）。1.2.1-IV 正式线即由此代码发布。Windows 包含 10 个 exe（5 中文 + 5 英文 `-en`），来自交叉编译；自动化测试只在 Linux 跑。Wine 6.0.3 冒烟通过 `version`、`doctor`、三次 `bench --json`、`serve` + `chat`，以及 N58/N59 夹具场景；冷启动/RSS/写入门禁受 Wine 开销影响，不作 Windows 基线。
