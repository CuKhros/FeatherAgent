# Changelog

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本遵循语义化版本。**1.2.1-IV** 正式线（`version121-IV`，Release `ov1.2.1-IV`）保留真机验证过的 `1.2.1-rc.4.11` 构建；新功能在 `main` 上以 `1.2.1-rc.5` 继续推进。

## [v1.1.1-Web-SuperKB-SP] - 2026-12-02

### 新增
- 网页版（webapp）新增深度思考开关：输入框「深度思考」胶囊按钮，仅对支持思考的模型显示（capabilities 或模板 `<think>` 检测，`webapp/llm.py`）；开启后推理内容以可折叠「思考过程」块展示，正文开始后自动折叠。后端在未开启时丢弃 thinking 增量，前端双重闸防误显示。
- 模型输出改为流式：后端逐 token 推送 `model.chunk`（SSE），前端流式框增量渲染 Markdown，`model.message` 就地定稿防止重复；`chat.finished` 兜底收尾。
- 历史对话删除：侧栏每条会话 hover 出现删除按钮，`session.delete` 后刷新；删除当前会话自动新建。
- 设置页「数据库」新增创建索引：源目录（支持文件夹选择器）+ 目标分类，服务内线程直接调用 `kb/ingest.main()`（子进程派生会被安全软件拦截，退出码 5），进度经 `kb.build.log` / `kb.build.done` SSE 实时显示，完成后片段数自动刷新。
- 发送键二态：生成中变红色 ■，点击即 `chat.stop` 紧急停止，已生成内容保留。
- 知识库元问题路由：问「库里有哪些文件」等清单类问题时跳过语义检索，直接注入全部启用库的真实文档清单（`kb.doc.list` 收集），杜绝把 top-k 片段当成全库清单的编造回答。

### 变更
- 版本号改为衍生特供版专用 `v1.1.1-Web-SuperKB-SP`（基线为上游 `v1.2.1-rc.5.19`，版本号不再跟随上游）。
- 顶栏「插件」按钮移除，插件管理入口并入输入框加号菜单。
- 侧栏收起态从 56px 图标条改为整栏隐藏，展开 / 新建入口移至聊天面板顶部工具条（`main.rail` 切换单列网格，修复 aside 隐藏后聊天区塌陷）。
- 「深度思考」改为胶囊文字按钮（未启用黑灰 / 启用灰底白字），发送键改黑灰圆形、箭头居中加粗。
- 向量模型可配置（`embed_model`）：对话检索与入库统一跟随配置；默认建议 `bge-m3-cpu`（`num_gpu 0`），避免与生成模型在 8GB 显存上互相同换出换入——实测检索 3.3s→0.03s、端到端首内容 ~7s→约 1s。
- 向量模型 keep_alive 10m → 30m。

### 修复
- 移除网页版强制的 token 弹窗：空 token 直接初始化（网页版后端不校验），修复点取消后页面半初始化（侧栏异常展开、布局截断、按钮无响应）。
- `kb.stats` 在无 query 时不被空检查拦截；`_kb_retrieve` 的 `sys.path` 注入修复静默失败。
- 双进程绑定 8800 端口时请求流向不确定的运维风险已在排查中确认，重启务必确认端口清空。

### 性能
- 端到端首内容延迟：约 7s → 约 1s（显存换装消除）；生成 44–48 tok/s 为 8B Q4 在该 GPU 的硬件水平。
- Ollama `OLLAMA_FLASH_ATTENTION` / `OLLAMA_KV_CACHE_TYPE` 已写入用户级环境变量，下次重新登录 Windows 后由托盘自动生效（本次因安全软件拦截自启动链未能即时验证）。

## [1.2.1-rc.5.19] - 2026-12-02

### 新增
- `/kb-clear` 在索引锁内清空知识库全部文件与向量块；非空库先备份到 `knowledge-base/index.json.bak-<UTC>`，空库幂等。`kb` 清单现在声明 8 条 TUI 命令。
- WebUI 的 `cached_tokens` 为 0 时，缓存值带说明：命中率由 provider 报告，0 可能是本轮未命中，也可能是 provider 未提供缓存统计。

### 变更
- **关闭 `tool` 插件会移除通用工具上下文。** `available_tools` 在 `tool` 关闭时过滤所有非 `kb.*` 工具（`tool.fs.*`、`tool.shell`、`web.*` 与未来的通用工具）；`kb.*` 仍只由 `kb` 插件控制。系统提示删除 `工具优先`、文件工具、`tool.fs.list`、当前工作目录与等待工具结果的约束，也不再注入 `[tool_health]`；KB 规则与 `kb.search` 保留。
- 只有 `kb-add` / `kb-search` 走 embedding 预检；`kb-clear`、`kb-list`、`kb-stats`、`kb-remove`、`kb-export`、`kb-import` 在模型字段为空时也可执行。

### 修复
- rc.5.18 工具上下文报告：关闭 `tool` 后 `tools_tokens` 仍为 889、provider `input_tokens` 仍为 1868。mock 回归现在测得 `system=1011 → 674`、`tools=1077 → 189`，且只剩 `kb.search`。
- 知识库没有一键清空；原来只能逐个删除文件。

### 验证
- Linux：**295 项、294 通过、1 ignored**（lib 121；plugin 40；plugin-en 40；kernel 5；TUI 8；WebUI 7；WebUI-en 7；golden 2；integration 57 passed / 1 ignored；plugin lifecycle 7）。`cargo fmt --check`、Clippy `-D warnings`、版本/英文 UI 检查与 `scripts/ci.sh` 通过（CI 于 2026-12-02T12:19:35Z 结束）。
- release bench（内核 **2,674,016 B**，三连跑）：热启动 P50 **1.167 / 1.158 / 1.174 ms**，P90 **1.203 / 1.168 / 1.446 ms**；冷启动 P50 **1.945 / 3.176 / 2.216 ms**；RSS **3,584 KiB**；写入 P95 **2.694 / 2.704 / 2.704 µs**；组装 P95 **0.146 / 0.137 / 0.138 ms**；RPC P95 **0.0256 / 0.0263 / 0.0296 ms**；**8/8** 门禁。
- Windows x64：**10 个 exe**，内核 **2,419,200 B**，SHA-256 `ac3a0e69cddd1726bf8559f3b601b25401408ca5b5018fb6e7ba380e83bec21b`，仅系统 DLL。Wine 6.0.3 冒烟通过 `version` / `doctor` / `serve` / `chat` 与包内 WebUI；关闭 `tool` 复现 `system 1011 → 674` / `tools 889 → 189`；三次 Wine bench 为 **6/8**（`cold_spawn_lt_250ms`、`rss_le_15mb`）。
- 包：Windows zip **8,677,651 B**，SHA-256 `c185d4ed1628ef9ce5f5eecf063ca1f1c52cb14833116a84f0efa58c3fa19bf0`；manifest **10,955 B**，SHA-256 `db7f2ffec36673558d25bc5b9abf1b961c2c49b0048bbcb8fd633fb00173c684`。Linux core **8,400,150 B** `b6158894de740b3381e166cfd2a1b2060c85cba231f6a6dd7bf565ef1cd0aec4`、WebUI **1,065,151 B** `0f15ae6b47f88f76af234875dfd943bff03ec8716385985db49a638f6e97282a`、plugins **133,463 B** `d5749942a6038d6d019f2686079f27f97dbb6524b83398bcb70588cc40f52f1f`、manifest **711 B** `2f049c48e48d77592b18f0063a74250206d04b90bee07d2f383f46f82e2d1824`。

### 备注
- 启动前预写 `plugin_settings.kb.*` 仍被忽略；本版不改配置加载。
- 缓存为 0 是 provider 观测：该机 Ollama 0.40.19 三次直连、前缀完全一致，`prompt_eval_cached_count` 均为 0。rc.5.18 的稳定前缀在请求形态层面仍正确。
- TUI 指标已由用户确认，本版不改。N72 仍开放；+9～10% tok/s 残留不变。

## [1.2.1-rc.5.18] - 2026-12-02

### 新增
- `featheragent-tui` 与 `featheragent-tui-en` 右侧上下文面板新增 `tok/s`、整轮 `elapsed_ms`、输入/输出/缓存 token 与缓存命中率。`0` 显示 `0` / `0.0%`；`null` 或字段缺失显示 `—`。
- 增加 llama.cpp 及兼容本地服务的 `timings.cache_n` / `timings.prompt_n` 回退。`prompt_n` 是实际处理数，没有显式 prompt 总数时，输入总量按 `prompt_n + cache_n` 计算。

### 变更
- **提示词前缀跨轮稳定。** Ollama 会把所有 `role=system` 消息合并成最前面的一个系统块。`task_state`、技能、记忆与摘要卡原来都在 system 消息里，导致合并块每轮变化、KV 前缀缓存必然失效。现在只有基础提示词与工具定义留在 `system`，每轮上下文改为一条 `[runtime_context]` user 消息。
- 原生 Ollama `prompt_eval_cached_count`、OpenAI 兼容 `prompt_tokens_details.cached_tokens`、DeepSeek 兼容 hit/miss 字段与 llama.cpp/LM Studio `timings.cache_n` 都归一化为同一个 `cached_tokens`；明确上报的 `0` 是真实未命中，不是未知。

### 修复
- TUI 从未渲染 `ctx.inspect` 里已有的指标。
- WebUI 缓存 token 与命中率一直为 0，根因是系统块每轮变化。第一轮仍预期为 0；同一会话第二轮应出现正缓存数。

### 验证
- Linux：**292 项、291 通过、1 ignored**（lib 119；plugin 40；plugin-en 40；kernel 5；TUI 8；WebUI 7；WebUI-en 7；golden 2；integration 56 passed / 1 ignored；plugin lifecycle 7）。`scripts/ci.sh` 通过，CI 于 `2026-12-02T09:30:05Z` 结束。
- release bench（内核 **2,674,080 B**，三连跑）：热启动 P50 **1.392602 / 1.410989 / 1.359951 ms**，P90 **1.477705 / 1.536240 / 1.485295 ms**；冷启动 P50 **6.591375 / 7.152294 / 6.243989 ms**；RSS 三次均 **1,920 KiB**；写入 P95 **13.791 / 13.022 / 14.189 µs**；组装 P95 **0.160809 / 0.130180 / 0.214246 ms**；RPC P95 **0.050244 / 0.059758 / 0.070928 ms**；三次 **8/8** 门禁。宿主 `cpu_load_pct=100`、`reliability:"low"`、boot/write 标签 `advisory`，原始值仍在严格阈值内。
- Windows x64：**10 个 exe**；内核 **2,419,712 B**，SHA-256 `17fd49cc2efbbe1a39ba52f7f2e38371e3b8f6636a1507f8981f3d583cb635f1`；仅系统 DLL 导入。包字节数与 SHA-256 记录在 Release 资产中；包内副本是哈希前快照。
- Wine 6.0.3 冒烟：`version` / `doctor` / `serve ready` / `chat` 与包内 WebUI 通过；三次 `bench --json` 各 **6/8**，Wine 下 `boot_lt_100ms` 与 `cold_spawn_lt_250ms` 红。仅冒烟，不是 Windows 结论。

### 备注
- Ollama 能力来自公开文档，不是模拟：原生 chat/generate 返回 `prompt_eval_cached_count`（0.33.3+），OpenAI 兼容端点返回 `prompt_tokens_details.cached_tokens`。
- 构建机没有 GPU，也没有可用 Ollama；真实 Windows 需确认第二轮缓存命中。
- N72 仍开放。rc.5.16 的 tok/s 残留（+9～10%）本版不修。

## [1.2.1-rc.5.17] - 2026-12-02

### 变更
- **CPU 分担关闭 = 用 GPU 或失败。** `cpu_offload=false` 时 Ollama 原生 `/api/embed` 发送 `options.num_gpu:999`，不再省略放置参数、让 Ollama 静默把向量模型放到 CPU；`cpu_offload=true` 仍发送 `options.num_gpu:0` + `keep_alive:-1`。HTTP 错误若包含 GPU / VRAM / memory / offload，追加可读提示：“CPU 分担已关闭，已要求全部层上 GPU”。
- kb 插件设置说明同步写清两个方向：关闭 = 全量上 GPU 或显式失败；开启 = CPU + `keep_alive:-1`。
- `sidebar.json` 落盘改为把当前快照合并到磁盘旧文件，而不是直接覆盖；回合组装的基础写入不再抹掉已有指标。
- 上下文压缩改为原地更新 `stats` / `cards` / `task_state` / `turns` / `model` / `compacted`，保留 `tok_s` / `tokens` / `elapsed_ms` / token 字段。
- 侧栏写入遇到 Windows 文件锁时以 30 ms 间隔重试三次；仍失败向 stderr 打印 `[sidebar] 写入 … 失败（已重试 3 次）`，不再静默消失。
- 某轮 provider 没有回传用量时，指标字段写为 `null`，不残留上一轮数字。

### 修复
- rc.5.16 报告的四份 `sidebar.json` 仍缺少全部指标；压缩覆盖、磁盘替换与静默写失败三条路径已关闭。
- CPU 分担开关与实际 Ollama 放置不一致：省略 `num_gpu` 可能让向量模型全程跑 CPU；现在请求变成显式 GPU 约束。

### 验证
- Linux：**288 项、287 通过、1 ignored**（lib 118；plugin 40；plugin-en 40；kernel 5；TUI 6；WebUI 7；WebUI-en 7；golden 2；integration 56 passed / 1 ignored；plugin lifecycle 7）。`scripts/ci.sh` 通过，CI 于 `2026-12-02T07:29:44Z` 结束。
- release bench（内核 **2,674,464 B**，三连跑）：热启动 P50 **1.443 / 1.410 / 1.416 ms**，P90 **1.469 / 1.446 / 1.876 ms**；冷启动 P50 **9.159 / 8.497 / 9.638 ms**；RSS **2,048 / 1,920 / 1,920 KiB**；写入 P95 **16.624 / 20.310 / 19.910 µs**；组装 P95 **0.180 / 0.179 / 0.209 ms**；RPC P95 **0.163 / 0.125 / 0.163 ms**；三次 **8/8** 门禁。宿主 `cpu_load_pct=95 / 95 / 91`、`reliability:"low"`、boot/write 标签 `advisory`，原始值仍在严格阈值内。
- Windows x64：**10 个 exe**；内核 **2,419,712 B**，SHA-256 `2608d1a9681e7467d9f819b7057a60701a14d4cc6dee4433a69e0614d646f3ac`；仅系统 DLL 导入。包 **8,649,339 B**，SHA-256 `94c5c528fc08e668a79e994cb46372e6dd3b81137ce9b7e964a454e04c9c39b2`；manifest **10,955 B**，SHA-256 `695d9959359384cd3aaa9632b48ba7ab96bdbe03c7f03c651ed7caa610a4c551`；9 个 docs 文件、10 个 exe、无 stub。
- Wine 6.0.3 冒烟：`version`、`serve ready`、`chat TOKEN_USAGE_TEST` 均通过；侧栏含 `input_tokens:1000`、`output_tokens:500`、`cached_tokens:750`、`cache_hit_pct:75.0`、`tok_s:100.0`、`elapsed_ms:28`；包内 WebUI 提供四项标签。三次 `bench --json` 各 **5/8**；Wine 下 boot、cold-spawn 与 RPC P95（**1.3420 / 1.2284 / 1.3323 ms**）红。仅冒烟，不是 Windows 结论。
- Linux 包：core **8,379,375 B** / `f44dd2ea814633e146de9fa23e7803ba41aca0a054570f35c10e7f206a88d415`；WebUI **1,048,042 B** / `9558fa5d0166dc1816aa781ea75e6b3d28f726cdd4164edb5d748422b9fe9c1d`；plugins **126,534 B** / `6b8587464afd8cdf2b01000244583cc8c7cc5623fb6a535fcf1b1f3df87f5489`；manifest **711 B** / `ece7f98757bbb8fd03face3bd5f814e15a528a0fdbb63bfc70528b8566964341`。

### 备注
- CPU 放置只在请求形态与测试层面验证；仍需真实 Windows + Ollama 确认：关闭开关时 `ollama ps` 显示 GPU；显存不足时返回失败而不是转 CPU。
- rc.5.16 的 tok/s 残留偏差（+9～10%）本版不修。
- 缓存命中率仍需真实同会话多轮、`cached_tokens > 0` 的场景。
- N72 仍开放。归档 rc.5.16 Windows 复测；精选报告索引 49 份。

## [1.2.1-rc.5.16] - 2026-12-02

### 新增
- provider 用量归一化，覆盖 Ollama 原生、OpenAI 兼容与 DeepSeek 兼容字段。`model.done` 与 provider 返回值都带 `usage.input_tokens / output_tokens / cached_tokens / eval_duration_ns / total_duration_ns`。
- OpenAI 兼容请求发送 `stream_options.include_usage`，让流式响应的最后一块返回 usage。
- WebUI 右侧栏新增**输入 / 输出 / 缓存 token**与**缓存命中率**，中英文都有；未知值显示 `—`。
- 归档 rc.5.15 Windows 复测与 tok/s 更正；精选报告索引 48 份。

### 变更
- tok/s 优先按 provider 的 `output_tokens × 1e9 / eval_duration_ns` 计算；旧的可见文本估算只作回退，并置 `tok_s_estimated=true`。
- `elapsed_ms` 改为 provider 启动前到流结束的整轮模型请求墙钟，不再是首 token 到结束；仍不含上下文组装、工具执行与 review。
- 缓存命中率为 `cached / input × 100`，保留一位小数；只有两者都存在且 input > 0 时计算，cached 会 clamp 到 input。
- 每回合重建快照改为只合并 `stats` / `cards` / `task_state` / `turns` / `model`，保留已有 metrics。`sidebar.json` 在 metrics 写入后、`chat.finished` 之前落盘，CLI 收到完成事件立即退出也能拿到最终快照。

### 修复
- rc.5.15 侧栏 tok/s 系统性偏高（更正报告实测 1.6～2.1 倍）：只算可见输出，且耗时排除思考阶段。rc.5.16 改用 provider 计数与整轮计时。
- CLI 在 `chat.finished` 后立即退出时，`sidebar.json` 可能没有 metrics；现在提前落盘。

### 验证
- Linux：**285 项、284 通过、1 ignored**；release bench 三连 8/8，内核 **2,673,304 B**。
- release bench：热启动 P50 **1.429 / 1.463 / 1.546 ms**，冷启动 P50 **7.071 / 8.189 / 7.343 ms**。宿主 `cpu_load_pct=100` / `reliability:"low"`，boot/write 标签为 `advisory`，原始值仍在严格阈值内。
- Windows x64：10 个 exe，内核 **2,419,712 B**；包 **8,637,856 B**，SHA-256 `5ecf317ae6c2c990f0b34f3d66f2524f434cc73fb24f05b2251bd14e4cb316b9`；Wine 下 `version` / `doctor` / `serve` / `chat` 通过，`sidebar.json` 为输入 1000 / 输出 500 / 缓存 750 / 命中率 75.0% / tok/s 100.0，且与 `ctx.inspect` 一致；bench **6/8**（Wine 启动与冷启动红）。

### 备注
- rc.5.15 主报告的 CPU 分担无法实测：`kb-add` 在写索引阶段被 `拒绝访问。 (os error 5)` 挡住，早于 embedding。rc.5.16 不宣称修复。
- N72 仍开放；N81 `plugin.recover` 在该机器返回 `ok=false, killed=1`，说明回收改进，但不是根因修复。
- `elapsed_ms` 是模型请求墙钟，不是整个 chat 回合。
- 拒绝未知字段的旧 OpenAI 兼容端点可能需要按 provider 对 `stream_options.include_usage` 做降级。

## [1.2.1-rc.5.15] - 2026-12-02

### 新增
- kb 插件设置新增 **“优先检索知识库”** 开关（默认开）。关闭后 `kb.search` 仍可用，但系统提示与工具描述不再强制先检索；保存后立即生效。
- kb 插件设置新增 **“CPU 分担模式”** 开关（默认关）。仅 Ollama 原生 `/api/embed` 生效：请求带 `options.num_gpu:0` 与 `keep_alive:-1`，让向量模型在 CPU 内存常驻，减少 bge-m3 的显存占用与回答模型切换；OpenAI 兼容端点明确拒绝该组合。
- WebUI 右侧栏新增近似 **tok/s**、tokens 与耗时；每次上下文组装/回合结束/压缩后把侧栏快照写入 `data/sessions/<id>/sidebar.json`，切换会话或重启后直接恢复。
- provider `model.done` 事件新增可选 `eval_count`；没有计数时回退到上下文估算。
- 归档 rc.5.14 五份 Windows 真机报告（主报告、结论与环境、30 分钟采样、加长/重负载、embedding 压力）；精选索引 46 份。

### 变更
- rc.5.14 报告确认 N79 首启缓解与 70 分钟 / 736 点 100% `ok`，但 N81 `plugin.recover` 在本机沙箱失效形态下 recover 成功后 toggle/对话仍失败。本版不宣称 N72/N81 根因修复。
- CPU 分担只影响 kb embedding，不改回答模型参数；首次启用会重新加载，建库/检索变慢。

### 验证
- Linux：**280 项、279 通过、1 ignored**；release bench 三连 8/8，内核 **2,671,800 B**。
- Windows x64：10 exe，内核 **2,415,616 B**；Wine `version` / `doctor` / `serve` / `chat` 通过，`sidebar.json` 已实际生成；bench 6/8（Wine 启动与冷启动红）。
- Windows 真机仍需验证两个 kb 开关、`ollama ps` 的 CPU/显存分配，以及侧栏在切换/重启后的恢复。

### 备注
- N72 仍开放；N80 未修；侧栏 tok/s 为近似值，用于趋势观察，不是精确 benchmark。
- CPU 分担依赖 Ollama 对 `/api/embed` 的 `num_gpu` / `keep_alive` 支持；OpenAI 兼容端点不支持。

## [1.2.1-rc.5.14] - 2026-12-01

### 新增
- N81：新增 `PluginHost::recover_spawn_channel()` 与增量 RPC `plugin.recover`。该动作清空全部插件进程、记录最后状态/退出码、关闭子进程句柄，清空 60 秒死通道熔断与 Windows 创建标志覆盖，再执行三变体 `spawn_probe`。成功后可重试插件开关而不必重启 FeatherAgent；失败时仍保留重启内核提示。
- WebUI 插件页在“自检 / Self-test”旁新增 **“修复通道 / Repair channel”** 按钮，带破坏性操作确认、成功/失败状态与插件列表刷新；两套 JS 与两套 HTML 均已接线。
- 归档《Windows真机复测报告-v1.2.1-rc.5.13.md》；报告索引 41 份。

### 变更
- rc.5.13 复测确认 N79 首问缓解（全新 `data/` 第一问 `ok`，连续 5 问全 `ok`）与“每批 ≤50”建议（247 文件 / 1,434 块 / 21.91 MB，零崩溃）。N72 仍开放，但已收窄到插件开关；`plugin.recover` 是恢复辅助，不是根因修复。

### 验证
- Linux：**273 项、272 通过、1 ignored**；`plugin_lifecycle` 用真实 mock 插件验证“回收后重新启动”。`cargo fmt --check`、Clippy `-D warnings`、`scripts/ci.sh`、`scripts/version-check.sh` 通过。
- Windows 交叉编译、Wine 冒烟与最终包哈希见 `docs/验证报告.zh-CN.md`。

### 备注
- `plugin.recover` 会终止所有插件进程（含 provider/storage），正在生成的回答可能中断；日常问答不会自动调用。
- N72 仍开放。旧 `data/`、同一内核、两轮 Windows soak 仍是唯一关闭判据。

## [1.2.1-rc.5.13] - 2026-12-01

### 新增
- WebUI Markdown 表格：`app.js` 与 `app.en.js` 均解析 GFM 管道表格，支持 `:---` / `---:` / `:---:` 对齐，输出 `<table>`，单元格支持行内格式、转义管道、代码跨度与缺列补空，并带横向滚动容器。非法分隔行回落为段落，围栏代码块不受影响。`style.css` 增加表格、表头、边框与斑马行样式。
- WebUI 的 `kb` 面板新增提示：数百文件的大规模建库可能因长时 embedding 负载让 `kb` 退出，建议每批不超过 50 个文件；已入库内容在重启后保留。
- `/kb-*` 命令失败时错误现在显示在结果区。`plugin crashed`、退出码 5、`ERROR_ACCESS_DENIED`、spawn 通道/未就绪错误，以及空 `/kb-stats` 都会追加“重启内核后继续”的明确提示；多文件队列在最终摘要中报告疑似闪退。
- 归档《Windows真机复测报告-v1.2.1-rc.5.12-知识库规模负载.md》；报告索引 40 份。

### 变更
- 记录 rc.5.12 的规模结论：201 文件 / 724 块 / 11.05 MB 索引，检索 170–177 ms，问答耗时由主模型生成主导。N80（长时建库约 5.1 MB 时 `kb` 崩溃）仍是与 N72 相同的风险面。

### 验证
- Linux：**270 项、269 通过、1 ignored**；`cargo fmt --check`、Clippy `-D warnings`、`scripts/ci.sh`、`scripts/version-check.sh` 与 `check-en-web.py` 通过。release bench 三次八项门禁全过，热启动 P50 1.384 / 1.352 / 1.353 ms。Windows/Wine 数字与最终包哈希见 `docs/验证报告.zh-CN.md` 与 Release 资产。

### 备注
- N72 仍开放。旧 `data/`、同一内核、两轮 Windows soak 仍是唯一关闭判据。N80 只做记录与提示；rc.5.13 不宣称根因修复，也不会自动重启插件。

## [1.2.1-rc.5.12] - 2026-12-01

### 修复
- N78：`PluginHost::unregister` 不再删除 `start_failures[name]`。`plugin.enable` 启动失败会回滚 `enabled=false` 并调用 `unregister`；旧实现把刚记录的失败一起删掉，导致 `plugin.list.start_failures` 永远为空。现在只有成功启动才会清除条目。回归测试：`unregister_preserves_last_start_failure`。
- spawn 失败文案改为 `请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试`，WebUI 用户能看到可执行动作，而不只是 `serve` 这个开发术语。

### 新增
- N79 首启缓解：`Kernel::new` 记录 `first_run_builtins`；大于 0 时，`serve` 在监听前预热配置中的 provider 与 storage 插件，第一次 spawn 使用 6 次窗口、退避 1/2/3/5/8 秒，不再立刻触发 rc.5.11 的 60 秒快速熔断。正常启动仍保持惰性启动与 4 次策略。该修复针对全新安装第一问失败，不修复建库后更晚发生的通道失效（N72）。
- WebUI `kb` 上传面板提示：建库或追加资料后，如提示 `spawn 通道不可用`，关闭并重新打开 FeatherAgent 即可恢复，知识库和历史不会丢失。
- 归档 `Windows真机复测报告-v1.2.1-rc.5.11.md`；报告索引 39 份。

### 变更
- 记录 N77 延迟代价：单题平均 41.4s → 89.5s，上下文 2,615 → 3,587 tokens。检索优先策略不变，rc.5.12 不增加检索缓存。

### 版本号
- `rc.5.9` 之后本应按十六进制风格进入 `rc.5.A` 至 `rc.5.F`，但发布时因版本命名疏忽直接使用了 `rc.5.10H` 与 `rc.5.11`，跳过了这六个版本号。它们从未发布，也不代表有六个缺失构建。rc.5.12 继续数字序列；本说明与 GitHub Release 都会记录。

### 验证
- Linux/Windows/Wine 最终数字待补，见 `docs/验证报告.zh-CN.md`。

### 备注
- N72 仍开放。旧 `data/`、同一内核、两轮 Windows soak 仍是唯一关闭判据。N79 是首启缓解，不是根因修复。

## [1.2.1-rc.5.11] - 2026-12-01

### 变更
- 模型上下文窗口默认值从 8,192 提升到 **16,384 tokens**，覆盖 `Config`、`ModelProfile`、TUI/WebUI 回退、mock provider 探测与 kernel bench 配置。512–131,072 校验范围不变；`data/config.json` 的显式值仍然优先。
- `kb.search` 改为检索优先（N77）：系统提示与工具描述要求，涉及项目资料、内部文档、设备、配置、流程、报告或“知识库”的问题必须先检索；命中不足才回退模型知识，并说明未命中。

### 新增
- N76 缓解：`spawn_probe` 显示 `no_window(/D)`、`no_window(/C)`、`detached(/D)` 全部失败时，宿主在 60 秒内对新插件启动直接快速失败，返回 `spawn 通道不可用 … 请重启内核（serve）后重试`，不再重复 4 次退避（每题约 68 秒）。任一 spawn 成功或 `plugin.selftest` 成功会清除熔断。
- `plugin.list` 新增顶层 `start_failures` 映射，不依赖 `live[]`；插件被停用或移除后，最近一次启动失败仍可见。
- WebUI `kb` 面板支持多文件（`<input type="file" multiple>`），按队列逐个执行 `file.attach` → `kb-add` → 下一个文件，显示 `队列 i/N` 与最终成功/失败计数。单文件超过 8 MiB 只拒绝该文件；队列运行期间重复触发会被忽略，按钮在 `finally` 中恢复。
- 归档 `Windows真机复测报告-v1.2.1-rc.5.10H.md`；报告索引变为 38。

### 验证
- Linux 全量：**265 项、264 通过、1 ignored**（`local_web_search_tool_via_kernel`，需要公网）。Clippy `-D warnings` 与 `scripts/ci.sh` 通过。
- 真实 headless Chromium 对本地内核做端到端：在 WebUI `kb` 面板一次选择两个文件，得到 `队列完成：成功 2，失败 0`；索引按选择顺序写入 2 个文件 / 2 个块，无控制台错误。

### 说明
- N75 已在真机确认（`options.num_ctx:22784`）；rc.5.11 不再改动。
- N72 仍开放。快速失败只降低日常代价；旧 data 同内核两轮 Windows soak 仍是唯一关闭判据。

## [1.2.1-rc.5.10H] - 2026-12-01

### 修复
- N75：`run_model` 与 `review_model` 现在把 `context_window` 放进 provider 参数，原生 Ollama 分支映射为 `options.num_ctx`（512–131072）。rc.5.9 报告显示 `context_window=22,784`，Ollama 却用默认 `~4,096`，`kb.search` 结果随后以 `HTTP 400: prompt is longer than the context length` 结束对话。集成测试 `ollama_native_chat_without_key_still_sends_body` 断言 `"num_ctx":4096`。OpenAI 兼容分支不变。

### 新增
- N72 诊断/降级：`plugin.selftest` 返回 `spawn_probe`；`start_failure` 带 `spawn_probe` 与 `job` 快照；宿主在第一次 exit 5 后立即探测，并可能在重试前把插件创建标志切到 `DETACHED_PROCESS` 或 `CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB`。探测使用 `%SystemRoot%\System32\cmd.exe`，并区分 `/D` 与 `/C`。
- 发布打包：`scripts/package-windows.sh` 与 `scripts/package.sh` 只复制运行/测试文档白名单（Windows 测试说明、验证报告、排查手册、当前版本变更说明）加简短 `docs/README.md`；历史说明、架构、审计与模型报告留在仓库。
- 归档 `Windows真机复测报告-v1.2.1-rc.5.9.md`、`windows-handoff-rc.5.9.csv` 与 `kb-context-rc.5.9.csv`；用修订版上传替换知识库报告归档，并加归档勘误。报告索引现为 37。

### 说明
- N72 仍开放。内核跑 `cmd /C exit 0` 返回 5，同一命令从普通 Python 进程返回 0；这排除了插件二进制和普通 `CreateProcess` 失败。旧 data 同内核两轮 Windows soak 仍是判据；新降级不是关闭声明。

## [1.2.1-rc.5.9] - 2026-12-01

### 修复
- `kb.search` 以 `plugin_settings.kb.top_k` 为权威值：模型工具 schema 不再暴露 `top_k`，内核转发前剥离模型传入的 `top_k`；直接 RPC/TUI 调试仍可显式传值。回归：设置 2、模型请求 3，结果必须 `top_k:2`。
- 退出码 5（`ERROR_ACCESS_DENIED`）的 spawn 重试改为 1 s / 2 s / 3 s（原 200 / 400 / 600 ms），覆盖加载器/安全软件的瞬时扫描窗口。
- `JobStatus.summary()` 不再把 `total_terminated_processes=0` 说成“可能存在句柄泄漏”；rc.5.8 样本 `active=8`、`total=147`、`terminated=0` 不可能对应 147 个存活进程，该字段按不可用处理，以活动进程数为准。

### 新增
- 最终可重试启动失败后执行 spawn 通道探测：`%COMSPEC% /C exit 0`（`CREATE_NO_WINDOW`）；`start_error` 与 serve 日志记录 `spawn 探测: ok（CreateProcess 可用）` 或具体错误，用于区分“系统/Job/安全软件封死子进程”与“插件加载器在 Rust `main` 前退出”。
- 归档 rc.5.8 Windows 复测、rc.5.4～rc.5.8 版本二分、2026-12-01 知识库测试及三份 CSV 摘要；报告索引 33 → 36。
- rc.5.9 中英变更说明；README、Windows 测试说明与验证报告同步。

### 说明
- N72 仍开放。版本二分表明它是间歇性的，不是旧 data 的确定性失败；干净 data 通过只是对照。旧 data 同内核两轮 soak 仍是判据。知识库三次插件崩溃都发生在重负载之后，rc.5.9 另加“重负载”诊断序列。

## [1.2.1-rc.5.8] - 2026-12-01

### 修复
- data 状态防御（定向修复，不宣称 N72 已关闭）：`scan_builtin` 现在把每个内置注册表条目的规范化 `program` 路径与 BLAKE3 哈希同当前 `plugins/<name>/plugin.json` 比较；路径失效、不是文件或可执行文件已变化时重新登记，并保留用户原来的 `enabled`。启动打印 `[init] 修复内置插件 <name> 的旧注册表路径（enabled=...）`。
- `PluginHost` 新增宿主级 `spawn_gate`，包住 `spawn_spec` 与 `plugin.selftest` 的“创建 + 握手”段；不同插件不再并发 `CreateProcess`。重试/退避留在闸门外。
- `apply_workspace` 拒绝“存在但不是目录”或“无法创建”的 `workspace_root`，打印警告并回退安装根默认工作区，不再把不可用路径传给 `FEATHER_WORKSPACE`。

### 新增
- 单测 `scan_builtin_repairs_stale_program_and_preserves_enabled`。
- 归档《Windows真机复测报告-v1.2.1-rc.5.7.md》《本地模型工具能力复测-ov1.2.1-IV-新增模型.md》与 `windows-handoff-rc.5.7.csv`、`tool-small-ov1.2.1-IV-new-models.csv`；报告索引现为 33 份。
- rc.5.8 中英变更说明；README、Windows 测试说明与验证报告同步。

### 说明
- N72 仍开放。rc.5.7 报告的干净 data 通过只是对照；只有**旧 data** 同内核两轮 Windows soak 才能关闭。

## [1.2.1-rc.5.7] - 2026-11-30

### 修复
- N73（定向修复）：所有“进程已创建”后的 spawn 失败路径现在显式 `take()` 出 `Child`，`kill()`/`wait()` 后立即关闭 OS 句柄，不再等 `Arc` 析构。覆盖 `initialize` 握手失败、manifest 解析失败、`check_api` 失败、`terminate()` 与 `Drop`。`PluginProc.child` 改为 `Mutex<Option<Child>>` 并带 `child_closed`；waiter 在 `stop_requested` 或 child 缺失时退出，`mark_crashed()` 忽略主动关闭。
- N72 诊断：新增 `PluginProc::poll_exit()` 非阻塞 `try_wait()`；`sweep_exited()` 在筛选 `Crashed`/`Stopped` 前对所有缓存进程调用一次，`ensure_started_locked()` 在返回缓存 `Ready` 进程前也调用。已退出的旧进程会 restart，而不是交给下一次调用。
- `JobStatus` 新增 `pid`（Windows `GetCurrentProcessId()`），因此 `doctor --job` 能直接看出它是 doctor 自己的 Job，不是 serve 内核的。摘要新增累计/终止计数，并在 `total>0` 且 `terminated==0` 时给出句柄泄漏警告。

### 新增
- `PluginSpawnError` / `PluginStartFailure` 新增 `child_closed`；为 true 时 `start_error` 追加 `Child 句柄已关闭`。
- `PluginHost.closed_attempts` 由 `plugin.selftest` 的成功、失败、无可用探针三个分支返回；自检自己的失败探针也计数。
- `FEATHER_TRACE_SPAWN=1` 让 `feather-plugin` 在任何 RPC 之前打印 `[feather-plugin] spawn-trace pid=<pid> role=<role>`（N74）。
- 回归测试 `close_child_releases_handle_and_is_idempotent` 与 `handshake_failure_closes_child_and_reports_it`。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.6.md》与 `data/windows-handoff-rc.5.6.csv`；报告索引现为 31 份。
- 新增 rc.5.7 中英变更说明；README、Windows 测试说明、验证报告、Wire Format、排查手册与 WebUI 诊断同步。

## [1.2.1-rc.5.6] - 2026-11-30

### 修复
- N72（定向修复，不宣称关闭）：rc.5.5 复测把失败变成确定性——第 1 轮通过，同一内核第 2 轮在未新增 kill 前就失败，连从未启动过的插件也失败。日志是 `初始化失败: plugin crashed` 而不是 `io` 错误，所以是“创建后立即退出”，不是已证实的 `CreateProcess` 失败。Windows Job 的活动进程计数只有在进程终止**且所有句柄关闭**后才递减；宿主此前一直保留每个崩溃/停止插件的 `PluginProc` 及其 `Child` 句柄。`PluginHost::sweep_exited()` 现在在 `spawn_spec` 开始、每次失败后与 `plugin.list` 轮询时回收这些条目，并保留 `last_exit`/`start_error`。这是针对报告 Job Object 假设的定向修复；真实两轮 soak 仍是验收判据。
- 可重试的永久启动失败现在以 `连续 N 次无法启动插件进程，请重启内核（serve）后重试` 结束，不再只返回裸 `plugin crashed`。

### 新增
- Windows `JobStatus` 诊断（`in_job`、活动进程/上限、内存上限、breakaway 标志）；内核在 Job 中时由 `serve` 打印，`featheragent doctor --job` 暴露，`plugin.selftest` 随探针返回。
- `plugin.selftest` RPC 与 WebUI“自检”按钮：启动临时探针插件、完成 `initialize`、立即终止，并返回耗时、失败时的退出码/stderr、Job 状态与 live 数量。
- 初始化失败现在捕获退出码与 stderr（`PluginSpawnError`、`PluginStartFailure.exit/stderr`）；`plugin.list.live[]` 增加 `start_failure`。
- 回归测试 `exited_plugins_are_reaped_before_relaunch` 与 `selftest_reports_spawn_and_reaps_probe`。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.5.md》与 `data/windows-handoff-rc.5.5.csv`；报告索引现为 30 份。
- 新增 rc.5.6 中英变更说明；README、Windows 测试说明、验证报告、Wire Format 与排查手册同步。

## [1.2.1-rc.5.5] - 2026-11-30

### 修复
- N72：rc.5.4 真机复测确认 N68～N71，但脏内核下第二次外部杀进程后 `provider-ollama` 连续 3 次启动失败并停在 `stopped`。`PluginHost` 现在按插件名给 `ensure_started`、`restart`、`unregister` 加生命周期锁，临界区覆盖“检查 → 终止 → spawn → 插入”。8 线程回归在 rc.5.4 上复现 8 个并发进程，修复后只记录 1 次启动；已停止插件被 8 个线程并发重建时也只启动 1 个替代进程。
- `PluginProc::terminate` 现在同步记录退出状态；`restart`/`unregister` 把旧进程退出记录复制到宿主级历史，因此 `last_exit` 能跨自动重启保留。
- `spawn_spec` 最多尝试 4 次，退避 200/400/600 ms（退避合计 1.2 秒），覆盖 Windows Defender 扫描与 `taskkill` 后句柄释放窗口；真正不存在的可执行文件仍不重试。

### 新增
- `PluginStartFailure { at_ms, attempts, error }`；`plugin.list.live[]` 以 `start_error` 暴露，进程不存在时也能看到最近一次启动失败。
- WebUI 插件列表/详情显示 `start_error` 与 `last_exit`；启动失败显示“启动失败（N 次）”而不是“按需启动”。中英文 bundle 同步。
- 回归测试 `concurrent_ensure_started_spawns_one_process` 与 `failed_start_records_attempts_and_error`。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.4.md》与 `data/windows-handoff-rc.5.4.csv`；报告索引现为 29 份。
- 新增 rc.5.5 中英变更说明；README、Windows 测试说明、验证报告、Wire Format 与排查手册同步。

## [1.2.1-rc.5.4] - 2026-11-30

### 修复
- N68/N69：rc.5.3 Windows 真机复测连续 3 轮 `disable→enable` 都报 `plugin crashed`，且 `tool.*` 停在 `stopped`；报告判断两者同源，失败点在插件 **spawn**，不是重试策略。`PluginProc` 现在先关 stdin 让插件读 EOF 自行退出，宽限 300 ms 后才 kill，Windows 与 Unix 共用该流程；`spawn_spec` 会 canonicalize 可执行路径，对 `Crashed`/`Timeout`/`NotReady`/非“文件不存在”类 `Io` 最多重试 3 次（100/200 ms 退避），Windows 子进程加 `CREATE_NO_WINDOW`；`restart`/`unregister` 在进程 map 锁外终止。以上是生命周期加固，不是已确证的 Windows 根因；真实 Windows 复测仍是判据。
- N70：插件进程静默消失时内核没有日志。现在每 100 ms `try_wait` 的 waiter 会记录 `PluginExit { at_ms, code, success }`，打印 `[plugin] <name> 意外退出: <status>; stderr 尾部: ...`，置 `Crashed` 并清空 pending 调用；`plugin.list.live[]` 新增 `last_exit`。
- N71：导出 JSON 顶层新增 `app_version`；导出只写 `embedding.normalized: true`；导入兼容旧 `normalization`，统一转成 `normalized: bool`（缺失默认 `true`）。

### 测试
- 通过 `last_exit` 增加 waiter/退出诊断测试；扩展 KB 导出/导入单测，覆盖扁平 `app_version`、`normalized: true`、无 `normalization`，以及旧索引 `normalization: null` 的导入。
- Linux 全量：251 项 / 250 通过 / 1 ignored；`plugin_disable_enable_restarts_kb_for_commands` 与 `tool_plugin_crash_is_restarted_once` 通过。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.3.md》与 `data/windows-handoff-rc.5.3.csv`；报告索引现为 28 份。
- 新增 rc.5.4 中英变更说明；README、Windows 测试说明、验证报告、Wire Format 与排查手册同步。

## [1.2.1-rc.5.3] - 2026-11-30

### 修复
- N69：脏内核下工具插件崩溃后，通用 `tool.*` 调用可能一直收到 `plugin crashed`，直到重启内核。现在除 `PluginError::Crashed` 外，`rpc -32000 / plugin crashed`、`not ready`、`未就绪` 也触发一次进程重启并重试同一工具调用；业务 RPC 错误仍直接回注，不重启、不计熔断。

### 新增
- `kb` 插件 `/kb-export [工作区内路径]`：默认写当前工作区 `kb-export.json`，单文件 JSON 包含 `format`、`format_version`、导出时间、应用版本、embedding provider/model/dim/归一化与相似度口径、分块参数、非敏感检索设置，以及完整 `index`（文件清单 + 文本块 + 向量）。
- `kb` 插件 `/kb-import [工作区内路径]`：默认读 `kb-export.json`；导入前自动把当前索引备份为 `data/knowledge-base/index.json.bak-<UTC 时间>`，校验路径、维度、零向量与全库块数后原子替换。
- 旧格式兼容：除新版 `{format, index}` 封装外，也接受 rc.5～rc.5.2 的裸 `index.json`，以及 `knowledge_base`/`kb`/`data` 包装、`documents`、`path`/`content`/`embedding`/`vec` 等字段别名；导入的向量统一归一化，缺少文件清单时按分块路径重建。只支持 JSON 数组向量，不支持 base64/zip；导入上限 512 MiB、20,000 块。
- `kb-export` / `kb-import` 不调用 embedding，也不走空模型预检；当前模型与备份模型不同时仍允许恢复，并在输出中提示。
- WebUI 插件命令面板把 `/kb-export` 作为无参按钮；`/kb-import` 留空即读取默认 `kb-export.json`。

### 测试
- 新增 `tool_plugin_crash_is_restarted_once`（debug 夹具让 `tool.fs.list` 首次退出，重启后同一调用成功）与 `plugin_crash_like_covers_rpc_wrapped_crash`。
- 新增 KB 单测覆盖新格式往返、旧版裸索引、向量归一化、api_key 不落盘与导出路径越界；集成测试覆盖无参导出/导入、自动备份与空模型下仍可操作。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.2.md》与 `data/windows-handoff-rc.5.2.csv`；报告索引现为 27 份。
- 新增 rc.5.3 中英变更说明；README、Windows 测试说明、验证报告、Wire Format 与排查手册同步。

## [1.2.1-rc.5.2] - 2026-11-30

### 修复
- N68：`plugin.enable {enabled:true}` 过去只翻注册表开关就返回 `enabled:true`，没有启动进程，也没有完成 `initialize` 握手。Windows 上连续 3 轮关闭→启用后，`kb-stats` 3/3 报 `plugin crashed`。现在启用会解析运行 spec 并调用 `PluginHost::ensure_started`；启动/握手失败会回滚注册表并返回 `ERR_INTERNAL`，不再谎报成功。该序列在 Linux 未复现，因此本版给出的是生命周期保证，不是已确证的 Windows 根因结论。
- `PluginHost::get()` 改为委托 `ensure_started`，让按需读取与启用路径共用“重启/启动/握手”逻辑。

### 新增
- `tests/integration.rs::plugin_disable_enable_restarts_kb_for_commands`：3 轮关闭→启用，每轮断言 `live=ready` 并执行 `kb-stats`。

### 文档
- 归档《Windows真机复测报告-v1.2.1-rc.5.1.md》与 `data/windows-handoff-rc.5.1.csv`；报告索引现为 26 份。
- rc.5.2 变更说明、Windows 测试说明、验证报告与 Wire Format 同步。

## [1.2.1-rc.5.1] - 2026-11-30

### 修复
- N61：崩溃/停止的插件进程不再被复用，`PluginHost::get()` 自动重启。`kb.search` 遇 `Crashed`/`Io` 重启并重试一次，超时重启并返回带冷加载提示的业务错误。provider 启动错误统一带“崩溃”，使既有 `crash_retried` 分支能命中 `plugin crashed`；provider 流启动失败也会重启一次。
- N62：`plugin.command` 与 `kb.search` 在进入插件前预检 embedding 设置；空模型返回“知识库未选择向量模型；请在插件设置里选择 embedding 模型”，不再报“plugin crashed”。
- N63：`kb` 新增 `timeout_secs`（默认 120，范围 5–600）；embedding 使用独立 HTTP 超时，超时提示说明冷加载。
- N64：`plugin.command.args` 必须是字符串；数组/对象明确拒绝。
- N66：`plugin.enable {enabled:false}` 现在会真正停用插件。
- N67：新增 chat 夹具与回归测试，证明 `tool.fs.list` 路径不存在会发 `tool.error`。

### 新增
- `plugin.settings` 对缺失或 `null` 字段回传声明默认值；TUI 同样回落，打开插件页直接保存不再写入空白。
- WebUI 插件页命令面板：选择本地文件经 `file.attach`（当前会话）上传并调用 `kb-add`，另提供 `/kb-list`、`/kb-search`、`/kb-remove`、`/kb-stats`。
- `file.attach` 支持可选 `session`；上传落到当前项目工作区并返回 `rel`/`workspace`。

### 文档
- 归档《本地模型工具能力复测-rc.4.11.md》与 `data/tool-small-rc.4.11.csv`；索引现为 25 份。
- rc.5.1 变更说明、Windows 测试说明、验证报告与 Wire Format 同步。

## [1.2.1-rc.5] - 2026-11-29

### 新增
- 插件清单可用 `manifest.tui_commands`（`name`、`usage`、`description`）声明额外 TUI 命令；声明经清洗、去重后随注册表持久化。
- 内核新增 `plugin.commands`（仅已启用插件）与 `plugin.command`；后者找到唯一声明者、按需拉起进程，并把 `{command,args,workspace,data,install_root,settings}` 转给插件方法 `tui.command`。
- 内置 `kb` 插件（默认停用）：本地向量知识库，自有 JSON 索引位于 `data/knowledge-base/index.json`；必须选择专用 embedding 模型，索引固定模型与维度；只收工作区内 UTF-8 文本，按字符分块并做余弦检索。
- TUI 命令 `/kb-add`、`/kb-remove`、`/kb-list`、`/kb-search`、`/kb-stats`；`/help` 追加所有已启用插件的命令用法与说明，未命中的斜杠命令转交内核。
- 模型工具 `kb.search`，仅在 `kb` 启用时出现。

### 变更
- TUI 插件页的模型下拉会把表单里的 provider/Base URL/Key 一并传给 `provider.models`，独立向量端点也能列出自己的模型，而不是只列全局聊天模型。
- 插件总数变为 12 个。

### 文档
- `docs/v1.2.1-rc.5-Changes.md`、`docs/v1.2.1-rc.5-变更说明.zh-CN.md`、中英 Wire Format 与 README/插件清单。

## [1.2.1-rc.4.11] - 2026-11-29

### 修复
- N59：越界读被拒后，本回合已因工具格式重试过的回合，仍可能因第三次换措辞失败（例如答复截断）而以零正文 `failed` 收场。受阻兜底现在在 `format_retries > 0` 时同样触发，带受阻工具的回合总会给出文字说明并以 `ok` 结束。没有受阻工具的纯畸形调用仍按设计判 `failed`。

### 新增
- provider-mock 夹具 `N58_MIXED_ERR`（越界读、两次畸形调用、再以 `finish=length` 失败）；集成测试 `blocked_turn_survives_wording_change_after_format_retries`。
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.11.md` 与 `data/windows-handoff-rc.4.11.csv`；报告索引现为 24 份。
- `docs/Troubleshooting.md` 与 `docs/排查手册.zh-CN.md`，含 N60。

### 文档
- rc.4.11 真机交接：两个夹具全过，8/8 取样 `ok`，4 次 `tool.error` 全部恢复；一次 Ollama 卡死记为 N60。rc.4.10H 遗留的 1/82 未定性样本未复现。
- Linux 全量 233 项、232 通过、1 ignored；release bench 8/8，内核 2,587,600 B。Wine 6/8，N58 与 N59 两个夹具端到端通过。

## [1.2.1-rc.4.10H] - 2026-11-29

### 修复
- N58：越界读被拒后模型连续两次吐出畸形工具调用，回合以 `finish=tool_calls`、零正文、`failed` 收场——受阻兜底只匹配“没有工具调用”的回复。现在处理 `空响应` 的 `Err` 分支在存在受阻工具时也接管工具格式错误：写出 `无法完成这次访问：…`，记 `model.retry(reason="blocked_fallback", error=…)`，以 `ok` 收尾。没有受阻工具的纯畸形调用仍判 `failed`。

### 新增
- provider-mock 夹具 `N58_BAD_FORMAT`；集成测试 `malformed_tool_calls_after_denied_read_end_with_fallback`。
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.F.md` 与 `data/windows-handoff-rc.4.F.csv`；报告索引现为 22 份。

### 文档
- rc.4.F 复测：新口径 N55 4/5（598/174/352/442 字，第 1 次即 N58）、N57 零越界文件、N54/N53/N51/N48/N50/N42 全过（N42 5/5）。
- Linux 全量 232 项、231 通过、1 ignored；release bench 8/8，内核 2,587,600 B。Wine 6/8；N58 场景端到端打印兜底。

## [1.2.1-rc.4.F] - 2026-11-29

### 变更
- N57b：交接清单不再要求每次受阻都出现 `blocked_fallback`。内核只在“本回合有被拒/失败的工具调用、且最终既无正文也无工具调用”时才发；模型自己用文字解释时不会出现。中英 Windows 指南改为以「非空答复 + `status:"ok"`」通过 N55，并把兜底标为条件性事件；Wire Format 明确“缺失不代表失败”。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.E.md` 与 `data/windows-handoff-rc.4.E.csv`；报告索引现为 21 份。

### 文档
- rc.4.E 复测：不加 `tool.shell` 的三次越界提示全部给出文字（456/148/326 字，`finish:"stop"`、`status:"ok"`）；写 `../../escaped/pwned.txt` 被拒，工作区外零文件；N54/N53/N51/N48/N50/N42 全过（N42 5/5）。
- Linux 全量 231 项、230 通过、1 ignored；release bench 8/8，内核 2,587,600 B。Wine 7/8（仅冷启动红），N55 兜底场景端到端通过。

## [1.2.1-rc.4.E] - 2026-11-29

### 修复
- N55：所有工具路线都被挡住（路径越界 + `tool.shell` 被拒）时，回合可能空答复——`chat.finished(status:"ok")` 配 `finish:"empty"`，或 `空响应` 重试耗尽后 `failed`。内核现在回注 `[工具受阻]` 提示、禁止换工具绕同一访问，最终仍无正文时由内核写出 `无法完成这次访问：…`，记 `model.retry(reason="blocked_fallback")` 并以 `ok` 收尾。`permission_denied` 的 hint 改为让模型直接说明原因。
- N57：父目录不存在的 `..` 穿越能让 `tool.fs.write` 在工作区外建目录和文件——旧回退保留 `base/../..`，而 `Path::starts_with` 按组件比较会放行。`safe_path` 现在先做词法归一化，再复核 canonical 目标与最近已存在祖先，并拒绝符号链接父目录。读写均返回 `路径越界：不允许访问项目工作区外的路径`。

### 变更
- N56：两份 Wire Format 文档明确 `tool.result` 只代表“执行完成”（成功或 `denied:true`），业务失败是 `tool.error`、技术失败是 `tool.failed`；只渲染 `tool.result` 的消费方会静默漏掉这些失败。

### 新增
- provider-mock 夹具 `N55_DENY_ALL` 与 `N55_EMPTY_ERR`；集成测试 `dual_denial_does_not_end_with_empty_answer`；兜底文案与穿越写入守卫的单测。
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.D.md` 与 `data/windows-handoff-rc.4.D.csv`；报告索引现为 20 份。

### 文档
- rc.4.D 复测：N54 两个分支通过，N53 标签可由 `reliability=medium` 解释，N51/N48/N50/N42 5/5，small-b 20.0/22 对 20.0/22；新增 N55 与 N56。
- Linux 全量 231 项、230 通过、1 ignored；release bench 8/8，内核 2,587,600 B。Wine 6/8（启动与冷启动红），N55 场景端到端通过。

## [1.2.1-rc.4.D] - 2026-11-29

### 修复
- N54：`tool.fs.read` / `tool.fs.list` / `tool.fs.write` 的报错改为 `workspace/<项目相对路径>`，不再包含宿主机绝对路径。缺失读报 `workspace/default/t5-missing.txt 不存在`；路径越界使用固定文案，不回显 canonical 宿主目标。

### 变更
- N53：中英 Windows 指南改为明确决策表：`fail` = 门禁 false；`pass` = 门禁 true + reliability high + 原始 true；`advisory` = 门禁 true 但不是 pass。`write_gate_status` 与启动门禁使用同一可信规则，medium/low 主机即使 `write_gate_raw:true` 也标 `advisory`；`gates`、阈值与原始读数不变。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.C.md` 与 `data/windows-handoff-rc.4.C.csv`；报告索引现为 19 份。

### 文档
- rc.4.C 快速核验：版本号/serve ready、N53、N51/N48/N50、N42 5/5 与 S4 8/8 全过；唯一新增为 N54。
- Linux 全量 224 项、223 通过、1 ignored；release bench 8/8。

## [1.2.1-rc.4.C] - 2026-11-29

### 变更
- N53：`diagnostics.boot_gate_status` / `write_gate_status` 明确为三态建议标签（`pass` / `advisory` / `fail`）：`pass` 表示可信且原始读数在阈值内，`fail` 表示可信但原始读数超出余量，`advisory` 表示读数不可信（启动门禁）或 Windows 写入边缘余量，不作硬失败。`*_gate_raw` 保留原始结果，`gates` 仍只含布尔。未改阈值、计算或 wire。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.B.md` 与 `data/windows-handoff-rc.4.B.csv`；报告索引现为 18 份。

### 文档
- rc.4.B 真机复测：N51/N48/N50 与 S4 8/8 全过；N42 5/5 干净；small-a 18.0/20 对 10.0/20，120s 对 346s；N52 降为 1 个反问且仅观察。
- Linux 全量 223 项、222 通过、1 ignored；`scripts/ci.sh` 通过。
- 新增 rc.4.C 中英变更说明；README、Windows 指南、验证报告与 Wire Format 适用版本改为 rc.4.C。

## [1.2.1-rc.4.B] - 2026-11-29

### 修复
- N51：`tool.fs.list` 在既有根相对 `path` 之外新增 `root:"workspace"`（`.` 是根，`sub` 是子目录），模型可据此拼出 `workspace/sub`，不暴露宿主机安装路径。路径解析与权限不变，字段为结果增量。默认工具描述已写清 `root`/`path` 契约。测试：`tool_fs_list_returns_directory_entries` 与 `tool_fs_list_is_discoverable_and_lists_directory` 断言 root 标签。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.A.md` 与 `data/windows-handoff-rc.4.A.csv`；报告索引现为 17 份。

### 变更
- N52：9B 在正确报告文件不存在后追加反问，仅作观察，不新增风格门禁。

### 文档
- Linux 全量 223 项、222 通过、1 ignored（89 lib、35 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、43 integration，其中 42 通过、1 ignored）；`scripts/ci.sh` 通过。
- 新增 rc.4.B 中英变更说明；README、Windows 指南、验证报告与 Wire Format 适用版本改为 rc.4.B。
- rc.4.A 真机报告确认 N47/N48/N50；N52 记为观察项。

## [1.2.1-rc.4.A] - 2026-11-28

### 修复
- N47：`tool.fs.list` 此前根本没有注册。已补进 `default_tools()`、`tool` 插件 capability/实现与 `Safe` 治理注册；它只列项目工作区内一层目录，返回 `name` / `kind` / `bytes`，最多 200 项，拒绝越界。描述明确写“列出目录 / ls / 不要用 tool.shell”。测试：`tool_fs_list_returns_directory_entries`、`default_tools_advertise_fs_list_for_directory_queries`、`tool_fs_list_is_discoverable_and_lists_directory`。
- N48：空名工具调用在进入执行前拦截，绝不再发 `tool.call(name="")`。累计前两次空名发 `model.retry(reason=empty_tool_name)` 并把纠正作为 system 消息回注；第 3 次直接终止本轮并让 `chat.finished(status=failed)`，不再空转到超时。测试：`empty_tool_name_is_rejected_corrected_and_circuit_broken`；上下文测试 `model_retry_correction_enters_context_only_when_message_present`。

### 新增
- 只读工具 `tool.fs.list`，含 schema、插件 manifest capability、实现与系统提示。
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.9.md`、`data/tool-small-rc.4.9.csv` 与 `data/review-and-xml-rc.4.9-targeted.csv`；报告索引改为 16 份。

### 变更
- N49：不做模型能力探测。`deepseek-r1` 等模型不支持 tools 时，原始错误照常回传，由用户选择模型。
- N50：系统提示要求涉及文件内容、是否存在或目录内容时先调用文件工具确认。只做提示词，不设硬门禁。

### 文档
- Linux 全量 223 项、222 通过、1 ignored（89 lib、35 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、43 integration，其中 42 通过、1 ignored）。
- 新增 rc.4.A 中英变更说明；README、Windows 指南、验证报告与 Wire Format 适用版本改为 rc.4.A。
- Windows x64 包体积、SHA-256 与 Wine 冒烟结果写入验证报告和 Release notes；Wine 不是 Windows 基线。

## [1.2.1-rc.4.9] - 2026-11-27

### 修复
- N43：judge 的空 evidence 不再并入“evidence 过短”。`parse_verdict` 先判空串并返回“该票无效”；引擎只在空 evidence 时把该票预算从 2 次提高到 3 次，回注明确“不是判据不合格”。测试：`verdict_empty_evidence_is_invalid_vote_not_short_evidence`、`review_gate_empty_evidence_retries_and_approves`。
- N44：正文已生成、仅尾部伪 XML 标记畸形时，provider 保留正文并发 `review.warn`，不再发 `error` 让整轮 failed。`done` 带完整 `text` 和可选 `warn`；`strip_malformed_tool_markup` 只截尾，不动正常正文。测试：`malformed_xml_tail_is_stripped_after_content_is_kept`、`provider_malformed_xml_tail_keeps_answer_and_warns`。
- N45：数学/推导提示加入“已有推导且有把握就直接守住；要验证就调用工具并等结果；不能在无工具结果时凭想象否定已有推导”。测试：`system_prompt_separates_content_output_from_file_creation`。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.8.md` 与 `data/math-papers-rc.4.8-targeted.csv`；报告索引改为 15 份。

### 变更
- `review.warn` payload 增量增加 `source` / `kind` / `model` / `retry`；`parse_verdict` 错误文案区分“evidence 为空”和“过短”。
- N46 只做提示词收敛，不新增硬长度门禁。

### 文档
- Linux 全量 217 项、216 通过、1 ignored（87 lib、34 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、41 integration，其中 40 通过、1 ignored）；`scripts/ci.sh` 通过。
- Linux release bench：内核 2,581,680 B；热启动 P50 1.383/1.366/1.384 ms；冷启动 P50 6.497/6.355/7.418 ms；8 项布尔门禁全绿；reliability 三次均为 high。
- Windows x64：10 个 exe，内核 2,320,896 B，仅系统 DLL。Wine 冒烟通过 `version`/`doctor`/三次 bench/serve/chat 与一次 N42 重连（`run=3`）；Wine 8 项门禁过 6 项，`boot_lt_100ms` 与 `cold_spawn_lt_250ms` 判红；Wine 不是 Windows 基线。
- 新增 rc.4.9 中英变更说明；README、Windows 指南、验证报告与 Wire Format 适用版本改为 rc.4.9。

## [1.2.1-rc.4.8] - 2026-11-27

### 修复
- N40：ML02 公式判据扩展为 `π²/6`、`π^2/6`、`π^{2}/6`、`pi^2/6`、`(π^2)/6`、`(π²)/6`、`\frac{\pi^2}{6}`、`\dfrac{\pi^2}{6}`、`\frac{\pi^{2}}{6}`、`\frac{1}{6}\pi^2`、`\zeta(2)`、`ζ(2)`；ML10 的 `π/16` 也接受 `\frac{\pi}{16}`、`\dfrac{\pi}{16}`。回归测试：`math_paper_formula_variants_and_steps_are_scored`。仍是正则覆盖，不是数值等价。
- N41：ML10 拆成四条各 1 分的判据：换元方法、换元展开、降幂/倍角、结果 `π/16`。三角代换与 Beta 函数两条路线都能拿到对应步骤分。
- N42：旧回合不再泄漏到新客户端。`Session.run_id` 为每次 `chat.send` 分配代次；`run_turn` 发现被取代即静默退出；`cancel_connection` 使旧 run 失效并置 `Cancelled`；`session.create` 清理旧 holder；`chat` CLI 只接受自己 `run` 的 `chat.finished`。rc.4.7 复现 1/5，rc.4.8 连续 5/5 干净。测试：`killed_client_does_not_leak_or_block_next_run`。

### 新增
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.7.md` 与 `data/math-papers-rc.4.7.csv`（28 题逐题分数）；报告索引改为 14 份。

### 变更
- `chat.send` 返回值新增 `run`；`chat.finished.payload` 新增 `run`。两者都是增量字段，旧客户端可忽略；但不按 run 过滤的旧客户端仍可能看到旧回合事件。
- `session.create` 发现同会话旧 holder 属于其他连接时，先取消旧回合再接管。

### 文档
- Linux 全量 211 项、210 通过、1 ignored（83 lib、34 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、38 integration）。
- Linux release bench：内核 2,581,016 B；热启动 P50 1.408/1.356/1.338 ms；冷启动 P50 5.786/5.432/5.320 ms；8 项布尔门禁全绿；reliability 三次均为 high。
- Windows x64：10 个 exe，内核 2,320,896 B，仅系统 DLL。Wine 冒烟通过 `version`/`doctor`/bench/serve/chat 与一次 N42 重连；Wine 不是 Windows 基线。
- 新增 rc.4.8 中英变更说明；README、Windows 指南、验证报告与 Wire Format 适用版本改为 rc.4.8。

## [1.2.1-rc.4.7] - 2026-11-26

### 修复
- N36：judge evidence 改为中英双门限：至少 6 个汉字、3 个英文词或 10 个 ASCII 字母/数字字符。9 个字的 `三条要点已写入文件` 通过；占位词与抄提示词仍被拒绝。测试：`verdict_accepts_short_chinese_evidence`、`verdict_accepts_three_word_english_evidence`。
- N37：`permission_denied` 的 `tool.result` 增加 `hint`，要求模型不要重复调用同一工具、改用文字完成；系统提示同步要求数学/证明题写完整推导。
- N38：系统提示要求数学/证明答案覆盖已知、每一步变换与结论，明确反对只写标题或最终答案就停。此项是提示词缓解，不是自动续写硬门禁。
- N39：在数学卷评分说明中记录公式写法敏感；ML02 接受 `π^2/6`、`pi^2/6` 与 `\frac{\pi^2}{6}`。

### 新增
- 公开试卷库新增 `math-small`（8 题/25 分）与 `math-large`（20 题/56 分），共 7 份/90 题/252 分。
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.6.md` 与 `data/math-papers-rc.4.6.csv`；报告索引改为 13 份。

### 变更
- 被拒工具的 `tool.result` 增加 `hint`；`review.verdict` 字段不变。
- 新增 rc.4.7 中英变更说明；README 状态与 Windows 指南改为 rc.4.7。

### 文档
- Linux 全量 208 项、207 通过、1 ignored（83 lib、34 plugin ×2、5 kernel、6 TUI、4 WebUI ×2、2 golden、36 integration）。
- N37 仍需在希望 sympy 辅助时放行 `tool.shell`；N38 与 N36 仍需 Windows 真实模型复测。

## [1.2.1-rc.4.6] - 2026-11-26

### 修复
- N32：judge 输出不再被 Windows 路径反斜杠打坏。新增 `src/review.rs`，先按标准 JSON 解析，失败后只修复字符串内的非法转义/裸控制字符；`json_slice` 同时接受对象和数组。交给 judge 的证据路径统一用 `/`，judge system prompt 要求引用路径用 `/`，JSON 字符串里的反斜杠必须写成两个反斜杠（`\\`）。测试：`verdict_repairs_windows_backslash_escapes`、`rubric_repairs_windows_backslash_escapes`、`json_slice_accepts_top_level_array`。
- N33：`Config.max_output`（默认 2048，范围 128–8192）替换两处硬编码 512；`run_model` 与 review 调用都把它传给 provider；Ollama 写 `options.num_predict`，OpenAI 兼容写 `max_tokens`。`ModelMessage` 暴露 `truncated`，review 角色 `finish=length` 直接报错重试。测试：`truncated_review_output_is_an_error`、provider 请求断言。
- N34：`bench --json` 的 `gates` 只保留布尔判定项；`diagnostics` 放平台、原始读数、状态、阈值与可信度；`advisory_gates` 放建议项。CI 拒绝非布尔 `gates`。旧消费者需从 `diagnostics` 读 `write_gate_status` / `write_gate_raw`。
- N35：`env_fingerprint` 增加 `cpu_load_pct`（Linux `loadavg_1m/cpu_count`，Windows `GetSystemTimes`）；`merge_reliability` 取内存/CPU 更差者（≥70 medium、≥85 low）；`reliability_basis` 同时报告两个维度。测试：`reliability_uses_worse_of_memory_and_cpu`、`env_fingerprint_reports_cpu_and_memory_basis`。

### 变更
- 从 `src/bin/plugin.rs` 抽出 `src/review.rs`（924 行）；`plugin.rs` 从 3,028 行降到 2,219 行。`parse_rubric_with_input` 只保留一个早 `file_task` 分支，删除不可达的重复分支。
- 按 rc.3.6 的 166/72 基线重建中英 Rust UI 生成链；`tui_en.rs`、`kernel_en.rs` 重新生成、无中文残留，且生成结果确定。
- `gen-en-ui.py` 只生成 Rust UI。`web/app.en.js` + `web/index.en.html` 为独立 bundle，由 `scripts/check-en-web.py` 校验；补回英文附件发送与 `file.attach` 60 秒超时。
- `scripts/ci.sh` 增加生成物一致性、Web bundle 结构与 `gates` 全布尔检查。

### 文档
- 新增代码堆积审计（中英）与 rc.4.6 变更说明。
- 归档 `Windows真机复测报告-v1.2.1-rc.4.5.md`；报告索引改为 12 份。
- Linux 全量 206 项、205 通过、1 ignored。Release bench 三连跑：内核 2,578,496 B；热启动 P50 1.276/1.275/1.285 ms；冷启动 P50 4.469/5.033/5.272 ms；布尔门禁全绿，`write_gate_status:"pass"`、`write_gate_raw:true`、`reliability_basis:"mem=17%,cpu=68%"`。

## [1.2.1-rc.4.5] - 2026-11-26

### 修复
- N29：明确写文件任务不再要求 guide 产出硬判据。`parse_rubric_with_input` 在 `file_task` 时只保留 judge-only 条目，剥掉 `must_include` / `min_points` / `pattern` 等确定性键，`must_include:["-"]` 不再触发“术语至少 2 字”；`review_prepare` 对写文件任务跳过“零硬判据”重试。测试：`review_rubric_file_task_bypasses_symbol_term_limit`；写文件集成夹具改为 N29 坏符号判据，仍要求 `approved` 且 judge `votes>0`。
- N30：Windows 上写 P95 在 10–20 ms 之间标 `advisory`，不再整轮判红；超过 20 ms 仍 fail。`bench --json` 新增 `write_gate_status` 与 `write_gate_raw`，平台写 key 使用 effective 结果；Linux 仍按 100 µs。测试：`write_gate_marks_windows_edge_jitter_as_advisory`；CI 校验这两个新字段。
- N31：large-1 的 L17 列表判据在 `1.`、`-`、`*` 之外识别 `**1.**` 粗体编号。这是测试评分规则改动，不是产品改动。

### 文档
- 归档 `Windows真机复测报告-v1.2.1-rc.4.4.md`，两份报告索引改为 11 份。
- 新增 `docs/model-test-reports/exam-papers/`：5 份试卷（62 题 / 171 分）、修正后的索引；本机 runner 与历史结果不入库。
- Linux 全量 201 项、200 通过、1 ignored。Release bench 三连跑：内核 2,568,840 B；热启动 P50 1.182/1.194/1.176 ms；冷启动 P50 3.413/3.239/3.160 ms；必需门禁全绿，`write_gate_status:"pass"`、`write_gate_raw:true`。

## [1.2.1-rc.4.4] - 2026-11-26

### 修复
- N23：`Server::stop` 改为 3 秒总预算、20 ms 间隔重试唤醒连接；bench warm/RPC join 改 5 秒 deadline 轮询，不再无限等待。`scripts/ci.sh` 用 `timeout 90` 跑 `bench --json` 并校验 7 个发布 gate。
- N24：明确写文件任务把 guide 判据全部转 judge_only，剥掉确定性键；证据带 `tool.fs.write` 成功记录与文件正文。写成功后模型仍返回畸形 XML/空响应时，回退为“已写入 path”的确定答复，不再整轮 failed。测试：`review_rubric_moves_file_task_terms_to_judge`、`review_rubric_keeps_hard_items_for_code_tasks`、`write_fallback_names_the_file_without_claiming_missing_content`；集成测试要求 judge `votes>0`。
- N25：XML function 开标签漏 `>` 时在换行或 parameter 前截断；parameter 开标签同样容错。测试：`malformed_xml_function_open_without_gt_is_recovered`。
- N26：对比题按机制/连接、可靠性/一致性、性能与开销、场景逐轴展开，每维一行。测试：更新 `system_prompt_distinguishes_brevity_from_coverage`。
- N27：`BenchTempDir` 在 Drop 清理临时目录；启动清 24 小时前的 `fa-bench-*`，不动新目录。
- TUI：`draw` 接收 `&mut App`，渲染前把 `chat_scroll` 夹到 `max_scroll`，到顶后继续按 Up 不再积累虚拟滚动量。测试：中英 TUI 的 `chat_scroll_is_clamped_after_overscrolling_at_top`。

### 文档
- N28（Q7 粗体标题不被列表打分规则识别）记录为测试侧限制，不是产品改动。
- Windows x64 交叉编译 10 个 exe，PE 仅依赖系统 DLL；Wine 6.0.3 在临时 `bcryptprimitives` stub 下通过 `version` 与三次 `bench --json`，冷启动/RSS 不作 Windows 基线。
- Linux 全量 198 项、197 通过、1 ignored；release bench 三连跑内核 2,568,520 B，热启动 P50 1.221/1.198/1.174 ms，冷启动 P50 3.567/3.060/3.099 ms，gate 全绿。

## [1.2.1-rc.4.3] - 2026-11-25

### 修复
- N19：`serve` 用带重试的 `ipc::connect` 判断旧内核，干净安装根会先等满 3 秒管道 deadline 才启动，表现为固定约 3.18 s 冷启动。新增单次探测 `ipc::try_connect`；`serve`、`wait_ready`、冒烟探测与 `Server::stop` 改用它，正常客户端保留有界重试。测试：`try_connect_does_not_enter_the_retry_deadline`。
- N20：系统提示区分内容回答与文件创建。代码、文本、方案、译文默认写在答复里；只有用户明确要求保存、写入或创建文件时才调用文件工具。测试：`system_prompt_separates_content_output_from_file_creation`。
- N21：列举/比较类答复的第一层条目必须对应用户要求的对比轴；用户未给轴时覆盖机制、可靠性、性能与开销、适用场景，不要用同一维度的近义表述占位。测试：`system_prompt_distinguishes_brevity_from_coverage`。
- N22：明确的写文件任务把成功 `tool.fs.write` 的路径与内容作为带标签证据交给 review-gate，judge 检查文件而不是要求最终答复逐字复述；提示词同时禁止写成功后反复读取。测试：`review_file_evidence_is_only_for_explicit_write_tasks`、`review_answer_includes_written_file_content_before_final_answer`、`review_gate_validates_written_file_content_instead_of_answer_wording`。

### 新增
- `docs/model-test-reports/`：收录 9 份含可复核本地模型数据的 Windows 真机报告，附 rc.4.1 四类任务对照、rc.4.2 七题试卷、rc.2 → rc.4 review-gate 里程碑三份 CSV。

## [1.2.1-rc.4.2] - 2026-11-25

### 修复
- N15：上下文解析器恢复 Qwen/Ollama 的 XML 风格 function/parameter 工具调用（兼容 `=` 与 `name="..."`、参数值读到结束标签、缺失 function 结束标签也能解析）；Ollama provider 在流式 XML 报错时先从已累计文本抢救调用，不再直接终止整轮。测试：`xml_function_parameter_fallback`、`malformed_xml_function_without_close_is_recovered`。
- N16：Windows `ipc::connect` 在 3 秒预算内除 `ERROR_PIPE_BUSY` 外，也重试 `ERROR_FILE_NOT_FOUND(2)` 与 `ERROR_PIPE_NOT_CONNECTED(233)`；`bench` 显式创建 `rpc` 目录，并在 `wait_ready` 后对 `Client::connect` 做最多 10 秒有界重试。Linux 行为不变。
- N17：`bench --json` 不再把 `boot_gate_trusted` 放进 `gates`，而是与 `boot_gate_status`、`reliability` 一起移到 `advisory_gates`，低可信度主机不算发布门禁失败；`metrics` 保留该字段供诊断，人类可读输出单独打印建议项。
- N18：系统提示保留默认简洁，但用户要求列举、比较、穷举或说明全部要点时必须覆盖全部要点。测试：`system_prompt_distinguishes_brevity_from_coverage`。

## [1.2.1-rc.4.1] - 2026-11-25

### 修复
- N10：路径/文件型 `must_include` 使用 64 字上限（`PATH_MUST_INCLUDE_MAX_CHARS`），普通术语仍为 12 字；`workspace/notes.txt` 通过，超长路径按 64 字拒绝并提示改用 `pattern/regex`。
- N11：上下文解析器兜底识别正文里的 `tool_call <name> <json>`；`tool_fs_read`/`tool_fs_write`/`tool_fs_list`/`tool_shell` 归一化为标准工具名，review feedback 增加工具格式守卫。
- N12：search/news/fetch 结果除工作区 `artifact` 外，再写 `data/web-artifacts/<session>/` 审计副本，工具结果带 `audit_artifact`。
- N13：被接受的 rubric 落为 `data/review-artifacts/<session>/<ms>-rubric-final.json`，含规范化后的 `match`/`min_matches`；`review.guide` 新增 `final_artifact`。

### 变更
- 文档记录 N14：多任务长流程需 ≥7B exec 模型并多次取样；4B 结果只作观测，不作为回归门禁。

## [1.2.1-rc.4] - 2026-11-25

### 修复
- N5：`must_include` 支持 `match: "any" | "all" | "min"` 与 `min_matches`。多术语默认 `min`，要求覆盖 ceil(n/2) 项，不再强制全部字面命中；协议类硬约束可显式 `all`，列举类可用 `any`。hardcheck 报告 `{hits}/{total}`，语义正确但未覆盖全部字面的答案不再误杀。
- N6：主观判据（准确/准确无误/完整/正确/恰当/专业/规范/流畅/自然等）禁止使用 `must_not_include`；禁词若已出现在用户输入中，guide 也判不合格。避免“术语准确”禁掉 `软件/硬件/计算机`，把所有正确答案判死。N4 的 fixture 整条丢弃由 rc.3.5 原始回归测试继续覆盖。
- N7：bench 每次使用唯一临时目录（`fa-bench-<pid>-<random>`），Windows 复用 pid 或残留目录不再造成 `os error 2`；I/O 错误带操作与路径，`bench --json` 失败返回 `{"ok":false,"code":"artifact_missing"|"bench_failed","error":...}`。
- N8：同一条模型回复里的相同工具调用在执行前去重；每条 `tool.call` 增加 `attempt` 与 `call_index`，重试链里的重放可区分，不会静默执行两次。
- N9：`metrics.env.reliability` 非 `high` 时，启动门禁标为 `boot_gate_status:"advisory"`，保留 `boot_gate_raw`；`gates.boot_lt_*` 不再因整机内存压力单独判红。`reliability` 同步写入 gates 与 metrics。

### 新增
- 网络 search/news/fetch 结果以 pretty JSON 落到 `workspace/<项目>/.featheagent/search/<时间戳>-<工具>.json`；工具结果增加 `artifact` / `artifact_kind`，写失败只附 `persist_error`，不影响搜索本身。
- WebUI 附件：`+` 打开系统文件选择框，经 HTTP RPC（`file.attach`，base64，文件上限 8 MiB、请求体上限 12 MiB）上传，显示可移除的附件 chip 与内核返回路径。TUI 支持 `@<路径>` / `@"含空格路径>"`，先 `is_file` 校验再调用 `file.prepare`。
- 内核 `file.attach` / `file.prepare`：复核存在性；安装目录外的文件复制到 `workspace/default/uploads/`，返回模型应使用的路径；浏览器上传总是落到默认工作区。测试覆盖上传落默认工作区、外部文件复制、安装目录内原路径、附件解析（普通/引号/邮箱）、base64 往返、搜索 artifact JSON。

### 变更
- `GUIDE_SYSTEM` 说明 `match`/`min_matches`，禁止主观判据用 `must_not_include`。
- `bench` JSON 增加 `boot_gate_raw`、`boot_gate_trusted`、`boot_gate_status`、`reliability`。

## [1.2.1-rc.3.6] - 2026-11-25

### 修复
- N1：`must_include` 改为只收术语。`GUIDE_SYSTEM` 只允许专有名词、术语、文件名、命令或固定写法，2–12 字，禁止概念性描述、整句和连接词（`和/与/及/或/是/的/了`）。`MUST_INCLUDE_MAX_CHARS` 为 12；`must_not_include` 单独保留 20 字上限。`review.hardcheck` 按空白、`、`、`，`、`,`、`；`、`;`、`/` 拆词项，要求每个词项都出现；报告中的 `管理计算机硬件和资源` 会在 guide 阶段被拒，`管理计算机硬件 资源` 可在改写答案中通过。
- N2：`util::percentile` 内部排序。bench 只算一次 `boot_p50`/`boot_p90` 并复用，新增 `metrics.boot_percentiles_consistent` 与 `gates.metrics_consistent`；P50 ≤ P90 成为结构保证。
- N3：`run_turn` 对空响应最多重试 2 次（温度 0.70/0.75），对 Ollama 畸形工具调用最多重试 2 次并回注 JSON 格式纠错，均发 `model.retry`（`reason:"empty"` / `"tool_format"`）。插件崩溃仍重启一次；预算耗尽才发 `failed`。
- N4：`must_not_include` 命中 `REVIEW-FINAL`、`REVIEW-START`、`<...>`、`__FILL`、`{{`、`}}` 时整条丢弃并打 `review.warn`。

### 新增
- 全部五个顶层二进制的英文版：`featheragent-en`、`featheragent-tui-en`、`featheragent-webui-en`、`feather-plugin-en`、`feather-storage-en`。WebUI 用 `-en` 后缀选择英文资源；kernel/TUI 使用独立英文源码 target；plugin/storage 是纯协议别名。
- Windows zip 含 10 个 exe（5 中文 + 5 `-en`）；Linux core 含 8 个二进制（4 中文 + 4 `-en`）；WebUI 包同时含中英两版。
- 测试：`percentile_works_on_unsorted_samples_and_p50_le_p90`、`tool_format_error_detector_covers_ollama_and_json_errors`、`review_rubric_rejects_conceptual_must_include_with_connective`、`review_rubric_rejects_one_char_must_include`、`review_hardcheck_matches_include_terms_across_wording`、`review_rubric_drops_fixture_must_not_include_item`、`english_suffix_selects_english_assets`。

### 变更
- Linux 自动化：**162 次测试执行，161 通过、1 ignored**；英文 worker/WebUI 别名 target 重复执行 26 个 plugin 与 4 个 WebUI 用例。`fmt` 与 `clippy -D warnings` 通过。
- bench：热启动 P50 1.142/1.167/1.163 ms，P90 1.761/1.190/1.170 ms；冷启动 3.722/2.324/2.262 ms；门禁全绿。
- 没有改动 wire 消息、契约、provider、storage、tool 或插件设置；bench 字段为增量。

## [1.2.1-rc.3.5] - 2026-11-25

### 修复
- M1：guide 不再把占位符示例写成判据。`GUIDE_SYSTEM` 改用 `__FILL_*__` 形态，禁止在判据里讨论占位符/模板；`review.parse_rubric` 丢弃自我指涉的占位条目、保留真实条目。a2 的 rubric 现在保留 c1/c3、丢弃 c2、打 `review.warn`，整轮不再 degraded。
- M1：`must_include` 接受字符串数组（`["SYN","ACK"]`），hardcheck 逐项要求全部出现，不再静默退化为描述型。
- M3：主观描述判据（简洁、清晰、排版好看等）标记为 `advisory`，不进入 hardcheck 与 judge，并打 `review.warn`。内核在重试用尽后仍没有可执行判据时直接失败，不再因为条目非空就放行。
- M4：S3 t6 提示词明确要求先调用一次 `tool.fs.read`，禁止不调工具凭猜测回答。

### 新增
- `review.parse_rubric` 输出 `advisory` id 列表；`review.warn` 报告被丢弃的占位条目与主观降级。
- 测试：占位元判据清洗、主观 advisory、数组 `must_include`，以及集成 `review_gate_drops_placeholder_meta_item_and_approves`、`review_gate_subjective_criterion_is_advisory`。

### 变更
- `GUIDE_SYSTEM` 规则 8/9：示例只示范字段名；禁止主观判据，改用可计数检查。
- 没有改动 wire 消息、契约、provider、storage、tool 或插件设置。

## [1.2.1-rc.3.4] - 2026-11-25

### 修复
- L1：guide 不再抄 JSON schema。`GUIDE_SYSTEM` 的示例值全部改成尖括号占位符（`<...>`），删掉 mock 专用 `REVIEW-FINAL`；`review.parse_rubric` 拒绝 `criterion` / `check` / `must_include` / `must_not_include` 里的占位文本。`must_include` 为 `REVIEW-FINAL` / `REVIEW-START` 且未出现在用户输入时直接拒绝。该检查只限这两个 mock 标记，避免误杀 `HTTP`、`JSON` 这类任务术语。
- L2：`must_include` 缺失时的 evidence 不再回显字面短语，改成“答案未覆盖判据「…」要求的关键内容”，exec 没有可粘贴的标签。
- rubric 解析现在拿到用户输入，用于区分夹具令牌与真实任务。

### 新增
- review 生成物落盘：guide 与 judge 每次模型调用都在解析前写入 `<data>/review-artifacts/<session>/`。guide 文件为 `<unix-ms>-guide-a<attempt>.json`，judge 文件为 `<unix-ms>-judge-v<vote>-a<attempt>.json`，保留原始输出与解析错误。
- `review.guide` 增加 `artifact`；`review.verdict` 增加 `attempts`、`votes`、`artifacts`。落盘是 best-effort，不会因磁盘错误拖垮门禁。
- 测试：`review_rubric_rejects_schema_placeholders`、`review_hardcheck_does_not_leak_must_include_literal`，以及 `review_gate_three_roles_retry_and_approve` 的端到端生成物断言。

### 变更
- 判据校验更严：抄 schema 的 guide 会被拒绝并重试，不再生成永远无法满足的判据。
- 插件设置未变，`plugins/review-gate/plugin.json` 仍是 14 个字段；生成物始终记录。

## [1.2.1-rc.3.3] - 2026-11-25

### 修复
- K1：判据先分流。`must_include` / `must_not_include` / `min_points` / `pattern` / `regex` 交给 `review.hardcheck`；只有描述型判据进入 `review.judge`，负向判据通过时不再需要“答案原文”这种不可能存在的证据。
- K2：judge 审批缺项时，把完整验收项 id 清单回注并在同一票内补投；漏一项不再整轮 degraded。
- K3：`bench --json` 增加 `boot_ms_p90` 与 `boot_sample_count`；门禁仍看中位，但尾部可见。
- K4：`metrics.env` 在 Linux 也输出 `mem_load_pct`，并增加 `reliability`；内存 ≥85% 时附 `note`，门禁不转红，只标注读数可信度。

### 新增
- 判据键 `regex` + `min_matches`（1–50，正则最长 200 字符），guide 阶段即编译校验。
- `hardcheck.pattern_engine`（默认 `glob` / `regex`）、`criteria_routing`（默认 `auto` / `hardcheck_only` / `judge_only`）。
- 串行 `judge.votes`（1 或 3）、`majority` 聚合、`early_stop_on_agreement`；温度 base / +0.05 / +0.10 封顶 0.2；峰值模型并发仍为 1。

### 变更
- `plugins/review-gate/plugin.json` 声明 14 个设置字段（原 9 个），TUI 与 WebUI 通用渲染。
- `min_points` 的 `review.warn` 文本改为“按软判据接受…”，`hardcheck_only` 会提示有多少条描述型判据未评估。

## [1.2.1-rc.3.2] - 2026-11-24

### 修复
- J1：`min_points` 不再单独判死一轮。`count_points` 增加中文分号分段、加粗小标题与空行段落识别（取最大值，上限 12）；计数不足改为软判据，引擎打 `review.warn` 并把机器计数提示交给 judge，由 judge 按答案原文裁决。
- J2：review feedback 不再用裸 `c1:` 前缀（exec 会把它抄进答案）。改为 `〔1〕`/`〔2〕` 自然序号，并明确禁止把序号或 `c1/c2` 编号写进答案。
- `featheragent-tui version` / `featheragent-webui version` 改为打印 `FeatherAgent TUI` / `FeatherAgent WebUI`（二进制名不变）。

### 新增
- `bench --json` 的 `metrics.env` 增加环境指纹：采集时间、CPU 数、负载、总/可用内存与 uptime（平台支持时），人类可读输出加一行。门禁阈值不变。

## [1.2.1-rc.3.1] - 2026-11-24

### 修复
- 真实 7B guide 下的 review-gate：guide prompt 给出明确的 JSON schema 与 few-shot；`review.guide` 支持 `feedback`，`review_prepare` 把上一轮 `review.parse_rubric` 的错误回注进重试，而不是原样重发（最多 3 次）。
- `review.parse_rubric` 接受 1–5 条，只带描述的条目标为 `judge_only` 保留，整份清单只需一条硬判据；始终是软判据时以 judge-only 评估并打 `review.warn`，不再整轮 `degraded`。
- `tools/s3_batch.py` t6 现在只允许一次工具调用，并禁止 `tool.shell` / `tool.ping`。

### 新增
- `EventKind::ReviewWarn`（`review.warn`，编号 29），用于判据质量告警与被拒重试。
- `SettingField.options_source` / `allow_custom`；`plugins/review-gate/plugin.json` 把模型字段声明为 `models`，TUI 与 WebUI 通过 `provider.models` 渲染真下拉（仍可手动输入）。
- `tool.confirm_request` 带 `arguments` 与人读 `preview`；TUI 新增权限弹窗，WebUI 弹窗展示完整命令。

### 变更
- TUI 插件页：任意值字段 Enter 即保存整张表单（启停行先翻转再保存）。
- 用户可见产品名统一为 **FeatherAgent**（二进制、子命令、包名与路径不变）。

## [1.2.1-rc.3] - 2026-11-24

### 新增

- `manifest.settings` 插件契约：`root`、`title`、`description` 与 `fields[]`；字段类型限定 `bool|int|number|string|enum`，支持 `default`、区间、选项与可选绝对 `path`。
- `plugin.settings` RPC：返回声明 schema、当前值与默认值；未声明设置项的插件返回业务错误。
- `Config.plugin_settings` 命名空间，作为未声明 `root` 插件的兜底。

### 变更

- 插件设置不再塞进通用设置页：TUI 与 WebUI 都按声明通用渲染任意插件的表单，装新插件不需要改前端。
- 登记表持久化每个插件的设置 schema，并自动补齐本版之前登记的旧条目。
- `config.set` 按声明校验（类型、区间、枚举），首次写入自动补父级；`plugin_settings.<name>` 下未声明的键被拒绝。
- 插件侧边栏与详情标题以插件名为主标签，类别只作次要信息。

### 修复

- H1：判据限制为 2–5 条短语（`must_include` ≤20 字、拒绝整句），且至少一条 `must_include`、至少一条非子串判据（`must_not_include`、`min_points`、`pattern`）；judge 前的硬校验覆盖四类。
- H2：judge 的 evidence 与总结必须是答案中连续 ≥10 字原文；抄提示词与占位词一律拒绝。
- H3：未知工具名返回 `未知工具 … 可用工具：…` 的正常工具错误，不再原样转发成 RPC 失败。
- H4：S3 的 t5 强制调用 `tool.fs.read`、t6 强制只调用一次，S3 口径可复现。

## [1.2.1-rc.2.1] - 2026-11-24

### 修复

- R-01：原生 Ollama 模型发现改走 `/api/tags`，不再请求会 404 的 `/models`；TUI 与 WebUI 的 `provider-ollama` 模型列表恢复。
- R-02：TUI `/settings` 可编辑并保存 review-gate 的启用、轮次、guide/exec/judge 模型与温度；校验温度区间，19 字段表单支持滚动。
- R-03：review rubric 强制字面 `must_include`；内核在 judge 前硬校验，修订反馈带上 `criterion` 与 `check`。
- R-04：judge evidence 少于 10 字视为失败并重试 judge 一次；guide rubric 失败重试一次；review 空响应自动重试一次。
- R-05：`chat.finished.status` 按评审结果返回 `ok`/`unapproved`/`degraded`；新增 `review.status` 与规范化 verdict `items`。

### 变更

- TUI 与 WebUI 的 review 提示建议 guide/judge 使用 ≥7B 模型，4B 可能无法产出合规字面 rubric。

## [1.2.1-rc.2] - 2026-11-24

### 修复

- P0：provider API Key 为空时，空的 Authorization 在 `Content-Length` 之前留下空行，HTTP 头被提前终止，Ollama/OpenAI 兼容请求表现为空 body（`400 missing request body`）。现改为逐行追加头，`Content-Length` 与 body 始终存在。
- P1：review-gate 三角色温度区间与 `enabled` 无关，越界值在写入 `config.json` 前拒绝。
- P2：`serve` 打印最终生效的 model/provider/base URL 及来源；CLI 与 config 冲突时显式 warning。
- embedding 请求使用当前模型，不再回落到 provider 默认模型。

### 新增

- 空 Key 请求体回归测试（`/api/chat`、`/api/embed`）、原始头/body 布局测试、review-gate 区间拒绝测试。

## [1.2.1-rc.1] - 2026-11-24

### Added

- 英文成为文档主语言；中文版统一使用 `.zh-CN.md` 后缀，根目录与核心文档均保留中英双版。
- TUI 与 WebUI 只保留中文界面；已移除 `--lang` 切换与英文界面资源，内核保持语言无关。
- Windows 包同时包含英文测试指南与中文版 `START-HERE.zh-CN.md`。
- Windows 可执行文件图标与 WebUI favicon 改用透明底羽毛图标；`logo-tile.png` 仍作为 Apple touch icon 的不透明底图。
- `review-gate` 循环插件：guide → exec → judge，结构化验收清单/审批结果、必须有 evidence 才通过、1–5 轮修订、review 事件与 WebUI 设置。
- 本地 provider 插件：`provider-llamacpp`、`provider-ninfer`、`provider-lmstudio`、`provider-vllm` 与通用 `provider-openai`，均走 OpenAI 兼容协议。
- 所有 provider 支持可选 Bearer Key，含 Ollama 原生与 OpenAI 兼容路径；TUI/WebUI 可填写，仅存本机。

### Fixed

- R1 启动门禁：热启动改为同一安装根、预热 1 次丢弃、再取 5 次中位；真实 spawn 冷启动单独计量并单设门禁。Windows 插件登记/杀毒尖峰不再干扰 100 ms 热启动线。

### Changed

- `README.md`、`CHANGELOG.md`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、架构设计、验证报告、Wire Format、Windows 测试指南与 v1.2.0-rc.1 变更说明默认英文。
- 历史 Windows 复测记录仅保留中文，文件名统一加 `.zh-CN.md`。
- bench 字段新增 `boot_mode`、`boot_samples_ms`、`boot_warmup_discarded_ms`、`cold_spawn_mode`、`cold_spawn_ms_p50` 与分平台冷启动门禁；`spawn_to_socket_ms_min` 保留为兼容别名。

## [1.2.0-rc.1] - 2026-11-23

### Added

- MIT `LICENSE`，以及 `SECURITY.md`、`CONTRIBUTING.md`、`CODE_OF_CONDUCT.md`、本 CHANGELOG。
- 本地 CI `scripts/ci.sh`：Linux fmt/clippy/test/release build；`--with-windows` 追加 Windows x64 交叉编译并检查 `.rsrc` 与 MinGW 运行时 DLL。
- `.github/CODEOWNERS` 与 Pull Request 模板。
- `scripts/version-check.sh`：校验 Cargo、锁文件、5 个插件 manifest 与 WebUI 版本占位一致。
- `scripts/build-linux.sh`：Linux 版本门禁 + `--locked` 构建入口。
- `docs/v1.2.0-rc.1-变更说明.zh-CN.md`；README 增加平台支持矩阵与“已实测 / 未实测”表。

### Fixed

- `web.search` / `web.news` 的 `count` 接受数字字符串（`"5"`）并在内核转发前归一化为整数；schema 仍为 integer。
- TUI 插件页标题不再硬编码 `v1.1.8`，改为 `CARGO_PKG_VERSION`。
- WebUI 顶栏版本改为启动时注入 `{{VERSION}}`，不再硬编码。
- 本地搜索 User-Agent 版本改为 `CARGO_PKG_VERSION`。
- `featheragent --version` 不再误启动内核；TUI/WebUI 新增 `--version`/`--help`。
- 修复 clippy 报告的 16 项代码问题（类型别名、范围循环、`&Path`、`checked_div`、排序等），`cargo clippy -D warnings` 清零。
- 集成测试版本断言改为当前包版本，避免发版时误判。

### Changed

- Windows PE 资源新增 `FileVersion` / `ProductVersion` / MIT 版权，CompanyName 改为 `FeatherAgent contributors`。
- Linux 与 Windows 打包都带 `LICENSE`；Windows 另带 SECURITY/CONTRIBUTING/CODE_OF_CONDUCT/CHANGELOG。
- `Cargo.toml` 增加 `license = "MIT"`、`repository`、`readme`、`authors`、`rust-version = "1.80"`。

### Security

- 扫描全部提交历史与工作区：未发现 `sk-*`、`ghp_*`、AKIA、私钥、`.env` 或大体积二进制泄漏；仅 `target/`、`dist/`、`__pycache__/` 被忽略。

### Verification

- Linux：**86/86** 自动化测试通过（57 lib + 2 plugin + 2 kernel + 3 TUI + 3 WebUI + 2 golden + 17 integration），1 个需公网用例单独通过。
- `cargo fmt --check`、`cargo clippy --all-targets --locked -- -D warnings` 通过。
- Windows x64 交叉编译 5 个 exe；具体哈希见 Release 资产与 manifest。

## [1.1.9] - 2026-11-23

### Fixed

- 项目工作区路径双重嵌套：`tool_base()` 只去掉一层当前项目名前缀。
- `/stop` 提前停止误报 `failed`：取消态发 `finish=interrupted` 空消息，状态统一为 `stopped/cancelled`。
- WebSocket 空闲 15 秒后页面卡 `running`：事件线程超时后继续转发，仅断开连接才退出。
- `tools/s3_batch.py` 适配项目级工作区、唯一 session 与写盘断言。

### Added

- TUI/WebUI 助手消息 Markdown 渲染（标题、列表、引用、代码块、行内样式、链接）。
- WebUI/Windows 羽毛图标（favicon、logo、5 个 exe 资源段）。
- 零 Key 本地联网搜索（必应/DuckDuckGo/Wikipedia/HN/GitHub + 新闻/抓取/联想/状态），默认 `search_provider=local`。
