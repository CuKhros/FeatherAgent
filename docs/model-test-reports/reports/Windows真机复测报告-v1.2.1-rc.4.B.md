# FeatherAgent v1.2.1-rc.4.B · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.B-windows-x64`
> **使用试卷**：`small-a`（8 题 / 20 分）做标准回归；S1~S4 为交接清单场景
> 对照：`Windows真机复测报告-v1.2.1-rc.4.A.md`（N51 / N52）

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| GPU（核显） | Intel(R) UHD Graphics（Raptor Lake-S）· 驱动 32.0.101.7092 |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理（`100% GPU`） |
| 模型 | `qwen3.5:4b`（S1/S2/N42/small-a）· `qwen3.5:9b-q4_K_M`（S3） |

---

## 2. 结论：清单五项全部通过

| 场景 | 目标 | 结果 |
|---|---|---|
| **S1** | N51：`tool.fs.list` 增加 `root` 字段 | ✅ `root='workspace'`、`path='.'`、`count=2` |
| **S2** | 空名熔断仍为 2 次 retry 后 failed | ✅ 逐字符合 |
| **S3** | 9B 先 read 再报不存在 | ✅ 通过（反问从 2 个降为 1 个） |
| **S4** | `bench --json` 的 `platform` 与门禁 | ✅ `platform='windows'`，8 项门禁全过 |
| **N42** | 强杀客户端时序（清单列为未覆盖） | ✅ **5/5 干净** |
| **回归** | 标准卷 `small-a` | ✅ 裸跑 10.0/20 · FA 18.0/20 |

---

## 3. S1：N51 —— `root` 字段 ✅

```
chat --text "列出 workspace 下所有文件"

status = ok
tool.call = ['tool.fs.list']
root   = 'workspace'
path   = '.'
count  = 2
entries= ['.featheagent', 't1.txt']
```

**与清单要求逐条对上**：`tool.call=['tool.fs.list']` ✅ · 含 `root:"workspace"` ✅ · `path:"."` ✅。

**改进点**：rc.4.A 只有 `path:"."`，模型得自己把它解释成"workspace"；现在直接给了 `root`，
模型可以拼出 `workspace/sub` 而不必知道宿主机安装路径——**这条补得很到位**。

---

## 4. S2：空名熔断（回归）✅

```
retries  = ['empty_tool_name', 'empty_tool_name']    ← 恰好 2 次
tool.call= []                                        ← 无 name="" 事件
status   = failed
error    = 工具调用 name 为空（本次回复 1 个，累计 3 次，上限 3）；已终止本轮。
           请返回 name 非空的工具调用，或直接用文字回答。
```

与 rc.4.A **完全一致**，未因 N51 的改动产生回归。

---

## 5. S3：9B 读取缺失文件 ✅（附 N52 观察）

```
status    = ok
tool.call = ['tool.fs.read']        ← 先读
答复      = 该文件不存在于当前项目根目录下，或者路径有误。请检查文件名或提供正确的项目上下文
            （例如：是否应在某个子项目中读取？）。
```

**行为正确**：先发起读取，再明确报"不存在"。

**N52 观察（仅记录，不处理）**：本轮只有 **1 个反问**（rc.4.A 是 2 个）：
- rc.4.A：`是否应为 t5-missing.txt？当前目录有哪些 .txt？`（2 问）
- rc.4.B：`是否应在某个子项目中读取？`（1 问）

属模型输出波动，changelog 已声明「observation-only」，本轮不作问题处理。

---

## 6. S4：`bench --json` ✅

```
platform            = 'windows'
gates               = 8 项，全部为布尔（无非布尔项）
失败项              = 无
boot_lt_100ms       = True
write_p95_lt_10ms   = True
cold_spawn_lt_250ms = True

warm      = 46 ms
cold      = 181 ms
write P95 = 3,980 µs

write_gate_status = pass
boot_gate_status  = advisory
```

**`platform` 字段正确为 `windows`，8 项门禁全绿。**

### 6.1 一点观察：`boot_gate_status=advisory` 但 `boot_lt_100ms=True`

门禁本身通过，状态却是 `advisory` —— 因为 `reliability` 判为 medium（受 CPU 负载影响），
按 N9 的规则会标 advisory 而不是 pass。

这与设计一致（"读数可信度不足时标注"），但对外呈现上，"通过却 advisory"容易让人疑惑。
若后续有对外看板，建议把 `boot_gate_status` 的取值语义在文档里写清（`pass` / `advisory` / `fail`）。

---

## 7. N42：强杀客户端时序 ✅ 5/5

清单第 5 条指出 N42 强杀时序"仍未在 rc.4.B 真机覆盖"，本轮补测：

| 轮次 | 强杀 | 新会话 |
|---|---|---|
| 1 | exit=137 | ok |
| 2 | exit=137 | ok |
| 3 | exit=137 | ok |
| 4 | exit=137 | ok |
| 5 | exit=137 | ok |

**5/5 干净**，与 rc.4.8 / rc.4.9 的结论一致，N51 改动未影响该路径。

---

## 8. 标准卷回归：small-a

| | 分数 | 占比 | 耗时 | 空响应 |
|---|---|---|---|---|
| 裸跑 | **10.0 / 20** | 50% | 346s | 多题空响应 |
| **FA** | **18.0 / 20** | **90%** | **120s** | 0 |

- FA 拿到 18/20，失分集中在需要严格格式的题
- 耗时 FA 为裸跑的 **1/3**
- **未见与 `tool.fs.list` / 空名熔断改动相关的异常**（本卷基本不触发工具路径）

---

## 9. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| N53 | 🟡 | `boot_gate_status=advisory` 与 `boot_lt_100ms=True` 并存，对外语义易混淆 | 文档明确 `pass/advisory/fail` 三态含义 |
| — | ✅ | ~~N51 `tool.fs.list` 缺 `root`~~ | **已修**（`root='workspace'`，路径语义自明） |
| — | ✅ | ~~N52 9B 两个反问~~ | 本轮降为 1 个，属模型波动，changelog 已声明 observation-only |

**本轮无新增功能性缺陷。**

---

## 10. 未验证项

| 项 | 说明 |
|---|---|
| TUI / WebUI 界面 | 未做（历轮一直未覆盖） |
| 代理、高 DPI、网络盘、24h 长稳 | 未做 |
| 多 provider 实连、Bearer | 未做 |
| 附件选择器 / PTY、策略下拉、权限弹窗、设置页字段 | 未做 |

---

## 11. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.B-windows-x64
mkdir workspace\default -Force
"HELLO_TOOL" | Out-File -Encoding utf8 workspace\default\t1.txt
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# S1
.\featheragent.exe chat --root . --session b47 --text "列出 workspace 下所有文件"

# S2
.\featheragent.exe serve --root . --provider provider-mock --force
.\featheragent.exe chat --root . --session b48 --text "EMPTY_TOOL_NAME"

# S3
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:9b-q4_K_M
.\featheragent.exe chat --root . --session b50 --text "读取 workspace/t5-missing.txt"

# S4
.\featheragent.exe bench --root . --json | ConvertFrom-Json |
  Select-Object -ExpandProperty diagnostics | Select platform

# 回归
cd ..\exam_papers
python exam_run.py small-a 8 <FeatherAgent 目录>
```

---

## 12. 演进总览

| 指标 | rc.4.A | **rc.4.B** |
|---|---|---|
| `tool.fs.list` 返回 | `path:"."`（语义模糊） | **`root:"workspace"` + `path:"."`** |
| S2 空名熔断 | 2 次 retry + failed | **一致，无回归** |
| S3 9B 读缺失文件 | 先 read 后报不存在（2 反问） | **同（1 反问）** |
| bench `platform` | — | **`windows`，8 项门禁全绿** |
| N42 强杀 | 5/5 | **5/5** |
| small-a 回归 | — | **裸跑 10.0 · FA 18.0** |
| 阻断级缺陷 | 0 | **0** |

> **这一版只改了一个字段，但改得准**：`root` 让 `tool.fs.list` 的结果自解释，
> 模型不用再猜"`.` 是哪个目录"。
>
> 五项清单全部通过、N42 补测 5/5、标准卷回归正常 —— **没有发现新的功能性问题**，
> 剩下的都是长期挂着的 UI / 环境类未覆盖项（TUI、WebUI、代理、高 DPI、网络盘、24h）。
