# FeatherAgent v1.2.1-rc.5.16 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.40.19 · RTX 5060 Laptop 8 GB
> 时间：2026-12-02 14:40 – 15:10
> 被测包：`FeatherAgent-1.2.1-rc.5.16-windows-x64`
> 重点：rc.5.15 报告中指出的 **tok/s 系统性偏高** 是否修好

---

## 1. 结论速览

| # | 项 | 结果 |
|---|---|---|
| 1 | **tok/s 偏高 1.6～2.1 倍** | ✅ **已修**：从 **+160%** 降到 **+9～10%** |
| 2 | 新增 input/output/cached tokens | ✅ 有值且合理（1,858 / 90 / 0） |
| 3 | `tok_s_estimated` 标记 | ✅ `false`（说明走的是 provider 计数，不是估算） |
| 4 | `elapsed_ms` 改为整请求 | ✅ 25,043 ms，与 1,858 token 预填充耗时吻合 |
| 5 | 指标持久化到 `sidebar.json` | 🔴 **未持久化** —— 切会话/重启后指标会丢 |

---

## 2. tok/s 修复验证

### 2.1 三组对照（同一机器，交替跑 FA 与直连 Ollama）

| 场景 | FA tok/s | 真实 tok/s | 偏差 |
|---|---|---|---|
| 短（只回答 OK） | **70.5** | 64.6 | **+9%** |
| 中（一句话解释 TCP 三次握手） | **71.6** | 65.6 | **+9%** |
| 长（1 到 40 逐行） | **73.1** | 66.2 | **+10%** |

### 2.2 与 rc.5.15 对比

| 版本 | 典型偏差 | 说明 |
|---|---|---|
| rc.5.15 | **+160% ～ +210%** | 只算可见输出，计时不含思考阶段 |
| **rc.5.16** | **+9% ～ +10%** | 改用 provider 计数 + 整请求计时 |

**量级问题解决了。** 75 分与 100 分的差别，现在是 5 分以内。

### 2.3 残留的 +9～10%

三组**方向一致、幅度一致**，说明不是随机误差，而是某个系统性口径差。

可能原因（供参考）：

| 猜测 | 佐证 |
|---|---|
| `output_tokens` 与 `eval_count` 不完全等价 | FA 报 90 而直连报 204（当轮输出长度本就不同，无法直接比） |
| `eval_duration_ns` 的起止点略窄 | 若把首 token 前的空档排除，分母变小 → 数值偏大 |
| 两次运行的上下文不同 | FA 输入 1,858 token，直连只有 13 token，KV 缓存状态不同 |

> **这不影响可用性**：+9% 在"大概多快"这个用途上完全够用。
> 但如果要和别的工具横向比数字，建议注明口径。

---

## 3. 新字段实测

`ctx.inspect` 返回的快照：

```json
{"tok_s": 70.5, "tokens": 90, "elapsed_ms": 25043,
 "input_tokens": 1858, "output_tokens": 90, "cached_tokens": 0,
 "tok_s_estimated": false}
```

| 字段 | 三轮实测 | 评价 |
|---|---|---|
| `input_tokens` | 1858 / 1873 / 1903 | ✅ 稳定，与 system prompt 1,011 + 历史一致 |
| `output_tokens` | 90 / 139 / 195 | ✅ 随输出长度合理变化 |
| `cached_tokens` | 0 / 0 / 0 | ⚠️ 三轮均未命中（见 §3.1） |
| `tok_s_estimated` | false / false / false | ✅ 确认走 provider 计数 |

### 3.1 缓存命中率三轮都是 0

`cached_tokens = 0`，所以命中率 `0 / 1858 = 0.0%`。

可能原因：

- 每个会话的 system prompt 前缀虽相同，但 Ollama 的 KV 缓存按**完整前缀**命中，
  会话间插入了不同的 user/tool 轮次，前缀不再一致
- 或者首次请求本就不会命中（这三轮都是各自会话的第一轮）

**未能验证命中率公式**（需要 cached > 0 的场景）。建议补一个"同会话连续多轮"的用例。

---

## 4. `elapsed_ms` 语义已改对

| 轮次 | `elapsed_ms` | 真实生成 | 差额解释 |
|---|---|---|---|
| 短 | **25,043 ms** | 3.16 s | 差额约 21.9 s ≈ 1,858 token 的**预填充**耗时 |
| 中 | 23,023 ms | 20.64 s | 差额约 2.4 s ≈ 预填充 |
| 长 | 23,864 ms | 4.37 s | 差额约 19.5 s ≈ 预填充 |

> 上一版 `elapsed_ms` 只记 1,435 ms（片段），这一版记的是**整次模型请求**，
> 与"1,858 token 预填充 20 秒"这个事实吻合 —— **语义对上了**。

也印证了 rc.5.15 的观察：**首字延迟的大头在提示词处理，不在生成。**

---

## 5. 🔴 指标没有持久化

`data/sessions/<id>/sidebar.json` 四份快照（a1/a2/a3/w1，均为 `turns=2` 的成功回合）**全部只有**：

```json
{"cards", "model", "persisted_ms", "stats", "task_state", "turns"}
```

| 字段 | 是否存在 |
|---|---|
| `tok_s` | ❌ |
| `tokens` | ❌ |
| `elapsed_ms` | ❌ |
| `input_tokens` / `output_tokens` / `cached_tokens` | ❌ |

### 5.1 影响

changelog 说快照会「合并 stats / cards / task_state / turns / model，让先前的指标得以保留」，
但**这五项里不含任何指标字段**。

后果：

- 切换会话 → `ctx.inspect` 拿到的是内存里的实时快照，正常
- **重启程序** → 内存快照丢失，`sidebar.json` 里又没有指标
  → 侧栏的 tok/s、input/output、缓存命中率**全部回到 `—`**
- 只有上下文预算（`stats`）能恢复

> 而 rc.5.15 的 changelog 写的是「switching sessions or restarting restores it directly」，
> **重启恢复这一条对指标不成立**。

### 5.2 建议

把指标字段一并放进 `sidebar.json` 的合并列表：

```diff
- merges stats / cards / task_state / turns / model
+ merges stats / cards / task_state / turns / model
+        / tok_s / tokens / elapsed_ms / tok_s_estimated
+        / input_tokens / output_tokens / cached_tokens
```

---

## 6. 未验证项（环境阻塞，与产品无关）

| 项 | 原因 |
|---|---|
| 缓存命中率公式 | 三轮 `cached_tokens` 都是 0，造不出命中场景 |
| CPU 分担 / 建库相关 | 沙箱拒绝「写 tmp → 改名替换索引」，`kb-add` 走不到 embedding |
| OpenAI 兼容端点 usage | 同上，`kb-add` 在更早一步就失败 |

---

## 7. 总评

| 维度 | 评价 |
|---|---|
| tok/s 修复 | ✅ **有效**，偏差从 2 倍级降到 10% 级 |
| 新指标字段 | ✅ 齐全、数值合理 |
| `elapsed_ms` 语义 | ✅ 已修正 |
| 持久化 | 🔴 指标未落盘，重启即丢 |
| 整体 | **这一版的修复方向正确，质量较 rc.5.15 明显提升** |
