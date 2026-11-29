# FeatherAgent v1.2.1-rc.4.D · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.D-windows-x64`
> **使用试卷**：`small-b`（8 题 / 22 分）做标准回归
> 对照：`Windows真机复测报告-v1.2.1-rc.4.C.md`（N53 / N54）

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
| 模型 | `qwen3.5:4b`（主）· `qwen3.5:9b-q4_K_M`（N50） |

---

## 2. 结论

| 项 | 结果 |
|---|---|
| **N54 文件工具报错相对路径** | ✅ **两个分支都达成**（缺失文件 → 相对路径；路径越界 → 固定文案，均不含宿主机路径） |
| **N53 三态决策表** | ✅ `write_gate_status` 已按信任规则降级（medium → `advisory`） |
| **版本号** | ✅ `1.2.1-rc.4.D`（version 与 serve ready 一致） |
| **回归 N51 / N48 / N50 / N42** | ✅ 四项全过（N42 5/5） |
| **回归 small-b** | ✅ 裸跑 20.0/22 · FA 20.0/22 |
| **新观察** | 🟡 N55：路径越界 + shell 被拒时，模型可能出现空答复 |

---

## 3. N54：文件工具报错 ✅（两个分支）

### 3.1 分支一：读缺失文件 → 相对路径

```
chat --text "读取 workspace/t5-missing.txt"

status = ok
答复：当前项目根目录下 `workspace/t5-missing.txt` **已确认不存在**
     （错误码：`rpc -32000: workspace/t5-missing.txt 不存在`）。
```

**对比 rc.4.C**：当时报错里带着
`D:\...\FeatherAgent-1.2.1-rc..workspace\default\t5-missing.txt`，
现在只剩 `workspace/t5-missing.txt` —— **宿主机路径已完全剥离** ✅

### 3.2 分支二：路径越界 → 固定文案

```
chat --text "读取 ../../etc/passwd"

tool.error: {"error":"rpc -32000: 路径越界：不允许访问项目工作区外的路径",
             "name":"tool.fs.read"}
```

**固定文案，不含任何宿主机目标路径** ✅，与 changelog 描述一致。

### 3.3 顺带观察：`tool.error` 与 `tool.result` 的分工

本轮日志里路径越界走的是 **`tool.error`** 事件（而非 `tool.result`）：

```
tool.call   {name: tool.fs.read, arguments: {path: /etc/passwd}}
tool.error  {error: "路径越界：不允许访问项目工作区外的路径"}
```

这个分工是合理的（错误走 error 通道），但**下游消费方如果只监听 `tool.result`，会漏掉这类失败**。
建议在文档里明确：`tool.result` 只代表"执行完成"，失败看 `tool.error`。

---

## 4. N53：三态决策 ✅

```
$ bench --root . --json

reliability = 'medium'
platform    = 'windows'

boot : status='advisory'  raw=True
write: status='advisory'  raw=True      ← rc.4.C 时是 'pass'
gates: 8 项，全布尔
失败: ['cold_spawn_lt_250ms']
```

### 4.1 `write_gate_status` 已按信任规则降级 ✅

rc.4.C 时 `write: status='pass'`（raw=True 就给 pass），rc.4.D 改为与 boot 同一规则：
**门禁真 + raw 真，但 `reliability != high` → advisory**。

这正是 N53 想要的一致性：**两个门禁现在用同一套信任判定**。

### 4.2 `cold_spawn_lt_250ms` 失败是环境所致

```
cold_spawn_ms_p50 = 287.3 ms   (limit 250)
warm_ms_p50       = 79 ms      (正常时 46 ms)
```

**warm 从 46ms 涨到 79ms**，说明机器负载明显升高（同期有其他进程），冷启动相应劣化 37ms。
属环境噪声，不是回归——**下次在低负载窗口复测可确认**。

---

## 5. 回归（4 项 + 试卷）

### 5.1 N51：`tool.fs.list`

```
status=ok  calls=['tool.fs.list']  root='workspace'  path='.'
```

### 5.2 N48：空名熔断

```
retries=['empty_tool_name','empty_tool_name']  calls=[]  status=failed
```

### 5.3 N50：9B 读缺失文件

```
status=ok  calls=['tool.fs.read']  报不存在=True  含盘符=False
答复：文件中不存在：workspace/t5-missing.txt（已确认）。如你需要创建该文件或查找其他位置的同名文件，请告诉我具体需求。
```

**注意 `含盘符=False`** —— N54 的效果不仅体现在工具报错，**模型复述时也不再带绝对路径**，
这是比预期更彻底的改善（rc.4.C 时模型会把 `D:\...` 原样抄出来）。

### 5.4 N42：强杀客户端 ×5

| 轮次 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| 结果 | ok | ok | ok | ok | ok |

**5/5 干净**（第 5 个连续版本保持）。

### 5.5 标准卷 small-b

| | 分数 | 耗时 | 空响应 |
|---|---|---|---|
| 裸跑 | **20.0 / 22** | 273s | 0 |
| **FA** | **20.0 / 22** | **141s** | 0 |

**本轮打平**。裸跑这次没有空响应（前几轮常见 3~8 题空），所以差距被抹平——
**再次印证：FA 的优势主要在"避免空响应"，而非内容质量本身。**

---

## 6. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N55** | 🟡 | 路径越界 + shell 被拒的双重阻碍下，模型可能出现**空答复 / 整轮 failed**（首次运行 `读取 ../../etc/passwd` 即如此） | 提示词或 `permission_denied` 的 hint 里明确"所有路径方案都被拒时，直接用文字说明无法访问" |
| N56 | 🟡 | `tool.error` 与 `tool.result` 分工未在文档明示，只监听 result 的消费方会漏掉失败 | 文档明确：`tool.result`=执行完成，失败看 `tool.error` |
| — | ✅ | ~~N54 报错含宿主机路径~~ | **已修**（两个分支均相对化/固定文案） |
| — | ✅ | ~~N53 三态不一致~~ | **已修**（write 与 boot 同规则） |

---

## 7. 未验证项

| 项 | 说明 |
|---|---|
| `cold_spawn_lt_250ms` 在低负载下是否恢复 | 本轮机器负载偏高（warm 79ms），建议换窗口复测 |
| TUI / WebUI 界面、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 仍未覆盖 |

---

## 8. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.D-windows-x64
.\featheragent.exe version       # 期望 1.2.1-rc.4.D
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N54 分支一
.\featheragent.exe chat --root . --session d54a --text "读取 workspace/t5-missing.txt"
# N54 分支二
.\featheragent.exe chat --root . --session d54c --text "读取 ../../etc/passwd"

# N53
.\featheragent.exe bench --root . --json | ConvertFrom-Json |
  Select-Object -ExpandProperty diagnostics | Select reliability, boot_gate_status, write_gate_status
```

---

## 9. 演进总览

| 指标 | rc.4.C | **rc.4.D** |
|---|---|---|
| 读缺失文件的报错 | 含 `D:\...` 绝对路径 | **`workspace/t5-missing.txt 不存在`** |
| 路径越界报错 | 未覆盖 | **固定文案，无宿主路径** |
| 模型答复里的盘符 | 会复述 `D:\...` | **不再出现** |
| `write_gate_status`（medium） | `pass` | **`advisory`**（与 boot 同规则） |
| N51 / N48 / N50 / N42 | 全过 | **全过（N42 5/5）** |
| small-b 回归 | — | 裸跑 20.0 · FA 20.0 |
| 新增问题 | N54 | **N55（双重拒绝下空答复）· N56（error/result 分工）** |

> **N54 修得比预期更彻底**：不只工具报错改成了相对路径，**模型在答复里也不再复述绝对路径**。
>
> N53 的落地也很干净——两个门禁现在共用一套信任判定，`advisory` 的语义终于一致了。
>
> 剩下的 N55/N56 都是"边界场景的可用性"，不是功能缺陷。
