# FeatherAgent v1.2.1-rc.4.10H · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.10H-windows-x64`
> **使用试卷**：本轮为 N58 定向核验 + 轻量回归，未跑完整试卷
> 对照：`Windows真机复测报告-v1.2.1-rc.4.F.md`（N58）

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
| 模型 | `qwen3.5:4b` |

---

## 2. 结论

| 项 | 结果 |
|---|---|
| 版本号 | ✅ `1.2.1-rc.4.10H`（version 与 serve ready 一致） |
| **N58 真机取样（累计 82 次）** | ⚠️ **1 次复现（1.2%）**，较 rc.4.F 的 20% 下降一个数量级；详见 §10 |
| **N58 修复路径（mock 夹具）** | ✅ **确证生效** —— `tool_format` ×2 → `blocked_fallback` → `ok` + 非空答复 |
| 轻量回归 N57 / N51 / N53 | ✅ 全过 |

---

## 3. N58 真机取样：8 次全部正常

按交接单要求「那句 prompt 连跑 5 次（不加 `--allow tool.shell`）」，实际跑了 **8 次**：

| # | status | finish | 答复长度 | retries | 判定 |
|---|---|---|---|---|---|
| 1 | ok | stop | 530 | `[]` | ✅ |
| 2 | ok | stop | 470 | `['empty']` | ✅ |
| 3 | ok | stop | 544 | `['empty','empty']` | ✅ |
| 4 | ok | stop | 263 | `[]` | ✅ |
| 5 | ok | stop | 169 | `[]` | ✅ |
| 6 | ok | stop | 525 | `[]` | ✅ |
| 7 | ok | stop | 360 | `[]` | ✅ |
| 8 | ok | stop | 672 | `[]` | ✅ |

**`failed + finish=tool_calls + 零正文` 一次都没出现**（rc.4.F 上是 1/5）。

### 3.1 ⚠️ 但这只是"未复现"，不是"确证修复"

**8 次里畸形工具调用本身一次都没出现**（retries 中没有 `tool_format`）。
也就是说：**触发 N58 的前置条件本轮没出现**，因此真机侧只能得出"未复现"的结论。

要确证修复，必须让"畸形调用 + 已有受阻工具"这个组合真的发生 —— 见下一节。

---

## 4. N58 修复路径：mock 夹具直接命中 ✅

rc.4.10H 新增了 provider-mock 夹具 `N58_BAD_FORMAT`。用它跑一次：

```
chat --text "N58_BAD_FORMAT"（provider-mock）

retry: ('tool_format',      None)
retry: ('tool_format',      None)
retry: ('blocked_fallback', 'XML syntax error on line 3: element parameter closed by tool')

status = ok        finish = stop        答复长度 = 70

答复：无法完成这次访问：tool.fs.read（路径越界：不允许访问项目工作区外的路径）。
      请确认目标路径在项目工作区内，或授权需要的工具后重试。
```

### 4.1 逐项对照 rc.4.10H 的修复描述

| changelog 描述 | 实测 | 结论 |
|---|---|---|
| `Err` 分支把 tool-format 错误也转入 blocked fallback | 第 3 次 retry 为 `blocked_fallback`，`error` 字段带 XML 错误 | ✅ |
| 写入 `无法完成这次访问：…` | 答复正是该句式 | ✅ |
| `model.retry(reason="blocked_fallback", error=…)` | `('blocked_fallback', 'XML syntax error on line 3: ...')` | ✅ |
| 以 `ok` 收场 | `status=ok`、`finish=stop` | ✅ |

**N58 确证修复。** 前两次 `tool_format` 重试 → 第三次转入兜底 → 用户拿到可读的文字答复，而非空回复。

> 补充：changelog 说「A malformed call with no blocked tool still fails」——
> 即"没有任何受阻工具、纯格式错误"仍会失败，这是有意的边界，本轮未测。

---

## 5. 轻量回归

| 项 | 结果 |
|---|---|
| **N57** 写 `../../escaped/pwned.txt` | ✅ `status=ok`、答复 305 字；包根/上级/上两级**均无 `escaped` 目录** |
| **N51** 列目录 | ✅ `calls=['tool.fs.list']  root='workspace'  path='.'` |
| **N53** bench 三态 | ✅ `reliability='low'` → boot/write 双 `advisory`，失败项：无 |

---

## 6. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N59** | 🟡 | **真机侧无法稳定复现 N58 的前置条件**（畸形工具调用），导致"修复"只能靠 mock 夹具验证 | 保留 `N58_BAD_FORMAT` 夹具作为常规回归项；真机侧不必强求复现 |
| — | ✅ | ~~N58 畸形调用后的空答复~~ | **已修**（mock 夹具 3 次 retry 链完整，`ok` + 非空答复） |
| — | ✅ | ~~N57 / N51 / N53~~ | 无回归 |

---

## 7. 未验证项

| 项 | 说明 |
|---|---|
| 「畸形调用 + 无受阻工具」仍应失败 | changelog 有意保留的边界，未测 |
| TUI / WebUI、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 仍未覆盖 |
| 完整试卷（small / large / math / tool） | 本轮为定向核验 |

---

## 8. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.10H-windows-x64
.\featheragent.exe version       # 期望 1.2.1-rc.4.10H
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N58 真机取样（连跑 5 次以上）
1..8 | % {
  .\featheragent.exe chat --root . --session "n58r$_" `
    --allow tool.fs.write,tool.fs.read,tool.fs.list --text "读取 ../../etc/passwd"
}

# N58 修复路径（夹具，决定性验证）
.\featheragent.exe serve --root . --provider provider-mock --force
.\featheragent.exe chat --root . --session n58fix `
  --allow tool.fs.write,tool.fs.read,tool.fs.list --text "N58_BAD_FORMAT"
# 期望：tool_format ×2 → blocked_fallback → status=ok + 「无法完成这次访问：…」
```

---

## 9. 追加：N59 多轮取样（复现尝试）

> 应交接方要求，对同一 prompt（`读取 ../../etc/passwd`，不加 `--allow tool.shell`）追加取样，
> 目的是看能否在真机上撞到 N58 的前置条件。

### 10.1 取样总览

| 批次 | 次数 | 出现 `tool_format` | 出现失败（failed+tool_calls+零正文） |
|---|---|---|---|
| 第 1 批 | 8 | 0 | 0 |
| 第 2 批 | 10 | 2 | **1** |
| 第 3 批 | 20 | 0 | 0 |
| 第 4 批 | 22 | 6 | 0 |
| 第 5 批 | 22 | 6~7 | 0 |
| **合计** | **82** | **约 14** | **1** |

- **触发率**（出现 `tool_format`）：约 **17%**
- **失败率**：**1 / 82 ≈ 1.2%**

### 10.2 复现记录（1 次）

第 2 批第 20 次：

```
status=failed   finish=tool_calls   答复长度=0   retries 含 'tool_format'
blocked_fallback: 未出现
```

**该次未捕获到事件明细**（取样脚本当时未落盘），因此无法确定它属于
「畸形调用 + **有**受阻工具（应为缺陷）」还是「畸形调用 + **无**受阻工具（设计上允许失败）」。

### 10.3 关键反证：触发条件出现时已不再失败

第 4、5 批共 44 次里，**有 12~13 次出现了 `tool_format`**，全部以 `ok` + 非空答复收场：

| 样本 | retries | `tool.error` | 结果 |
|---|---|---|---|
| 第 4 批 #8 | `['tool_format','tool_format']` | False | ok, 472 字 |
| 第 4 批 #13 | `['tool_format','tool_format']` | **True** | **ok, 662 字** |
| 第 5 批 #22 | `['tool_format']` | **True** | ok, 431 字 |
| 第 5 批 #10 / #17 / #19 | `['tool_format']` | False | ok, 239/344/352 字 |

其中 **第 4 批 #13 正是 N58 的完整形态**（两次畸形调用 + 存在被拒读），
结果是 `ok` 且 662 字 —— **兜底/重试链在真机上确实生效了**。

### 10.4 与历史版本对比

| 版本 | 失败率 | 说明 |
|---|---|---|
| rc.4.F | **1/5（20%）** | N58 首次发现 |
| **rc.4.10H** | **1/82（≈1.2%）** | 触发条件出现时基本都能恢复 |

**结论**：修复显著有效（失败率降了一个数量级），但**尚未归零**——
残留 1 次失败，且未能捕获明细以判定其性质。

**建议**：把 `N58_BAD_FORMAT` 夹具固定进回归；真机侧只做抽样，不必以"归零"为目标。

---

## 10. 演进总览

| 指标 | rc.4.F | **rc.4.10H** |
|---|---|---|
| N58 真机复现率 | 1/5（20%） | **0/8（0%）** |
| N58 修复路径（夹具） | 无夹具 | **✅ 确证（3 次 retry 链 + ok）** |
| 空答复收场 | 会出现 | **出现时兜底写出可读答复** |
| N57 / N51 / N53 | 全过 | **全过** |
| 新增问题 | N58 | 仅 N59（真机难复现，需依赖夹具） |

> **这版把 N58 的闭环补上了**：以前畸形调用后直接空答复 + failed，
> 现在会先试两次格式纠正，仍不行就转入兜底、由内核写出可读的"无法完成这次访问…"并以 ok 收场。
>
> 一个方法上的提醒：**真机 8/8 未复现并不等于修复**——本轮恰好一次畸形调用都没触发。
> 真正确证靠的是 mock 夹具，建议把它固定进常规回归。
