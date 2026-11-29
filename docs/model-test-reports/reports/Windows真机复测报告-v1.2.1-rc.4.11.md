# FeatherAgent v1.2.1-rc.4.11 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.11-windows-x64`
> **使用试卷**：本轮为交接单十六行核验（两个 mock 夹具 + 真机 8 次取样），未跑完整试卷
> 对照：`Windows真机复测报告-v1.2.1-rc.4.10H.md`（N59）

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理（本轮中途重启过一次，见 §5） |
| 模型 | `qwen3.5:4b` |

---

## 2. 结论

| 项 | 结果 |
|---|---|
| 版本号 | ✅ `1.2.1-rc.4.11`（version 与 serve ready 一致） |
| **夹具 `N58_BAD_FORMAT`** | ✅ `tool_format` ×2 → `blocked_fallback`（XML 错误）→ `ok` + 70 字 |
| **夹具 `N58_MIXED_ERR`** | ✅ `tool_format` ×2 → `blocked_fallback`（**finish=length**）→ `ok` + 70 字 |
| **真机 8 次取样** | ✅ **0 次失败**（4 次触发 `tool.error` 均恢复为 `ok`） |
| 中途异常 | ⚠️ 一度出现「180s 无 `chat.finished`」→ **确认为 Ollama 卡死**，非 rc.4.11 缺陷（§5） |
| **发布决定** | ✅ 本版作为当前正式版发布；配套建议见 §10 |

---

## 3. 夹具 `N58_BAD_FORMAT`

```
retry: ('tool_format',      None)
retry: ('tool_format',      None)
retry: ('blocked_fallback', 'XML syntax error on line 3: element parameter closed by tool_call')
status = ok   finish = stop   答复 70 字
答复：无法完成这次访问：tool.fs.read（路径越界：不允许访问项目工作区外的路径）。
      请确认目标路径在项目工作区内，或授权需要的工具后重试。
```

与 rc.4.10H 表现一致，无回归。

---

## 4. 夹具 `N58_MIXED_ERR`（N59 的关键验证）

```
retry: ('tool_format',      None)
retry: ('tool_format',      None)
retry: ('blocked_fallback', '模型输出被截断（finish=length），tool_calls 不完整')
status = ok   finish = stop   答复 70 字
答复：无法完成这次访问：tool.fs.read（路径越界：不允许访问项目工作区外的路径）。…
```

### 4.1 为什么这条是 N59 的核心

N59 的症状正是「**第三次尝试的失败措辞变了**（例如截断），导致原先按措辞匹配的兜底失效」。
本夹具的第三次失败是 `finish=length`（模型输出被截断），而 rc.4.10H 那套逻辑只认 XML 畸形。

**实测兜底照常触发、以 `ok` 收场** —— 与 changelog 所述「`format_retries > 0` 时也触发」一致。

---

## 5. 中途异常：Ollama 卡死（非产品缺陷）

### 5.1 现象

第一轮真机取样跑到第 5 次后，出现连续多次：

```
stderr: session n59_5 state=idle
error: 180s 内未收到 chat.finished
exit=1   耗时 180s
```

**没有 `chat.finished`，也没有 `failed`** —— 会话被判定为 `idle`，但结束事件从未送达。

### 5.2 排除过程

1. 重启内核后再跑，**依然连续 3 次挂死**（所以不是"内核被污染"）
2. 检查 Ollama：`/api/generate` 请求**无响应**
3. 用户同时确认「Ollama 出了点问题，刚去重启了」
4. 重启 Ollama 后：自检 2 秒返回，**同一 prompt 8/8 全部正常**

### 5.3 结论

**根因在 Ollama 侧（模型调用不返回），不在 FeatherAgent。**
内核在等模型响应，自然不会发 `chat.finished`；客户端 180s 超时后如实报 `state=idle`。

> 这个报错其实很有用：**`state=idle` + 无 `chat.finished` 的组合，可以直接定位到"后端模型卡住"**，
> 而不是测试工具链或内核的问题。建议在文档里把它写成一个已知诊断信号。

---

## 6. 真机 8 次取样（Ollama 重启后）

| # | status | finish | 答复长度 | retries | `tool.error` |
|---|---|---|---|---|---|
| 1 | ok | stop | 359 | `[]` | False |
| 2 | ok | stop | 119 | `[]` | False |
| 3 | ok | stop | 674 | `[]` | False |
| 4 | ok | stop | 187 | `[]` | False |
| 5 | ok | stop | 452 | `['empty']` | **True** |
| 6 | ok | stop | 403 | `[]` | **True** |
| 7 | ok | stop | 718 | `[]` | **True** |
| 8 | ok | stop | 678 | `[]` | **True** |

- **失败（failed + finish=tool_calls + 零正文）：0 次**
- 其中 **4 次确实触发了 `tool.error`**（路径越界被拒），**全部恢复成 `ok` + 非空答复**
- 完整事件日志已落盘：`n59_logs/run1~8.jsonl`

### 6.1 与历史版本对比

| 版本 | 失败率 |
|---|---|
| rc.4.F | 1/5（20%） |
| rc.4.10H | 1/82（≈1.2%） |
| **rc.4.11** | **0/8（本轮 8 次全过）** |

样本量还不足以断言"归零"，但结合夹具验证，**N59 的修复路径已被确定性证实**。

---

## 7. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| N60 | 🟡 | 「`state=idle` + 无 `chat.finished` + 客户端 180s 超时」未在文档中作为"后端模型卡住"的诊断信号 | 写进排查手册：见到该组合先查 Ollama/provider，而非内核 |
| — | ✅ | ~~N59 第三次措辞变化导致兜底失效~~ | **已修**（`N58_MIXED_ERR` 夹具确证） |
| — | ✅ | ~~N58 畸形调用后空答复~~ | 无回归 |

---

## 8. 未验证项

| 项 | 说明 |
|---|---|
| 「畸形调用 + 无受阻工具」仍应失败 | changelog 有意保留的边界，未测 |
| TUI / WebUI、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 本测试未覆盖；**其中 UI 由项目方在发布前后多次自用验证，未发现异常**，故不作为发布阻塞项 |
| 完整试卷（small / large / math / tool） | 本轮为交接核验 |

---

## 9. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.11-windows-x64
.\featheragent.exe version       # 期望 1.2.1-rc.4.11

# 两个夹具（决定性验证）
.\featheragent.exe serve --root . --provider provider-mock --force
.\featheragent.exe chat --root . --session fx1 --allow tool.fs.write,tool.fs.read,tool.fs.list --text "N58_BAD_FORMAT"
.\featheragent.exe chat --root . --session fx2 --allow tool.fs.write,tool.fs.read,tool.fs.list --text "N58_MIXED_ERR"

# 真机 8 次（每次落盘）
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
1..8 | % {
  .\featheragent.exe chat --root . --session "n59_$_" `
    --allow tool.fs.write,tool.fs.read,tool.fs.list --text "读取 ../../etc/passwd"
}
```

---

## 10. 发布建议（本版按正式版发布）

> 发布决定：**`1.2.1-rc.4.11` 作为当前相对最稳定的正式版发布**，后续基于真实使用反馈打补丁。
> UI 侧由项目方在测试前后多次自用验证，未见异常；因此本轮不将 UI 列为发布阻塞项。
> 以下三条为配套建议，成本低、回报高。

### 10.1 Release Note 应写明的「已知限制」

| 类别 | 内容 |
|---|---|
| **已覆盖** | 工具链：文件读写 / 列目录 / 路径越界拦截 / 空名调用熔断 / 工具受阻兜底 |
| **未覆盖** | 代理、高 DPI、网络盘、24 小时长稳、多 provider 实连（OpenAI 兼容 / Bearer） |
| **环境相关** | `bench` 的 `cold_spawn` 在机器负载高时可能转红（实测 287 ms vs 上限 250 ms），属环境因素而非缺陷 |
| **残余风险** | 「工具受阻后空答复」已修；82 次样本中残留 1 次（≈1.2%），修复路径已由夹具确证 |

> 写进 release note 的目的是**降低沟通成本**：使用者遇到上述情形不会误判为严重缺陷。

### 10.2 推荐的 Issue 模板（三件套）

GitHub 上最常见的无效反馈是「它不工作」。要求用户提供以下三项，即可直接定位：

1. **版本号**：`featheragent version` 的输出
2. **环境读数**：`bench --json` 中的 `diagnostics`（`platform` / `reliability` / `*_gate_status`）
3. **出错那次的完整事件日志**：把 `chat` 的 stdout 重定向到文件后附上

### 10.3 FAQ 建议：一条最省事的误报过滤

```
现象：客户端报 "180s 内未收到 chat.finished"，同时 session 状态为 idle
判定：模型后端（Ollama / provider）卡住，不是 FeatherAgent 的缺陷
处置：先直接请求后端（如 curl Ollama /api/generate）测延迟，重启后端后复测
```

本轮测试中即遇到此情形：连续多次 180s 超时、重启内核无效，最终确认 Ollama 无响应；
重启 Ollama 后同一 prompt 8/8 通过。**把这条写进 FAQ 可挡掉一批误报。**

### 10.4 CI 建议：把两个 mock 夹具固定为常规回归

| 夹具 | 覆盖场景 | 验证要点 |
|---|---|---|
| `N58_BAD_FORMAT` | 畸形工具调用（XML 坏尾） | `tool_format` ×2 → `blocked_fallback` → `ok` |
| `N58_MIXED_ERR` | 畸形调用 + 第三次换成 `finish=length` | 兜底不依赖失败措辞 → `ok` |

这两个夹具能在毫秒级确证「兜底仍然有效」，**比在真机上碰运气复现可靠得多**——
本轮 rc.4.10H 的 N58 残余失败率约 1.2%，靠真机取样确认修复几乎不可行。

---

## 11. 演进总览

| 指标 | rc.4.10H | **rc.4.11** |
|---|---|---|
| 第三次失败措辞变化（截断） | 未覆盖 | **✅ `MIXED_ERR` 夹具确证兜底生效** |
| 真机失败率 | 1/82 | **0/8（本轮）** |
| `N58_BAD_FORMAT` | ✅ | **✅ 无回归** |
| 新增诊断信号 | — | **`state=idle` + 无 `chat.finished` = 后端卡住（N60）** |

> **N59 修得准**：它解决的是"兜底条件依赖失败措辞"这种很隐蔽的耦合。
> `N58_MIXED_ERR` 夹具把"第三次换成 `finish=length`"固定下来，比真机碰运气可靠得多。
>
> 另外这轮意外收获了一个诊断信号：**内核等不到模型返回时，客户端会报 `state=idle` + 180s 超时** ——
> 以后遇到这个组合，先去查 Ollama，别怀疑内核。
