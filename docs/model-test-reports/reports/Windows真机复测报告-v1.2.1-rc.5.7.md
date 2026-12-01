# FeatherAgent v1.2.1-rc.5.7 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-12-01
> 被测包：`FeatherAgent-1.2.1-rc.5.7-windows-x64`
> **使用试卷**：交接单「真机交接判据」—— 同一内核连续两轮 soak + `plugin.selftest` 指标
> 对照：`Windows真机复测报告-v1.2.1-rc.5.6.md`

---

## 1. 结论

| 项 | 结果 |
|---|---|
| 同一内核连续两轮 soak | 🔴 **第 1 轮通过、第 2 轮失败** → **N72 未关闭** |
| `closed_attempts` | **121**（> 0） |
| `start_failure.child_closed` | **true** |
| 退出码 5 是否仍出现 | **是** |
| **按交接单判据** | **「句柄泄漏不是全部根因」**（当时据此指向 Job 配额与安全软件，后经 §8 排除） |
| 🆕 本轮新证据 | **本机运行火绒 HIPS（`HipsDaemon` / `HipsTray`），Defender 实时保护已关闭** |

---

## 2. 两轮 soak 结果

### 2.1 第 1 轮：✅ 通过

```
第1/2/3 轮 toggle: ✅ kb=ready
export: ✅
taskkill #1 → kb=crashed
taskkill #2 → kb=crashed
普通       : status=ok
工具       : status=ok  count=1
kb.search : status=ok  hits=0
[最终] provider-ollama=ready  storage=ready  tool=ready  kb=ready
```

### 2.2 第 2 轮（同一内核，未重启）：🔴 失败

```
第1轮 toggle: ❌ 插件 kb 启动失败:
   io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭；连续 4 次
第2/3 轮     : ❌ 同上
export      : ❌ 没有启用的插件声明命令

普通 / 工具 / kb.search → 全部 status=failed
  error = provider 崩溃（io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭…）
[最终] provider-ollama=crashed  storage=ready  tool=crashed
```

---

## 3. 交接判据的数据应答

### 3.1 `plugin.selftest` 采样

| 时点 | ok | closed_attempts | reaped | live | job.pid | active | total | terminated |
|---|---|---|---|---|---|---|---|---|
| 基线 | true | **0** | 0 | 0 | 7708 | 10 | 65 | **0** |
| 第 1 轮后 | true | **0** | 0 | 4 | 7708 | 19 | 96 | **0** |
| **第 2 轮后** | **false** | **121** | 0 | 1 | 7708 | 7 | **338** | **0** |

```json
// 第 2 轮后的 selftest
{
  "ok": false,
  "closed_attempts": 121,
  "reaped": 0,
  "live": 1,
  "error": "plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭",
  "exit": {"at_ms": …, "code": 5, "success": false},
  "stderr": "",
  "job": {"pid": 7708, "active_processes": 7,
          "total_processes": 338, "total_terminated_processes": 0}
}
```

### 3.2 `start_failure`

```json
{
  "at_ms": …,
  "attempts": 4,
  "child_closed": true,
  "error": "plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭；连续 4 次无法启动插件进程，请重启内核（serve）后重试",
  "exit": {"at_ms": …, "code": 5, "success": false}
}
```

### 3.3 按判据下结论

> 交接单原话：**「若 `closed_attempts>0` 但退出码 5 仍出现，说明句柄泄漏不是全部根因。」**

本轮：`closed_attempts = 121 > 0`，`child_closed = true`，**退出码 5 依旧**。

**→ 判据成立：句柄泄漏**不是**全部根因。**

---

## 4. 🆕 新证据：本机装有火绒 HIPS

### 4.1 系统状态

| 项 | 值 |
|---|---|
| Windows Defender 实时保护 | **False**（已关闭） |
| Defender 引擎版本 | 0.0.0.0（未激活） |
| **`HipsDaemon`（PID 27224）** | **运行中** ← 火绒 HIPS 主服务 |
| **`HipsTray`（PID 17084）** | **运行中** |

### 4.2 为什么这条重要

- 失败形态是 **`退出码 5 = ERROR_ACCESS_DENIED`**、`stderr` 为空、142 ms 即退
- 这**不是**程序内部 panic（那样 stderr 会有内容）
- **HIPS（主机入侵防御）恰恰会在"进程被高频创建"时拦截 `CreateProcess`，返回 ACCESS_DENIED**

而本轮的进程创建密度确实很高：Job 的 `total_processes` 从 65 一路涨到 **338**，
`closed_attempts` 也到了 121 —— 也就是**几百次快速 spawn/kill 循环**。

> **高度怀疑：火绒 HIPS 在大量快速 spawn 之后开始拒绝新的进程创建。**
> 这能同时解释："重启内核后立刻恢复（进程密度清零）"、"第一轮总是过、第二轮必崩"。

---

## 5. 其他观察

| 项 | 说明 |
|---|---|
| `reaped` 始终为 0 | 即使 `closed_attempts=121`，`reaped` 仍为 0；两者语义不同 |
| `total_terminated_processes` 始终为 0 | 三次采样（65/96/338 个累计进程）都没变过，值得单独查 |
| `stderr` 空 | 子进程 142 ms 内退出且无输出，说明死在很早的阶段 |
| 第 1 轮内 N68/N69 | ✅ 3/3 toggle `ready`；两次 kill 后三条试探全 `ok` |
| N70 / N71 | 本轮未单独复测（时间用于 soak 与指标采集） |

---

## 6. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.5.7-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
.\featheragent-webui.exe --root .

# 轮次 1（通过）→ 轮次 2（失败）
#   每轮：plugin.enable kb
#         3 × (enable false → enable true)
#         plugin.command kb-export
#         taskkill /F /IM feather-plugin.exe  ×2
#         chat 三种
#   轮次 2 第一个 enable 即报：
#   io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭；连续 4 次

# 关键观测
#   plugin.selftest → closed_attempts（本轮 121）、job.pid/total/terminated
#   plugin.list     → provider-ollama.start_failure.child_closed = true
```

---

## 7. 追加：关闭火绒托盘后的复测（结果反而更差）

> 应要求，关闭火绒（托盘退出）后重跑两轮 soak。**结论：情况更糟，且指向更明确。**

### 7.1 环境变化

| 项 | 关闭前 | 关闭后 |
|---|---|---|
| `HipsTray` | 运行 | **已退出** |
| **`HipsDaemon`（PID 27224）** | 运行 | **仍在运行** ⚠️ |
| Defender 实时保护 | False | False |

> **重要**：退出托盘图标 ≠ 停止保护。真正拦截的是 **`HipsDaemon`**。

### 7.2 复测结果：连第 1 轮都过不了

```
[基线] selftest: ok=False  closed_attempts=1
       error = plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）
       job: pid=32712 active=5 total=71 terminated=0

第1/2/3 轮 toggle: ❌ 插件 kb 启动失败:
   io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭；连续 4 次
export: ❌ 没有启用的插件声明命令
普通 / 工具 / kb.search → 全部 failed
```

**关闭前是"第 1 轮过、第 2 轮崩"，关闭后变成"全新内核的基线就崩"。**

日志里连内置插件都起不来：

```
[plugin] storage 初始化失败: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）
[plugin] storage 启动放弃（4 次）
[plugin] __selftest__ 意外退出: ExitStatus(ExitStatus(5))
```

### 7.3 关键对照：手工运行是正常的

```
$ ./feather-plugin.exe kb < /dev/null
exit=0        ← 正常
stderr 空

$ ./featheragent.exe version
FeatherAgent 1.2.1-rc.5.7 (contract 1.0)   ← 主程序正常
```

**同一个二进制，手工跑 exit 0，被内核拉起 exit 5。**

### 7.4 排除"速率限制"

静置 25 秒、再静置 40 秒后重试：

| 时点 | ok | closed_attempts | 结果 |
|---|---|---|---|
| 失败后立即 | false | 187 | 退出码 5 |
| 静置 25s | false | **191** | 退出码 5 |
| 静置 40s | false | **192** | 退出码 5 |

**静置不恢复** → 不是"高频 spawn 触发限流"，而是**持续性的创建拦截**。

### 7.5 推断

三条事实放在一起：

1. **子进程自己退出 5**（不是 `CreateProcess` 失败）
2. **手工运行同一个二进制正常**，只有"被 `featheragent.exe` 拉起"才失败
3. 所有插件（含内置 `storage`）一律失败，静置不恢复

> **最合理的解释：安全软件按"父进程 → 子进程"关系拦截了 `featheragent.exe` 创建 `feather-plugin.exe`。**
> 这正好解释"手工能跑、内核拉不起来"，也解释了为何关掉托盘后反而更严（可能切换到更强的防护策略）。

> ⚠️ **本推断已在 §8 被推翻** —— 后续实验证明火绒并未拦截通用进程创建，
> 真正的影响因素是 `data/` 里的历史状态。此处保留原始推断以记录排查过程。

## 8. 追加（12-01 上午）：二分定位 —— **失败与 `data/` 历史状态强相关，清空即不复现**

> 上一轮把矛头指向火绒 HIPS。本轮做了系统性排除，**结论需要修正：不是安全软件，也不是路径，而是数据目录里的历史状态。**

### 8.1 先排除的三条（都不是原因）

| 假设 | 实验 | 结果 |
|---|---|---|
| 命名管道残留 | 失败状态下枚举 `\.\pipe\` | ❌ 无任何插件管道，只有内核自己的 1 条 |
| 管道实例耗尽 | 用 `CreateFileW` 直连内核管道 | ❌ **连接成功**（handle 348），实例没满 |
| 内核句柄泄漏 | 失败时 `HandleCount` | ❌ 114~117，正常 |
| **安全软件拦截通用进程创建** | Python 连开 **40 个子进程** | ❌ **40/40 成功，0 失败** |
| spawn 次数过多 | 不 kill，连做 **25 次** `enable` | ❌ **25/25 成功** |

> 尤其第 4 条：**火绒没有拦截通用的 `CreateProcess`**，所以之前"父→子进程拦截"的推断站不住。

### 8.2 决定性对照：换目录 / 换数据

| 目录 | data/ | 第 1 轮 | 第 2 轮 |
|---|---|---|---|
| `…\FeatherAgent_test\FeatherAgent-1.2.1-rc.5.7-windows-x64` | **旧（积累的）** | 🔴 失败 | 🔴 失败 |
| 同上 | **清空** | ✅ 通过 | ✅ 通过 |
| `C:\temp\fa-pathtest`（副本） | 新 | ✅ 通过 | ✅ 通过 |
| `D:\fa-pathtest`（副本） | 新 | ✅ 通过 | ✅ 通过 |
| `…\FeatherAgent_test\fa-short`（副本） | 新 | ✅ 通过 | ✅ 通过 |
| `…\FeatherAgent_test\` + 37 个 `a`（**等长 111 字符**） | 新 | ✅ 通过 | ✅ 通过 |

- **换成空 `data/` → 同一个目录里两轮全过**
- **把旧 `data/` 还原 → 立刻复发**（第 1 轮第一个 toggle 就失败）
- **等长路径的纯字母目录 → 通过**，所以**与路径长度无关**
- 换盘符、换层级都通过 → **与路径本身无关**

### 8.3 数据目录内的二分（未收敛到单文件）

| 只保留 | 第 1 轮 | 第 2 轮 |
|---|---|---|
| 全部旧 data | 🔴 | 🔴 |
| 旧 data **删掉 `sessions/`** | ✅ | 🔴 |
| 只放回 `index/index.db`（48 KB） | ✅ | ✅ |
| 只放回 `plugins/registry.json`（21 KB） | ✅ | ✅ |
| 完全空 data | ✅ | ✅ |

**没有单个文件能单独复现**；`sessions/` 删掉能把失败推迟一轮，说明它是**累积状态的一部分**。

### 8.4 目前的判断

> **N72 是"数据目录历史状态 + 多次 spawn"的组合触发，不是安全软件、不是路径、不是句柄泄漏、也不是管道问题。**

- 干净数据目录下，这个包**两轮 soak 稳定通过**
- 旧数据目录下，**第 1 轮就失败**
- 失败形态依旧是 `退出码 5 / ERROR_ACCESS_DENIED`、`stderr` 空

## 9. 演进总览

| 指标 | rc.5.6 | **rc.5.7** |
|---|---|---|
| 第二轮 soak | 🔴 失败 | 🔴 **仍失败** |
| `closed_attempts` | 无此字段 | ✅ **121（可观测）** |
| `child_closed` | 无 | ✅ **true** |
| 失败信息 | `退出码 5` | **`退出码 5 / ERROR_ACCESS_DENIED；Child 句柄已关闭`** |
| 判据应答 | 无法回答 | **✅ 已明确：句柄泄漏不是全部根因** |
| 新线索 | — | 本机火绒 HIPS 在运行（§8 已排除） |

> **rc.5.7 的价值是"把问题从产品内挤到了产品外"。**
>
> `closed_attempts=121` + `child_closed=true` + 退出码 5 依旧 —— 按你们自己定的判据，
> 这已经证明句柄关闭做对了，但**失败另有来源**。
>
> 而 §8 的二分实验表明：真正的影响因素是 `data/` 里的历史状态 ——
> 在干净的数据目录下，rc.5.7 两轮 soak 稳定通过。
