# rc.5.15 · tok/s 结论更正

> 时间：2026-12-02 13:20
> 起因：作者反馈「我用的时候看到了 tok/s」，触发复查
> 影响报告：`Windows真机复测报告-v1.2.1-rc.5.15.md` §2 **作废**

---

## 1. 更正

| 项 | 原结论 | **更正后** |
|---|---|---|
| tok/s 是否可用 | ❌ 「功能在但不出数，恒显示 `—`」 | ✅ **可用，能正常显示** |
| 数据来源 | 误判为 `sidebar.json` | **`rpc("ctx.inspect")` 的 `snapshot`** |
| 数值准确性 | 未测 | ⚠️ **偏高约 1.6～2.1 倍** |

### 1.1 我错在哪

原报告依据两条证据，**两条都不成立**：

1. **只看 `sidebar.json`** —— 那里确实没有 `tok_s`。
   但侧栏读的是 `ctx.inspect` 的实时快照，`sidebar.json` 只是另一份上下文统计的持久化。
2. **CLI 事件流里没有 `eval_count`** —— CLI 只透出部分事件（无 `model.done`），
   而 WebUI 走的是完整事件流，两者不是同一条通道。

正确代码路径（`app.js`）：

```js
const v = await rpc("ctx.inspect", { session: current });
const snap = v.snapshot || {};
const rate = Number(snap.tok_s || 0);
const tokens = Number(snap.tokens || 0);
const elapsed = Number(snap.elapsed_ms || 0);
```

---

## 2. 实测：数值偏高

`ctx.inspect` 返回的 `snapshot` 字段：

```json
{"cards":…, "tok_s":136.5, "tokens":138, "elapsed_ms":1011, "stats":{…}}
```

字段齐全，确实在工作。

### 2.1 与真实值对比

同一问题「从 1 数到 40，每行一个数字，不要任何解释」：

| 来源 | tokens | 耗时 | tok/s |
|---|---|---|---|
| **Ollama 真实**（`eval_count` / `eval_duration`） | **588** | **9.16 s** | **64.2** |
| **FA `ctx.inspect`** | **151** | **1,435 ms** | **105.2** |

另一轮（「用一句话解释 TCP 三次握手」）：

| 来源 | tok/s |
|---|---|
| Ollama 真实（两次取均值） | **63.0**（62.6 / 63.5） |
| FA `ctx.inspect` | **136.5** |

### 2.2 偏差方向

```
tokens：  151  vs  588   → 少 3.9 倍
耗时：   1.4s  vs 9.16s  → 少 6.4 倍
结果：  105.2 vs 64.2    → 高 1.6 倍
```

Wall clock 对照：FA 那轮**墙钟 26.2 秒**，而 `elapsed_ms` 只记了 **1.4 秒**。

> **`elapsed_ms` 不是整轮耗时**，`tokens` 也不是真实生成 token 数。
> 两个都偏小，比值就偏大了。

### 2.3 可能的口径差异（待作者确认）

| 猜测 | 说明 |
|---|---|
| 只统计「可见输出」 | qwen3.5 是推理模型，思考 token 不显示；`tokens` 只算可见部分（151 vs 588） |
| 计时只覆盖片段 | `elapsed_ms` 可能只算最后一段流式或某个窗口，不含思考阶段 |

**两者叠加会让 tok/s 系统性偏高。**

---

## 3. 建议

1. **直接用 Ollama 的原始数**：`/api/chat` 响应里 `eval_count` 与 `eval_duration` 都有，
   `eval_count / (eval_duration/1e9)` 就是准确生成速度，不需要自己估。
2. **把口径写清楚**：若坚持只算可见输出，建议标注「可见 token/s」，
   并同时显示总耗时，避免用户拿它跟别的工具比。
3. **`elapsed_ms` 建议改为整轮墙钟**，否则和「耗时」两字对不上。

---

## 4. 其余结论不受影响

`rc.5.15` 主报告中以下部分仍然成立：

- CPU 分担无法实测（建库被沙箱挡在 embedding 之前）
- N81 `recover` 复测：`ok=false, killed=1`（回收逻辑有改进）
- 系统提示 1,011 token / 简单问题上下文 2,046 token —— 首字延迟大头在提示词处理
- 三项待确认里，只有 tok/s 一项属于「能测且测了」
