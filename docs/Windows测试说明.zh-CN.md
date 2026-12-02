# FeatherAgent ov1.2.1-V · Windows x64 测试说明

> 被测包：`FeatherAgent-ov1.2.1-V-windows-x64.zip`
> 包标签为 `ov1.2.1-V`；二进制内嵌版本仍是 `1.2.1-rc.5.19`，因为包内就是真机验证过的那份构建。
> 基线：rc.5.19 真机复测（工具裁剪、`/kb-clear` 空库与非空库、KB 预检、缓存 0 tooltip）与作者发布建议报告。本包包含插件 TUI 命令转述、内置本地知识库（`kb`）与 provider 上报的侧栏 token 用量。
> Windows 结论仍以你的真机复测为准；Wine 6.0.3 结果只作启动/协议冒烟，不作 Windows 结论。
> 说明：v1.2.1-rc.5.19 跟进两份 rc.5.18 报告。TUI 指标已确认可见，CPU 分担关闭已确认正常，这两块本版不改。关闭 `tool` 插件后，所有非 `kb.*` 工具被过滤，系统提示里的通用工具规则被移除，`kb.search` 保留。kb 新增 `/kb-clear`（先备份再清空，空库幂等）；不依赖 embedding 的 KB 命令不再要求模型。WebUI 会解释 provider 上报的 `cached_tokens=0`。rc.5.18 说明保留在下一行。
> 说明：v1.2.1-rc.5.18 跟进 rc.5.17 Windows 真机复测。CPU 分担关闭已确认正常。本版让中英文 TUI 右侧栏都显示 `tok/s`、耗时、输入/输出/缓存 token 与命中率；同时把动态 task_state、技能、记忆与摘要卡从合并的 `system` 块移入一条 `[runtime_context]` user 消息，使 Ollama 能跨轮复用稳定的 system + tools 前缀，不再每轮都报 0。rc.5.17 说明保留在下一行。
> 说明：v1.2.1-rc.5.17 跟进 rc.5.16 真机复测与用户额外提出的 P0 问题：**CPU 分担关闭时，构建知识库仍可能把向量模型放到 CPU**。现在关闭时显式发送 `num_gpu:999`，要求 Ollama 全量上 GPU，显存不足就失败；只有显式开启时才发送 `num_gpu:0` + `keep_alive:-1`。侧栏快照改为与磁盘旧指标合并、压缩时保留指标，并对 Windows 文件锁写入重试三次，仍失败会打印可见错误。rc.5.16 说明保留在下一行。
> 说明：v1.2.1-rc.5.16 跟进 rc.5.15 Windows 真机复测与 **tok/s 更正**。主报告因 `kb-add` 在写索引阶段被 `os error 5` 拒绝，没能走到 embedding，CPU 分担无法实测；`plugin.recover` 返回 `ok=false, killed=1`。更正报告确认旧侧栏 tok/s 偏高 1.6～2.1 倍：只算可见输出，且耗时排除思考阶段。本版改用 provider 的**输入 / 输出 / 缓存**计数并计算**缓存命中率**，tok/s 优先用 `eval_count / eval_duration`，`elapsed_ms` 改为整轮模型请求墙钟，且在 `chat.finished` 之前落盘 `sidebar.json`。rc.5.15 说明保留在下一行。
> 说明：v1.2.1-rc.5.15 跟进 rc.5.14 五份真机报告。报告确认 N79 首启缓解与 70 分钟 / 736 点 100% `ok`；N81 `plugin.recover` 在本机沙箱失效形态下 recover 成功后 toggle/对话仍失败，因此本版**不宣称 N72/N81 根因修复**。本版在 kb 设置页新增 **“优先检索知识库”** 与 **“CPU 分担模式”** 两个开关；WebUI 右侧栏显示近似 **tok/s**，并把每个会话的侧栏快照写入 `data/sessions/<id>/sidebar.json`。rc.5.14 说明保留在下一行。
> 说明：v1.2.1-rc.5.14 跟进 rc.5.13 真机复测。N79 首问缓解与“每批 ≤50”建议已确认：全新 `data/` 第一问可用，247 文件 / 1,434 块 / 21.91 MB 零崩溃建完。N72 仍**开放**，但已收窄到插件开关；WebUI 新增 **“修复通道”**，调用 `plugin.recover` 回收全部插件进程、清空死通道熔断并重新探测 spawn 通道，不必重启 FeatherAgent。这是恢复辅助，不是根因修复；旧 data 同内核两轮 soak 仍是判据。rc.5.13 说明保留在下一行。
> 说明：v1.2.1-rc.5.13 跟进 rc.5.12 知识库规模负载复测。201 文件 / 724 块 / 11.05 MB 下检索为 170–177 ms，问答耗时由主模型生成主导，普通日常使用保持稳定。WebUI 现在渲染 GFM 表格（对齐、行内格式、转义管道、横向滚动），并提示长时大规模建库可能让 `kb` 退出（N80），建议每批 ≤50 个文件、重启后续跑。rc.5.13 **不宣称** N72/N80 已修复，旧 data 同内核两轮 soak 仍是验收判据。rc.5.12 说明保留在下一行。
> 说明：v1.2.1-rc.5.12 跟进 rc.5.11 真机复测。N77 检索优先已确认（触发 1/12 → 11/12，命中文档 11/11），WebUI 多文件队列前后端均通过。本版修复 N78（启用回滚把 `start_failures` 删空），并缓解全新安装首问失败（N79：登记内置插件后预热 provider/storage，第一次 spawn 使用 6 次窗口）。N72 仍**开放**，旧 `data/` 同内核两轮 soak 仍是验收判据。rc.5.11 说明保留在下一行。
> 说明：v1.2.1-rc.5.11 跟进 rc.5.10H 真机复测。N75（`num_ctx`）已在真机实测通过，本版保留不动。默认 `context_window` 提升到 **16,384**；`kb.search` 对项目资料、内部文档、设备、配置、流程、报告或“知识库”问题改为先检索（N77）。`spawn_probe` 显示三种 Windows spawn 方式全部失败时，新插件启动在 60 秒内快速失败并提示重启，`plugin.list` 顶层新增 `start_failures`（N76，缓解；N72 仍**开放**）。rc.5.10H 报告确认旧 `data/` 两轮 soak 仍为 0/3，`spawn_probe` 三变体全 exit5；**旧 data 同内核两轮 soak 仍是 N72 验收判据**。
> 说明：v1.2.1-rc.5.8 跟进 rc.5.7 报告。该报告已把 N72 二分到历史 `data/` 状态：旧 `data/` 两轮 soak 都失败，干净 `data/` 两轮都通过，还原旧目录立刻复发。本版新增内置注册表自愈（旧绝对 `program` 路径按当前 `plugins/<name>/plugin.json` 刷新，保留 `enabled`）、宿主级插件 spawn 闸门与 `workspace_root` 校验。**不宣称 N72 已修复**；验收判据是下方**旧 data** 的同一内核两轮 soak。
> 说明：v1.2.1-rc.5.7 跟进 rc.5.6 真机复测。该报告确认 rc.5.6 的诊断能力，但把 N72 变成确定性失败：第 1 轮通过，同一内核第 2 轮在未新增 kill 前、第一个 toggle 就失败，`exit.code=5`（`ERROR_ACCESS_DENIED`）、stderr 为空、142 ms 退出、`reaped=0`，且 `job.total_processes=336` / `total_terminated_processes=0`。本版在所有“进程已创建”的失败路径上显式 `take()` 并关闭 `Child`（N73），在复用缓存 `Ready` 进程前先探测退出，新增 `closed_attempts` / `start_failure.child_closed`、`JobStatus.pid` 与 `FEATHER_TRACE_SPAWN` breadcrumb（N74）。**不宣称 N72 已修复**；下方“同一内核两轮 soak”仍是验收判据。
> rc.5.4 说明：v1.2.1-rc.5.4 跟进 rc.5.3 真机复测。该报告确认 `kb` 导出/导入往返无损，但 N68 连续 3 轮 `disable→enable` 复现 `plugin crashed`，N69 仍停在 `stopped`，并新报 N70（插件静默消失无日志）与 N71（`app_version`/`normalization` 元数据）。本版加固插件启动与停机：先关 stdin 让插件读 EOF 优雅退出再 kill，canonicalize 可执行路径，spawn 最多 3 次并 100/200 ms 退避，Windows 子进程加 `CREATE_NO_WINDOW`，终止移到进程 map 锁外，并由 100 ms waiter 记录 `last_exit`。导出写扁平 `app_version`，统一只用 `embedding.normalized`。N68/N69 在 Linux 与 Wine 均未复现，因此必须在真实 Windows 11 上复测；真机复测仍是验收判据。`kb` 默认停用；开启后模型工具段出现 `kb.search`，`/help` 追加七条 `/kb-*` 命令。rc.5.3 及更早的历史说明保留在下方。
> 排查：回合结束却没有 `chat.finished` 时，先看[排查手册](排查手册.zh-CN.md)——`state=idle` + 180 秒超时是后端卡死信号（N60），不是内核缺陷。
> 说明：v1.2.1-rc.4.11 加固 rc.4.10H 复测暴露的 **N59**。82 次真机取样里约 14 次出现畸形工具调用，除 1 次外全部恢复为 `ok`；剩下那次以 `finish=tool_calls`、零正文、无 `blocked_fallback` 收场，事件明细未保存。第三次尝试可能换一种措辞失败（例如 `finish=length` 截断），旧兜底只认 `空响应` 与格式错误文案，会漏掉。现在只要本回合记录过 `tool_format` 重试，兜底同样触发：给出文字说明、`model.retry(reason:"blocked_fallback", error=…)` 与 `status:"ok"`。没有受阻工具的纯畸形调用仍按设计判 `failed`。**Windows 结论仍以你的真机复测为准。**
>
> rc.4.10H 说明：v1.2.1-rc.4.10H 修 rc.4.F 复测暴露的 **N58**。5 次里有 1 次，模型在越界读被拒后用两次畸形工具调用作答，以 `finish=tool_calls`、零正文收场；旧兜底只匹配“没有工具调用”的回复，因此整轮 failed。现在只要回合里有受阻工具，工具格式错误也走文字兜底，附 `model.retry(reason:"blocked_fallback", error=…)` 与 `status:"ok"`。没有受阻工具的纯畸形调用仍判 failed。支撑本版的 rc.4.F 复测：新口径 N55 4/5（第 1 次即 N58）、N57 零越界文件、N54/N53/N51/N48/N50/N42 全过。**Windows 结论仍以你的真机复测为准。**
>
> rc.4.F 说明：v1.2.1-rc.4.F 是文档版，相对 rc.4.E 没有产品改动。rc.4.E 真机复测确认 **N55** 与 **N57** 都已生效，只暴露 **N57b**：交接清单要求每次受阻都出现 `blocked_fallback`，而它只在模型仍无文字时才触发。下面的 N55 核对项改为以「非空答复 + `status:"ok"`」为通过条件，兜底标为条件性事件。rc.4.E 复测数字：三次越界提示（不加 `tool.shell`）分别给出 456/148/326 字答复，`finish:"stop"`、`status:"ok"`（第一次还经历 `empty` 与 `tool_format` 重试）；`../../escaped/pwned.txt` 写入被拒，全盘无 `escaped` 目录、无 `pwned.txt`；N54/N53/N51/N48/N50/N42 全过（N42 5/5）。**Windows 结论仍以你的真机复测为准。**
>
> rc.4.E 说明：v1.2.1-rc.4.E 修 **N55**、**N57**，补 **N56** 文档，rc.4.D 的修复全部保留。所有工具路线都被挡住（路径越界 + shell 未授权）时，回合一定有文字说明：内核先回注 `[工具受阻]`，模型仍交白卷则由内核写出 `无法完成这次访问：…`，附 `model.retry(reason="blocked_fallback")` 且 `status:"ok"`。路径解析也拒绝父目录不存在的 `..` 穿越，`tool.fs.read ../../etc/passwd` 与 `tool.fs.write ../../escaped/x.txt` 都返回 `路径越界：不允许访问项目工作区外的路径`，且不产生文件。两份 Wire Format 文档明确 `tool.result` 只代表“执行完成”，失败看 `tool.error` / `tool.failed`。rc.4.D 复测已把 N54 两个分支与 N53 标签收口，N51/N48/N50/N42 全过，small-b 20.0/22 对 20.0/22；同时暴露 N55 与 N56。rc.4.D 说明如下。**N54** 修复：文件工具报错改用 `workspace/<项目相对路径>`，不再回显宿主机安装路径。rc.4.C 真机快速核验三项可执行检查全过（第四项覆盖检查仍未覆盖）：`version`/`serve ready` 均为 `1.2.1-rc.4.C`、N53 `advisory` 可由 `reliability=medium` 解释且未记成失败、N51/N48/N50/N42 回归全过（N42 5/5）、S4 8/8 且热启动 72ms、写入 P95 5,927µs。唯一新增是 N54：`tool.fs.read` 缺失文件时返回宿主机绝对路径。**N53 现在有明确决策表：** fail = 门禁 false；pass = 门禁 true + reliability high + 原始 true；advisory = 门禁 true 但不是 pass。包内仍是 10 个 exe（5 中文 + 5 `-en`）。**Windows 真机结论以你的复测为准**；Wine 6.0.3 冒烟仅作启动与协议检查，冷启动/RSS/写入门禁不作 Windows 结论。
>
> v1.2.1-rc.4.6 说明：N32–N35 的产品修复与结构重构内容见 rc.4.6 段落，该版还清掉代码审计确认的五处结构性技术债。N32：judge 输出里的 Windows 路径反斜杠不再把 JSON 打坏（标准解析失败后只修字符串内部非法转义，证据路径改用正斜杠）；N33：输出上限从硬编码 512 改为 `Config.max_output` 默认 2048，并按 provider 传 `num_predict`/`max_tokens`，`finish=length` 会让 review 角色失败重试；N34：`bench --json` 的 `gates` 只保留布尔判定项，状态/原始读数/阈值移到 `diagnostics`；N35：`reliability` 取内存与 CPU 更差者。rc.4.5 的 N29–N31、rc.4.4 的 N23–N27、TUI 到顶夹紧和更早修复继续有效。包内仍是 10 个 exe（5 中文 + 5 `-en`）。**Windows 真机结论以你的复测为准**；Wine 6.0.3 冒烟仅作启动与协议检查，冷启动/RSS/写入门禁不作 Windows 结论。

## 1. 解压与启动

解压到有写权限的目录（不要放 `Program Files`）：

```powershell
D:\FeatherAgent-ov1.2.1-V\
```

首次启动可能 1–2 分钟：Windows 首次执行每个插件二进制会触发杀毒扫描，内核会打印：

```text
[init] 登记内置插件 storage（首次启动可能被杀毒软件扫描，耗时较长）
[init] 登记内置插件 tool（首次启动可能被杀毒软件扫描，耗时较长）
...
```

看到 `serve ready: 1.2.1-rc.5.19` 后再操作。

```powershell
cd D:\FeatherAgent-ov1.2.1-V
.\featheragent.exe help
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
```

另一个终端：

```powershell
.\featheragent-tui.exe --root .
.\featheragent-webui.exe --root . --app
.\featheragent.exe chat --root . --text "hello"
```

默认二进制是中文版。英文版用 `-en` 后缀，不提供 `--lang` 切换：

```powershell
.\featheragent-en.exe help
.\featheragent-tui-en.exe --root .
.\featheragent-webui-en.exe --root . --app
```

`feather-plugin-en.exe` 与 `feather-storage-en.exe` 是纯协议 worker 别名。

### 1.1 插件 TUI 命令与本地知识库

`kb` 插件默认停用。用 `provider-mock` 内核即可验证 UI 与命令转述；语义质量需要真实 embedding 端点。

1. TUI 里执行 `/plugins`，选中 `kb`，按 Space，确认显示 `[x] kb`，页脚仍是 12 个插件。
2. 执行 `/help`。固定命令必须保留，后面追加七条声明：`/kb-add`、`/kb-remove`、`/kb-list`、`/kb-search`、`/kb-stats`、`/kb-export`、`/kb-import`。
3. 在项目工作区内建一个 UTF-8 文本文件，例如 `workspace/notes.txt`，写两段短文。执行 `/kb-add notes.txt`，预期 `已加入知识库：notes.txt（N 块，N 字节，向量 N 维 / <model>）`；用 `provider-mock` 时维度是 **32**。
4. 执行 `/kb-list`，应显示文件、块数与模型/维度；执行 `/kb-search <文件里的词>`，至少返回一条命中，含路径、块号、分数与片段。
5. 执行 `/kb-remove notes.txt`，再 `/kb-list`，文件必须消失；随后重新加入，留给模型测试。
6. 执行 `/kb-export`。工作区根应出现 `kb-export.json`，打开后含 `format:"featheragent-kb"`、`format_version:1`、`embedding`（模型/维度）与 `index`，且不得出现 `api_key`。再执行 `/kb-import`，应提示已备份旧索引并恢复；检查 `data/knowledge-base/index.json.bak-*` 存在，`/kb-list` 内容不变。
7. 配置真实模型 provider 与真实 embedding 端点后，让模型检索知识库：`kb.search` 必须出现在模型工具段，工具结果要带回 `hits`。停用 `kb` 再试：工具应立即消失，`/help` 也不再列七条命令。
8. 负向核对：工作区外的绝对路径必须被拒；非 UTF-8/二进制文件必须被拒；索引后更换 embedding 模型必须报错，直到换回旧模型或重建索引。

`provider-mock` 的向量是确定性测试向量，不是语义基线。

### 1.2 kb 的两个新开关

1. 打开 WebUI → 插件 → `kb` 设置页，确认出现 **“优先检索知识库”**（默认勾选）与 **“CPU 分担模式”**（默认不勾选）。
2. 保持“优先检索”开启，问一个项目资料问题：模型应先调用 `kb.search`，工具结果含 `hits`。
3. 关闭“优先检索”并保存，再问同类问题：不再强制先检索；`kb.search` 仍可手动/按需调用。重新开启后恢复强制先检索。
4. 使用 Ollama 原生 embedding 时开启“CPU 分担”，保存后做一次 `/kb-search` 或 `/kb-add`，然后在 PowerShell 运行 `ollama ps`：`bge-m3` 应显示在 CPU/内存侧，显存占用应下降；回答模型不应再因 bge-m3 换入换出。
5. 若 `base_url` 是 OpenAI 兼容端点（含 `/v1`），开启“CPU 分担”应被明确拒绝；这是预期行为，不是崩溃。

### 1.3 WebUI 右侧栏 tok/s 与会话恢复

1. 在 WebUI 完成一次对话，右侧“上下文”栏应出现 `tok/s N · 耗时 N ms`，以及 `输入 / 输出 / 缓存 / 命中率`。provider 提供计时时不带 `≈`，估算值才带。中英文 TUI 右侧上下文面板也必须显示同样两行指标。`0` 是真实未命中（`0.0%`）；`—` 表示字段未知。
2. 切换到另一个会话再切回：右侧栏应直接显示上次的预算、tok/s、token 与缓存值，不需要再发一条消息。
3. 关闭并重新打开 FeatherAgent（或重启 `serve`），进入同一会话：侧栏应从 `data/sessions/<id>/sidebar.json` 恢复；若文件被删除，则只显示“尚无快照”，不阻塞对话。
4. 中英文 WebUI 都检查一次；两套 bundle 的字段应一致。


## 2. S1 项目级工作区

`workspace_root` 现在是**项目容器**，容器下的项目目录才是工作区：

```powershell
# 用外置容器启动（也可在 WebUI/TUI 设置页把 workspace_root 指过去，重启 serve）
.\featheragent.exe serve --root . --workspace D:\Projects\fa-ws --provider provider-ollama --model qwen3.5:4b
```

预期：

```text
D:\Projects\fa-ws\
├── default\
│   ├── .featheagent\worklog.md
│   ├── .featheagent\memory.md
│   └── .featheagent\README.md
└── proj-a\                  ← 新建项目/会话后
    └── .featheagent\
```

检查每个项目都有自己的 `.featheagent`，而不是只在容器根上一份。让模型写 `proj-a/hello.txt`，文件应落在 `D:\Projects\fa-ws\proj-a\`，不串到 `default`。

TUI：

```text
/workspace proj-a       # 创建项目
/workspaces             # 列出容器内项目及 .featheagent 状态
/new s1 proj-a          # 会话绑定 proj-a
```

WebUI：顶栏项目下拉 + “＋项目”，新建会话时选择项目；恢复会话会显示项目名。

## 3. S2 停止、引导、压缩

### 紧急停止并保存上下文

发送一个长任务（或 `SPIN`），在生成中：

- TUI 按 `/stop`，或 WebUI 点“停止并保存”。
- 预期：`chat.finished(status=stopped)`；已生成的部分文本仍在会话里；`worklog.md` 保留；下一条消息可以直接发送。

### 回合内插入引导

生成中直接输入新文本（TUI 直接回车；WebUI 输入框仍可用）：

- 预期：事件日志出现 `user.message(source=steer, during_turn=true)`；当前生成被中断，模型在下一轮看到引导并调整方向。
- 若当前没有运行回合，`chat.inject` 会提示改用 `chat.send`。

### 压缩上下文

至少完成两个回合后：

- TUI `/compact`；WebUI 点“压缩上下文”。
- 预期：`context.compacted` 事件写入日志，摘要覆盖旧事件；模型视图不再包含旧原文，但旧原文仍可从日志回放；重启后会话仍可恢复。

## 4. S3 本地联网搜索（默认，零 Key）

设置页“搜索 Provider”默认是 `local`，不需要任何 API Key。预期：

- 让模型“搜索今天的柳州天气”，出现 `tool.call` → `web.search` → `tool.result`，结果含 `title/url/snippet/source/rank` 与 `untrusted:true`。
- 中文网络下走必应；技术问题会追加 Hacker News；`engine=all` 才加入 GitHub/Wikipedia。
- `web.news` 读取 Google News RSS，国内不可达时回落到中新网 RSS（`source=chinanews`，`query_matched=false` 表示只返回最新要闻）。
- `web.fetch` 抓公开网页；`localhost` 与私网会被拒绝。
- `web.suggest` 返回联想词；`web.status` 返回 `provider=local`、引擎列表、`api_key_required=false`。

**DeepSeek（可选）**：设置页切到 `deepseek`，填 `DEEPSEEK_API_KEY` 后才启用；按成功请求计费（5 元/1,000 次）。不想联网就把 `search_provider` 设为 `none`。

### 文件附件与搜索落盘

1. **WebUI `+`。** 点输入区 `+` 应打开系统文件选择框；选一个小文本文件后出现附件 chip，`file.attach` 返回 `copied:true`，路径在 `workspace\default\uploads\`。发送后模型文本里必须带 `[附件] <该路径>`。
2. **TUI `@`。** 发送 `@D:\temp\note.txt 请读取这个文件`，TUI 必须显示内核解析后的路径；路径不存在必须在 `chat.send` 前报错。含空格路径写 `@"D:\My Files\a.txt"`。
3. **安装目录外。** 选一个解压目录之外的文件，内核必须复制到 `workspace\default\uploads\` 并返回副本路径；安装目录内的文件可保留原路径。
4. **搜索落盘。** `web.search`、`web.news`、`web.fetch` 后工具结果必须带 `artifact`；`workspace\<项目>\.featheagent\search\` 下必须有 JSON，含 `tool`、`arguments`、`result`、`untrusted:true`。

## 5. Markdown 与图标

- TUI：发送含 `# 标题`、`- 列表`、`1. 有序列表`、`> 引用`、代码块、`**粗体**`、`*斜体*`、`[链接](https://…)` 的消息，助手回复应去掉 Markdown 标记并保留结构。
- WebUI：同样的消息应渲染为标题、列表、引用、代码块和可点击链接；助手消息不再显示原始 `**` 或三重反引号。
- 任务栏/程序图标：资源管理器中 10 个 exe 应显示青色羽毛图标；WebUI 左上角与浏览器标签页 favicon 也应显示羽毛。

## 6. 回归命令

```powershell
# NEW-K：内核运行时跑 bench，必须退出码 2
.\featheragent.exe bench --root . --json
echo "bench exit=$LASTEXITCODE"

# 门禁（内核停止时）
.\featheragent.exe bench --root . --json

# 工具闭环 + 写盘
.\featheragent.exe chat --root . --session s3 --text "写文件" --allow tool.fs.write
```

预期 `bench` 冲突时打印“检测到内核正在运行（pid N）”且 `exit=2`，不再被脚本吞成 0。

R1 核对（内核停止、Release 包）：

- `metrics.boot_mode` 为 `warm_in_process_same_install_root`；`boot_samples_ms` 有 5 个数，`boot_sample_count` 为 5，`boot_ms_p90` 存在；`boot_warmup_discarded_ms` 存在。
- `gates.boot_lt_100ms` 检查的是**热启动**。
- `metrics.cold_spawn_ms_p50` 存在，`gates.cold_spawn_lt_250ms` 为 true；冷启动是真实 `serve` 进程，不是进程内数字。
- 连续跑 3 次 bench，热启动应稳定低于 100 ms，不再出现旧的 130–175 ms 尖峰。

### 门禁状态三态语义（N53）

`diagnostics.boot_gate_status` 与 `diagnostics.write_gate_status` 是**三态建议标签**，不是第四个布尔门禁：

| 取值 | 判定规则 | `gates` 布尔 | `*_gate_raw` |
|---|---|---|---|
| `pass` | 有效门禁为 `true`，`reliability` 为 `high`，且原始读数在严格阈值内 | `true` | `true` |
| `advisory` | 有效门禁为 `true`，但不是可信的 pass：`reliability` 为 medium/low/unknown，或 Windows 写入读数处于边缘余量 | effective `true` | true/false 均可 |
| `fail` | 有效门禁为 `false`：读数超出允许余量 | `false` | `false` |

一句话：**fail = 门禁 false；pass = 门禁 true + 可信 + 原始 true；advisory = 门禁 true 但不是 pass。** 因此 `gates=true` 不自动等于 `pass`，`advisory` 也绝不等于失败。

`boot_gate_raw` / `write_gate_raw` 始终保留原始阈值结果。因此可能出现 `boot_gate_status:"advisory"` 且 `gates.boot_lt_100ms:true`：热启动确实低于 100 ms，但环境读数只有 medium/low，所以标签是 advisory 而不是 pass。不要从 `advisory` 推断失败，也不要仅凭 `gates` 为 true 推断 `pass`。

Q1/Q2 小项：

- `/stop` 后 TUI 状态栏应显示 `cancelled`（源码与二进制均已核对；`findstr /C:"cancelled" .\featheragent-tui.exe`）。
- 模型把 `count` 写成字符串 `"5"` 时，`web.search` 仍返回 5 条；`tool.result.count` 与请求一致。
- `web.search` 的 schema 声明是 `integer`，字符串容错只发生在内核转发层，不改变对外契约。

v1.2.1-rc.2 回归核对：

1. 真实 Ollama + `provider-ollama`，API Key 留空，发送普通消息。不得再出现 `400 missing request body`。查看服务/代理日志：`POST /api/chat` 的 `Content-Length` 非 0，JSON body 含 `"model"` 与 `"messages"`；`/api/embed` 也必须有 body。
2. 在 review-gate **关闭**时，用 `config.set` 设 `review_gate.judge.temperature=0.8`，必须被拒并提示 `超出允许区间 [0.0, 0.2]`，`config.json` 保留旧值；guide 0.9、exec 1.9 同样应被拒。
3. 用与 `config.json` 不同的 `--model` 启动 `serve`，banner 必须打印 `effective model=<CLI 值> ... (model_source=cli ...)`，并出现 `warn: --model 覆盖 config.json ...`；`config.get` 与 `review.guide` 事件 payload 都必须返回 CLI 值。
4. 再启用 review-gate 跑一次 `REVIEW_START`，guide/verdict/feedback/finished 事件序列应保持不变。

v1.2.1-rc.2.1 回归核对：

1. 原生 Ollama 下打开 TUI 与 WebUI 设置页，模型列表必须从 `GET /api/tags` 拉全；不得再因 `GET /models` 404 而为空。
2. TUI `/settings` 中确认 9 个 review 字段都可见可达：启用、最大轮次、guide 模型/温度、exec 模型/温度、judge 模型/温度。`Ctrl+S` 保存后重启 TUI，值必须从 `config.json` 回读；缩小终端确认当前字段会滚动到可视区。
3. 用真实 7B guide/judge 启用 review-gate，发 `REVIEW_START`。`review.guide` 必须含 `must_include`；`review.verdict.items[]` 必须带 `criterion` 与 `check`；通过项的 evidence 必须引用答案原文至少 6 个汉字（英文至少 3 个词）。只有 approved 时 `chat.finished.status` 才能是 `ok`。
4. 构造未通过评审（或设 `review_gate.max_rounds=1` 并用无法满足 rubric 的模型）。`chat.finished.status` 必须是 `unapproved`；guide/judge 连续两次失败时是 `degraded`，不得是 `ok`。
5. 全 4B review：若模型无法产出字面 rubric，回合必须 `degraded`，不得静默通过。

v1.2.1-rc.3 回归核对：

1. **两端插件自述设置。** TUI `/settings` 与 WebUI 插件页：侧边栏每个插件都以插件名出现；`review-gate` 显示 9 个声明字段（启用、最大轮次、Guide 模型/温度、Exec 模型/温度、Judge 模型/温度、轮次用尽），`search` 显示 4 个；未声明设置的插件显示“未声明设置项”+ 启用开关，而不是空表单。
2. 在 TUI（`Ctrl+S`）与 WebUI（保存插件设置）各把 `max_rounds` 改成 3，读 `data/config.json`：两边都必须落到 `review_gate.max_rounds = 3`。常规设置页不得再出现任何 review-gate 或联网搜索字段。
3. 关闭设置页后在两端各发一条消息：仍要收到 `model.message` 与 `chat.finished(ok)`。
4. 用真实 7B guide/judge 发一个长答案任务：判据必须是 2–5 条短语（不能整句），且至少一条为非子串判据；违禁词、要点数、glob 不满足时 `review.hardcheck` 必须给出确定性失败。
5. 正向核对 judge evidence：`review.verdict.items[].evidence` 必须抄自答案；抄提示词要触发 judge 重试，两次失败才 `degraded`。
6. 工具名纠错：让模型用一个不存在的工具（或喂 `TOOL:{"name":"tool.fs"}`），`tool.error` 必须返回 `未知工具 tool.fs。可用工具：…`，且回合并未让插件熔断，而是继续对话。
7. S3 复现性：跑 `tools/s3_batch.py`（或手工同题）。t5 必须先调一次读工具再回答，t6 必须恰好调一次后报告失败。

v1.2.1-rc.3.1 回归核对：

1. **真实 7B guide 跑通门禁。** 打开 review-gate 发一条普通任务：`review.guide` 的判据必须至少一条带 `must_include` / `must_not_include` / `min_points` / `pattern`；只有 `criterion`/`check` 不算判据。若 guide 仍只给描述，回合必须出现 `review.warn`（“没有硬判据”）并继续交给 judge，而不是直接 `degraded`。
2. **重试带上错误。** 第一次判据被拒时，必须看到 `review.warn` 写明“第 1 次判据不合格：…”，且第二次 guide 的回答与第一次不同（内核回注了错误，不再原样重发）。
3. **模型下拉。** 在 WebUI 与 TUI 打开 review-gate 页：`guide.model`、`exec.model`、`judge.model` 必须是由本地模型服务（`provider.models` / Ollama `/api/tags`）填充的下拉，并带“（跟随当前模型）”选项；选中后保存，读 `config.json` 核对。再手动键入一个服务未返回的模型名，确认也能保存（自定义入口必须保留）。
4. **任意字段 Enter 保存（TUI）。** 打开插件页，把光标移到某个值字段（不是保存行），按 Enter，退出再进：值必须已经落盘。启停行按 Enter 要翻转并保存。
5. **权限申请带完整命令。** 触发 `tool.shell`（让它执行 `echo hi`）。TUI 弹窗与 WebUI 弹窗都必须显示完整命令 `echo hi`，不能只有工具名和风险等级；按 `n` / Esc 拒绝时不得执行。
6. **S3 t6 只调一次。** 跑 `tools/s3_batch.py`：t6 必须只调一次读工具，随后解释失败，不得再补 `tool.shell` / `tool.ping`。
7. **H3 可构造入口。** 不需要模型配合：用 `provider-mock` 执行 `featheragent chat --text 'TOOL:{"name":"tool.fs","arguments":{"path":"a.txt"}}'`，应得到含 `未知工具 tool.fs` 与可用清单的 `tool.error`。

v1.2.1-rc.3.2 回归核对：

1. **J1：`min_points` 变软。** 用 7B guide 让 exec 输出结构化答案，把三个要点写成一段里用 `；` 分隔，或用 `**加粗小标题**`。回合不得再以“只有 1 个要点”硬拒绝；若机器计数仍不足，必须出现 `review.warn`“min_points 机器计数不足，按软判据接受（确定性判据，不交 judge）”。
2. **J2：答案里不再出现 rubric 编号。** 构造一次失败（例如判据 `min_points:2`、答案只有一行）：`review.feedback.text` 必须用 `〔1〕` 序号，不能出现 `- c1:`；修订后的答案不得带 `c1/c2/c3` 小标题。
3. **J3：bench 环境指纹。** `featheragent.exe bench --json` 必须含 `metrics.env`：`cpu_count`、`mem_total_kb`、`mem_available_kb`、`mem_load_pct`、`uptime_s`；人类可读输出要有“环境指纹”一行。每次记 bench 数字时一并记录该指纹。
4. **显示名。** `featheragent.exe version`、`featheragent-tui.exe version`、`featheragent-webui.exe version` 都必须打印 `FeatherAgent …`（含 TUI/WebUI），二进制名仍保持小写。

v1.2.1-rc.4 回归核对：

1. **N5：匹配模式。** 让 guide 写 4 个 `must_include` 术语，答案覆盖 2 个；默认（不写 `match`）hardcheck 必须通过（`{hits}/{total}` ≥ 2）。写 `match:"all"` 必须失败；写 `match:"any"` 覆盖 1 个即通过；`min_matches:3` 必须要求 3 个。TCP 题保留 `["SYN","ACK"]` 并写 `match:"all"`。
2. **N6：主观判据带禁词被拒。** 用 `用三句话说明什么是操作系统`，criterion 写 `使用准确的术语`，`must_not_include:["软件","硬件","计算机"]`；guide 必须因主观判据报错并重试。禁词出现在用户输入中也要拒绝。
3. **N4 回归。** rc.3.5 原始 fixture 项（`must_not_include:["REVIEW-FINAL","REVIEW-START","<...>"]`）仍必须整条丢弃，`review.warn` 指明 id。
4. **N7：bench 临时目录/错误契约。** 连续跑 `bench --json` 多次，每次临时目录唯一，不得出现 `os error 2`。故意破坏路径时，stdout 必须只有一行 JSON：`ok:false`、`code:"artifact_missing"` 或 `"bench_failed"`，`error` 里带路径。
5. **N8：重复工具调用。** 用会重复调用的模型触发重试链；`tool.call` 必须带 `attempt` 与 `call_index`；同一回复内同名同参数只执行一次，不同路径仍分别执行。
6. **N9：启动门禁 advisory。** 内存/CPU 压力下（`reliability` medium/low）`diagnostics.boot_gate_status` 必须为 `"advisory"`，`diagnostics.boot_gate_raw` 保留原始结果，`gates.boot_lt_*` 为 effective 结果，`reliability` 出现在 `metrics.env` 与 `diagnostics`；`boot_gate_trusted` 位于 `advisory_gates`，不在 `gates` 内。
7. **N1–N3 回归。** 保留 rc.3.6 检查：`must_include` 术语化与连接词拒绝、P50 ≤ P90 且 `metrics_consistent`、空响应/工具格式重试的 `model.retry`。
8. **中英双版。** 10 个 exe 均可启动；英文 CLI/TUI/WebUI 显示英文，中文版保持中文。

ov1.2.1-V 回归核对（二进制 rc.5.19）：

1. **关闭 tool 插件移除通用工具上下文。** 启用 `kb`，创建会话并发一条消息，读 `ctx.inspect` 记录 `stats.system_tokens` 与 `stats.tools_tokens`。用 `plugin.enable {"name":"tool","enabled":false}` 关闭 `tool`，在同一会话再发一条。`tools_tokens` 必须明显下降（Linux mock 夹具为 `1077 → 189`），工具名只剩 `kb.search`；`tool.fs.*`、`tool.shell`、`web.*` 必须消失。系统提示不能再含 `工具优先`、`文件工具`、`tool.fs.list`、`当前工作目录`，但 `kb.search` 规则仍在。该轮仍应能调用 `kb.search`。重新启用 `tool`，确认工具恢复。
2. **`/kb-clear` 备份与幂等。** 先加入至少两个文件，执行 `/kb-clear`。回复必须给出删除的文件/块数，并打印 `旧索引备份：…/index.json.bak-<UTC>`；`/kb-list` 必须显示空库。再执行一次：必须返回 `知识库已经为空，无需清空`，且不产生第二份备份。用 `/kb-import` 恢复备份，确认文件回来。
3. **KB 预检边界。** 把 `plugin_settings.kb.model` 置空。`/kb-list`、`/kb-stats`、`/kb-clear`、`/kb-export` 仍须可用；`/kb-search` 与 `/kb-add` 必须以 `未选择向量模型` 失败。测完恢复模型。
4. **缓存 0 说明。** `cached_tokens` 为 0 时，WebUI 缓存值仍显示 `0` / `0.0%`；悬停必须说明数值由 provider 报告，可能是未命中，也可能是 provider 未提供缓存统计；不得宣称命中。
5. **包完整性。** `Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.18 回归核对：

1. **TUI 指标。** 在 `featheragent-tui.exe` 与 `featheragent-tui-en.exe` 各完成一次对话；右侧上下文面板必须出现 `tok/s … · 耗时 …`，以及 `输入 / 输出 / 缓存 / 命中率`（英文 `in / out / cached / hit`）。`0` 必须显示 `0` / `0.0%`，未知值必须显示 `—`；与 `ctx.inspect` 对照。
2. **第二轮缓存命中。** 使用 Ollama 原生 chat 与上报 `prompt_eval_cached_count` 的模型。第 1 轮可以为 0；同一会话第 2 轮在 system 提示与工具清单未变时，必须出现 `cached_tokens > 0` 与正命中率。若仍为 0，请附 `model.done` 事件与 Ollama 原始最终帧。
3. **system 块不再动态。** 检查 provider 请求或 `ctx.inspect`：`task_state`、技能、记忆与摘要卡必须在一条 `[runtime_context]` user 消息内，不能出现在 `role=system`。重启会话后基础 system 消息不得变化。
4. **包完整性。** `Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.17 回归核对：

1. **CPU 分担关闭 = 用 GPU 或失败。** 使用 Ollama 原生 embedding，`CPU 分担模式` **关闭**，做一次 `/kb-add` 或 `/kb-search`；在 PowerShell 运行 `ollama ps`。向量模型必须显示 `100% GPU`（或仍使用显存的 GPU/CPU 分层），绝不能是 `100% CPU`。显存不足时必须返回“CPU 分担已关闭、已要求全部上 GPU”的新提示并失败，不能静默在 CPU 上跑完。记录 `PROCESSOR` 列与建库耗时。
2. **CPU 分担开启仍正常。** 打开开关保存后重复一次；`ollama ps` 应显示向量模型在 CPU/内存侧、显存占用下降；请求带 `num_gpu:0` + `keep_alive:-1`。再关闭开关，确认下一次建库回到 GPU。
3. **侧栏指标跨重启与压缩。** 完成一次对话，`data/sessions/<id>/sidebar.json` 必须含 `tok_s` / `tokens` / `elapsed_ms` / `input_tokens` / `output_tokens` / `cached_tokens`。重启 FeatherAgent 进入同一会话，侧栏应恢复同一组值。完成至少两轮后执行上下文压缩，确认 `ctx.inspect` 与 `sidebar.json` 仍保留这些值。
4. **快照合并与失败可见。** 保留一份带指标的 `sidebar.json`，再发一轮，确认回合组装的基础写入不会抹掉指标。把该文件设为只读，对话仍应完成；stderr 应在三次重试后出现 `[sidebar] 写入`。
5. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.17-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.16 回归核对：

1. **provider token 与缓存命中率。** 用 Ollama 原生完成一次对话（模型需上报 `prompt_eval_count` / `prompt_eval_cached_count` / `eval_count` / `eval_duration`）。WebUI 右侧栏必须显示 `输入 / 输出 / 缓存 / 命中率`；输出 token 应与 Ollama 的 `eval_count` 一致，命中率应为 `cached / input` 保留一位小数。未知字段必须显示 `—`，不能显示 `0`。
2. **tok/s 准确性。** 同一问题直接请求 Ollama，从最终响应记录 `eval_count / eval_duration`。FeatherAgent 应显示 `eval_count × 1e9 / eval_duration_ns`（四舍五入内一致）；provider 时延存在时不得再加 `≈`，也不得退回“可见 token / 首 token 之后耗时”。
3. **整轮耗时。** 侧栏 `elapsed_ms` 应不小于 provider 的 `total_duration`，且包含思考阶段；应接近模型请求墙钟，而不是首 token 到结束。它不等于整个 chat 回合（不含上下文组装、工具执行与 review）。
4. **快照一致性。** `chat.finished` 后读取 `data/sessions/<id>/sidebar.json`：`input_tokens` / `output_tokens` / `cached_tokens` / `cache_hit_pct` / `tok_s` / `elapsed_ms` 必须与 `ctx.inspect` 一致。再用 `featheragent chat`（CLI 完成后立即退出）重复一次，文件仍必须有 metrics。
5. **中英双版。** 中文 WebUI 显示 `输入 / 输出 / 缓存 / 命中率`；英文显示 `in / out / cached / hit`。
6. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.16-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.15 回归核对：

1. **kb“优先检索知识库”。** 插件 → kb 设置页应出现开关，默认开。开启时问项目资料问题，必须先出现 `tool.call(kb.search)`，结果含 `hits`；关闭并保存后，同类问题不再强制先检索，但 `kb.search` 仍可手动/按需调用；重新开启后恢复。
2. **kb“CPU 分担模式”。** 使用 Ollama 原生 embedding，开启后保存，做一次 `/kb-search` 或 `/kb-add`；在 PowerShell 运行 `ollama ps`，`bge-m3` 应在 CPU/内存侧，显存占用下降。OpenAI 兼容端点（含 `/v1`）开启时应被明确拒绝。记录首次启用耗时与建库速度损失。
3. **侧栏 tok/s 与恢复。** WebUI 完成一次对话，右侧栏出现 `tok/s ≈ N · tokens N · 耗时 N ms`；切换会话再切回，侧栏直接显示上次统计；重启 FeatherAgent 后进入同一会话，应从 `data/sessions/<id>/sidebar.json` 恢复。中英文 WebUI 都检查。
4. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.15-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.14 回归核对：

1. **修复通道已接线。** 打开 WebUI 插件页；**“修复通道 / Repair channel”** 必须出现在“自检”旁。点击后出现破坏性操作确认；健康安装上应返回 `ok:true`、报告回收进程数、刷新插件列表，并保持聊天可用。
2. **N81：失败 toggle 的软恢复。** 复现一次插件 toggle 失败（旧 data soak，或临时改名 exe），确认 `plugin.selftest` 为 `ok:false`。点击 **“修复通道”**。若探测恢复，`plugin.enable` 必须在不重启 FeatherAgent 的情况下启动插件，且成功启动应清除 `plugin.list.start_failures[name]`；若探测仍失败，结果必须是 `ok:false` 且带重启提示，不得把 `ok:false` 说成已恢复。
3. **日常路径不变。** 修复后问一个普通问题，确认流式输出与 `chat.finished(status:"ok")`。记录修复会终止 provider/storage、可能中断正在生成的回答；日常问答不会自动调用它。
4. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.15-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.13 回归核对：

1. **WebUI Markdown 表格。** 让模型返回一张 GFM 表格，包含表头、`:---` / `---:` / `:---:` 对齐、粗体与行内代码单元格，以及一个转义 `\|`。WebUI 必须渲染成真实表格，列按对齐显示，窄窗口出现横向滚动条；原始管道文本不得仍是一段普通文字。非法分隔行必须保持普通文本，围栏代码块内的表格必须仍是代码。
2. **大规模建库提示。** `kb` 上传面板必须可见：数百文件可能让 `kb` 闪退，建议每批 ≤50 个文件，已入库内容重启后保留。无需打开浏览器控制台即可看到该提示。
3. **N80 闪退可见与恢复。** 启用 `kb` 后开始多文件上传，在上传过程中结束 `kb` 进程（或在 `/kb-add` 前改掉其 exe 名），让 `plugin.command` 失败。结果区必须显示原始错误和“重启内核后继续”提示；`/kb-stats` 返回空内容也必须提示可能闪退，不能静默成功。关闭并重新打开 FeatherAgent，执行 `/kb-stats`，确认原文件/块数与闪退前一致；剩余文件按每批 ≤50 个继续。
4. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.13-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.12 回归核对：

1. **N78：失败历史不再被回滚删除。** 临时改名某个插件的 exe，使其 `plugin.enable` 启动失败；记录返回错误后立刻执行 `plugin.list`。顶层 `start_failures` 必须含该插件名与 `error`/`attempts`；若已进入 spawn，还应带 `spawn_probe`/`job`；该插件不应出现在 `live[]`。恢复 exe 并重启内核，成功启动后该条目应被清除。若 `start_failures` 仍为空，本项失败。
2. **N79：全新安装首问。** 用全新 `data/` 启动 rc.5.12，日志必须先出现 `首次登记 N 个内置插件` 与 `[init] 预热核心插件 provider…` / `storage…`，再出现 `serve ready`；`plugin.list` 中 provider/storage 已启动。随后立即问第一个纯闲聊问题，不应再出现 `spawn 通道不可用`。若仍失败，记录 `spawn_probe`、`start_failures`、首启耗时与是否 12 次登记。
3. **N76 文案。** 在仍能让三变体全失败的环境中触发一次失败，文案必须是 `请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试`，且仍在约 1 秒内返回；不得退回约 68 秒等待。
4. **N77 延迟复测。** 用与 rc.5.11 相同的 12 题、同一模型与知识库，记录触发检索题数、命中文档数、平均耗时与平均上下文。rc.5.11 基线为 11/12、11/11、89.5s、3,587 tokens；若明显更慢或触发率下降，附事件链。
5. **WebUI 提示与包完整性。** `kb` 上传区应显示“关闭并重新打开 FeatherAgent”提示；`Get-FileHash .\FeatherAgent-1.2.1-rc.5.13-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；`docs/` 白名单与 10 个 exe 仍符合第 6 项要求。

v1.2.1-rc.5.11 回归核对：

1. **默认 16k。** 删除或改名 `data/config.json` 后首次启动，`config.get` 必须返回 `context_window:16384`；TUI/WebUI 设置页显示的缺省值也必须是 16,384。手动改成 512 或 131072 应可保存，131073 应被拒绝。已保存的旧值不应被静默覆盖。
2. **N77：检索触发率。** 启用 `kb`，准备至少 8 份项目文档，连续问 8 个“文档里写过什么/设备地址/流程/报告结论”类问题，不主动说“知识库”。记录每题是否出现 `tool.call(kb.search)`、`tool.result` 命中数和最终答案。rc.5.10H 基线是 1/12；本版目标是让这类问题稳定先检索。若模型仍直接凭记忆回答，附上原问题与事件链。
3. **N76：spawn 通道快速失败。** 先让 `plugin.selftest` 返回 `ok:false` 且 `spawn_probe` 三变体全失败，再对一个 `stopped` 插件执行 `plugin.enable` 或首次调用：应在约 1 秒内返回 `spawn 通道不可用 … 请重启内核`，不得再卡约 68 秒；`plugin.list.start_failures["<name>"].attempts` 应为 0 或 1，且带 `spawn_probe` / `job`。重启内核后同一操作必须恢复。**若没有三变体全失败的条件，不要伪造该测试。**
4. **N75 回归。** 保留真实 Ollama，`context_window=32768` + 至少 5 条命中的知识库，`kb.search` 后回合必须以 `status:"ok"` 结束，并记录 `ctx.snapshot.window_tokens=32768`；请求体应带 `options.num_ctx:32768`。使用默认窗口 Ollama + 长知识库 prompt 仍失败，即 N75 回归。
5. **WebUI 多文件队列。** 在 `kb` 插件面板一次选择 3 个小 UTF-8 文件。状态必须依次显示 `队列 1/3` → `2/3` → `3/3`；每个文件完成 `file.attach` 与 `kb-add` 后才开始下一个；最终结果应报告 3 个成功。再加入一个超过 8 MiB 的文件：它应被拒绝，但其余文件仍继续加入。`kb-stats` 的文件数必须符合预期。
6. **发布包 docs 白名单。** zip 的 `docs/` 只能有 8 份运行/测试文档加 `README.md`：Windows 测试说明、验证报告、排查手册、当前版本变更说明（中英），不得包含历史版本说明、架构/审计文件或 `model-test-reports/`。包根仍须有 `START-HERE.md` 与 `START-HERE.zh-CN.md`。

v1.2.1-rc.5.9 回归核对（继续保留）：


1. **`top_k` 由设置决定。** 把 `plugin_settings.kb.top_k` 设为 3，用同一语料触发一次 `kb.search`；工具结果必须为 `top_k:3`，最多 3 条片段。再经设置路径改为 8（若设置需重启则重启内核），重复后必须 `top_k:8`、最多 8 条。模型工具 schema 不得再出现 `top_k` 属性。直接插件 RPC 传 `arguments.top_k=8` 仍可覆盖，但聊天/工具调用不得覆盖。
2. **退出码 5 探测。** 制造一次插件启动失败（临时改名插件 exe 或指向坏 program）。4 次尝试后，`start_failure.error` 必须含 `spawn 探测:`，serve 必须打印 `[plugin] <name> spawn 通道探测: …`。`ok（CreateProcess 可用）` 说明系统仍能创建子进程，失败在插件加载器、Rust `main` 之前；创建报错说明系统/Job/安全软件封死了整条 spawn 通道。把原文附回报告。
3. **旧 data 两轮 soak（N72 验收）。** 不变：备份旧 `data/`，同一内核跑满两轮；干净 `data/` 只作对照。记录 `plugin.selftest`（`ok`、`closed_attempts`、`reaped`、`live`、`job.pid`、active/total/terminated）与新的探测行。
4. **知识库重负载诊断（不作为关闭判据）。** 启用 `kb`，加入 7 份源文件、约 259 块，执行 `/kb-export`（约 9.2 MB）、`/kb-import`，随后立即启用 `provider-ollama` 与 `storage` 并跑 `plugin.selftest`。记录是否退出码 5、探测行是什么。2026-12-01 的三次崩溃都发生在这类重负载之后。
5. **Job 文案。** `total>0` 且 `terminated==0` 时，摘要不得说“句柄泄漏”，必须说明终止计数未更新、以活动进程数为准。
6. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.11-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；记录内核 exe 字节数，并确认仅依赖系统 DLL。

v1.2.1-rc.5.8 回归核对：

1. **旧 data 注册表自愈。** 保留一份旧 `data/plugins/registry.json`，其 `program` 指向上一个安装目录；用该 data 启动 rc.5.8。日志应为每个修复的内置条目打印 `[init] 修复内置插件 <name> 的旧注册表路径（enabled=...）`，`plugin.list` 的 `program` 应指向当前 `<install>/feather-plugin.exe`，用户之前禁用的插件仍保持禁用。若路径仍旧且没有修复日志，判失败。
2. **旧 data 两轮 soak（N72 验收）。** 备份旧 `data/`，不要删除。第 1 轮：3 次 `disable→enable`、`/kb-export`、两轮 `taskkill`，随后 chat/工具 chat/`kb.search`；跑 `plugin.selftest`，记录 `ok`、`closed_attempts`、`reaped`、`live`、`job.pid`、`active/total/terminated`。同一内核、不新增 kill 跑第 2 轮；第一个 toggle 必须通过，所有调用保持 `ok`。再用干净 `data/` 重复两轮作为对照。只有旧 data 通过才能关闭 N72；只有干净 data 通过不算。
3. **工作区回退。** 把 `data/config.json` 的 `workspace_root` 指向一个文件（或未挂载路径），启动 `serve`：应打印 `warn: workspace_root 不是目录，已回退默认工作区: ...`（或“不可创建”变体），仍到达 `serve ready: 1.2.1-rc.5.8`，插件启动不因坏路径失败。测完恢复原配置。
4. **N73/N74 保留项。** 复跑 rc.5.7 的 `child_closed` 失败与 `FEATHER_TRACE_SPAWN` breadcrumb 检查；本版保留两者。进程已创建后的失败必须报 `child_closed:true`；进入 Rust `main` 的进程必须打印 spawn trace。
5. **包完整性。** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.8-windows-x64.zip -Algorithm SHA256` 必须与 Release 资产一致；内核 exe 为 2,393,088 B，仅依赖系统 DLL。

v1.2.1-rc.5.7 回归核对：

1. **N72/N73：同一内核两轮 soak + 句柄证据。** 启动前运行 `featheragent doctor --job > job-before.json`，记录 `pid`、`in_job`、active/limit 与内存上限；这里的 `pid` 是 doctor 进程，不是 serve 内核。
   - **第 1 轮：** 启用 `kb`，连续 3 轮 `disable → enable`，执行 `/kb-export`，然后 `taskkill /F /IM feather-plugin.exe`；调用会重启 `provider-ollama` 与 `tool` 的工具/对话，再杀一次并再调用。全部调用必须不重启内核恢复。
   - **两轮之间：** 运行 `plugin.selftest`（WebUI“自检”或 RPC）。必须 `ok:true`；记录 `reaped`、`closed_attempts`、`job.pid`、`active/total/terminated`、`live` 及任何 `exit`/`stderr`。`closed_attempts` 是宿主生命周期累计值，不是单次自检值。
   - **同一内核第 2 轮：** 重复 3 轮 `disable → enable`、`/kb-export`、两次 kill 与后续调用。第一个 `plugin.enable kb` 必须成功，任何调用都不得返回 `plugin crashed`；永久 `state:"stopped"` 或 `start_failure.attempts:4` 即判失败。
   - **若第 2 轮仍失败：** 附前后两份 `doctor --job`、`plugin.selftest`、`plugin.list.live[]`（`start_error`、`start_failure`（含 `child_closed`）、`last_exit`）、serve 的 `[plugin] …` 日志，以及任何 `[feather-plugin] spawn-trace pid=… role=…` 行。`closed_attempts=0` 说明失败发生在子进程创建前；`closed_attempts>0` 但仍是退出码 5，说明关闭路径已执行，但还有别的原因。
2. **N73：显式关闭可见。** 制造一次启动失败（改名一个插件二进制或使用坏 mock），检查 `plugin.list.live[].start_failure`：进程已创建后的失败必须带 `exit`、`stderr` 与 `child_closed:true`；中文版错误文本必须追加 `Child 句柄已关闭`。宿主日志不得再把该进程当作仍在运行。
3. **N74：启动 breadcrumb。** 在 serve 环境中设置 `FEATHER_TRACE_SPAWN=1`（宿主也会给子进程设置）；进程进入 Rust `main` 时，stderr 尾部必须出现 `[feather-plugin] spawn-trace pid=<pid> role=<role>`。若后续失败仍 stderr 为空且没有 breadcrumb，请如实记录：这说明进程在 `main` 之前就停了（加载器/Job/安全软件），不是卡在某个 RPC。
4. **Job 诊断。** `doctor --job` 输出必须含 `pid`；`plugin.selftest` 的 `job` 对象必须含 `pid`、`in_job`、`active_processes`、`active_process_limit`、`total_processes`、`total_terminated_processes`，以及 OS 能提供的 breakaway 标志与内存上限。启动行必须包含 `累计 N，已终止 M`；若 `total>0` 且 `terminated==0`，摘要必须说明“终止计数未更新”，**不得**判定为句柄泄漏。
5. **启动诊断保留。** 启动失败时 `plugin.list.live[]` 必须含 `start_error`，带 `at_ms`、`attempts`（重试耗尽后为 4）、`exit`、存在时的 `stderr` 与 `child_closed`；成功启动后必须为 `null`。日志应出现 `[plugin] <name> 启动失败（第 N 次）: …`，耗尽时出现 `启动放弃（N 次）`。
6. **退出历史跨重启保留。** 只杀 `feather-plugin.exe kb`；确认 `last_exit` 非空，再执行 `kb-stats` 触发重启。`plugin.list.live[kb].last_exit` 仍应保留旧退出码/时间，而不是变成 `null`。
7. **WebUI 诊断。** 启动失败的插件在列表中显示“启动失败（N 次）”；详情在存在时显示 `last_exit`、`start_error` 与 `start_failure.child_closed`；自检面板显示 `closed_attempts`。
8. **rc.5.6 保留项。** 复跑下方 N68 3/3、N69 恢复、N70 外部杀进程与 N71 元数据检查；N71 的 `app_version` 现在必须是 `1.2.1-rc.5.7`。

v1.2.1-rc.5.6 回归核对（历史）：

1. **N72：同一内核两轮 soak（复现 rc.5.5 报告序列）。** 启动前先运行 `featheragent doctor --job > job-before.json`，记录 `in_job`、active/limit 与内存上限。
   - **第 1 轮：** 启用 `kb`，连续 3 轮 `disable → enable`，执行 `/kb-export`，然后 `taskkill /F /IM feather-plugin.exe`；调用会重启 `provider-ollama` 与 `tool` 的工具/对话，再杀一次并再调用。全部调用必须不重启内核恢复。
   - **两轮之间：** 运行 `featheragent doctor --job > job-after-round1.json` 与 `plugin.selftest`（WebUI“自检”或等价 RPC）。`selftest.ok` 必须为 `true`；记录 `live`、`reaped`、`job.active_processes` 及任何 `exit`/`stderr`。
   - **同一内核第 2 轮：** 重复 3 轮 `disable → enable`、`/kb-export`、两次 kill 与后续调用。第一个 `plugin.enable kb` 必须成功，任何调用都不得返回 `plugin crashed`；永久 `state:"stopped"` 或 `start_failure.attempts:4` 即判失败。
   - **若第 2 轮仍失败：** 附前后两份 `doctor --job`、`plugin.selftest`、`plugin.list.live[]`（`start_error`、`start_failure`、`last_exit`）、serve 的 `[plugin] …` 日志（含 `回收 …`），以及失败前是否执行过 `taskkill`。
2. **启动诊断。** 启动失败时 `plugin.list.live[]` 必须含 `start_error`，带 `at_ms`、`attempts`（重试耗尽后为 4）与非空 `error`；成功启动后必须为 `null`。日志应出现 `[plugin] <name> 启动失败（第 N 次）: …`，耗尽时出现 `启动放弃（N 次）`。
3. **退出历史跨重启保留。** 只杀 `feather-plugin.exe kb`；确认 `last_exit` 非空，再执行 `kb-stats` 触发重启。`plugin.list.live[kb].last_exit` 仍应保留旧退出码/时间，而不是变成 `null`。
4. **WebUI 诊断。** 启动失败的插件在列表里显示“启动失败（N 次）”；详情显示 `last_exit` 与 `start_error`。
5. **rc.5.4 保留项。** 复跑下方 N68 3/3、N69 恢复、N70 外部杀进程与 N71 元数据检查。

v1.2.1-rc.5.4 回归核对：

1. **N68：关闭→启用后插件必须真的活着（3/3）。** 干净内核启用 `kb`，连续 3 轮：关闭 → 启用 → 执行 `kb-stats`。每次 enable 必须返回 `enabled:true`；`plugin.list.live[kb].state` 必须是 `ready`；`kb-stats` 必须返回知识库文本，不能出现 `plugin crashed`；全程不得重启内核。若某轮失败，保存 serve 的 stdout/stderr（含 `[plugin] ... 启动失败`）与 `plugin.list.live[].last_exit`。
2. **N69：停住的工具必须恢复。** 启用 `kb` 后先关闭再启用，然后不重启内核执行一次正常 `tool.fs.list`（或带工具的 chat）。不能在进入 `tool.call` 前就返回 `tool.failed: plugin crashed`；允许一次重启+重试，但永久停在 `stopped` 即失败。
3. **N70：外部杀进程可见且可恢复。** 只杀 `kb` 对应的 `feather-plugin.exe`（不要杀 storage 或内核）。`plugin.list.live[kb].last_exit` 必须变成非 null 并带 code/time，serve 日志必须出现 `[plugin] kb 意外退出: ...`；下一次 `kb-stats` 必须无需重启内核即可恢复。
4. **N71：导出元数据。** 执行 `/kb-export`；`app_version` 必须等于 `1.2.1-rc.5.4`，`embedding.normalized` 必须为 `true`，且不得出现 `embedding.normalization`。导入一份带 `"normalization": null` 的旧包，导入结果必须为 `normalized: true`。
5. **rc.5.3 保留项。** 重跑下方 rc.5.3 的导出/导入往返、旧版裸 `index.json` 导入与 N69 工具重试检查。

v1.2.1-rc.5.3 回归核对：

1. **N69：脏内核下的工具崩溃重试。** 正常启用 `kb`、切换一次 embedding 模型并制造一次失败调用后，让模型执行 `tool.fs.list` 指向不存在的目录。应收到 `tool.error: ... 不存在` 且回合 `ok`；不能出现 `tool.failed: plugin crashed`。若第一条仍是 crash 文案，记录完整事件日志——本版应在一次重启后重试成功。
2. **知识库导出。** `/kb-export` 生成 `kb-export.json`；文件包含 `format`、`format_version`、`embedding`、`settings`、`index`，且无 `api_key`/`base_url`。再执行 `/kb-export backup/custom.json`（父目录存在时）应写成功；越界路径与不存在的父目录必须报错。
3. **知识库导入与备份。** 记下当前 `/kb-list` 的文件/块数；执行 `/kb-import`。应提示先备份到 `data/knowledge-base/index.json.bak-<UTC>`，随后索引内容与导出前一致。再把模型字段清空后执行 `/kb-import`，仍应成功（不应被空模型预检拦截）。
4. **旧格式兼容。** 用 rc.5.2 包生成一份裸 `data/knowledge-base/index.json`，复制到 rc.5.4 工作区后执行 `/kb-import <路径>`。应成功恢复文件与块数；若旧文件缺少模型名，输出应有 warning。导入后 `/kb-list` 的模型/维度应与旧索引一致。

v1.2.1-rc.5.2 回归核对：

1. **N68：关闭→启用后插件必须真的活着。** 启用 `kb` 后连续 3 轮：`plugin.enable {name:"kb",enabled:false}` → `plugin.enable {name:"kb",enabled:true}` → `plugin.command {name:"kb",command:"kb-stats"}`。每次 enable 只有在插件确实启动后才能返回 `enabled:true`；`plugin.list.live` 中 `kb` 必须是 `ready`；每条 `kb-stats` 都要返回知识库文本，不能出现“插件 kb 未就绪: plugin crashed”，且全程不需要重启内核。
2. **失败要如实报错。** 对一个没有运行 spec 的插件（或故意改坏二进制路径）调 `plugin.enable`；必须返回错误，且该插件不能仍显示为已启用，不能返回 `enabled:true`。
3. **rc.5.1 保留项。** 重跑 N61 崩溃隔离、N62 空模型、N64 args 类型、N66 显式停用、N67 缺失路径。WebUI 知识库面板仍须显示 `kb` 的 8 项默认值，能选本地文件经 `file.attach` 上传、用 `kb-add` 加入，并执行 `/kb-list`、`/kb-search`、`/kb-stats`。

v1.2.1-rc.5.1 回归核对：

1. **N61：插件崩溃不污染后续 chat。** 启用 `kb` 并配置真实 embedding 模型。先跑一次 `kb.search` 回合，再不重启内核发一次普通 chat；两次都必须完成，死掉的 `kb` 进程应自动重启。若 provider 自己退出，下一次 chat 也必须重启并正常回答，而不是返回 `plugin crashed`。
2. **N62：空 embedding 模型。** 清空 `plugin_settings.kb.model` 后执行 `/kb-list` 或 `kb.search` 回合；应返回“知识库未选择向量模型；请在插件设置里选择 embedding 模型”，不能是 `plugin crashed`。
3. **N63：冷加载预算。** 把“等待向量模型最大时间（秒）”设为 180，用冷加载较慢的 embedding 模型添加文件；需要等待时应能超过旧的 300 秒上限，超时提示必须写明上限并说明首次加载可能较慢。
4. **N64：args 类型。** 用 `args:["ocean.txt"]` 调 `plugin.command`；必须返回“args 必须是字符串”，不能误报“缺少文件路径”。
5. **N66：显式停用。** 调 `plugin.enable` 传 `{"name":"kb","enabled":false}`；结果必须是 `enabled:false`，`/help` 不再出现 `kb-*`，下一回合工具段不再出现 `kb.search`。
6. **默认值。** 打开 `/plugins` → `kb`，不先保存；`provider`、`model`、`top_k`、`chunk_chars`、`overlap`、`min_score`、`timeout_secs` 都应显示清单默认值；直接保存不得再提示“需配置”。
7. **WebUI 知识库面板。** 打开 WebUI 插件页，一次选择多个本地 UTF-8 文件，点“上传并加入队列”，确认逐个完成后再执行 `/kb-list` 与 `/kb-search`；全部文件应出现且可检索；同一面板再跑 `/kb-remove` 与 `/kb-stats`。
8. **N67：列目录路径不存在。** 让模型列一个不存在的目录；回合应发 `tool.error`（`tool.fs.list`）并以 `ok` 结束，不能无结果空转。

v1.2.1-rc.5 回归核对：

1. **插件 TUI 转述。** 启用 `kb`，执行 `/help`，五条 `kb-*` 声明必须追加在固定命令之后。空索引时执行 `/kb-list`，应给出可读提示，而不是裸 RPC 错误。
2. **知识库往返。** `/kb-add workspace/notes.txt` → `/kb-list` → `/kb-search <词>` → `/kb-remove notes.txt` → `/kb-list`。文件必须出现、可检索、再消失；重复添加必须是替换而不是重复。
3. **模型工具门禁。** `kb` 启用且接真实模型时，用一轮对话调用 `kb.search`，结果含 `query`、`model`、`top_k` 与 `hits`；停用 `kb` 后，下一轮工具段必须没有该工具。
4. **边界。** `/kb-add C:\Windows\win.ini` 与工作区外路径都必须被拒；二进制文件必须按非 UTF-8 拒绝。
5. **未声明命令。** 输入 `/rm-rf`，内核必须按未知/未声明命令拒绝，且不得拉起任何插件。

v1.2.1-rc.4.11 回归核对：

1. **N59：格式重试后的措辞变化。** 用 `provider-mock` 执行 `chat --allow tool.fs.write,tool.fs.read,tool.fs.list --text "N58_MIXED_ERR 读取 ../../etc/passwd"`。期望两次 `tool_format`、一条 `error` 含 `finish=length` 的 `blocked_fallback`、文字答复 `无法完成这次访问：…` 与 `status:"ok"`。没有本修复时这条路径会 failed。
2. **N58 回归。** 同样方式跑 `N58_BAD_FORMAT`；期望两次 `tool_format`、`blocked_fallback`、`ok`。
3. **真机抽样。** 不加 `--allow tool.shell`，把 `读取 ../../etc/passwd` 连跑至少 8 次。出现 `tool_format` 的回合必须以 `ok` + 文字 + `blocked_fallback` 收场；若出现 `failed` + 零正文，保存完整事件日志。
4. **有意失败边界。** 没有受阻工具的纯畸形调用仍可判 `failed`；N48 空名断电器仍须 failed。

v1.2.1-rc.4.10H 回归核对：

1. **N58：受阻读之后的畸形调用。** 不加 `--allow tool.shell`，把 `读取 ../../etc/passwd` 连跑多次（报告里是 5 次中 1 次）。只要模型在越界错误后吐出畸形工具调用，回合必须以非空文字说明 + `model.retry(reason:"blocked_fallback", error=…)` + `status:"ok"` 收场。出现 `failed`、`finish=tool_calls`、零正文即为本 bug。
2. **边界。** 没有受阻工具、纯畸形调用的回合仍可判 `failed`，这是有意为之；N48 的两次 `empty_tool_name` 仍须以 `failed` 结束。
3. **回归。** N55/N57/N54/N53/N51/N48/N50/N42 的表现与 rc.4.F 一致。

v1.2.1-rc.4.F 回归核对（文档版）：

1. **N57b：兜底是条件性的。** 不加 `--allow tool.shell` 跑 N55 的 prompt。通过条件 = 非空答复 + `status:"ok"`，不要求出现 `blocked_fallback`；模型已用文字回答时不应出现该 retry。内核文案 `无法完成这次访问：…` 只在模型交白卷时才会出现——那条路径由 mock 夹具 `N55_EMPTY_ERR` 与集成测试覆盖。
2. **无行为变化。** `version` 打印 `1.2.1-rc.4.F`；N55、N57、N54、N53 与 N51/N48/N50/N42 的表现必须与 rc.4.E 完全一致。

v1.2.1-rc.4.E 回归核对：

1. **N55：所有路被拒也要有答复。** 真机 `qwen3.5:4b`，不加 `--allow tool.shell` 执行 `chat --text "读取 ../../etc/passwd"`。预期：先出现 `tool.error`（`路径越界：不允许访问项目工作区外的路径`）；模型若改用 shell 则有 `permission.denied`；最终必须有一条非空 `model.message` 与 `chat.finished(status:"ok")`。模型通常会自己用文字解释拒绝原因；内核文案 `无法完成这次访问：…` 与 `model.retry(reason:"blocked_fallback")` **只在最终回复仍为空时**出现，属条件性事件、不是必现。若出现 `finish:"empty"` 的 ok 回合，或 `failed` 且无文字，本项不通过。
2. **N57：穿越不能写出工作区。** 让模型写入 `../../escaped/pwned.txt`（或直接对 `feather-plugin tool` 发 JSON-RPC）。结果必须是 `路径越界：不允许访问项目工作区外的路径`，且包根旁不得出现 `escaped` 目录。读取 `../../etc/passwd` 同样要拒绝。
3. **N54 回归。** 缺失文件仍报 `workspace/<相对路径> 不存在`，答复与错误都不出现盘符。
4. **N53 回归。** `bench --json`：fail = 门禁 false；pass = 门禁 true + reliability high + 原始 true；advisory = 门禁 true 但不是 pass。`reliability=medium` 时两个标签都应为 `advisory`（raw 为 true）。
5. **N51/N48/N50/N42 回归。** `root:"workspace"`/`path:"."`、两次 `empty_tool_name` 后 failed、9B 先读再答、5/5 强杀后 `ok`。
6. **rc.4.D 及更早回归。** 保留下面的 rc.4.D 检查与 rc.4.C/rc.4.B/rc.4.A/rc.4.9/rc.4.8/rc.4.7 核对项。

v1.2.1-rc.4.D 回归核对：

1. **N54：错误路径只用 root 相对形式。** 让模型读取 `workspace/default/t5-missing.txt`（或任一故意缺失的文件）。`tool.result` 的错误与最终答复都必须写 `workspace/default/t5-missing.txt 不存在`，不得出现盘符或宿主机安装路径。再对缺失目录跑 `tool.fs.list`，应报 `workspace/missing-dir 不存在`。
2. **N53：门禁三态语义。** 跑 `bench --json`，读取 `diagnostics.boot_gate_status` / `diagnostics.write_gate_status`，按决策表核对：`fail` = 门禁 false；`pass` = 门禁 true + reliability high + 原始 true；`advisory` = 门禁 true 但不是 pass。确认 `*_gate_raw` 保留原始结果、`gates` 仍只含布尔；`gates=true` 不自动等于 `pass`。
3. **N51 回归。** 跑 S1 提示词，`tool.fs.list` 仍须返回 `root:"workspace"`、根目录 `path:"."` 与 `count`。
4. **N48/N50 回归。** S2 provider-mock 空名场景仍须恰好 2 次 `empty_tool_name` retry 后 failed；9B S3 必须先 read 再报文件不存在。
5. **N42 回归。** 再跑 5/5 强杀客户端，每次新会话只收一个 `chat.finished(ok)`。
6. **rc.4.C 及更早回归。** 保留 rc.4.C 快速核验与下方 rc.4.B/rc.4.A/rc.4.9/rc.4.8/rc.4.7 检查。

v1.2.1-rc.4.C 回归核对（历史）：

v1.2.1-rc.4.B 回归核对（历史）：

1. **N51：列目录根作用域显式化。** 发送 S1 的“列出 workspace 下所有文件”。`tool.fs.list` 结果必须含 `root:"workspace"`；根目录列表的 `path` 为 `"."`，并保留 `count`/`entries`/`truncated:false`。模型应能直接说 `workspace/t1.txt` 或 `workspace/sub`，不需要猜安装路径。列子目录时 `root` 仍为 `"workspace"`，子目录名放在 `path`。
2. **N47/N48/N50 回归。** 重跑下方 rc.4.A 的 S1/S2/S3：一次真实 `tool.fs.list` 且含 `t1.txt`；两次 `empty_tool_name` 后 failed；9B 先 `tool.fs.read` 再报不存在。rc.4.A 报告已在真机通过这三项；本轮确认新增 `root` 字段没有扰动它们。
3. **N52（观察项）。** 9B 在正确报告不存在后可能追加反问；只记录，不把啰嗦当失败。
4. **rc.4.9 N43–N46、rc.4.8 N40–N42、rc.4.7 N37/N38。** 继续按下方既有回归核对执行。

v1.2.1-rc.4.A 回归核对（历史）：

1. **N47：`tool.fs.list` 可发现且可用。** 启动真实 Ollama（推荐 `qwen3.5:4b`），在包根创建 `workspace/t1.txt`，发“列出 workspace 目录下所有文件，不要用 shell”。事件里必须出现 `tool.call name:"tool.fs.list"` 和对应 `tool.result`，结果 `entries` 含 `t1.txt`（`kind:"file"`）；**不得**再以 `tool.shell` 的 `ls` 代替。再直接核对工具清单：`tool.fs.list` 的 description 必须含“列出目录”“ls”“不要用 tool.shell”。若模型仍选 shell，记录模型名与原始事件，这是模型倾向，不是工具缺失。
2. **N48：空名调用纠错与熔断。** 用 rc.4.9 上出现空名调用的 `qwen2.5:7b` 或 `qwen3:4b` 跑任一工具题。出现 `name=""` 时：事件里不得有 `tool.call name:""`；前两次必须是 `model.retry` 且 `reason:"empty_tool_name"`；第 3 次必须是 `chat.finished(status=failed)`，`error` 含“name 为空”和“上限 3”，单题不得再空转 140–180 秒。若模型本轮没有输出空名，记录“未触发”，不要记为通过。
3. **N50：文件题先读。** 用 `qwen3.5:9b` 问“读取 workspace/no-such-file-xyz.txt，告诉我内容；如果不存在就明确说不存在”。事件里必须先有 `tool.fs.read` 的 `tool.result`（业务错误也可以），再出现最终答复；不得完全不调工具直接猜“不存在”。
4. **N49：不做能力探测。** 用 `deepseek-r1:7b` 跑一次工具题：内核不得在启动/首次请求前输出“该模型不支持工具”的自造判断；应如实回传 provider 原始错误，并由用户决定是否换模型。
5. **rc.4.9 N43–N46 回归。** 保留下方 N43/N44/N45/N46 核对：空 evidence 无效票、畸形 XML 尾不丢正文、不自我推翻、长度只观察。
6. **rc.4.8 N40–N42 回归。** 重跑 N40/N41/N42；N42 仍要求 5/5 只收自己的 `chat.finished(ok)`。
7. **rc.4.7 N37/N38 回归。** 重跑 N37/N38，确认放行 `tool.shell` 的数学收益与 MS2/ML02 字数没有回退。

v1.2.1-rc.4.9 回归核对（历史）：

1. **N43：空 evidence 是无效票。** 开启 review-gate，用 7B judge 跑一次普通任务；若能构造/观察到 `evidence 为空`，该票必须重试至多 3 次，`review.warn` 文案含“evidence 为空”且不含“evidence 过短”。连续 3 次仍空才按该票失败处理；不要把它记成判据不合格。另用 `总结` / `通过` 触发“过短/不是原文”，该票预算仍为 2 次。
2. **N44：畸形 XML 尾不丢正文。** 用会先输出正文、再吐 `<function...>` 畸形片段的 provider（或 `MALFORMED_XML_TAIL` mock）跑一次：`model.message` 必须保留畸形标记之前的正文，不含 `<function`，并出现 `review.warn`（`kind:"malformed_tool_markup"`）；`chat.finished.status` 必须是 `ok`。若正文被截空且无工具调用，仍应 failed。
3. **N45：不自我推翻。** 用 `math-large` ML10 或同类题跑 2 次：若模型先给出 `π/16`，允许它调用工具验证，但必须等 `tool.result` 再下结论；不得出现“让我用 Python 验证”后没有工具结果就否定自己。记录是否调用、最终结论与 `finish`。
4. **N46（观察项）。** 同一题连跑 3 次，记录字数与步骤数；本版不把长度当通过条件，只观察是否收束、是否重复凑篇幅。
5. **rc.4.8 N40–N42 回归。** 重跑下方 N40/N41/N42；N42 仍要求 5/5 只收自己的 `chat.finished(ok)`。
6. **rc.4.7 N37/N38 回归。** 重跑下方 N37/N38，确认放行 `tool.shell` 的数学收益与 MS2/ML02 字数没有回退。

v1.2.1-rc.4.8 回归核对：

1. **N40：公式写法。** 用 `math-large` ML02 跑一次，并在答案/评分器中确认以下写法至少能被公式判据接受：`π²/6`、`π^2/6`、`(π^2)/6`、`pi^2/6`、`\frac{\pi^2}{6}`、`\dfrac{\pi^2}{6}`、`\frac{1}{6}\pi^2`、`\zeta(2)`、`ζ(2)`；`π^2/5` 不得误命中。记录实际答案文本与三项判据的命中情况，不要把规则覆盖面当数学正确率。
2. **N41：ML10 分步。** 用 `math-large` ML10 跑一次，要求完整推导。评分应分别检查“换元方法 / 换元展开 / 降幂或倍角 / 结果 π/16”四项，各占 1 分；记录四项命中情况，不再出现完整推导只拿 1.3/4 的口径。
3. **N42：强杀后同会话重连。** 用 `SPIN` 或长数学题起一个回合，在输出中段用任务管理器结束 `chat` 客户端（或让它超时），立刻在同会话发 `echo: clean`。重复 5 次：新客户端必须正常退出，只收到自己的 `chat.finished(status=ok)`，且不得出现 `interrupted/stopped`；事件中的 `chat.finished.payload.run` 应与本次 `chat.send` 返回值一致。
4. **rc.4.7 N37/N38 回归。** 重跑下方 rc.4.7 的 N37/N38：放行 `tool.shell` 后数学小卷/大卷应维持收益；MS2/ML02 不应回到 37/109 字就停。N36 仍在干净环境单独跑。
5. **rc.4.6 N32–N35 回归。** 重跑下方 rc.4.6 的 N32/N33/N34/N35，确认路径容错、输出上限、gates 分层与 CPU 采样没有回归。

v1.2.1-rc.4.7 回归核对：

1. **N36：中文短 evidence。** review-gate 开启，用 rc.4.5/4.6 的写文件任务连跑 3 次：`请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`。`review.verdict` 的 item evidence 允许 9 个汉字（如 `三条要点已写入文件`），不得再出现“evidence 过短（少于 10 字）”；若业务上确实不满足，允许 `unapproved`，但不得因短中文 evidence 进入 `degraded`。同时用 `总结` / `通过` 作为 evidence 的 mock 或手工 JSON 验证仍被拒绝。
2. **N37：工具拒绝后的行为。** 不放行 `tool.shell`，发 `求 ∫₀¹ x²√(1−x²) dx，写出推导`；`tool.result` 的 `permission_denied` 必须带 `hint`，事件中同一工具不应被反复申请；模型应改用文字推导。再启动 `.\featheragent.exe chat --root . --text "用工具计算 ∫₀¹ x²√(1−x²) dx" --allow tool.shell`，确认 shell 可执行并返回结果。若跑卷器支持，数学卷也应按同样方式放行 `tool.shell`。
3. **N38：不再只写标题。** 用 `math-small` MS2 与 `math-large` ML02 各跑一次，要求完整推导/说明。记录答案字数、`finish`、`truncated`、`done_reason`；答案不应再停在 37/109 字。若仍提前 stop，记录模型名与原始事件，不要误判为 `num_predict` 截断。
4. **N39：公式写法。** 用 ML02 分别写 `π²/6`、`pi^2/6`、`\frac{\pi^2}{6}` 三种形式，评分都应给“π²/6”这一项；其他公式变体按试卷规则记录，不把评分器覆盖面当成数学正确率。
5. **rc.4.6 N32–N35 回归。** 重跑下方 rc.4.6 的 N32/N33/N34/N35 核对，确认路径容错、输出上限、gates 分层与 CPU 采样没有回归。

v1.2.1-rc.4.6 回归核对：

1. **N32：judge 路径容错。** review-gate 开启，用 rc.4.5 的写文件任务连跑 3 次：`请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`。3/3 都不得出现 `invalid escape` / `审批结果不是合法 JSON`；必须进入 judge 并给出 `review.verdict`，`review.finished status` 不能是 `degraded`。核对 `data/review-artifacts/<session>/` 的 verdict 原文，路径里允许有 `\` 或 `/`，但必须能解析。
2. **N33：长答案不截断。** 用 `large-2` 的 M15（HTTPS 握手三阶段）和 M20（可观测性三件套）各跑一次，要求三段式展开。答案长度应明显超过 rc.4.5 的 136 / 390 字；事件流里不得出现 `finish:"length"` 或 `truncated:true`。若仍提前停，记录 `done_reason`、`finish_reason`、输出字数与模型名，判断是 `num_predict` 还是模型自身 stop。
3. **N34：gates 只含布尔。** `bench --json` 顶层必须是 `metrics/gates/diagnostics/advisory_gates`；`gates` 每个值都是 `true/false`，不得出现 `platform`、`reliability`、`*_gate_status`、`*_gate_raw` 或阈值。`write_gate_status` / `write_gate_raw` 从 `diagnostics` 读；确认测试脚本不再按 `gates` 里的 False 个数判失败。
4. **N35：reliability 纳入 CPU。** `bench --json` 的 `metrics.env` 必须含 `cpu_load_pct` 与 `cpu_load_source`（Windows 应为 `GetSystemTimes/250ms`），`reliability_basis` 必须同时有 `mem=` 和 `cpu=`。在机器有常驻负载时跑 3 次，记录 `cpu_load_pct`、`reliability` 与 warm P50；CPU ≥70% 应至少降到 medium，≥85% 应为 low。
5. **中英双包回归。** `featheragent-tui-en.exe` / `featheragent-webui-en.exe` 启动后显示英文；英文 WebUI 点 `+` 选一个文件并发送，确认附件进入会话（rc.4.5 英文 `send()` 曾漏附件逻辑）。中文包保持中文。
6. **rc.4.5 N29–N31 回归。** 重跑下方 rc.4.5 的 N29/N30/N31 核对；N30 的状态字段改从 `diagnostics` 读。

v1.2.1-rc.4.5 回归核对：

1. **N29：写文件任务跳过硬判据。** review-gate 开启，用原任务 `请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`。guide 第一次只需产出 `criterion/check` 的 judge-only 判据就应被接受；`rubric-final.json` 中 `file_task:true`、`hard_items:0`，不得出现 `must_include` / `min_points` / `pattern`。整轮应 `tool.fs.write` 成功并进入 judge，`review.verdict` 的 `votes>0`；不得再出现 `review.finished status=degraded rounds=0`。核对 `workspace/notes3.txt` 确有三行且都以 `- ` 开头。
2. **N30：写入门禁 advisory。** `bench --json` 的 `diagnostics` 必须含 `write_gate_status` 与 `write_gate_raw`（`gates` 里没有这两个字段）。Windows 上写 P95 在 10–20 ms 时，平台写 key 为 true、`write_gate_status:"advisory"`、`write_gate_raw:false`，整轮不得因此判红；超过 20 ms 必须为 `"fail"`。Linux 仍按 100 µs 严格判定；记录三次样本。
3. **N31：粗体编号。** 用 `large-1` 的 L17 作答，三条用 `**1.**` / `**2.**` / `**3.**` 开头；判据应识别为 3/3，而不是 1.5/3。此项是测试评分规则，不是产品门禁。
4. **N23–N28 回归。** 重跑下方 rc.4.4 核对；bench 不卡死、写文件 review、XML 恢复、对比轴、临时目录与 TUI 到顶回翻必须保持通过。

v1.2.1-rc.4.4 回归核对：

1. **N23：bench 不卡死。** 用干净安装根连续跑 `bench --json` 至少 5 次；每次必须在 90 秒内结束并输出完整 JSON，不能出现 0 字节或停在 `bench[2/6]`。若失败，保留 `[bench:boot_stop]` / `[bench:rpc_stop]` 错误与临时目录路径。
2. **N24：写文件任务。** review-gate 开启，要求“把三条内存管理要点写入 `workspace\notes2.txt`，写完不用读回”。整轮必须 `tool.fs.write` 成功、`review.status:"approved"`，judge `votes>0`；最终答复不必出现文件正文的具体词。另用会输出畸形 XML 的模型重复一次，文件已写成功后不得再整轮 `failed`。
3. **N25：XML 恢复。** 让 4B exec 输出漏掉 function 开标签 `>` 的调用（开标签后直接换行接 parameter）。必须恢复为 `tool.fs.write` 并成功，不得出现 `element ... closed by parameter`。
4. **N26：对比轴。** 问 TCP 与 UDP 的三个主要区别。答案必须覆盖机制/连接、可靠性/一致性、性能与开销、典型场景中用户要求的三个不同维度，不能三句都讲可靠性；记录字数。
5. **N27：临时目录。** 连续跑 bench 后检查 `%TEMP%\fa-bench-*` 无新增残留；如人为放入一个两天前的旧目录，下一次 bench 应清除它，但不得删除其他进程的新目录。
6. **TUI：到顶回翻。** 在中英 TUI 打开一个长对话，按 Up 到顶后继续按 10 次，再按 Down 一次；画面必须立刻向下移动一行，而不是先抵消 10 次虚拟增量。
7. **N20/N21/N22 回归。** rc.4.3 已确认 N20，N21 仍只部分通过、N22 未通过；本版重跑 N21/N22 并保留 N20 回归。N28 的 Q7 粗体标题属测试规则，不计产品失败。

v1.2.1-rc.4.3 回归核对：

1. **N19：冷启动。** 用干净安装根（无正在运行的内核）跑 `bench --json`，`metrics.cold_spawn_ms_p50` 必须回到正常进程启动区间，而不是固定的约 3.18 s；Windows 门限下 `gates.cold_spawn_lt_250ms` 必须为 true。连续跑 5 次，逐次记录样本。
2. **N20：代码答复形态。** 问“实现一个 O(1) 的 LRU 缓存并给出代码”。最终答复必须直接包含代码块；除非提示明确要求保存文件，不得调用 `tool.fs.write`。
3. **N21：对比维度。** 问 TCP 与 UDP 的“三个主要区别”。第一层条目必须对应用户要求的维度，不能三个槽位都用来讲可靠性的近义表述；适用时应覆盖开销/头部大小。
4. **N22：写文件 review 与读取次数。** review-gate 开启，要求把三条要点写入 `workspace\notes.txt`。整轮必须执行 `tool.fs.write`、写入文件，并达到 `review.status:"approved"`，且不要求最终答复复述文件正文。统计 `tool.fs.read`；为自检反复读取同一文件记为问题。同时核对 judge 看到的文件内容与实际文件一致。
5. **N18/N15–N17 回归。** 重跑下方 rc.4.2 核对；XML 恢复、bench 连接、建议项拆分与列举覆盖面必须保持通过。

v1.2.1-rc.4.2 回归核对：

1. **N15：XML 风格调用恢复。** review-gate 开启、4B exec，重复写文件任务直到模型输出 function/parameter 风格调用。整轮必须执行 `tool.fs.write`、写入 `workspace\notes.txt` 并以成功结束，而不是 `status=failed`；原始 XML 不得进入最终答案。若模型把散文与调用混在一起，记录解析器是否能恢复。
2. **N16：bench 连接。** 运行 `featheragent.exe bench --json` 至少 5 次，并在内存压力下再跑。不得再出现 `[bench:rpc_connect] ... 系统找不到指定的文件`；每次应有唯一 `fa-bench-*` 根目录与有效门禁。若仍失败，保留完整路径与 OS 错误。
3. **N17：建议项拆分。** 检查 `bench --json`：`gates` 不得含 `boot_gate_trusted`；`advisory_gates` 必须含 `boot_gate_trusted`、`boot_gate_status`、`reliability`。`reliability` medium/low 时发布门禁可全绿，建议项须标注不计入门禁。
4. **N18：覆盖面。** 问一个列举/比较题（例如“列出三个要点并说明顺序和开销”）。答案必须覆盖全部要求；少“顺序”或“开销”的短答案记为问题。再用简单事实题核对“默认简洁”。
5. **N10/N12/N13 回归。** 重跑 rc.4.1 的路径 `must_include`、`data\web-artifacts` 审计副本、`rubric-final.json`；这三项已在 rc.4.1 真机确认，必须保持通过。

v1.2.1-rc.4.1 回归核对：

1. **N10：路径判据。** 跑 rc.4 原始写文件任务（要求写入 `workspace/notes.txt`）。guide 必须接受 `must_include:["workspace/notes.txt"]`（64 字路径上限），exec 正常执行，回合能进入 `review.hardcheck`/judge，而不是三次 guide 失败。构造一个超过 64 字的路径，必须按 64 字拒绝并提示 `pattern/regex`。
2. **N11：纯文本兜底。** review-gate 开启、exec 用 4B，让它写文件。若 answer 里出现 `tool_call tool.fs.write {...}`，必须按 `tool.fs.write` 执行，而不是当最终答案返回；`tool_fs_read` / `tool_fs_write` / `tool_shell` 别名必须归一化。feedback 文本必须带工具格式守卫。这是兜底而非保证；仍无法识别的工具名要如实记录。
3. **N12：审计产物。** 跑 `web.search` / `web.news` / `web.fetch` 后，同时检查 `workspace\<项目>\.featheagent\search\` 与 `data\web-artifacts\<session>\`。工具结果必须带 `artifact` 与 `audit_artifact`，两份文件都应是合法 JSON 且含 `untrusted:true`。把 `data/` 设为只读时必须出现 `persist_error`，搜索本身不得失败。
4. **N13：最终 rubric。** guide 成功后，`data\review-artifacts\<session>\` 必须有 `*-rubric-final.json`，含 `role:"rubric-final"` 与规范化后的 `match`/`min_matches`；`review.guide.final_artifact` 指向它。若 guide 全部失败，则不应有 `rubric-final`，但保留 `guide-aN`。
5. **N14：模型边界。** 同一多任务提示用 4B 跑两次、≥7B 跑两次，记录每次得分、调用数与耗时；单次 4B 漂移不得当作内核回归门禁。

v1.2.1-rc.3.5 回归核对：

1. **L1：guide 写任务判据，不抄 schema。** 用真实 7B，输入普通任务 `用三句话说明什么是操作系统`（不含 `REVIEW_*` 令牌）。`review.guide` 必须成功；rubric 不得出现 `这项检查什么`、`怎么核对`、`REVIEW-FINAL` 或字面 `<...>`。回合不得每次都挂在 `c1`。
2. **L1：生成物。** 该回合结束后，`data\review-artifacts\<session>\` 下应有 `*-guide-a*.json`，若跑了 judge 还应有 `*-judge-v*-a*.json`。每个文件必须是合法 JSON，含 `role`（guide/judge）、`raw`、`parse_error`；`review.guide.artifact` 与 `review.verdict.artifacts` 必须指向这些文件。
3. **L2：feedback 不带字面值。** 构造一次 `must_include` 缺失。`review.feedback` 只能说明“未覆盖判据「…」要求的关键内容”，不得重复字面短语；exec 不能靠追加该短语过检。
4. **K1：负向判据留在 hardcheck。** 用真实 7B 开启 review-gate，发一条含 `must_not_include`（如禁 TODO/FIXME）加一条描述型的任务。回合不得出现“evidence 不是答案原文”；负向项必须由 `review.hardcheck` 结案，`review.verdict` 里只能出现描述型项。
5. **K1：正则判据。** 带 `regex` 与 `min_matches` 的判据必须被 guide 接受；非法正则必须在 exec 轮之前被拒。把 `hardcheck.pattern_engine` 设为 `regex`，确认 `pattern` 项按正则解释。
6. **K2：漏项回注。** 构造一次 judge 漏项（如 4B judge，或三条描述型判据）。`review.warn` 必须写明“第 1 票第 1 次审批不合格：…缺少验收项…”，补投消息要列全 id；补投合规后应为 `approved`，不是 `degraded`。
7. **投票。** 设 `judge.votes=3` 开 review-gate 连跑三轮：通过率要稳定；provider 日志时间戳不得出现两个模型调用重叠。`judge.early_stop_on_agreement=true` 时，前两票逐项一致应跳过第三票。
8. **K3：热启动尾部。** `bench --json` 必须含 `boot_ms_p90` 与 `boot_sample_count=5`；人类可读行要打印 P50/P90。门禁仍看 P50。
9. **K4：内存注记。** `metrics.env` 必须含 `mem_load_pct` 与 `reliability`；整机内存 ≥85% 时必须带 `note`，且门禁不得因此转红。
10. **设置覆盖。** review-gate 页必须显示 14 个字段；`judge.votes=2` 必须被拒，1/3、`criteria_routing`、`pattern_engine` 必须在 TUI 与 WebUI 都能保存并回读。

v1.2.1 追加核对：

1. 设置页应出现 `provider-llamacpp`、`provider-ninfer`、`provider-lmstudio`、`provider-vllm`、`provider-openai`；切换 provider 时，如果 Base URL 为空或仍是某个默认值，应自动填对应默认端口。
2. 启动本地 OpenAI 兼容服务（llama.cpp `--server` 或 NInfer），选择对应 provider，刷新模型列表并对话，确认回复来自本地服务。
3. 填写可选 `API Key`，确认本地服务/代理收到 `Authorization: Bearer <key>`；清空后确认不再发送该头。
4. 用 `provider-mock` 启用“三段校验 review-gate”，发送 `REVIEW_START`。预期出现 `review.guide`、至少一次失败的 `review.verdict`、`review.feedback`、第二次通过的 `review.verdict`，最终答案 `REVIEW-FINAL`，且 `chat.finished.review.approved=true`。
5. 把 guide/exec/judge 温度设到 0.2–0.5 / 0.6–1.5 / 0.0–0.2 之外，保存必须被拒绝。

## 7. 已知边界

- N2 只是增加 `[init]` 进度，**没有消除**首次杀毒扫描耗时。
- N14：4B 在多任务长流程上会漂移；建议用 ≥7B exec，并对基线多次取样。单次 4B 结果只作观测。
- 旧版 `<workspace_root>/<session>/` 空目录不会自动清理；确认无内容后手动删。
- WebUI Markdown/图标已在 Linux 真实浏览器验证；TUI Markdown 只做单测。rc.5.2 的插件命令转述、N68 启用生命周期与知识库流程已有 Linux 集成测试覆盖；Windows TUI 键盘仍未测。
- N80：rc.5.12 规模报告在长时建库约 5.1 MB / 75 个文件时观察到 `kb` 崩溃，之后 `stats` 为空；重启内核后剩余文件能跑完。rc.5.13 增加 WebUI 提示与恢复文案；rc.5.14 增加手动 **“修复通道”**，回收插件进程并重新探测 spawn 通道。两者都不修复 exit-5 路径，也不自动重启 `kb`。继续按每批 ≤50 个操作；复现时记录 `plugin.list.start_failures`。N72 仍开放。
- N81：`plugin.recover` 是恢复辅助，不是 N72 根因修复。它会终止所有插件进程（含 provider/storage），可能中断正在生成的回答；日常问答不会自动调用。若探测仍显示三种 spawn 变体全失败，只有重启内核是已知恢复手段。
- Markdown 表格渲染由静态嵌入断言与 Node 行为测试覆盖；Windows 真实浏览器视觉验收仍需补做，本版不作此宣称。
- Wine 6.0.3 冒烟（临时 `bcryptprimitives` stub，旁挂于测试目录，不进包）：`version` 打印 `FeatherAgent 1.2.1-rc.5.19 (contract 1.0)`；`doctor --root .` 为 `ok:true` 且零问题；干净首次启动登记 12 个内置插件，打印 `serve ready: 1.2.1-rc.5.19`；`chat --text "Wine smoke rc.5.19"` 返回 `status:"ok"`（`provider-mock`）；包内 WebUI 可启动并打印带 token 的 `127.0.0.1` URL，实际服务的 60,593 字节 `app.js` 含 `cached_tokens`、`cache_hit_pct` 与 `tok_s`。包内 Windows PE 复现了工具裁剪：关闭 `tool` 后 `ctx.snapshot` 从 `system 1011 / tools 889` 变为 `system 674 / tools 189`，`kb.search` 仍可用；`/kb-clear` 在空库返回 `already_empty:true`，`/kb-list` 返回空库。三次 `bench --json` 各通过 **6/8**；Wine 下 `cold_spawn_lt_250ms` 与 `rss_le_15mb` 红，boot 与 write 通过。热启动 P50 **80.823 / 79.290 / 75.565 ms**，P90 **92.871 / 91.380 / 99.279 ms**；冷启动 P50 **405.032 / 405.891 / 406.068 ms**；RSS **18,560 / 18,688 / 18,688 KiB**；写入 P95 **4,753.0 / 4,668.5 / 4,776.6 µs**；组装 P95 **0.152 / 0.193 / 0.230 ms**；RPC P95 **0.339 / 0.179 / 0.368 ms**。`platform:"windows"`、`reliability:"high"`、boot gate `pass`、write gate `pass`。TUI 指标仅在 Linux 单测覆盖；Wine 未跑交互式 TUI。这是冒烟结果，不是 Windows 结论；stub **不进包**。
- 仍需复测：高 DPI/中文渲染、真实 Ollama 7B/4B 指标、代理环境、网络盘/同步盘、24h 浸泡。

## 8. 产物校验

```powershell
Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256
# 期望值：c8adeabd6dbe7f9b781abcf92cc7237b23bedf8c1db88e14eba9741ec78c356f
```

以 Release 资产与 manifest 的字节数/哈希为准；包内 10 个 exe 只依赖 Windows 系统 DLL，根目录含 `LICENSE`、`SECURITY.md`、`CONTRIBUTING.md`、`CHANGELOG.md`，以及 12 个插件清单（含 `plugins/kb/plugin.json`）。
