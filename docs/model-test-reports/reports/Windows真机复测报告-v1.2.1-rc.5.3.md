# FeatherAgent v1.2.1-rc.5.3 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.3-windows-x64`
> **使用试卷**：N69 定向核验 + 新增 `kb-export` / `kb-import` 专项
> 对照：`Windows真机复测报告-v1.2.1-rc.5.2.md`

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 聊天模型 | `qwen3.5:4b` ｜ 向量模型 `embeddinggemma-2:740m`（768 维） |

---

## 2. 结论

| 项 | 结果 |
|---|---|
| **`kb-export` / `kb-import`（新功能）** | ✅ **完整往返无损**，检索分数一字不差 |
| **N69** 插件崩溃后自动重启 | ❌ **未修好**（`tool` 停在 `stopped`，`fs.list` 永远 `plugin crashed`） |
| **N68** `disable → enable` | 🔴 **回归**（3/3 启动失败，rc.5.2 是 3/3 通过） |
| **N70**（新观察） | 🟠 插件进程在使用中**自发消失**，内核日志无记录 |
| **N71**（新，轻微） | 导出元数据 `app_version: null`；`normalization` 与 `normalized` 字段不一致 |

---

## 3. 新功能：`kb-export` / `kb-import` ✅ 做得很扎实

### 3.1 完整往返流程

| 步骤 | 结果 |
|---|---|
| 导出前 | `files=3 chunks=3 dim=768 bytes=506` |
| `/kb-export kb-export.json` | ✅ 76,349 字节，`3 个文件 / 3 块`，模型 `embeddinggemma-2:740m` |
| **手动删除 `index.json`**（模拟换机） | 清空后 `files=0 chunks=0 dim=0` |
| `/kb-import kb-export.json` | ✅ 恢复 `files=3 chunks=3 dim=768 bytes=506` |
| 检索校验 | ✅ **三条分数与导出前完全一致** |

```
导出前  海洋生物怎么换气 → ocean.txt  0.759
导入后  海洋生物怎么换气 → ocean.txt  0.759   ← 一致
        数据包如何选择下一站 → network.txt 0.683
        怎么把肉炖得软烂 → cooking.txt 0.779
```

**向量是无损往返的**，不是重算，这条对新功能来说很关键。

### 3.2 导出文件结构

```
顶层键: app, embedding, exported_at_ms, format, format_version, index, settings
format          : "featheragent-kb"
format_version  : 1
embedding       : {provider: provider-ollama, model: embeddinggemma-2:740m,
                   dim: 768, metric: cosine}
index           : files=3, chunks=3（含 chunk 文本与向量）
```

结构清晰，元信息齐全（provider / model / dim / metric / chunk 设置），
**换机或交接时够用**。

> `app_version` 字段存在但值为 `null`（见 N71）。

---

## 4. 🔴 N68 回归：`disable → enable` 无法重启插件

### 4.1 实测（全新内核，3 轮）

| 轮次 | disable | enable | `plugin.list` 的 kb | `kb-stats` |
|---|---|---|---|---|
| 1 | `enabled:false` ✅ | **报错** | **不在 live 列表** | ❌ `没有启用的插件声明命令` |
| 2 | `enabled:false` ✅ | **报错** | 不在 | ❌ |
| 3 | `enabled:false` ✅ | **报错** | 不在 | ❌ |

enable 的完整响应：

```json
{"error":{"code":500,"message":"rpc -32603: 插件 kb 启动失败: plugin crashed"}}
```

**3/3 全部启动失败**，且**重试也无效**（连续两次同样报错）。

### 4.2 与 rc.5.2 对比

| 版本 | disable→enable ×3 |
|---|---|
| rc.5.1 | 返回 `enabled:true`（**谎报**），实际 `crashed` |
| rc.5.2 | ✅ 3/3 `live=ready`，`kb-stats` 正常 |
| **rc.5.3** | 🔴 3/3 `插件 kb 启动失败: plugin crashed` |

**好的一面**：不再谎报成功（rollback + 明确报错已生效）。
**坏的一面**：**插件真的起不来了** —— 比 rc.5.1 的"假成功"更明确，但对使用者是更硬的阻断。

---

## 5. ❌ N69 未修好：`tool` 插件停在 `stopped` 后无法恢复

### 5.1 现象

```
plugin.list → provider-ollama: stopped, search: stopped, tool: stopped,
              review-gate: stopped, kb: ready, storage: stopped

chat --allow tool.fs.list --text "调用 tool.fs.list，path 必须是 no-such-dir"
→ tool.failed: {"error":"plugin crashed","name":"tool.fs.list"}
```

`fs.list` **连 `tool.call` 都没有**（工具层直接失败），而不是返回 `workspace/no-such-dir 不存在`。

### 5.2 尝试过的恢复手段（全部无效）

| 手段 | 结果 |
|---|---|
| 直接再调用（期待 `crash_retried`） | ❌ 仍 `plugin crashed` |
| `plugin.enable` 重新启用 | ❌ `启动失败: plugin crashed` |
| 杀掉残留 `feather-plugin.exe` 再启用 | ❌ 仍 `启动失败: plugin crashed` |
| **重启内核** | ✅ 立即恢复（chat ok，插件进程回来，索引完好） |

**rc.5.3 changelog 声称的"RPC -32000 含 plugin crashed / not ready / 未就绪 时重启一次并重试"，
在本轮观察到的场景里没有生效** —— 因为**重启（spawn）本身就失败了**，不是"没有重试"。

---

## 6. 🟠 N70：插件进程在使用中自发消失

### 6.1 观察

一台持续使用约 1 小时的内核（期间做过：启用 kb → 加 3 文件 → 导出 → 删索引 → 导入 → 多次检索），
某次 `chat` 突然报：

```
provider 崩溃（plugin crashed）
```

此时 `tasklist` 里 **`feather-plugin.exe` 数量为 0**（只剩 `feather-storage.exe`）。
**内核日志（`serve` 的 stdout）里没有任何插件退出的记录**。

### 6.2 未能复现的部分

- 在健康内核上做 embedding（gemma，768 维）后立刻 chat → **正常**
- export → 删 index → import → 立刻 chat → **正常**
- 所以"哪个动作导致插件进程消失"**未能锁定**

### 6.3 建议

1. 内核**记录插件进程退出**（exit code / signal / 时间），否则这类问题只能靠猜
2. 插件宿主对子进程加 **Job Object + 存活监控**，进程消失时自动重建

---

## 7. 🟡 N71：导出元数据的两个小瑕疵

```json
"app_version": null          ← 有字段但没填
"embedding": { "normalization": null, ... }
```

而导入侧返回的是：

```json
"embedding": { "normalized": true, ... }
```

- `app_version` 为 `null`，换机后无法知道这份索引是哪个版本导出的
- `normalization`（导出）与 `normalized`（导入）**命名不一致**，值也一空一实

**建议**：导出的 `app_version` 填真实版本；统一用 `normalized`（布尔）并给出默认值。

---

## 8. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N68** | 🔴 | `disable → enable` 后插件**启动失败**（3/3），只能重启内核 | 查 spawn 路径：为何 disable 后进程无法重建（rc.5.2 是好的） |
| **N69** | 🔴 | `tool` 插件 `stopped` 后无法恢复，`fs.list` 永久 `plugin crashed` | 同上，与 N68 同源；重试逻辑在 spawn 失败时无意义 |
| **N70** | 🟠 | 插件进程使用中自发消失，**内核无退出日志** | 记录子进程退出原因 + Job Object 存活监控 |
| **N71** | 🟡 | 导出 `app_version: null`；`normalization` / `normalized` 不一致 | 填版本号，统一字段名 |
| — | ✅ | ~~kb-export / kb-import~~ | **新功能工作良好，往返无损** |

---

## 9. 未验证项

| 项 | 说明 |
|---|---|
| `kb-import` 的负向检查 | 维度不符、越界路径、超库容的拒绝行为未测 |
| `kb-import` 对旧格式（rc.5～rc.5.2 裸 `index.json`）的兼容 | changelog 声明支持，未测 |
| `timeout_secs` 小值行为 | 未测 |
| N42 / N48 / N50 等常规回归 | 本轮聚焦插件与 kb |

---

## 10. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.5.3-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# 新功能：往返
#   TUI: /kb-add notes.txt → /kb-export → 删 data\knowledge-base\index.json → /kb-import
#   → /kb-stats 应恢复 files/chunks/dim，/kb-search 分数应与导出前一致

# N68（应 3/3 都失败）
#   RPC: plugin.enable{enabled:false} → plugin.enable{enabled:true}
#        ⇒ {"error":{"message":"插件 kb 启动失败: plugin crashed"}}
```

---

## 11. 演进总览

| 指标 | rc.5.2 | **rc.5.3** |
|---|---|---|
| `kb-export` / `kb-import` | 无 | **✅ 往返无损（分数一致）** |
| `disable → enable` ×3 | ✅ 3/3 ready | 🔴 **3/3 启动失败** |
| `tool` 插件 `stopped` 后恢复 | 🟡 未解决 | 🔴 **仍未解决** |
| 插件自发退出 | 未观察 | 🟠 **观察到 2 次，无日志** |
| 索引持久化 | ✅ | ✅（导入导出后仍 3 文件/768 维） |

> **新功能做得很好，插件生命周期反而退了一步。**
>
> `kb-export` / `kb-import` 的实现质量明显高于插件宿主：结构完整、元信息齐全、
> **向量真正无损往返**（不是重算），这在换机/交接场景下是硬需求。
>
> 但 rc.5.2 刚刚修好的 `disable → enable`，在 rc.5.3 又断了，而且**报错变得更诚实、结果变得更糟**：
> 以前是"假成功"，现在是"明确失败且无法恢复"。建议把 N68/N69 当作同一个
> 「**插件进程重建**」问题一起修 —— 它们的失败点都在 `spawn`，不在重试策略。
