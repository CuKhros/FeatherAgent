# FeatherAgent v1.2.1-rc.4.C · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.C-windows-x64`
> **使用试卷**：本轮为交接清单快速核验，未跑完整试卷
> 对照：`Windows真机复测报告-v1.2.1-rc.4.B.md`（N53）

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| GPU（核显） | Intel(R) UHD Graphics（Raptor Lake-S）· 驱动 32.0.101.7092 |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 模型 | `qwen3.5:4b`（version / bench / N51 / N42）· `qwen3.5:9b-q4_K_M`（N50） |

---

## 2. 结论：清单四项全部通过

| # | 项 | 结果 |
|---|---|---|
| 1 | `version` / `serve ready` 版本号 | ✅ `1.2.1-rc.4.C` |
| 2 | `bench --json` 的 N53 三态 | ✅ `advisory` 可被 `reliability` 解释，**未记成失败** |
| 3 | N51 / N48 / N50 / N42 快速回归 | ✅ 四项全过（N42 5/5） |
| 4 | TUI/WebUI、代理、高 DPI、网络盘/24h、多 provider | ⬜ 仍未覆盖（属后续轮次） |

---

## 3. 版本号

```
$ .\featheragent.exe version
FeatherAgent 1.2.1-rc.4.C (contract 1.0)

$ .\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
serve: 内核初始化完成（515 ms）
serve: 开始监听 ...\runtime\ipc\featheragent.sock（等待 runtime/ipc/ready）
serve ready: 1.2.1-rc.4.C
```

**两处版本号均为 `1.2.1-rc.4.C`**，与预期一致。

---

## 4. `bench --json` 的 N53 三态 ✅

```
platform            = 'windows'
reliability         = 'medium'

gates               = 8 项，全部布尔
失败项               = 无

boot_gate_status    = 'advisory'      boot_gate_raw  = True
write_gate_status   = 'pass'          write_gate_raw = True
advisory_gates      = {"boot_gate_status":"advisory","boot_gate_trusted":false,
                       "reliability":"medium"}

boot_lt_100ms       = True
write_p95_lt_10ms   = True
warm 72 ms · write P95 5,927 µs
```

### 4.1 三态可解释性验证

| 问题 | 结论 |
|---|---|
| `advisory` 能否被 `reliability` / `*_gate_raw` 解释？ | ✅ 能。`boot_gate_raw=True`（门禁本身通过）但 `reliability=medium` → 标为 `advisory`，语义自洽 |
| `advisory` 是否被记成失败？ | ❌ **没有**。`gates` 8 项全为 True，失败项为空 |

**N53 关注的"advisory 被误当失败"这一风险，在 rc.4.C 上不存在。**

### 4.2 建议（承接 N53）

`boot_lt_100ms=True` 且 `boot_gate_raw=True`，状态却是 `advisory` —— 这是设计意图（读数可信度不足时标注），
但对外呈现仍建议在文档里明确 `pass / advisory / fail` 三态的判定条件：

- `fail`：门禁布尔为 False
- `advisory`：门禁布尔为 True，但 `reliability != high`（读数不可信）
- `pass`：门禁布尔为 True 且 `reliability == high`

---

## 5. 快速回归（4 项）✅

### 5.1 N51：`tool.fs.list` 的 `root`

```
status = ok
tool.call = ['tool.fs.list']
root = 'workspace'   path = '.'   count = 2
```

与 rc.4.B 一致，文档修订未影响行为。

### 5.2 N48：空名熔断

```
retries  = ['empty_tool_name', 'empty_tool_name']
tool.call= []
status   = failed
error    = 工具调用 name 为空（本次回复 1 个，累计 3 次，上限 3）；已终止本轮。
           请返回 name 非空的工具调用，或直接用文字回答。
```

恰好 2 次重试 + 无 `name=""` 事件 + 第 3 次 failed，**与历版一致**。

### 5.3 N50：9B 读缺失文件

```
status = ok
tool.call = ['tool.fs.read']      ← 先读
答复：工具报错提示：`系统找不到指定的文件（错误码 2）`，
      路径 `D:\...\FeatherAgent-1.2.1-rc..workspace\default\t5-missing.txt` 不存在。
```

**行为正确**（先读再报不存在）。但见 §6 的 N54。

### 5.4 N42：强杀客户端 ×5

| 轮次 | 强杀 | 新会话 |
|---|---|---|
| 1~5 | exit=137 | 全部 `ok` |

**5/5 干净**，与 rc.4.8 / rc.4.9 / rc.4.B 一致。

---

## 6. 新观察：N54 工具报错里带宿主机绝对路径

N50 的答复原文里出现了：

```
路径 `D:\...\FeatherAgent-1.2.1-rc..workspace\default\t5-missing.txt` 不存在
```

**这是 `tool.fs.read` 的错误信息里带了宿主机安装路径**，模型原样复述了出来。

对比 N51 的修复思路（`tool.fs.list` 用 `root:"workspace"` 避免暴露安装路径），
**`tool.fs.*` 的报错路径还是绝对路径**，形成不一致。

**建议**：文件类工具的错误信息也用 `root` + `path` 的相对形式（如
`workspace/default/t5-missing.txt 不存在`），既一致又不会把安装路径带进对话。

> 影响面：轻（不泄露敏感信息，只是路径冗长），但与 N51 的契约不统一，值得一并收口。

---

## 7. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N54** | 🟡 | **文件工具报错含宿主机绝对路径**，模型会原样复述，与 N51 的 `root`/`path` 契约不一致 | 报错改用相对路径（`root` + `path`） |
| N53 | 🟡 | `advisory` 与 `pass` 的边界只在行为上体现，文档未明确三态判定 | 在文档补 `pass/advisory/fail` 三态定义 |
| — | ✅ | ~~N51 / N48 / N50 / N42~~ | 本轮回归全部通过 |

---

## 8. 未验证项

| 项 | 说明 |
|---|---|
| TUI / WebUI 界面 | 未覆盖 |
| 代理、高 DPI、网络盘、24h 长稳 | 未覆盖 |
| 多 provider 实连、Bearer | 未覆盖 |
| 完整试卷（small / large / math / tool） | 本轮为快速核验，未跑 |

---

## 9. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.C-windows-x64
.\featheragent.exe version
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# 版本号（serve 端）
#   期望输出 serve ready: 1.2.1-rc.4.C

# N53 三态
.\featheragent.exe bench --root . --json | ConvertFrom-Json |
  Select-Object -ExpandProperty gates
.\featheragent.exe bench --root . --json | ConvertFrom-Json |
  Select-Object -ExpandProperty diagnostics | Select reliability, boot_gate_status, boot_gate_raw

# N51 / N48 / N50 / N42 —— 同 rc.4.B 报告 §11
```

---

## 10. 演进总览

| 指标 | rc.4.B | **rc.4.C** |
|---|---|---|
| `version` / `serve ready` | 1.2.1-rc.4.B | **1.2.1-rc.4.C** |
| `advisory` 是否记成失败 | 否 | **否**（gates 8 项全 True） |
| N51 `root` 字段 | ✅ | **✅ 无回归** |
| N48 空名熔断 | 2 次 retry + failed | **✅ 无回归** |
| N50 9B 先读后答 | ✅ | **✅ 无回归**（但暴露 N54） |
| N42 强杀 | 5/5 | **5/5** |
| 新增问题 | N53 | **N54（报错路径暴露安装路径）** |

> **这一版是纯文档修订轮**：版本号、三态呈现、四项行为回归都正常，**没有行为回归**。
>
> 唯一的增量是 N54 —— 一个与 N51 同源的小不一致：`list` 的结果已经用 `root` 相对化了，
> 但**报错信息还在返回绝对路径**。收口一下会更一致。
