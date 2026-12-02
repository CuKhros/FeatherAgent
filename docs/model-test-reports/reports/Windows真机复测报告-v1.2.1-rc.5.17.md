# FeatherAgent v1.2.1-rc.5.17 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.40.19 · RTX 5060 Laptop 8 GB
> 时间：2026-12-02 16:30 – 18:10
> 被测包：`FeatherAgent-1.2.1-rc.5.17-windows-x64`
> 重点：作者列出的三条「仍需真机确认」

---

## 1. 三条待确认的结果

| # | 待确认项 | 结果 |
|---|---|---|
| 1 | 关闭 CPU 分担后向量模型必须在 GPU；显存不足应失败 | 🔴 **未能验证** —— kb 的 `plugin_settings` 在本机读不到，改不了 `base_url`/`cpu_offload` |
| 2 | 侧栏指标跨重启、跨压缩保留；写失败能看到三次重试后的错误 | ⚠️ **一半成立**：错误可见性 ✅ 已验证；跨重启保留 ❌ 本机写盘被沙箱挡住 |
| 3 | 旧 data/ 两轮 soak 是 N72 唯一判据 | ⚠️ 未跑（本机失效形态已知，与产品无关） |

---

## 2. 「写失败能看到三次重试后的错误」——✅ 验证通过

这是本版最实在的改进，**实测有效**。

对话完成后，磁盘上的 `sidebar.json` 仍只有 6 个字段，但内核 stderr 明确打印：

```
[sidebar] 写入 D:/__test_dir/r17/data/sessions/p1/sidebar.json 失败（已重试 3 次）: 拒绝访问。 (os error 5)
[sidebar] 写入 … 失败（已重试 3 次）: 拒绝访问。 (os error 5)
[sidebar] 写入 … 失败（已重试 3 次）: 拒绝访问。 (os error 5)
```

| 对比 | rc.5.16 | **rc.5.17** |
|---|---|---|
| 写盘失败时 | **静默**，文件停在旧内容 | **打印 3 次重试后的错误** ✅ |
| 排查难度 | 完全看不出为什么没数据 | 一眼定位到 `os error 5` |

> 这条改动**直接把「指标为什么不落盘」这个悬案破了**：
> 不是合并逻辑的问题，是**文件写入被拒**。

---

## 3. 内存快照：字段完整，指标数值正常

`ctx.inspect` 返回：

```json
{
  "tok_s": 71.0, "tokens": 114, "elapsed_ms": 22324,
  "input_tokens": 1860, "output_tokens": 114, "cached_tokens": 0,
  "cache_hit_pct": …, "tok_s_estimated": false,
  "stats": {…}, "cards": […], "task_state": "…", "turns": 2
}
```

| 字段 | 状态 |
|---|---|
| `tok_s` / `tokens` / `elapsed_ms` | ✅ 有值 |
| `input/output/cached_tokens` | ✅ 有值（1860 / 114 / 0） |
| `cache_hit_pct` | ✅ **新增字段存在** |
| `tok_s_estimated` | ✅ `false`（走 provider 计数） |

### 3.1 tok/s 仍维持 rc.5.16 的水平

```
rc.5.16 实测：70.5 / 71.6 / 73.1（真实 64.6 / 65.6 / 66.2，偏差 +9~10%）
rc.5.17 实测：71.0（同量级）
```

本版 changelog 也明确「tok/s +9~10% 残留本版未宣称解决」，**与实测一致**。

---

## 4. CPU 分担：卡在「设置读不到」，不是功能问题

### 4.1 尝试路径

| 步骤 | 结果 |
|---|---|
| 预写 `data/config.json`（含 `plugin_settings.kb.base_url` / `cpu_offload`） | ✅ 文件内容正确、24 键完整 |
| 启动内核 | ✅ 正常，`model_source=config` 正确读取 |
| `kb-search` | ❌ kb 仍用**默认** `nomic-embed-text`，`base_url` 也没生效 |
| `config.set` 改设置 | ❌ `拒绝访问 (os error 5)`（沙箱） |

### 4.2 证据：代理一条都没收到

我架了 `127.0.0.1:11500 → 11434` 的代理，并把 `kb.base_url` 指向它：

```
代理日志合计 1 条 —— 且是我自己的自检请求
FA 的 embedding 请求从未到达代理
```

而 `kb-search` 直接报的是 Ollama 原生 404：

```json
{"error":"向量模型 HTTP 404（nomic-embed-text）: {\"error\":\"model 'nomic-embed-text' not found\"}"}
```

**说明 `plugin_settings.kb.*` 全部没被应用。**

> 因此「`num_gpu:999` 是否真的发出去」「显存不足是否报错」这两项，
> **在本机无法观测** —— 我连请求都造不出来。

### 4.3 顺带：索引结构已反向工程出来了

为了让 `kb-search` 走通，我从文件系统里的 `index.json.tmp` 推出了完整 schema
（这对作者核对序列化格式可能有用）：

```json
{
  "version": "1",            // 字符串
  "model": "bge-m3:latest",
  "dim": 1024,
  "files": [{"path","name","bytes","chunks","sha256","added_ms"}],
  "chunks": [{"file","seq": 0, "text", "vector": [1024 个 float]}]
}
```

关键坑（我自己踩了两轮）：

| 字段 | 正确类型 | 错误类型会报 |
|---|---|---|
| `version` | **string** | `invalid type: integer` |
| `seq` | **usize（整数）** | `invalid type: string "0", expected usize` |

按此 schema 预置后，索引**能被正常加载**（不再报“损坏”），
只在模型名不匹配时停下：

```
知识库由向量模型 bge-m3:latest 建立，当前选择 nomic-embed-text；请改用原模型
```

> **这个提示很好**：比「索引损坏」精确得多，直接指出是模型不一致。

---

## 5. 未验证清单与原因

| 项 | 阻塞原因 |
|---|---|
| `num_gpu:999` 是否发出 | `plugin_settings.kb.*` 不生效 → 改不了 base_url，代理抓不到请求 |
| 显存不足是否报错而非跑 CPU | 同上，且本机 8 GB 显存跑 bge-m3（0.69 GB）根本不会不足 |
| 指标跨重启保留 | 写盘被沙箱拒绝（`os error 5`），文件停在首次写入的 6 个字段 |
| 跨压缩保留 | 需要长对话触发压缩，且同样受写盘限制 |
| 旧 data/ 两轮 soak | 本机 spawn 通道失效形态已知，跑不出有意义的结论 |

---

## 6. 总评

| 维度 | 评价 |
|---|---|
| 写失败可见性（te 项 2 后半） | ✅ **完全达成**，且直接帮我定位了根因 |
| 指标字段完整性 | ✅ 内存快照齐全，含新增 `cache_hit_pct` |
| 指标落盘 | ⚠️ 代码路径可能是对的，但我这边**写不进去**，无法证伪也无法证实 |
| CPU 分担（项 1） | ⚠️ **未能验证**，卡在设置读取 |
| tok/s | 维持 rc.5.16 水平（+9~10%），与 changelog 自述一致 |

> **给作者的一条建议**：
> 如果 `plugin_settings.kb.*` 只认 `config.set` 写入的值、不认 `config.json` 里预置的值，
> 那在「配置文件被外部预置」的场景下会出现**设置静默失效**。
> 建议启动时校验一次：配置里有值但插件读到的是默认值 → 打一行 warn。
