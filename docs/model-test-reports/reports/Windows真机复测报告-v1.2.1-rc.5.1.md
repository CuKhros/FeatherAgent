# FeatherAgent v1.2.1-rc.5.1 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.1-windows-x64`
> **使用试卷**：本轮为 N61 ～ N67 定向核验 + 向量库回归
> 对照：`Windows真机复测报告-v1.2.1-rc.5-向量库专项.md`

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 聊天模型 | `qwen3.5:4b` ｜ **向量模型 `bge-m3:latest`（1024 维）** |

---

## 2. 结论：六个缺陷全部修复 ✅，但发现一个新的

| # | 项 | rc.5 | **rc.5.1** |
|---|---|---|---|
| **N61** | `kb.search` 模型工具路径 | 🔴 必崩 + **污染内核** | ✅ **正常**（hits=3，不污染） |
| **N62** | 未选向量模型 | 🔴 插件直接 crash | ✅ **清晰报错 + 自愈** |
| **N63** | 冷加载超时 | 🔴 74s 被打断 | ✅ **`timeout_secs` 可配**（默认 120s） |
| **N64** | `args` 传数组 | 🟡 报"缺少文件路径" | ✅ **显式拒绝并举例** |
| **N66** | `plugin.enable{enabled:false}` | 🟡 被忽略且谎报 | ✅ **生效** |
| **N67** | `fs.list` 路径不存在 | 🟡 静默无事件 | ✅ **返回 `tool.error`** |
| **N68** | *（新发现）* | — | 🟠 **disable→enable 后插件保持 crashed** |

---

## 3. N61：`kb.search` 工具路径 ✅（最重要的一条）

### 3.1 实测

```
chat --text "用知识库查一下鲸鱼是怎么呼吸的，把原文片段告诉我" --allow kb.search

第1次: status=ok  error=None
  事件: ['call:kb.search', 'result:hits=3']
  答复: 根据知识库《ocean.txt》中的记载：
        > 鲸鱼虽然生活在海里，却是哺乳动物。它们用肺呼吸，每隔一段时间必须浮到水面换气。
         在深海中能见度极低，鲸类依靠回声定位判断方向与猎物位置。

第2次: status=ok  事件: ['call:kb.search', 'result:hits=3']
```

### 3.2 污染检查（N61 的另一半）

`kb.search` 成功之后立刻发一条普通聊天：

```
chat --text "只回答 OK"  →  status=ok  答复="OK"
```

**内核未被污染** —— 这是 rc.5 最严重的问题，现已解除。

> 对比 rc.5：当时一次 `kb.search` 就会让**后续所有 chat 全部 `plugin crashed`**，必须重启内核。

---

## 4. N62：未选向量模型 ✅

把 `plugin_settings.kb.model` 置空后：

```
kb-add ocean.txt
→ rpc -32602: 知识库未选择向量模型；请在插件设置里选择 embedding 模型
```

**是业务错误，不是崩溃** ✅

### 4.1 附带验证：自愈

把模型设回 `bge-m3:latest` 后**立即**再 `kb-add`：

```
→ 已加入知识库：ocean.txt（1 块，203 字节，向量 1024 维 / bge-m3:latest）
```

**不需要重启内核** ✅

---

## 5. N63：冷加载超时 ✅

`plugin.settings` 的 kb 字段列表：

```
['provider', 'model', 'base_url', 'top_k', 'chunk_chars', 'overlap', 'min_score', 'timeout_secs']
```

**`timeout_secs` 已就位**（默认 120，范围 5–600），embedding 走独立 HTTP 超时。
本轮用 bge-m3（冷加载约 1s）未触发冷加载场景，超时文案未实测。

---

## 6. N64：`args` 必须字符串 ✅

```
plugin.command {command:"kb-add", args:["ocean.txt"]}
→ rpc -32602: args 必须是字符串（例如 "notes.md"），不接受数组或对象
```

**显式拒绝且给了正确写法** ✅（rc.5 时只说"缺少文件路径"，极易误判）

---

## 7. N66：`plugin.enable` 认 `enabled:false` ✅

```
plugin.enable {name:"kb", enabled:true}   → enabled: true
plugin.enable {name:"kb", enabled:false}  → enabled: False   ✅
```

---

## 8. N67：`fs.list` 路径不存在 ✅

在**全新内核**上受控验证三步：

| 步骤 | 工具事件 |
|---|---|
| 1. `path="."` | `tool.call` → **`tool.result`** ✅ |
| 2. `path="no-such-dir"` | `tool.call` → **`tool.error: rpc -32000: workspace/no-such-dir …`** ✅ |
| 3. 再回 `path="."` | `tool.call` → **`tool.result`** ✅（插件未被搞坏） |

**不再静默**，模型能拿到明确错误。

---

## 9. 🟠 N68（新发现）：`disable → enable` 后插件保持 crashed

### 9.1 现象

```
for 3 轮:
  plugin.enable {kb, enabled:false}  → enabled:false   ✅
  plugin.enable {kb, enabled:true}   → enabled:true    ✅（返回体说启用了）
  plugin.command kb-stats            → 插件 kb 未就绪: plugin crashed   ❌
```

**3/3 全部如此**，必须**重启内核**才能恢复。

### 9.2 影响

- UI 里"关掉再打开插件"（很自然的操作）会让插件**永久失效**，直到重启
- 这解释了我本轮早期遇到的"连环 crashes"：N66 测试里连续 toggle 之后，
  **所有后续 chat 都是 `provider 崩溃（plugin crashed）`**

### 9.3 建议

`plugin.enable {enabled:true}` 时若插件处于 `Crashed`/`Stopped`，应**先重启进程再返回成功**；
或者返回 `ok:true` 之前做一次 health check，失败则如实报错（而不是谎报 enabled:true）。

---

## 10. 向量检索回归

| 查询（与原文无字面重合） | 命中 | 分数 |
|---|---|---|
| 海洋生物怎么换气 | `ocean.txt` | 0.619 |
| 数据包如何选择下一站 | `network.txt` | 0.558 |
| 怎么把肉炖得软烂 | `cooking.txt` | 0.614 |

**3/3 命中，分数与 rc.5 完全一致**（同一模型 bge-m3 / 1024 维），说明索引与检索逻辑未被改动。

---

## 11. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N68** | 🟠 | **`disable → enable` 后插件保持 `crashed`**（3/3），需重启内核；返回体仍谎报 `enabled:true` | enable 时对 Crashed/Stopped 状态先重启进程 + health check |
| — | ✅ | ~~N61 `kb.search` 崩溃 + 污染内核~~ | **已修**（ok + hits=3，后续 chat 正常） |
| — | ✅ | ~~N62 空模型崩溃~~ | **已修**（业务错误 + 自愈） |
| — | ✅ | ~~N63 冷加载超时~~ | **已修**（`timeout_secs`） |
| — | ✅ | ~~N64 args 类型~~ | **已修**（显式拒绝） |
| — | ✅ | ~~N66 enable(false)~~ | **已修** |
| — | ✅ | ~~N67 fs.list 静默~~ | **已修**（`tool.error`） |

---

## 12. 未验证项

| 项 | 说明 |
|---|---|
| `timeout_secs` 在小值（如 5s）下的行为与冷加载提示文案 | 本轮 bge-m3 冷加载仅 1s，未触发 |
| `embeddinggemma-2`（74s 冷加载）在新超时下的表现 | 建议下一轮用 gemma 复测 |
| N48 / N50 / N54 / N53 / N42 回归 | 本轮聚焦 kb，未跑 |
| TUI / WebUI 界面、代理、高 DPI、网络盘 / 24h、多 provider 实连 | 仍未覆盖 |

---

## 13. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.5.1-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N61（应 ok + hits）
.\featheragent.exe chat --root . --session kb61 --allow kb.search `
  --text "用知识库查一下鲸鱼是怎么呼吸的，把原文片段告诉我"

# N68（应复现 crashed）
#   RPC：plugin.enable{name:kb,enabled:false} → plugin.enable{name:kb,enabled:true}
#        → plugin.command{command:"kb-stats"}  ⇒ 插件 kb 未就绪: plugin crashed
```

---

## 14. 演进总览

| 指标 | rc.5 | **rc.5.1** |
|---|---|---|
| `kb.search` 模型工具 | 🔴 必崩 | **✅ ok + 3 hits** |
| 崩溃后内核可用性 | 🔴 全废，需重启 | **✅ 不受影响** |
| 未配模型的报错 | 🔴 `plugin crashed` | **✅ 明确业务错误** |
| 冷加载超时 | 🔴 硬超时 | **✅ 可配 120s** |
| `args` 类型错误 | 🟡 提示含糊 | **✅ 显式拒绝** |
| `enable(false)` | 🟡 被忽略 | **✅ 生效** |
| `fs.list` 缺路径 | 🟡 静默 | **✅ `tool.error`** |
| 插件开关后状态 | — | 🟠 **N68：enable 后仍 crashed** |
| 检索质量 | 3/3 | **3/3（分数一致）** |

> **rc.5 的六条全部修到位**，尤其是 N61 —— 从"一点就废"变成"正常返回且不传染"，
> 这是质的改善。
>
> 新发现的 N68 是同一个"插件生命周期"话题的尾巴：**禁用再启用**这条路径没走通。
> 修好它，kb 的运维体验就闭环了。
