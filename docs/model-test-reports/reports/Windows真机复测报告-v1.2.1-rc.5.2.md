# FeatherAgent v1.2.1-rc.5.2 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.2-windows-x64`
> **使用试卷**：N68 定向核验 + kb 全链路回归
> 对照：`Windows真机复测报告-v1.2.1-rc.5.1.md`

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 聊天模型 | `qwen3.5:4b` ｜ 向量模型 `embeddinggemma-2:740m`（768 维）· `bge-m3`（1024 维） |

> **测试纪律**：本轮严格执行「**涉及插件生命周期的用例，每个用例前重启内核**」。
> 上一轮的教训是：脏内核会把 N68 的连带影响误判成其他缺陷。

---

## 2. 结论

| # | 项 | rc.5.1 | **rc.5.2** |
|---|---|---|---|
| **N68** | `disable → enable` 后插件保持 crashed | 🟠 3/3 复现 | ✅ **3/3 通过（`live=ready`）** |
| **N61** | `kb.search` 模型工具 | ✅ | ✅ **ok + hits=5** |
| **N62** | 空模型 | ✅ | ✅ **清晰业务错误** |
| **N63** | 冷加载超时 | ✅（未实测场景） | ✅ **gemma 冷加载 14s 成功** |
| **N64** | `args` 类型 | ✅ | ✅ |
| **N66** | `enable(false)` | ✅ | ✅ |
| **N67** | `fs.list` 缺路径 | ✅ | ✅ **2/2 `tool.error`** |
| **N69** | *（新观察）* | — | 🟡 **脏内核下 tool 插件死后不自动重启** |

**N68 修复确认 —— 这是本轮唯一的阻塞项，现已解除。**

---

## 3. N68：`disable → enable` ✅

与 rc.5.1 完全相同的序列，连续 3 轮：

| 轮次 | disable 返回 | enable 返回 | `plugin.list` 状态 | `kb-stats` |
|---|---|---|---|---|
| 1 | `enabled:false` | `enabled:true` | **`ready`** | ✅ files=3 chunks=20 dim=768 |
| 2 | `enabled:false` | `enabled:true` | **`ready`** | ✅ files=3 chunks=20 dim=768 |
| 3 | `enabled:false` | `enabled:true` | **`ready`** | ✅ files=3 chunks=20 dim=768 |

**3/3 全部 `ready` 且命令可用**（rc.5.1 是 3/3 全部 `plugin crashed`）。

> 关键差异：现在 `enable` 之后 `plugin.list` 里的 `state` 是 **`ready`** 而不是 `stopped`，
> 说明 `ensure_started` 的握手确实完成了。

---

## 4. N61 / N67：干净内核复核 ✅

### 4.1 N61：`kb.search` 模型工具

```
chat --allow kb.search --text "用知识库查一下鲸鱼是怎么呼吸的"
→ status=ok  error=None
   事件: ['call:kb.search', 'hits=5']
   答复: 根据知识库中的原文片段：…
```

### 4.2 N67：`fs.list` 路径不存在（连测 2 次 + 正常路径）

| 步骤 | 事件 |
|---|---|
| 第 1 次 `path=no-such-dir` | `tool.error: rpc -32000: workspace/no-such-dir 不存在` ✅ |
| 第 2 次 `path=no-such-dir` | `tool.error: rpc -32000: workspace/no-such-dir 不存在` ✅ |
| 第 3 次 `path="."` | `tool.result: count=2, entries=[…]` ✅ |

---

## 5. N62 / N63 / N64 / N66

### 5.1 N62：空模型

```
plugin_settings.kb.model = ""
kb-add ocean.txt → rpc -32602: 知识库未选择向量模型；请在插件设置里选择 embedding 模型
```

**业务错误，非崩溃** ✅

> 备注：后续再 `kb-add` 会因**索引模型不匹配**或**文件不存在**而失败，这是预期保护，不是 N62 复发。

### 5.2 N63：冷加载（本轮补上真实场景）✅

上一轮只测了 bge-m3（冷加载 1s），未覆盖真实场景。本轮用 `embeddinggemma-2`：

```
1. 卸载模型：POST /api/generate {model: embeddinggemma-2, keep_alive: 0}  → 200
2. kb-add ocean.txt
   → ✅ 已加入知识库：ocean.txt（1 块，203 字节，向量 768 维 / embeddinggemma-2:740m）
   耗时 14 秒（远小于默认 timeout_secs=120）
```

**冷加载路径通过** ✅（后续两次 `kb-add` 各 1 秒，热态正常）

### 5.3 N64：`args` 传数组

```
→ rpc -32602: args 必须是字符串（例如 "notes.md"），不接受数组或对象
```
✅

### 5.4 N66：`enable(false)`

```
plugin.enable {kb, enabled:false} → enabled: False
plugin.enable {kb, enabled:true}  → 重新启用后 kb-stats 正常
```
✅

---

## 6. 向量检索回归（gemma / 768 维）

| 查询（与原文无字面重合） | 命中 | 分数 |
|---|---|---|
| 海洋生物怎么换气 | `ocean.txt` | **0.759** |
| 数据包如何选择下一站 | `network.txt` | **0.683** |
| 怎么把肉炖得软烂 | `cooking.txt` | **0.779** |

**3/3 命中，分数与 rc.5.1 完全一致**，索引与检索逻辑未变。

---

## 7. 🟡 N69（新观察）：脏内核下 tool 插件死后不自动重启

### 7.1 现象

在一台经历过「3 轮 toggle + 模型反复切换 + 若干失败调用」的内核上：

```
chat --allow tool.fs.list --text "path 必须是 no-such-dir"
→ tool.failed: {"error":"plugin crashed","name":"tool.fs.list"}
   （本应是 tool.error: workspace/no-such-dir 不存在）
```

**同内核下此前的 `kb.search` 也报 `provider 崩溃（plugin crashed）`。**

### 7.2 复现尝试（未成功）

用**干净内核 + 正常使用顺序**（启用 kb → gemma → `kb-add` → `kb-search` → `fs.list` 缺路径）：

```
kb-add → dim=768 ✅
kb-search → status=ok ✅
fs.list(no-such-dir) → tool.error: workspace/no-such-dir 不存在 ✅
```

**正常路径不复现** —— 说明这是"多次异常操作累积"后的状态残留，不是常规使用会遇到的。

### 7.3 建议

`PluginHost::get()` 已改为走 `ensure_started`，但仍观察到 `tool.failed: plugin crashed` 不再重试。
建议：**工具调用遇到 `plugin crashed` 时也做一次 `ensure_started` 重试**（与 kb.search 的 `crash_retried` 对齐），
避免"一次崩溃 → 该工具永久不可用直到重启"。

---

## 8. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N69** | 🟡 | 脏内核下 tool 插件死后不自动重启，`fs.list` 一直 `plugin crashed` | 工具侧也加 crash-retry（对齐 `kb.search`） |
| — | ✅ | ~~N68 disable→enable 后 crashed~~ | **已修**（3/3 `ready`） |
| — | ✅ | ~~N61 / N62 / N63 / N64 / N66 / N67~~ | 全部复核通过 |

---

## 9. 未验证项

| 项 | 说明 |
|---|---|
| `timeout_secs` 设为小值（如 5s）时的超时文案 | 未测 |
| bge-m3 与 gemma 的**多文件大索引**性能 | 仅 3 个短文件 |
| N42 / N48 / N50 / N54 / N53 常规回归 | 本轮聚焦 kb |
| TUI / WebUI 界面、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 仍未覆盖 |

---

## 10. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.5.2-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N68（应 3/3 都 ready）
#   RPC：plugin.enable{enabled:false} → plugin.enable{enabled:true}
#        → plugin.list（kb.state 应为 ready）→ plugin.command{command:"kb-stats"}

# N63（冷加载）
curl -X POST http://127.0.0.1:11434/api/generate -d '{"model":"embeddinggemma-2:740m","keep_alive":0}'
#   然后把 kb 模型设为 embeddinggemma-2:740m，执行 kb-add，应在 120s 内成功

# N61
.\featheragent.exe chat --root . --session n61 --allow kb.search --text "用知识库查一下鲸鱼是怎么呼吸的"
```

---

## 11. 演进总览

| 指标 | rc.5.1 | **rc.5.2** |
|---|---|---|
| `disable → enable` ×3 | 🟠 3/3 crashed | **✅ 3/3 ready** |
| `kb.search` 工具路径 | ✅ ok+hits | **✅ ok+hits=5** |
| `fs.list` 缺路径 | ✅ tool.error | **✅ 2/2 tool.error** |
| 空模型报错 | ✅ | **✅** |
| `args` 类型校验 | ✅ | **✅** |
| `enable(false)` | ✅ | **✅** |
| gemma 冷加载 | 未实测 | **✅ 14s 成功** |
| 检索 3/3 | ✅ 0.759/0.683/0.779 | **✅ 完全一致** |
| 新问题 | N68 | **N69（脏内核残留，低优先）** |

> **rc.5.2 把 N68 修干净了**：`plugin.list` 里 `state=ready` 是最直接的证据 ——
> 说明 enable 不再只是翻标志位，而是真的完成了进程启动与握手。
>
> 唯一残留的 N69 只在"反复异常操作后"出现，正常使用链路（enable → 加文件 → 检索 → 文件工具）
> 完全跑通。建议按"工具侧也加 crash-retry"收尾即可，不构成发版阻塞。
