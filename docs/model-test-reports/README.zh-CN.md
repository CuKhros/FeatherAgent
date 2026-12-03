# 本地模型测试报告归档

这个目录保存 Windows 真机复测中**含有可复核本地模型测试数据**的报告。它是精选证据集，不是全部回归报告的堆叠。

## 收录标准

满足以下任一项才收录：

- 有“同一模型裸跑 vs FeatherAgent 环境”的受控对照；
- 有逐题得分、耗时、输出长度或重复次数等可复核数据；
- 有本地 `guide` / `exec` / `judge` 模型的多轮行为记录，包含模型名、温度、状态和失败原因。

只包含构建缺陷、UI 缺陷清单的复测报告不收录：它们属于回归历史，不属于模型测试数据。

## 测试环境

| 项 | 值 |
|---|---|
| 机器 | Windows x64 真机 |
| 运行时 | Ollama；按报告而定（rc.5.12 起为 0.40.19，早期为 0.32.9） |
| 执行模型 | 按报告而定；rc.4.9 为 8 个本地模型横向对比 |
| Guide / Judge 模型 | `qwen2.5-coder:7b` |
| 传输 | 本地 Ollama HTTP API；测试时显式配置代理 |

## 入选报告

| 报告 | 核心模型数据 | 入选理由 |
|---|---|---|
| [v1.2.1-rc.2](reports/Windows真机复测报告-v1.2.1-rc.2.md) | 首次真实模型 review-gate：全 4B 配置 3/3 degraded；7B guide/judge + 4B exec 走满 3 轮但最终 unapproved | 建立最初的 real-model 失败基线 |
| [v1.2.1-rc.2.1](reports/Windows真机复测报告-v1.2.1-rc.2.1.md) | 7B guide/judge + 4B exec 在 2 轮内 `approved` | 首次真实模型通过，同时暴露 `must_include` 整句照抄问题 |
| [v1.2.1-rc.3](reports/Windows真机复测报告-v1.2.1-rc.3.md) | 更严格的 rubric schema 下 4/4 degraded | 证明“尺子做得更准”可能超出 7B 模型的 schema 能力 |
| [v1.2.1-rc.3.1](reports/Windows真机复测报告-v1.2.1-rc.3.1.md) | 3 次运行：1 approved、2 unapproved；`min_points` 误杀 | 第一次出现相对均衡的真实模型结果 |
| [v1.2.1-rc.3.5](reports/Windows真机复测报告-v1.2.1-rc.3.5.md) | TCP 任务 2/2 一轮通过，judge 未参与；S3 触发 5/5、t6 单次调用 4/5 | 目前成本最低、最干净的一次 review-gate 通过 |
| [v1.2.1-rc.3.6](reports/Windows真机复测报告-v1.2.1-rc.3.6.md) | 4 次畸形调用尝试中 3 次靠 `model.retry` 恢复；1 次因连续空响应耗尽预算 | 量化小模型重试链的实际收益 |
| [v1.2.1-rc.4](reports/Windows真机复测报告-v1.2.1-rc.4.md) | review-gate 开/关多任务对照：OFF 3/4、1/4；ON 0/4、0/4；ON 耗时是 OFF 的 3.2–4.2 倍 | 量化门禁成本与 4B 波动 |
| [v1.2.1-rc.4.1](reports/Windows真机复测报告-v1.2.1-rc.4.1.md) | 代码/设计/翻译/答题四类：15/16 vs 15/16；总耗时 49s vs 104s | 受控的裸跑 vs FA 能力对照 |
| [v1.2.1-rc.4.2](reports/Windows真机复测报告-v1.2.1-rc.4.2.md) | 七题 24 分试卷：24/24 vs 17/24；143s vs 332s | 更大的混合任务对照，包含两次裸跑空响应 |
| [v1.2.1-rc.4.3](reports/Windows真机复测报告-v1.2.1-rc.4.3.md) | 七题 24 分试卷：22/24 vs 11/24；123s vs 335s；裸跑 Q4–Q7 在 50–66 秒后空响应 | 确认代码答复形态，同时暴露写文件 judge 假阴性与 bench 卡死（阻断 N19） |
| [v1.2.1-rc.4.4](reports/Windows真机复测报告-v1.2.1-rc.4.4.md) | 大试卷 1（20 题 / 54 分）：50.5/54 vs 30.0/54；319s vs 856s；裸跑 8 题空响应；bench 47.1ms、冷启动 214.1ms | 确认 N23/N19 已修，并暴露写文件任务 N29 的规则冲突 |
| [v1.2.1-rc.4.5](reports/Windows真机复测报告-v1.2.1-rc.4.5.md) | 大试卷 2（20 题 / 60 分）：48.0/60 vs 45.0/60；1,653s vs 1,059s；judge 因 Windows 路径非法转义 3/3 degraded；FA 两题截断为 136 / 390 字 | 区分“避免空响应”与“内容质量”，并暴露 N32–N35 |
| [v1.2.1-rc.4.6](reports/Windows真机复测报告-v1.2.1-rc.4.6.md) | 数学小卷 19.5/25 vs 16.5/25；大卷 40.7/56 vs 31.7/56；大卷 FA 1 题空响应 vs 裸跑 5 题；N32–N35 真机通过；N36 的 9 字 evidence 被 10 字门限误杀 | 首次数学双卷对照，确认四项修复，暴露 N36–N39 |
| [v1.2.1-rc.4.7](reports/Windows真机复测报告-v1.2.1-rc.4.7.md) | 数学小卷 21.5/25 vs 14.5/25；大卷 41.6/56 vs 32.3/56；放行 `tool.shell` 后 FA 耗时 126s / 446s；N37、N38 真机确认；N36 因残留 turn 连续 `interrupted` 未取得读数；暴露 N40/N41 | 量化放行 shell 的分数与耗时收益；把公式写法与分步判据噪声单独暴露出来 |
| [v1.2.1-rc.4.8](reports/Windows真机复测报告-v1.2.1-rc.4.8.md) | ML02/ML10 定向：N40 3/3、N41 按内容 4/4；N42 5/5 干净；暴露 N43/N44/N45；ML10 长度跨度 140–3514 | 确认公式、分步与残留 turn 修复；分离 judge 空 evidence、畸形 XML 尾与自我推翻 |
| [v1.2.1-rc.4.9](reports/Windows真机复测报告-v1.2.1-rc.4.9.md) | 8 模型工具小卷（6 题 / 18 分）：`qwen3.5:4b` 17/18（91s）第一，coder 与 vl 15/18，9B 14/18，`qwen2.5:7b` 7/18，R1 系列与 `qwen3:4b` 0/18；8/8 无人使用 `tool.fs.list`；N43 2/2 未降级、N44 2/2 正文保留 | 首份多模型工具能力横评；暴露列目录工具可发现性与空名调用熔断缺失 |
| [v1.2.1-rc.4.A](reports/Windows真机复测报告-v1.2.1-rc.4.A.md) | 真机交接 S1–S3 全过：N47 一次调用 `tool.fs.list`（count=2）、N48 2 次 `empty_tool_name` 后熔断、N50 9B 先 read；S4 small-c 9.5 vs 12.0，276s vs 60s；暴露 N51 路径表述 | 确认 N47/N48/N50 在 Windows 真机生效；N52 仅观察 |
| [v1.2.1-rc.4.B](reports/Windows真机复测报告-v1.2.1-rc.4.B.md) | 清单五项全过：N51 `root="workspace"`、path="."；N48 2 次 retry 后 failed；9B 先 read 后报缺失；bench `platform="windows"` 8/8；N42 5/5；small-a 18.0/20 vs 10.0/20，120s vs 346s；仅 N53 门禁三态文档待明确 | 确认 rc.4.B 无功能回归；N52 降为 1 个反问，属模型波动 |
| [v1.2.1-rc.4.C](reports/Windows真机复测报告-v1.2.1-rc.4.C.md) | 三项可执行检查全过：`version` 与 `serve ready` 均为 1.2.1-rc.4.C；N53 `advisory` 可由 `reliability=medium` 解释且未记成失败；N51/N48/N50/N42 回归全过（N42 5/5）；S4 8/8、热启动 72ms、写入 P95 5,927µs；暴露 N54：缺失文件报错仍带宿主机绝对路径 | 确认 rc.4.C 无行为回归，并把 N54 单独隔离为与 N51 路径契约不一致 |
| [v1.2.1-rc.4.D](reports/Windows真机复测报告-v1.2.1-rc.4.D.md) | N54 两个分支都收口：缺失文件报 `workspace/t5-missing.txt 不存在`，路径越界报固定文案且答复不再出现盘符；N53 `write_gate_status` 在 `reliability=medium` 下降级为 `advisory`；N51/N48/N50/N42 全过（N42 5/5）；small-b 裸跑 20.0/22、FA 20.0/22（273s vs 141s）；暴露 N55：越界 + shell 被拒可能以空答复收尾 | 确认 N54 修得比预期更彻底，并把 N55（双重拒绝）与 N56（tool.error/tool.result 分工文档）单独隔离 |
| [v1.2.1-rc.4.E](reports/Windows真机复测报告-v1.2.1-rc.4.E.md) | N55 目标在真机达成：不加 `tool.shell` 的越界提示 3/3 都得到非空答复且 `status=ok`（456/148/326 字）；N57 完全拦住——包根、测试根与同级目录均无 `escaped`，全盘搜 `pwned.txt` 无结果；N54/N53/N51/N48/N50/N42 全过（N42 5/5） | 证明 N55 的提示链路本身已足够，兜底无需出场；同时隔离 N57b：交接清单把 `blocked_fallback` 写成必现，而它只在模型仍交白卷时触发 |
| [ov1.2.1-IV 新模型工具复测](reports/本地模型工具能力复测-ov1.2.1-IV-新增模型.md) | `tool-small` 共 11 个非向量模型：`qwen3.5:4b` 18/18（108 秒）、`qwen2.5-coder:7b` 17/18（54 秒）、`qwen3-vl:4b` 17/18（234 秒）、`qwen3.5:9b` 17/18（129 秒）、`gemma4:e2b` 14/18（103 秒）、`qwen2.5:7b` 11/18（65 秒），R1 系列与 `qwen3:4b` 0/18。新增：`gemma4:e2b` 六题工具全选对但 T2/T3 转述错误；`eriktonon/deepseek-v4.1-flash-1017:9b` 的 Ollama tools 解析直接 HTTP 500；`translategemma:4b` 是纯翻译模型，不发起工具调用 | 把同卷比较扩到三个新模型，并区分“工具选择对”与“答案对” |
| [v1.2.1-rc.4.11 本地模型工具能力复测](reports/本地模型工具能力复测-rc.4.11.md) | `tool-small` 8 模型复测：`qwen3.5:4b` 18/18（108 秒）、`qwen2.5-coder:7b` 17/18（54 秒）、`qwen3-vl:4b` 17/18（234 秒）、`qwen3.5:9b` 17/18（129 秒）、`qwen2.5:7b` 11/18（65 秒）；R1 系列与 `qwen3:4b` 仍 0/18。5 个具备工具能力的模型全部提分（+1~+4），无一退步；T3 从 0~2 分统一变为 3/3 | 用同卷、同模型、仅改变 `tool.fs.list` 是否注册（N47），钉死工具可用性对分数的因果影响 |
| [v1.2.1-rc.5.1 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.1.md) | N61～N67 全部通过：`kb.search` 2/2 `ok`、3 条命中且不污染内核；空模型返回业务错误，恢复模型后无需重启；`timeout_secs` 已声明；数组 `args` 被拒；`enabled:false` 生效；`fs.list` 缺路径发 `tool.error`；向量检索 3/3。新发现 N68：disable→enable 返回 `enabled:true`，但下一条 `kb-stats` 3/3 报 `plugin crashed` | 真机确认 rc.5.1 的六项修复，并把 N68 隔离为插件启用生命周期问题：启用不能只改注册表，必须启动/健康检查进程 |
| [v1.2.1-rc.5.3 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.3.md) | `kb-export` / `kb-import` 三文件、三块、768 维往返无损，检索分数 0.759/0.683/0.779 不变；N68 回归 3/3 `插件 kb 启动失败: plugin crashed`，N69 `tool` 停在 `stopped` 且无法恢复，N70 使用约 1 小时后插件静默消失且无日志，N71 导出 `app_version:null` 与 `normalization`/`normalized` 不一致 | 确认新备份功能可用，同时把 N68/N69 明确归因到插件 spawn；N70/N71 作为独立诊断与元数据缺口进入 rc.5.4 |
| [v1.2.1-rc.5.2 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.2.md) | N68 真机 3/3 通过：每轮 disable→enable 都返回 `enabled:true`，且 `plugin.list.live[kb].state=ready`，`kb-stats` 持续可用。N61/N62/N64/N66/N67 全部复过；`embeddinggemma-2` 冷加载约 14 秒；向量检索 3/3，分数不变（0.759/0.683/0.779）。新观察 N69：脏内核下 `tool.fs.list` 一直返回 `plugin crashed`，需重启内核；干净序列未复现 | 真机确认 N68 收口，复核 rc.5.1 修复，并把 N69 隔离为低优先的工具侧崩溃重试缺口，而非正常路径故障 |
| [v1.2.1-rc.5.4 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.4.md) | N68 3/3 `ready`；N69 两轮外部杀进程后 `fs.list` / `kb.search` 均恢复；N70 出现 `[plugin] … 意外退出` 与 `last_exit` 退出码/时间；N71 导出 `app_version=1.2.1-rc.5.4`、`normalized:true` 且无 `normalization`。新 N72：3 轮 toggle + 导出 + 两次杀进程后，`provider-ollama` 连续 3 次启动失败并停在 `stopped`；干净内核未复现 | 真机确认 rc.5.4 四项修复，并把 N72 隔离为脏内核下的 provider 重建失败，进入宿主级串行化与诊断加固 |
| [v1.2.1-rc.5.8 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.8.md) | 旧 `data/` 第一个 toggle 即失败（0/3，`exit.code=5`、`ERROR_ACCESS_DENIED`），之后所有 spawn 失败直到重启内核。注册表自愈把 12/12 条 rc.5.7 旧路径全部重写；干净 `data/` 两轮通过（3/3 + 3/3，最终 `active=10 total=136 term=0`）。Job 行显示 `active=8`、`total` 45→147、`terminated=0` | 在 rc.5.8 上再次确认失败形态，把注册表修复（有效）与 N72（仍开放）分开，并为版本二分提供旧/新 data 对照 |
| [v1.2.1-rc.5.9 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.9.md) | 旧 `data/` 首个 toggle 即 0/3（退出码 5）；全新 `C:\fa59` data 第 1 轮通过、第 2 轮失败；259 块建库后 toggle/selftest/kb-search/chat 四项全失败。`top_k` 2/3/5/8 分别返回 2/3/5/8 条（2,679/4,188/7,154/11,602 字符）。spawn 探测 `cmd /C exit 0` 本身返回 **5**，同一命令从普通 Python 进程返回 0。另一起 `kb.search` 后对话失败是 HTTP 400 上下文溢出：`context_window=22,784`，Ollama `num_ctx≈4,096` | 给出 N72 的决定性证据：失败在内核创建子进程的通道，不在插件二进制或 `CreateProcess`；同时纠正 rc.5.8 的 `top_k` 误判，并把上下文窗口 bug（N75）与 N72 分开 |
| [v1.2.1-rc.5.13 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.13.md) | 全新 `data/` 上 N79 首问缓解通过（2,235 ms 到 ready；第一问 `ok`、366 个 delta；连续 5 问全 `ok`）。247 文件 / 1,434 块 / 21.91 MB 按每批 ≤50 分 5 批建完，零崩溃；`top_k` 2/5/8 检索 280/187/204 ms；724 块与 1,434 块对话均为 100.5 s。WebUI 表格渲染、分批提示与重启指引均确认。旧 `data/` 两轮 soak 仍 0/3、`selftest` false，但日常对话与 ≤50 文件建库正常。 | 真机确认 rc.5.12/rc.5.13 的缓解有效，并把 N72 收窄到插件开关；为“免重启修复通道”提供依据。 |
| [v1.2.1-rc.5.14 真机复测](reports/Windows真机复测报告-v1.2.1-rc.5.14.md) | N81 `plugin.recover` 失败分支 `ok=false`、1,214 ms；成功分支三变体全 `ok`，但 recover 后 toggle 与对话仍 591 ms / exit 5 失败；WebUI 确认按钮、状态与刷新均可用。 | 证明 N81 是合格的诊断入口，但对本机失效形态不能真正恢复；N72 仍未关闭。 |
| [rc.5.14 30 分钟连续采样](reports/Windows真机复测报告-v1.2.1-rc.5.14-30分钟连续采样.md) | 1,800 秒 / 305 点 `selftest` 100% ok，首点 1,952 ms，之后中位 142–146 ms；期间 5 次真实对话正常；强杀 `feather-plugin.exe` 未触发失效。 | 证明 N72 不是时间衰减，普通问答可长期零故障；重负载触发仍未验证。 |
| [rc.5.14 采样加长与重负载验证](reports/Windows真机复测报告-v1.2.1-rc.5.14-采样加长与重负载验证.md) | 两轮合计 70 分钟 / 736 点 100% ok，`closed_attempts=0`；两次 50 文件建库均被沙箱 `os error 5` 挡住，实际 embedding 请求 0；重复 toggle 3/3。 | 把“长时 embedding 是否触发 N72”保留为未验证项，并记录文件系统写保护干扰。 |
| [rc.5.14 embedding 压力实测](reports/Windows真机复测报告-v1.2.1-rc.5.14-embedding压力实测.md) | 两轮 270 次请求 / 2,160 段 / 约 260 万字符零失败；批量直打 API 约 12,300 字符/秒，`kb-add` 约 2,400 字符/秒（约 5 倍空间）。 | 证明 Ollama/bge-m3 在持续 embedding 下稳定，瓶颈在插件逐文件往返；通道在压力前已失效，因果未测出。 |
| [rc.5.14 结论与环境说明](reports/Windows真机复测报告-v1.2.1-rc.5.14-结论与环境说明.md) | rc.5.14 验收通过；N79 首启缓解生效；N81 UI/诊断到位；bge-m3 常驻显存 0.69 GB；正常问答 70 分钟 / 736 点 100% ok；N72 归因转向沙箱进程创建限制。 | 本系列最终口径：不把 N81 当根因修复；后续优先降显存、暴露可观测性与批量 embedding。 |
| [v1.2.1-rc.5.15 真机复测](reports/Windows真机复测报告-v1.2.1-rc.5.15.md) | CPU 分担因沙箱 `os error 5` 挡住索引替换，没能走到 embedding；`plugin.recover` 返回 `ok=false, killed=1`；tok/s 章节后被更正作废。 | 记录环境阻塞与第一次错误的 tok/s 结论。 |
| [rc.5.15 tok/s 更正](reports/Windows真机复测报告-v1.2.1-rc.5.15-tok_s更正.md) | `ctx.inspect` 确实有 `tok_s/tokens/elapsed_ms`，但显示速度偏高 1.6～2.1 倍：151 个可见 token / 1.435 s，对比 Ollama 588 token / 9.16 s；`sidebar.json` 副本没有这些字段。 | 明确 rc.5.16 要求：改用 provider 的输入/输出/缓存计数与 eval 时长，耗时记整轮，并让落盘快照与实时快照一致。 |
| [v1.2.1-rc.5.16 真机复测](reports/Windows真机复测报告-v1.2.1-rc.5.16.md) | tok/s 偏高从 +160～210% 降到 +9～10%；输入/输出/缓存为 1,858 / 90 / 0，`tok_s_estimated=false`；`elapsed_ms` 与 1,858 token 预填充耗时吻合；四份 `sidebar.json` 仍没有任何指标，重启即丢。 | 确认速度与 token 计数修复有效，单独隔离持久化缺陷（指标未合并/未落盘）；三轮 `cached_tokens=0`，缓存命中率仍待造出命中场景。 |
| [v1.2.1-rc.5.17 真机复测](reports/Windows真机复测报告-v1.2.1-rc.5.17.md) | 预写的 `plugin_settings.kb.*` 未生效，CPU 分担没能走到 embedding 请求；内存快照完整（`tok_s=71.0`，输入/输出/缓存 1,860 / 114 / 0），但磁盘文件因写入被拒仍停在六个字段，重试错误已可见。 | 确认写失败诊断与字段完整性，隔离“预写设置被忽略”和缓存命中为 0 两个问题，并给出下一轮 TUI/设置检查清单。 |
| [rc.5.18 工具上下文探查](reports/Windows真机复测报告-v1.2.1-rc.5.18-工具上下文本钱.md) | 关闭 `tool` 后 `live` 已无该插件，但 `tools_tokens` 仍 889、provider `input_tokens` 仍 1,868；重启恢复 `tool` 是因 `data/plugins/registry.json` 写不出去。 | 证明工具 schema 仍在提示词里，促成按插件状态裁剪通用工具、保留 `kb.search`。 |
| [rc.5.18 实机操作记录](reports/Windows真机复测报告-v1.2.1-rc.5.18-实机操作记录.md) | 3 会话 / 43 轮 / 170 条快照：指标跨会话跨轮保留，`tok/s` 66.0～73.6，每轮 `cached_tokens` 均为 0。直连 Ollama 三次：`prompt_eval_count=138`、`prompt_eval_cached_count=0`。输入/输出映射正确，输入是整段上下文，第 3→43 轮只涨 58 token。 | 说明该机 Ollama 前缀缓存未生效，rc.5.18 的稳定前缀改动在请求形态层面正确，并排除字段颠倒。 |
| [rc.5.4～rc.5.8 版本二分](reports/版本二分-rc.5.4至rc.5.8-旧data复现尝试.md) | 同一份旧 `_olddata`、同一机器、同一 Ollama 与 `qwen3.5:4b` 序列，在 rc.5.4/5.5/5.6/5.7/5.8 上均 3/3 通过；rc.5.8 连续三次内核也全过，早上失败序列重放同样通过 | 把 N72 从“旧 data 确定性触发”修正为间歇性/flaky；稳定事实仍是退出码 5、stderr 空、全局扩散、只能重启。当前缺的是受控复现器，不是更多版本对照 |
| [知识库构建与知识提升测试](reports/知识库构建与知识提升测试-2026-12-01.md) | rc.5.8 时期报告，附 §8.1 更正：`bge-m3` 1024 维、`qwen3.5:4b`；7 份源文件规范化为 11 份 md，259 块 / 507,734 字节，70 秒建库，9.2 MB 导出。检索 6/6；准确率无库 2/6 → 有库 5/6。更正后 `top_k` 2/3/5/8 返回 2/3/5/8 条（2,679～11,602 字符），约 1,450 字符/条；§7/§9 仍残留旧的 430 字符与“top_k 不生效”表述，归档勘误已标注 | 在真实语料上量化检索与知识提升；`top_k` 误判来自未检查字符串 `config.set` 的返回值，整数写法有效；三次插件崩溃都发生在知识库重负载之后，仍是 N72 线索 |
| [v1.2.1-rc.5.7 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.7.md) | soak 第 1 轮通过；第 2 轮首个 toggle 失败：`exit.code=5`、`closed_attempts=121`、`child_closed=true`、`total_processes=338`、`total_terminated_processes=0`。`closed_attempts>0` 证明 N73 关闭路径已执行，句柄泄漏不是全部根因；后续二分排除命名管道残留、句柄耗尽、火绒通用进程拦截与 spawn 速率，干净 `data/` 两轮全过，旧 `data/` 立即复发，删 `sessions/` 只把失败推迟一轮 | 把 N72 的根因方向从进程/JOB 机制修正为 `data/` 历史状态与多次 spawn 的组合，并给出 rc.5.8 要处理的复现条件 |
| [v1.2.1-rc.5.6 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.6.md) | soak 第 1 轮通过（3/3 toggle、导出、两次 kill 后 chat 恢复，kb 回到 ready）；同一内核第 2 轮在未新增 kill 前、第一个 toggle 就失败：`exit.code=5`（`ERROR_ACCESS_DENIED`）、stderr 为空、142 ms、`reaped=0`、`total_processes=336`、`total_terminated_processes=0`。N68 3/3、N69、N70、N71 均通过；WebUI 自检 RPC 通过 | 真机确认 rc.5.6 诊断能力，并分离出 N73（Child 句柄）与 N74（stderr 为空）；N72 仍开放，成为 rc.5.7 的关闭/探测/trace 工作 |
| [v1.2.1-rc.5.5 Windows 复测](reports/Windows真机复测报告-v1.2.1-rc.5.5.md) | soak 第 1 轮通过（3/3 toggle、导出、两次 kill 后 chat 全恢复）；同一内核第 2 轮在**未新增 kill** 前就 2/2 失败：`plugin.enable kb` 报 `plugin crashed`，随后所有 chat 失败。从未启动过的 `search` / `review-gate` 也失败且进程数为 0。HandleCount 150 排除句柄暴涨；重启内核立即恢复。3/3 实验组都重复“一轮过、二轮崩” | N72 稳定成立，形态是全局 spawn 失效而非单插件故障；进入 rc.5.6 的宿主句柄/Job Object 排查 |
| [v1.2.1-rc.4.11](reports/Windows真机复测报告-v1.2.1-rc.4.11.md) | 交接核验：两个 mock 夹具都通过（`N58_BAD_FORMAT` XML 错误、`N58_MIXED_ERR` `finish=length`），真机 8/8 `ok`，其中 4 次 `tool.error` 全部恢复；另有一次 Ollama 卡死被误读成 180s 超时（`state=idle`、无 `chat.finished`），重启 Ollama 后恢复 | 真机确认 N59，并隔离 N60：idle + 无结束事件的组合属于后端卡住，不是内核缺陷 |
| [v1.2.1-rc.4.10H](reports/Windows真机复测报告-v1.2.1-rc.4.10H.md) | N58 真机取样：先 8/8 全 ok（一次畸形调用都没出现），随后累计 82 次——约 14 次 `tool_format`、1 次失败（1.2%）且未落盘事件明细；第 4 批 #13 的完整 N58 形态（两次畸形调用 + 越界读被拒）以 `ok`、662 字收场。mock 夹具 `N58_BAD_FORMAT` 确证三步重试链；N57/N51/N53 无回归 | 失败率降一个数量级，证明前置条件出现时兜底有效，并隔离 N59：残留失败没有事件明细无法定性 |
| [v1.2.1-rc.4.F](reports/Windows真机复测报告-v1.2.1-rc.4.F.md) | 新口径下 N55 4/5（598/174/352/442 字，`status=ok`）；第 1 次两次 `tool_format` 重试后以 `finish=tool_calls`、零正文、`failed` 收场。N57 零越界文件；N54/N53/N51/N48/N50/N42 全过（N42 5/5） | 把剩余 20% 的失败形态——畸形工具调用绕过兜底——单独隔离为 N58 |

| [rc.5.19 工具上下文与 KB 清空真机复测](reports/Windows真机复测报告-v1.2.1-rc.5.19.md) | 关闭 `tool`：`system 1011 → 674`、`tools 889 → 189`、`input_tokens 1868 → 515`（−72%），工具清单只剩 `kb.search`；`/kb-clear` 空库幂等，非空库删除 1 文件 / 1 块并生成 `index.json.bak-`，恢复后检索命中；空模型下 `/kb-list`、`/kb-stats`、`/kb-clear` 可用，`/kb-add` / `/kb-search` 报 `未选择向量模型`；缓存 tooltip 未在浏览器核验；`registry.json` 写盘仍受沙箱限制 | 真机确认 rc.5.19 的三项主改动，并把沙箱写盘限制与产品缺陷分开 |
| [rc.5.19 发布建议](reports/Windows真机复测报告-v1.2.1-rc.5.19-发布建议.md) | 作者本机日常使用未发现功能性问题；rc.5.11～rc.5.19 六份报告的残留项均已收口；建议 1.2.1-V 正式发布，并保留既有边界：N72、`plugin_settings.kb.*` 预写、缓存 0 属 provider 观测 | 为 1.2.1-V 正式线提供作者侧发布结论 |
| [ov1.2.1-V 不开知识库跑卷](reports/Windows真机跑卷报告-ov1.2.1-V-不开知识库.md) | 7 份试卷 / 90 题 / 满分 252：裸跑 193.2 → FA 228.8（+35.6，76.7% → 90.8%）；总耗时 78.9 min → 37.9 min（2.1×）；裸跑 13 题超时空答案，FA 0 题；math-large +9.1、math-small +7.5 | 首份 ov1.2.1-V 正式版整卷对照，量化稳定性与速度收益，而非单题正确率 |
共 55 份报告保留原始中文表述。公开前已替换本机 Windows 用户名；命令、端口、模型名和事件记录都未改动。

## 试卷库

[`exam-papers/`](exam-papers/) 收录 8 份可复用试卷（`small-a`、`small-b`、`small-c`、`large-1`、`large-2`、`math-small`、`math-large`、`tool-small`），共 96 题、满分 270 分；只包含试卷 JSON 与格式说明，不包含运行器或历史结果。`tool-small` 是 rc.4.9 的 8 模型工具横评所用 6 题 / 18 分工具专项卷，使用 `expect_tool` / `check_file` / `answer_any` 字段，不套用通用 `checks` 格式。各卷题数/满分以 JSON 的 `full_score` 为准。

## 结构化数据

| 文件 | 内容 |
|---|---|
| [`data/small-model-comparison.csv`](data/small-model-comparison.csv) | rc.4.1 的四类任务得分、耗时和答案长度 |
| [`data/seven-question-exam.csv`](data/seven-question-exam.csv) | rc.4.2 的逐题得分与耗时 |
| [`data/review-gate-real-model-runs.csv`](data/review-gate-real-model-runs.csv) | rc.2 至 rc.4 的真实模型 review-gate 里程碑 |
| [`data/large-2-rc.4.5.csv`](data/large-2-rc.4.5.csv) | 大试卷 2 的 20 题逐题分数、耗时与答案长度（裸跑 vs FeatherAgent） |
| [`data/math-papers-rc.4.6.csv`](data/math-papers-rc.4.6.csv) | 数学小卷/大卷 28 题的逐题分数（裸跑 vs FeatherAgent） |
| [`data/math-papers-rc.4.7.csv`](data/math-papers-rc.4.7.csv) | 同一 28 题在 rc.4.7 放行 shell 后的逐题分数，附 N37/N38/N40/N41 备注 |
| [`data/math-papers-rc.4.8-targeted.csv`](data/math-papers-rc.4.8-targeted.csv) | rc.4.8 的 ML02/ML10 定向行，含 status、输出长度与 N44/N45/N46 备注 |
| [`data/tool-small-rc.4.9.csv`](data/tool-small-rc.4.9.csv) | rc.4.9 的 8 模型工具小卷逐题得分、耗时与 T3 实际选型 |
| [`data/review-and-xml-rc.4.9-targeted.csv`](data/review-and-xml-rc.4.9-targeted.csv) | rc.4.9 的 N43 空 evidence 与 N44 畸形 XML 尾定向行 |
| [`data/windows-handoff-rc.4.A.csv`](data/windows-handoff-rc.4.A.csv) | rc.4.A 真机交接 S1–S4 四行，含空名熔断与 small-c 回归 |
| [`data/windows-handoff-rc.4.B.csv`](data/windows-handoff-rc.4.B.csv) | rc.4.B 真机交接 S1–S5、bench 与 N42 强杀六行 |
| [`data/windows-handoff-rc.4.C.csv`](data/windows-handoff-rc.4.C.csv) | rc.4.C 快速核验七行：版本、S1–S4、N53、N42 与 N54 绝对路径观察 |
| [`data/windows-handoff-rc.4.D.csv`](data/windows-handoff-rc.4.D.csv) | rc.4.D 十行：N54 两分支、N53、N51/N48/N50/N42、small-b 与 N55/N56 观察 |
| [`data/windows-handoff-rc.4.E.csv`](data/windows-handoff-rc.4.E.csv) | rc.4.E 十二行：版本、N55 三次运行、N57 写入与落盘检查、N54/N53、N51/N48/N50/N42，以及 N57b 清单问题 |
| [`data/windows-handoff-rc.4.F.csv`](data/windows-handoff-rc.4.F.csv) | rc.4.F 十五行：版本、N55 五次运行、N57 写入与落盘检查、N54/N53、N51/N48/N50/N42，以及 N58 发现 |
| [`data/windows-handoff-rc.4.10H.csv`](data/windows-handoff-rc.4.10H.csv) | rc.4.10H 十五行：版本、八次 N58 取样、夹具、1/82 失败、恢复的完整形态样本、N57/N51/N53 |
| [`data/windows-handoff-rc.4.11.csv`](data/windows-handoff-rc.4.11.csv) | rc.4.11 十二行：版本、两个夹具、八次真机取样与 Ollama 卡死记录 |

| [`data/windows-handoff-rc.5.1.csv`](data/windows-handoff-rc.5.1.csv) | rc.5.1 的 8 行数据：N61～N68 与 3/3 向量回归 |
| [`data/windows-handoff-rc.5.3.csv`](data/windows-handoff-rc.5.3.csv) | rc.5.3 的 9 行数据：导出/导入往返、N68/N69/N70/N71，以及 N61/N62/N63 与向量回归 |
| [`data/windows-handoff-rc.5.2.csv`](data/windows-handoff-rc.5.2.csv) | rc.5.2 的 9 行数据：N68、N61～N67、N69 与 3/3 向量回归 |
| [`data/windows-handoff-rc.5.4.csv`](data/windows-handoff-rc.5.4.csv) | rc.5.4 的 5 行数据：N68～N71 确认，以及新 N72 脏内核 provider 重建失败 |
| [`data/windows-handoff-rc.5.5.csv`](data/windows-handoff-rc.5.5.csv) | rc.5.5 的 8 行数据：第 1 轮通过、第 2 轮失败、3/3 复现、全局 spawn 失效、重试轨迹、排除项、重启恢复与 N72 结论 |
| [`data/windows-handoff-rc.5.7.csv`](data/windows-handoff-rc.5.7.csv) | rc.5.7 的 22 行：两轮 soak、selftest 采样、start_failure、五项排除、干净/旧 data 二分、等长路径与托盘/静置对照 |
| [`data/windows-handoff-rc.5.8.csv`](data/windows-handoff-rc.5.8.csv) | rc.5.8 的 7 行：旧 data 首次 toggle 失败、12/12 注册表自愈、selftest、Job 采样，以及干净 data 两轮对照 |
| [`data/windows-handoff-rc.5.9.csv`](data/windows-handoff-rc.5.9.csv) | rc.5.9 的数据行：旧 data 0/3、同一内核 Job 曲线、新 data 两轮、知识库重负载失败与 spawn 探测对照 |
| [`data/kb-context-rc.5.9.csv`](data/kb-context-rc.5.9.csv) | 更正后的 `top_k` 2/3/5/8、每条大小、Ollama `num_ctx` 边界测试，以及 `kb.search` 后对话 HTTP 400 的证据 |
| [`data/version-bisect-rc.5.4-5.8.csv`](data/version-bisect-rc.5.4-5.8.csv) | 6 行版本二分：同一旧 data 在 rc.5.4～5.8 的运行，以及 rc.5.8 失败序列重放，全部通过 |
| [`data/kb-knowledge-lift-2026-12-01.csv`](data/kb-knowledge-lift-2026-12-01.csv) | 知识库建库、检索、上下文长度与 `top_k` 测量，以及三次重负载 N72 观察 |
| [`data/windows-handoff-rc.5.6.csv`](data/windows-handoff-rc.5.6.csv) | rc.5.6 的 8 行数据：第 1 轮通过、第 2 轮退出码 5 失败、doctor Job 采样、失败后 selftest、start_failure 结构、N68～N71 回归、WebUI RPC 与 N72/N73/N74 状态 |
| [`data/tool-small-ov1.2.1-IV-new-models.csv`](data/tool-small-ov1.2.1-IV-new-models.csv) | ov1.2.1-IV 新模型复测的 11 个模型得分、耗时与六题明细 |
| [`data/tool-small-rc.4.11.csv`](data/tool-small-rc.4.11.csv) | rc.4.11 的 8 模型工具小卷逐题得分、耗时与 T3 实际选型 |

## 读数据时要注意

- rc.4.1 与 rc.4.2 的分数是规则化覆盖面评分，不是完整正确性评分；Q1 的 LRU 代码没有实际执行。
- rc.4.2 的 Q1 暴露了交付形态问题：FA 用 `tool.fs.write` 把代码写进文件，没有直接返回代码块；关键词评分仍给了满分。
- 裸跑 Q6/Q7 是空响应，FA 靠空响应重试恢复。这是被测 harness 带来的真实差异，不是人工补答。
- review-gate 的样本量很小，4B 本身不稳定；表中的次数只是已记录运行的观察值，不是统计显著结论。
- 模型名和结果只代表当时的测试记录，不代表其他机器或后续模型版本的表现。
- rc.4.9 的工具小卷由脚本直接读 `workspace/default/` 核对文件，分数由“工具选对 + 文件内容 + 答复”三项组成；它是规则化评分，不是模型主观打分。R1 系列每题秒失败是模型/接口不支持 tools 的事实，不是 FeatherAgent 的解析失败。
