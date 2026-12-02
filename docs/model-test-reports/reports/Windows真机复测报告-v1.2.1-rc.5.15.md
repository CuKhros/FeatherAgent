# FeatherAgent v1.2.1-rc.5.15 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.40.19 · RTX 5060 Laptop 8 GB
> 时间：2026-12-02 12:30 – 14:30
> 被测包：`FeatherAgent-1.2.1-rc.5.15-windows-x64`
> 重点（按 changelog 的「仍需真机确认」三项）

---

## 1. 结论速览

| # | 待确认项 | 结果 |
|---|---|---|
| 1 | **CPU 分担的实际显存释放 / 模型切换** | 🔴 **未能验证** —— 建库被沙箱挡住，走不到 embedding |
| 2 | **真实 provider 下的 tok/s 计数** | ⚠️ **功能在但不出数** —— `snap.tok_s` 全程为空，侧栏只会显示 `—` |
| 3 | N72 / N81 后续复现 | ⚠️ N81 `recover` 仍 `ok=false`（本机失效形态），但 `killed=1` 有改进 |
| 4 | 新增配置项 | ✅ `cpu_offload` / `prefer_search` 默认值正确、能被读取生效 |

**独立测得的真实模型速度：60.68 tok/s**（可作为 tok/s 显示的对照基准）。

---

## 2. tok/s 显示：接了，但没有数据源

### 2.1 前端只读不算

`web/app.js` 中 `tok_s` **只出现 1 次**，且是纯读取：

```js
const rate = Number(snap.tok_s || 0)
…
<span>tok/s</span> ${rate > 0 ? "≈" + rate.toFixed(1) : "—"}
```

**没有任何地方给 `snap.tok_s` 赋值**，`app.js` 里也不存在 `eval_count`（0 次命中）。

### 2.2 快照里确实没有这个字段

三次对话后落盘的 `data/sessions/<id>/sidebar.json`：

```json
{
  "cards": [], "model": "qwen3.5:4b", "persisted_ms": 1796185904157,
  "stats": {"dropped_events":0, "history_tokens":15, "layers":{…},
            "system_tokens":1011, "task_state_tokens":13, "total_tokens":1939, …},
  "task_state": "回合数: 1\n当前目标: …",
  "turns": 2
}
```

**顶层与 stats 里都没有 `tok_s`，也没有 `elapsed_ms`。** `turns` 只是个计数。

### 2.3 事件流里也没有 eval_count

一次成功对话收到的事件类型：

```
chat.finished · ctx.snapshot · memory.recalled · model.delta
model.message · session.created · user.message
```

**没有 `model.done`**，`eval_count` 一次都没出现。

### 2.4 但 Ollama 明明给了

直接调 `/api/chat`（同一模型、同一机器）：

```json
{"eval_count": 175, "eval_duration": 2884000000,
 "prompt_eval_count": 13, "load_duration": …}
```

```
真实 tok/s = 175 / 2.884s = 60.68
```

> **结论**：`provider-ollama` 没有把 `eval_count` 透出来，
> 因此 `model.done` 拿不到数 → `snap.tok_s` 永远为空 → **侧栏恒显示 `—`**。
>
> changelog 写的「没有计数时回退到上下文估算」这条回退，**在落盘快照里也没生效**
> （`sidebar.json` 连 `tok_s` 字段都没有）。

---

## 3. CPU 分担：实现存在，但无法实测效果

### 3.1 配置链路是通的

新建三个目录，预写不同配置后启动，全部正常：

| 目录 | kb.model | cpu_offload | prefer_search | 启动 |
|---|---|---|---|---|
| offA | bge-m3:latest | **false** | true | ✅ |
| offB | bge-m3:latest | **true** | true | ✅ |
| offC | text-embedding-3-small | **true**（+ provider-openai） | true | ✅ |

配置被正确读取（`config.json` 24 个键完整保留，kb 插件正常启用）。

### 3.2 但触发不了 embedding

`kb-add` 一律停在**写索引**这一步：

```json
{"error":"插件 kb 执行失败: 替换知识库索引失败: 拒绝访问。 (os error 5)"}
```

关键点：**这个失败发生在 embedding 之前**，所以：

- 代理抓不到 FA 发出的 `/api/embed` 请求（只抓到我自己的测试请求）
- `ollama ps` 里 **bge-m3 从未加载**（只有 qwen3.5:4b）
- 「OpenAI 端点显式拒绝」这条也走不到（同样在 embed 之前就失败）

> **不是 cpu_offload 的问题，是本机沙箱不允许「写 tmp → 改名替换索引」。**
> 只要索引写入这一步不成立，所有依赖建库/embedding 的验证都无法进行。

### 3.3 已经验证的部分

我架了一个本地代理（`127.0.0.1:11500 → 11434`）抓请求，
确认**代理可以完整捕获 `options` 与 `keep_alive` 字段**：

```json
{"path":"/api/embed","model":"bge-m3:latest",
 "options":{"num_gpu":0},"keep_alive":-1,"n_input":1}
```

这正是 changelog 描述的形态（`num_gpu:0` + `keep_alive:-1`）。
**只差 FA 真正发一次请求来比对** —— 这一步被索引写入挡住了。

---

## 4. N81 `plugin.recover` 复测

| 项 | rc.5.14 | **rc.5.15** |
|---|---|---|
| 健康时 recover | `ok=true, killed=0` | 未测（本次内核启动即失效） |
| 失效时 recover | `ok=false, killed=0` | **`ok=false, killed=1`** |
| 错误文案 | 保留重启指令 | 保留重启指令 ✅ |

`killed=1` 说明这次**回收到了 1 个存活插件**（rc.5.14 时是 0），
回收逻辑比上一版更完整。但仍无法恢复本机的失效形态（已知是沙箱导致）。

---

## 5. 顺带测到的性能数据

### 5.1 三次对话

| 轮次 | 状态 | 墙钟 | delta | eval_count |
|---|---|---|---|---|
| 1（只回答 OK） | ok | 49.6 s | 1 | 无 |
| 2（一句话解释 TCP） | ok | 45.8 s | 50 | 无 |
| 3（列 5 个协议） | ok | 44.9 s | 5 | 无 |

### 5.2 一个值得注意的落差

```
直连 Ollama（13 token 提示）：24.4 s，其中生成仅 2.88 s
FA 走一遍（system 1011 token）：45～50 s
```

`sidebar.stats` 显示：**system_tokens = 1011，total_tokens ≈ 1917**。

> 简单问一句「只回答 OK」，上下文已经 1,917 token。
> **首字延迟的大头在提示词处理，不在生成** —— 生成只占 2.9 秒。

### 5.3 建议（与沙箱无关，可优化）

1. **透出 `eval_count`**：`provider-ollama` 的 `/api/chat` 响应里本来就有，
   直接放进 `model.done` 即可让 tok/s 有数。
2. **系统提示瘦身**：1,011 token 的 system prompt 对短问答来说偏重，
   可考虑按场景裁剪（尤其在 4B 模型上，prompt 处理耗时占比很高）。

---

## 6. 未验证清单（环境阻塞，非产品问题）

| 项 | 阻塞原因 |
|---|---|
| CPU 分担的显存释放 | 建库需「写 tmp → 改名」，沙箱拒绝 |
| 模型切换效果 | 同上（需要有库才能触发 embed 与模型换入换出） |
| OpenAI 端点显式拒绝 | 同上（走不到 embed 阶段） |
| `prefer_search` 关闭后的提示词差异 | 需要非空知识库做对照 |
| WebUI 侧栏 tok/s 的实际显示 | 需浏览器；CLI 侧已确认数据源为空 |
