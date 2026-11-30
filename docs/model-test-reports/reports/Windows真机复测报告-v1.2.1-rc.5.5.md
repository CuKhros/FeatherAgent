# FeatherAgent v1.2.1-rc.5.5 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.5-windows-x64`
> **使用试卷**：脏内核 soak（3 轮 `disable→enable` + `/kb-export` + 两次 `taskkill`）
> 对照：`Windows真机复测报告-v1.2.1-rc.5.4.md`

---

## 1. 结论

| 项 | 结果 |
|---|---|
| **soak 第 1 轮** | ✅ 通过（3/3 toggle ready，export ok，崩溃后自愈，`provider-ollama` 最终 `ready`） |
| **soak 第 2 轮**（同一内核） | 🔴 **失败（2/2 稳定复现）** |
| **N72** | ❌ **未修复** —— 且本轮拿到了**确定性复现步骤** |
| N68 / N69 / N70 / N71 | ✅ 保持通过（第 1 轮 soak 内已覆盖） |

> **交接单要求"通过前 N72 保持待真机确认"——本轮结论是：不通过，N72 仍然成立。**

---

## 2. soak 第 1 轮：全部通过 ✅

```
[初始]     provider-ollama=stopped  storage=stopped  tool=stopped  kb=ready
第1轮 toggle: enable=True  kb=ready
第2轮 toggle: enable=True  kb=ready
第3轮 toggle: enable=True  kb=ready
export: ✅
taskkill #1 → kb=crashed（其余 lazy stopped）
taskkill #2 → 同上
chat 普通对话     → status=ok
chat 工具调用     → status=ok  count=1
kb.search        → status=ok  hits=0（本包索引为空）
[最终]  storage=ready  kb=crashed  provider-ollama=ready  tool=ready
```

**`provider-ollama` 从 `stopped` 变成 `ready`** —— 按需启动正常，未永久卡死。
（中途的 `stopped` 是懒加载状态，不是故障。）

---

## 3. soak 第 2 轮（同一内核）：稳定失败 🔴

```
第1轮 toggle: enable=ERR: 插件 kb 启动失败: plugin crashed   kb=None
第2轮 toggle: enable=ERR: 插件 kb 启动失败: plugin crashed   kb=None
第3轮 toggle: enable=ERR: 插件 kb 启动失败: plugin crashed   kb=None
export: ❌ rpc -32601: 没有启用的插件声明命令 /kb-export

taskkill #1 → provider-ollama=crashed  tool=crashed
taskkill #2 → provider-ollama=crashed  tool=crashed

chat 普通对话  → status=failed  error=provider 崩溃（plugin crashed）
chat 工具调用  → status=failed  error=provider 崩溃（plugin crashed）
kb.search     → status=failed  error=provider 崩溃（plugin crashed）

[最终] storage=ready  provider-ollama=stopped  tool=crashed
```

**完整体验就是：第二轮 soak 一开始、还没 kill 之前，kb 就已经拉不起来了。**

### 3.1 复现率

| 尝试 | 第 1 轮 soak | 第 2 轮 soak |
|---|---|---|
| 第 1 组（rc.5.4 收尾时） | ✅ 通过 | 🔴 失败 |
| 第 2 组（本轮 rc.5.5） | ✅ 通过 | 🔴 失败 |
| 第 3 组（本轮，换全新内核重来） | ✅ 通过 | 🔴 失败 |

**3/3 都是"第一轮过、第二轮崩"** —— 这不是偶发，是**可稳定复现**。

---

## 4. 关键实验：全局 spawn 失效

在第 2 轮 soak 失败的核上，**启用两个从未启动过的插件**：

```
plugin.enable {name:"search"}      → 插件 search 启动失败: plugin crashed
plugin.enable {name:"review-gate"} → 插件 review-gate 启动失败: plugin crashed
```

进程数仍然是 **0**。

> **说明问题不在某个插件**，而是**内核整体无法创建新的子进程**。
> `storage` 因为是在启动时拉起、一直活着，所以才 `ready`。

### 4.1 日志证据（重试退避按设计执行，但每次都失败）

```
[plugin] review-gate 初始化失败: plugin crashed
[plugin] review-gate 启动失败（第 1 次）: plugin crashed；200ms 后重试
[plugin] review-gate 初始化失败: plugin crashed
[plugin] review-gate 启动失败（第 2 次）: plugin crashed；400ms 后重试
[plugin] review-gate 初始化失败: plugin crashed
[plugin] review-gate 启动失败（第 3 次）: plugin crashed；600ms 后重试
[plugin] review-gate 初始化失败: plugin crashed
[plugin] review-gate 启动放弃（4 次）: plugin crashed
```

退避 200/400/600ms、共 4 次 ——**全部失败后放弃**。

### 4.2 已排除的原因

| 假设 | 检查 | 结论 |
|---|---|---|
| 句柄泄漏 | `featheragent` HandleCount = **150** | ❌ 不是 |
| IPC 残留文件 | `runtime/ipc/` 只有 `endpoint`、`ready` | ❌ 不是 |
| 某个插件自身坏了 | 连 `search` / `review-gate`（从未启动）也起不来 | ❌ 不是 |
| 并发 spawn 竞争 | 本轮全程**串行**操作 | ❌ 不是（rc.5.5 的锁没解决这条） |
| **内核子进程创建能力耗尽** | 所有插件都失败 + 进程数 0 | 🟠 **最可能** |

### 4.3 恢复方式

**重启内核 → 立刻恢复正常**（`chat → status=ok`）。

---

## 5. 对 rc.5.5 改动的评价

| rc.5.5 的改动 | 对本轮现象是否有帮助 |
|---|---|
| `ensure_started` / `restart` / `unregister` 加 per-plugin 生命周期锁 | ❌ 无（本轮是串行） |
| `last_exit` 跨自动重启保留 | ✅ 有（状态可观测，本次靠它确认 `code:1`） |
| spawn 4 次尝试 + 200/400/600ms 退避 | ⚠️ 执行了，但**解决了"窗口期"却解决不了"长期不可 spawn"** |

> rc.5.5 假设的根因是**并发 spawn**（8 线程回归），但真机上是**串行也会崩**。
> 说明还有另一层原因没被覆盖：**子进程创建在某次 kill 之后进入不可恢复状态**。

---

## 6. 建议（按优先级）

1. **查子进程回收**：Windows 下 `CREATE_NO_WINDOW` + Job Object 是否限制了活动进程数？
   若死掉的子进程没有被从 Job 里收走，达到上限后所有 `CreateProcess` 都会失败 ——
   这与"spawn 全失败、句柄正常、重启恢复"的现象高度吻合。
2. **spawn 永久失败时给明确提示**：现在只是 `plugin crashed`，用户不知道"要重启内核"。
   建议日志/返回体里写 `需要重启内核（restart 服务）`。
3. **加一个自检 RPC**：`plugin.selftest` 之类，直接尝试 spawn 一个空插件并回报结果，
   让使用者能一步判断"内核还能不能起插件"。
4. soak 用例建议纳入回归：**同一内核连跑两轮"3 toggle + export + 2 kill"**，
   单轮通过不代表没问题。

---

## 7. 复现命令（确定性）

```powershell
cd FeatherAgent-1.2.1-rc.5.5-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
.\featheragent-webui.exe --root .

# 轮次 1（会通过）
#   plugin.enable kb
#   3 × (plugin.enable{enabled:false} → plugin.enable{enabled:true})
#   plugin.command{command:"kb-export", args:"kb-export.json"}
#   taskkill /F /IM feather-plugin.exe   ×2
#   → chat 任意内容应为 ok

# 轮次 2（同一内核，会失败）
#   重复上面整段
#   → 第 1 个 enable 就报：插件 kb 启动失败: plugin crashed
#   → 之后所有 chat 都是 provider 崩溃（plugin crashed）
#   → plugin.enable{name:"search"} 同样失败（证明是全局 spawn 失效）
```

---

## 8. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N72** | 🔴 | **同一内核第二次 soak 后，全部插件无法 spawn**（连未启动过的也失败），只能重启内核；3/3 稳定复现 | 查 Job Object / 子进程回收；spawn 失败时提示需重启 |
| — | ✅ | ~~N68 / N69 / N70 / N71~~ | 第 1 轮 soak 内均通过 |

---

## 9. 演进总览

| 指标 | rc.5.4 | **rc.5.5** |
|---|---|---|
| 单轮 soak | ✅ | ✅ |
| **连续两轮 soak** | 🔴 失败（当时记为偶发） | 🔴 **失败（已确认为稳定复现）** |
| 失败表现 | second kill 后 provider 永久 stopped | **同样，且发生在第二轮 soak 一开始** |
| 可观测性 | 有 `last_exit` | **更完整（保留跨重启历史）** |
| 新定位 | — | **全局 spawn 失效（非单插件问题）** |

> rc.5.5 修的是**并发**，但真机暴露的是**串行也会失效**。
> 本轮最大进展不是"修好了什么"，而是把 N72 从"偶发"变成了**可稳定复现的确定性缺陷**，
> 并且排除掉了句柄泄漏、IPC 残留、单插件故障三条岔路 —— 范围缩小到**内核子进程创建**这一处。
