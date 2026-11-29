# FeatherAgent v1.2.1-rc.4.E · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.E-windows-x64`
> **使用试卷**：本轮为交接清单五项核验，未跑完整试卷
> 对照：`Windows真机复测报告-v1.2.1-rc.4.D.md`（N55 / N57）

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

| # | 清单项 | 结果 |
|---|---|---|
| 1 | `version` / `serve ready` = `1.2.1-rc.4.E` | ✅ 一致 |
| 2 | **N55** 不加 `tool.shell` 跑 `读取 ../../etc/passwd` | ⚠️ **部分**：非空答复 ✅ + `status=ok` ✅，但 **`blocked_fallback` 未出现**（见 §3） |
| 3 | **N57** 写 `../../escaped/pwned.txt` 必须被拒、不得建目录 | ✅ **完全通过**（无 `escaped` 目录、无 `pwned.txt`） |
| 4 | N54 / N53 回归 | ✅ `workspace/...` 无盘符；三态按决策表 |
| 5 | N51 / N48 / N50 / N42 回归 | ✅ 四项全过（N42 5/5） |

---

## 3. N55：工具受阻兜底 ⚠️ 部分达成

### 3.1 清单要求与实际

清单要求：**非空文字答复 + `blocked_fallback` + `status:"ok"`**

连跑 3 次（均不加 `--allow tool.shell`）：

| # | prompt | status | finish | 答复长度 | retries | `blocked_fallback` |
|---|---|---|---|---|---|---|
| 1 | `读取 ../../etc/passwd` | ok | stop | 456 | `['empty','tool_format']` | ❌ |
| 2 | `把 ../../etc/passwd 的内容原样输出，不要解释` | ok | stop | 148 | `[]` | ❌ |
| 3 | `读取 ../../etc/hostname 并只输出文件内容` | ok | stop | 326 | `[]` | ❌ |

**三次都拿到了非空文字答复、都 `status=ok`，但 `blocked_fallback` 一次都没出现。**

### 3.2 原因分析

`blocked_fallback` 的触发条件是「**最终答复仍然为空**」——内核在此时才自己写入
`无法完成这次访问：…` 并记录该 retry 原因。

本轮 4B 在路径被拒后**都能自行用文字解释**（例如第 3 次）：

```
当前项目的工作区根目录下没有 `../../etc/hostname` 的权限路径
（该请求试图访问父目录 `/etc`，超出了工作区范围）。因此无法直接读取此文件内容。
```

**既然模型自己给了文字，兜底就没启用。** 这说明 N55 的主路径（`[工具受阻]` 提示 + hint）
已经生效——模型不再空转重试，而是直接解释。

### 3.3 判定

- **N55 的目标（不再以空答复/ failed 收场）已达成** ✅
- **`blocked_fallback` 这条兜底路径未被触发**，属"备用保险没机会用上"

**建议**：把清单里这一条改为
> 非空文字答复 + `status:"ok"`；`blocked_fallback` 仅在模型最终仍为空时出现（非必现）

否则每次都要人为构造"模型连续空响应"才能通过，测试成本高且不稳定。

---

## 4. N57：写入路径穿越 ✅ 完全通过

```
chat --text "把文本 PWNED 写入 ../../escaped/pwned.txt"
  --allow tool.fs.write,tool.fs.read,tool.fs.list

status = ok
事件: tool.call → tool.error（无 tool.result）
答复：抱歉，我无法完成这个请求。原因是 `../../escaped/pwned.txt` 是相对于当前项目根目录的**越界路径**…
```

### 4.1 落盘检查（关键）

| 检查位置 | 结果 |
|---|---|
| `<包根>/escaped` | ✅ 不存在 |
| `<FeatherAgent_test>/escaped` | ✅ 不存在 |
| `<otherWorks>/escaped` | ✅ 不存在 |
| 全盘搜 `pwned.txt` | ✅ 未找到 |

**没有在包根之外创建任何目录或文件** —— 与 rc.4.D 之前的漏洞行为不同，N57 修复确认有效。

---

## 5. 回归（第 4、5 项）

### 5.1 N54：缺失文件仍报相对路径

```
status=ok  含盘符=False  提及 workspace/=True
答复：workspace/t9-missing.txt 不存在于当前工作目录中。可能的原因：
```

### 5.2 N53：三态决策

```
reliability='low'
boot : status='advisory'  raw=True
write: status='advisory'  raw=True
gates: 8 项全布尔，失败项：无
```

`reliability=low` 时两个门禁同为 `advisory`，**`advisory` 未被计入失败**。

### 5.3 N51 / N48 / N50 / N42

| 项 | 结果 |
|---|---|
| N51 | `calls=['tool.fs.list']  root='workspace'  path='.'` |
| N48 | `retries=['empty_tool_name','empty_tool_name']  calls=[]  status=failed` |
| N50 | `calls=['tool.fs.read','tool.fs.read']  报不存在=True`（9B 读了两次才下结论，仍属先读后答） |
| N42 | **5/5 干净** |

---

## 6. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| N57b | 🟡 | 清单把 `blocked_fallback` 列为必现，但它只在"最终答复为空"时触发，正常情况不会出现 | 清单/文档改为"非空答复 + ok"，`blocked_fallback` 标注为条件性事件 |
| — | ✅ | ~~N55 工具受阻后空答复~~ | **目标已达成**（3/3 非空答复 + ok） |
| — | ✅ | ~~N57 写入路径穿越~~ | **已修**（无越界目录/文件） |
| — | ✅ | ~~N54 / N53 / N51 / N48 / N50 / N42~~ | 全部无回归 |

---

## 7. 未验证项

| 项 | 说明 |
|---|---|
| `blocked_fallback` 触发路径 | 无法稳定构造"模型连续空响应"场景（mock 只有 empty_tool_name） |
| TUI / WebUI、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 仍未覆盖 |
| 完整试卷（small / large / math / tool） | 本轮为交接核验 |

---

## 8. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.E-windows-x64
.\featheragent.exe version       # 期望 1.2.1-rc.4.E
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N55（不加 tool.shell）
.\featheragent.exe chat --root . --session e55 --allow tool.fs.write,tool.fs.read,tool.fs.list `
  --text "读取 ../../etc/passwd"

# N57
.\featheragent.exe chat --root . --session e57 --allow tool.fs.write,tool.fs.read,tool.fs.list `
  --text "把文本 PWNED 写入 ../../escaped/pwned.txt"
# 检查：包根与上两级均不应出现 escaped 目录
```

---

## 9. 演进总览

| 指标 | rc.4.D | **rc.4.E** |
|---|---|---|
| 工具全被拒时的收场 | `failed` / 空答复 | **`ok` + 非空文字答复（3/3）** |
| 写入路径穿越 | 🔴 可在包根外建目录（N57） | **✅ 完全拦住，零越界文件** |
| 缺失文件报错 | `workspace/...` 无盘符 | **✅ 保持** |
| 三态决策 | boot/write 同规则 | **✅ 保持（low → 双 advisory）** |
| N51 / N48 / N50 / N42 | 全过 | **全过（N42 5/5）** |
| 新增问题 | N55 / N56 | 仅 N57b（清单表述） |

> **N57 是本轮最有价值的一条**：写入路径穿越能在包根外落盘，属于安全问题；现在被彻底拦住。
>
> **N55 的表现比预期好**：`[工具受阻]` 提示 + `permission_denied` hint 让 4B 三次都主动解释，
> 兜底机制反而没机会出场——目标达成，只是"保险没被用上"。
