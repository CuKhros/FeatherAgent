# FeatherAgent v1.2.1-rc.5.6 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.6-windows-x64`
> **使用试卷**：交接单五项（两轮 soak / `doctor --job` / 失败诊断 / N68-N71 / WebUI 自检）
> 对照：`Windows真机复测报告-v1.2.1-rc.5.5.md`

---

## 1. 结论

| # | 交接项 | 结果 |
|---|---|---|
| 1 | 同一内核两轮 soak，第二轮不得重启内核 | 🔴 **第 1 轮过、第 2 轮失败**（N72 仍未修） |
| 2 | `doctor --job` 记录 | ✅ 可用，拿到了关键数据（见 §4） |
| 3 | 失败时 `plugin.selftest` + `start_failure` | ✅ 全部拿到，**新增决定性线索：退出码 5** |
| 4 | N68 3/3 / N69 / N70 / N71 | ✅ **全部通过** |
| 5 | WebUI 自检按钮（job + reaped，探针不留列表） | ✅ RPC 层通过（UI 按钮未点，见 §7） |

> **N72 仍未修复，但本轮拿到了能直接定位的诊断数据。**
> 最可疑的一条：`total_processes` 涨到 **336**，而 `total_terminated_processes` 始终是 **0**，`selftest` 的 `reaped` 也是 **0** ——
> **Job 的终止计数从未增加过**，说明 `sweep_exited()` 实际没有回收任何条目。

---

## 2. 两轮 soak 结果

### 2.1 第 1 轮：✅ 通过

```
[初始] tool=stopped  kb=ready  storage=stopped  provider-ollama=stopped
第1/2/3 轮 toggle: ✅ enable=True  kb=ready
export: ✅
taskkill #1 → kb=crashed
taskkill #2 → kb=crashed
普通       : status=ok
工具       : status=ok  count=1
kb.search : status=ok  hits=0
[最终] tool=ready  kb=ready  storage=ready  provider-ollama=ready
```

**注意**：本次 `kb` 在崩溃后恢复成了 `ready`（rc.5.5 时停在 `crashed`）—— 说明 sweep/重启在单轮内是有效的。

### 2.2 第 2 轮（同一内核，未重启）：🔴 失败

```
[初始] tool=ready  kb=ready  storage=ready  provider-ollama=ready   ← 状态是健康的

第1轮 toggle: ❌ 插件 kb 启动失败: io: plugin crashed（退出码 5）；
            连续 4 次无法启动插件进程，请重启内核
第2轮 toggle: ❌ 同上
第3轮 toggle: ❌ 同上
export: ❌ 没有启用的插件声明命令 /kb-export

taskkill #1 → tool=crashed  provider-ollama=crashed
taskkill #2 → 同上

普通 / 工具 / kb.search → 全部 status=failed
  error = provider 崩溃（io: plugin crashed（退出码 5）；
          连续 4 次无法启动插件进程，请重启内核（serve）后重试）
[最终] tool=crashed  storage=ready  provider-ollama=crashed
```

**注意失败点在"第二轮 soak 的第一个 toggle"** —— 不是被 kill 打死的，而是**一开始就起不来**。

---

## 3. 🆕 决定性线索：退出码 5

所有失败都带同一个细节：

```
io: plugin crashed（退出码 5）
exit = {"at_ms": …, "code": 5, "success": false}
stderr = ""          ← 空
elapsed_ms = 142     ← 142 毫秒就退出
```

**Windows 上 exit code 5 = `ERROR_ACCESS_DENIED`（拒绝访问）**，而且 stderr 完全为空、142 ms 内退出。

> 这不像"程序内部 panic"（那样 stderr 会有内容），更像是**子进程启动阶段某个资源打不开就退出**。
> 结合 Job 数据（下表），"打不开的"很可能是**已被泄漏句柄占住的管道/Job 关联**。

---

## 4. Job 数据：终止计数从未增加

### 4.1 `doctor --job` 三次采样

| 时点 | active_processes | total_processes | **total_terminated_processes** |
|---|---|---|---|
| soak 前 | 7 | 43 | **0** |
| 第 1 轮后 | 7 | 10 | **0** |
| 第 2 轮后 | 7 | 14 | **0** |

### 4.2 `plugin.selftest`（第 2 轮失败后）

```json
{
  "ok": false,
  "elapsed_ms": 142,
  "error": "plugin crashed（退出码 5）",
  "exit":  {"at_ms": …, "code": 5, "success": false},
  "job":   {"in_job": true, "active_processes": 7,
            "total_processes": 336, "total_terminated_processes": 0,
            "active_process_limit": null},
  "live": 1,
  "reaped": 0,
  "stderr": ""
}
```

**三个数字放在一起看**：

- `active_processes = 7`（变化很小）
- `total_processes = 336`（**累计创建了 336 个**）
- `total_terminated_processes = 0`（**一个都没被判定终止**）
- `reaped = 0`（**sweep_exited 一个都没回收**）

> 累计创建 336 个、终止 0 个 —— 说明**子进程句柄确实没被关闭**，
> Job 的终止计数压根没动过。这与 rc.5.6 假设的方向一致，但 `sweep_exited()` **没有真正生效**。

### 4.3 `start_failure` 结构（符合交接预期）

```json
{
  "at_ms": …,
  "attempts": 4,
  "error": "plugin crashed（退出码 5）；连续 4 次无法启动插件进程，请重启内核（serve）后重试",
  "exit": {"at_ms": …, "code": 5, "success": false}
}
```

字段齐全，**对定位很有帮助**。

---

## 5. 回归（第 4 项）：全部通过 ✅

| 项 | 结果 |
|---|---|
| **N68** `disable → enable` ×3 | ✅ 3/3 `enable=True`、`state=ready`、`kb-stats` 正常 |
| **N69** 外部 kill 后恢复 | ✅ `fs.list` → `ok count=1`；`kb.search` → `ok` |
| **N70** kill 可观测性 | ✅ `kb` 记录 `last_exit={"code":1,"success":false}` |
| **N71** 导出元数据 | ✅ `app_version='1.2.1-rc.5.6'`、`normalized: true`、`normalization` 字段已不存在 |

> N70 里 `tool` / `provider-ollama` 的 `last_exit` 为 `null`，是因为它们当时是**懒加载 `stopped`**（没运行过）、
> 并未崩溃，属正常。

---

## 6. WebUI 自检（第 5 项）

| 检查点 | 结果 |
|---|---|
| `plugin.selftest` 返回 `job` | ✅ 含 `in_job / active_processes / total_processes / total_terminated_processes / limits` |
| 返回 `reaped` | ✅ 字段存在（本次值 `0`，见 §4.2） |
| 探针是否残留在 `plugin.list` | ✅ **未残留**（列表只有真实插件：tool / provider-×6 / storage / review-gate / search / kb） |

> **UI 按钮本身未点击**（本机没有浏览器自动化配置），验证的是它背后的 `plugin.selftest` RPC。

---

## 7. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N72** | 🔴 | **第二轮 soak 必失败**（本轮 1 次复现）：`kb` 启动即 `退出码 5`，全部插件无法 spawn，需重启内核 | **重点查 `sweep_exited()` 为什么 `reaped=0`** —— Job 的 `total_terminated_processes` 始终为 0 |
| **N73** | 🟠 | `total_processes` 累计 336 而 `total_terminated_processes=0`，说明 Child 句柄未关、Job 计数从未回退 | 显式 `CloseHandle(child)`；在 sweep 里验证 `GetExitCodeProcess` + 关闭 |
| **N74** | 🟡 | 失败时 `stderr` 为空、142ms 退出，单看日志无法知道子进程卡在哪一步 | 子进程启动早期把关键步骤写 stderr（或加 `--trace-spawn`） |
| — | ✅ | ~~N68 / N69 / N70 / N71~~ | 全部通过 |

---

## 8. 未验证项

| 项 | 说明 |
|---|---|
| WebUI 自检按钮的实际点击路径 | 无浏览器自动化，仅验证了 RPC |
| 第三轮 soak | 第二轮已失败，未继续 |
| `kb-export` / `kb-import` 完整往返 | 本轮只验元数据（索引为空） |
| N42 / N48 / N50 常规回归 | 本轮聚焦 soak |

---

## 9. 复现命令（确定性，1 轮过 / 2 轮崩）

```powershell
cd FeatherAgent-1.2.1-rc.5.6-windows-x64
.\featheragent.exe doctor --job                    # 记一次基线
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
.\featheragent-webui.exe --root .

# —— 轮次 1（通过）
#   plugin.enable kb
#   3 × (enable false → enable true)  → 全部 ready
#   plugin.command kb-export
#   taskkill /F /IM feather-plugin.exe  ×2
#   chat 三种 → 全部 ok
.\featheragent.exe doctor --job                    # 再记一次

# —— 轮次 2（同一内核，失败）
#   重复上面整段 → 第一个 enable 就报：
#   io: plugin crashed（退出码 5）；连续 4 次无法启动插件进程，请重启内核
#   此时执行：
#     plugin.selftest   → reaped=0，job.total_processes 很大，total_terminated=0
#     plugin.list       → provider-ollama.start_failure 带 attempts=4 / exit.code=5
```

---

## 10. 演进总览

| 指标 | rc.5.5 | **rc.5.6** |
|---|---|---|
| 第二轮 soak | 🔴 失败 | 🔴 **仍失败** |
| 失败信息 | `plugin crashed` | **`io: plugin crashed（退出码 5）；…请重启内核`** ✅ |
| 诊断手段 | 仅日志 | **`doctor --job` + `plugin.selftest`（job/exit/stderr/reaped）** ✅ |
| `start_failure` | 无 | ✅ 有（attempts / exit.code / error） |
| 单轮内崩溃恢复 | kb 停在 crashed | **✅ kb 回到 ready**（有改善） |
| N68 / N69 / N70 / N71 | ✅ | ✅ |

> **这版的进步在"可诊断性"而不是"修好了"。**
>
> 以前只知道"起不来"，现在能拿到：**退出码 5、142ms、stderr 空、reaped=0、累计 336 个进程而终止 0 个**。
> 这组数据把范围压到了 `sweep_exited()` 是否真的关闭了 Child 句柄 —— 建议下一步就用
> `doctor --job` 观察 `total_terminated_processes` 是否会在 sweep 后 +1，作为修复的判定标准。
