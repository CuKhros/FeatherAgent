# FeatherAgent v1.2.1-rc.5.10H · Windows 真机复测报告

> 测试机：Windows x64 · Ollama **0.40.19** · RTX 5060 Laptop 8 GB
> 复测时间：2026-12-01
> 被测包：`FeatherAgent-1.2.1-rc.5.10H-windows-x64`
> **使用试卷**：交接单四项
> 对照：`Windows真机复测报告-v1.2.1-rc.5.9.md`

---

## 1. 四项结论

| # | 交接项 | 结果 |
|---|---|---|
| 1 | 旧 `data/` 同内核连续两轮 soak（N72 唯一判据） | 🔴 **两轮均 0/3 —— N72 未关闭** |
| 2 | `context_window=22,784` 下请求体带 `num_ctx=22784`，检索后不再 400 | ✅ **两项都成立** |
| 3 | 记录 `spawn_probe` / Job 快照 / 退出码 | ✅ 已记录（**探测结果为 exit5，不是 ok**） |
| 4 | 包内容：`docs/` 9 文件、无样本 zip、无 `bcryptprimitives.dll` stub | ✅ **全部符合** |

---

## 2. 第 2 项：`num_ctx` 已正确传递（本轮最重要修复）

### 2.1 方法

起一个**记录请求体的反向代理**（`127.0.0.1:11499` → `11434`），
让内核通过它访问 Ollama，直接观察发出去的 JSON。

```
serve --root . --provider provider-ollama --model qwen3.5:4b --base-url http://127.0.0.1:11499
config.set context_window = 22784
```

### 2.2 实测请求体

代理抓到 2 条 `/api/chat`：

```json
{
  "path": "/api/chat",
  "model": "qwen3.5:4b",
  "options": { "num_ctx": 22784, "num_predict": 2048, "temperature": 0.7 },
  "stream": true,
  "messages": 5,
  "tools": 10
}
{
  "path": "/api/chat",
  "options": { "num_ctx": 22784, "num_predict": 2048, "temperature": 0.7 },
  "messages": 8,
  "tools": 10
}
```

- **`options.num_ctx = 22784`，等于 `context_window`，逐字一致** ✅
- 第一次 5 条消息（含 `tools: 10`）→ 模型返回 tool_call
- 第二次 8 条消息（含检索结果）

### 2.3 检索后不再 400

同一句「检索知识库，告诉我 rc.5.6 有哪些已知问题」：

```
事件序列：session.created → user.message → memory.recalled → ctx.snapshot
        → model.message → tool.call → tool.result → ctx.snapshot
        → model.delta ×554 → model.message → chat.finished
```

**无 error，正常出答案。**

> 对照 rc.5.9：同一序列在 `tool.result` 之后直接 `chat.finished` 并返回
> `HTTP 400: the prompt is longer than the context length`。
>
> **rc.5.9 里那个"设置写 22,784、Ollama 却按 4,096 跑"的问题，5.10H 已经修掉了。**

---

## 3. 第 1 项：旧 data 两轮 soak

### 3.1 数据与基线

移植 rc.5.7 的旧 `data/`（**4.4 MB**，含 259 块索引 + 旧 sessions + 旧 registry）。

| 基线 | 值 |
|---|---|
| `doctor --job` | active=13, total=154, terminated=0 |
| `plugin.selftest` | `ok=true`, `closed_attempts=0` |

### 3.2 结果

| 轮次 | 3 轮 toggle | `doctor --job` | `selftest` |
|---|---|---|---|
| 第 1 轮 | **0/3** 🔴 | active=8, total=48, terminated=0 | ok=false, closed=13 |
| 第 2 轮 | **0/3** 🔴 | active=8, total=95, terminated=0 | ok=false, closed=26 |

**两轮都没过第一关（toggle 全失败），N72 未关闭。**

---

## 4. 第 3 项：spawn 探测与 Job 快照

### 4.1 `plugin.selftest` 返回

```json
{
  "ok": false,
  "closed_attempts": 27,
  "elapsed_ms": 107,
  "error": "plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭",
  "exit": { "at_ms": …, "code": 5, "success": false },
  "stderr": "",
  "reaped": 0,
  "live": 0,
  "job": {
    "in_job": true, "pid": 34748,
    "active_processes": 5, "active_process_limit": null,
    "total_processes": 259, "total_terminated_processes": 0,
    "breakaway_ok": false, "silent_breakaway_ok": false
  },
  "spawn_probe": "cmd=C:\\windows\\System32\\cmd.exe；no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；选用 no_window(0x08000000)"
}
```

### 4.2 `spawn_probe` 解读（关键：**不是 ok**）

探测尝试了**三种**启动方式，全部失败：

| 变体 | 结果 |
|---|---|
| `no_window` + `/D` | **exit5** |
| `no_window` + `/C` | **exit5** |
| `detached` + `/D` | **exit5** |

**没有一条返回 0。** 也就是说：

> **探测结果明确指向「内核创建子进程的通道不可用」，而不是「插件加载失败」。**
>
> 这一条**不能**被解读成"N72 已修复"，恰恰相反 —— 它证明失败发生在插件之外，
> 连 `cmd.exe /C exit 0` 都跑不起来。

### 4.3 同一结论在 serve 日志中重复出现

```
[plugin] kb spawn 通道探测: cmd=C:\windows\System32\cmd.exe；no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；选用 no_window(0x08000000)
[plugin] kb spawn 通道探测（重试前）: ……同上……
[plugin] kb spawn 通道探测: ……同上……
```

### 4.4 `start_failure` 字段

`plugin.list` 的 `live[]` 中**没有 `start_failure`**（kb 已不在 live 列表里）。
探测信息只出现在 **`plugin.selftest` 返回值**与 **serve 日志**中。

### 4.5 自身对照（排除环境干扰）

在**同一台机器、同一时刻**，用 Python 直接调 `cmd /C exit 0`：

```
普通               exit=0
CREATE_NO_WINDOW   exit=0
连测 5 次           [0, 0, 0, 0, 0]
```

**普通进程能跑，内核派生就是 5。**

---

## 5. 第 4 项：包内容核对

| 检查项 | 期望 | 实测 |
|---|---|---|
| `docs/` 文件数 | 9 | ✅ **9** |
| 样本 zip | 无 | ✅ **0 个 zip** |
| `bcryptprimitives.dll` stub | 无 | ✅ **0 个** |
| 包内 dll 总数 | — | **0** |

`docs/` 实际内容：

```
README.md                     Troubleshooting.md
v1.2.1-rc.5.10H-Changes.md    v1.2.1-rc.5.10H-变更说明.zh-CN.md
Verification-Report.md        Windows-Test-Guide.md
Windows测试说明.zh-CN.md       排查手册.zh-CN.md
验证报告.zh-CN.md
```

---

## 6. 结论

| 指标 | rc.5.9 | **rc.5.10H** |
|---|---|---|
| 请求体带 `num_ctx` | ❌ 未传（Ollama 落默认 4K） | ✅ **`num_ctx: 22784`** |
| 检索后对话 | 🔴 HTTP 400 | ✅ **正常完成** |
| 旧 data 两轮 soak | 🔴 0/3 | 🔴 **仍 0/3（两轮）** |
| `spawn_probe` | 无 | ✅ **三变体全 exit5** |
| 包内容核对 | — | ✅ 全部符合 |
| **N72** | 开放 | **仍开放** |

> 5.10H 解决的是**上下文窗口那条线**（第 2 项，已实测确认）。
>
> N72 那条线**没有进展**：`spawn_probe` 三种启动方式全部 exit5，
> 说明内核侧仍无法创建可运行的子进程 —— 而且这次证据比以往更硬：
> **连不带窗口的 `cmd /D`、以及 detached 方式也都 5**，
> 把「控制台/窗口创建」这一层也排除掉了。

---

## 7. 追加：日常使用稳定性（非极端场景）

> 目的：**不看极端压力**，只看「平时正常用」时的稳定性。
> 方法：**不删除现有 `data/`**，在其基础上继续扩库，然后按普通用户的方式连续提问。

### 7.1 起点与扩库

| 项 | 扩库前 | 扩库后 |
|---|---|---|
| 文件数 | 6 | **17** |
| 分块数 | 49 | **308** |
| 索引字节 | 707 KB | **570 KB**（含新增 11 份） |
| 扩库耗时 | — | **66 秒**（11 个 md / bge-m3） |

> 原库里的 6 个文件是先前上传的报告与 README，**未做任何删除**，新增的 11 份直接叠加。

### 7.2 ⚠️ 第一个日常痛点：建库后直接用会失败

扩库（66 秒 embedding）完成后，**不重启内核**直接提问：

```
错误：provider 崩溃（io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；
      Child 句柄已关闭；连续 4 次无法启动插件进程，请重启内核（serve）后重试）
```

连续 8 题全部同样失败，每题卡约 68 秒才返回。

> **这是最典型的日常路径**：用户建完库，随手就问第一个问题 —— 结果直接撞墙。
> 必须**重启内核**才能继续。这一点在产品使用上是硬伤。

### 7.3 重启后的 12 轮连续对话

重启内核后，用 12 个普通业务问题（覆盖合规/信息安全/内容安全/设备/运维/AI/取证）连续提问，
每次单独会话、允许 `kb.search`：

| # | 领域 | 状态 | 耗时 | 上下文 tokens | 是否调用检索 |
|---|---|---|---|---|---|
| 1 | 合规 | ok | 33.9s | 4,725 | 否 |
| 2 | 信息安全 | ok | 30.8s | 472 | 否 |
| 3 | 内容安全 | ok | 71.7s | 5,151 | 否 |
| 4 | 网络设备 | ok | 29.8s | 2,353 | 否 |
| 5 | 监控运维 | ok | 32.0s | 5,032 | 否 |
| 6 | AI 模块 | ok | 29.8s | 3,481 | 否 |
| 7 | 流量取证 | ok | 44.7s | 630 | 否 |
| 8 | 网络设备 | ok | 30.0s | 698 | 否 |
| 9 | 合规 | ok | 35.7s | 4,415 | 否 |
| 10 | 监控运维 | ok | 36.5s | 22 | 否 |
| 11 | 内容安全 | ok | 82.3s | 4,391 | **是（5 条）** |
| 12 | 信息安全 | ok | 39.7s | 14 | 否 |

**统计：**

- **状态 12/12 全部 `ok`，零崩溃** —— 日常连续对话稳定性**通过**
- 平均耗时 **41.4 秒**（最快 29.8s，最慢 82.3s）
- 平均上下文 **2,615 tokens**（范围 22 ～ 5,151）
- **只有 1/12 真正调用了 `kb.search`**（第 11 题）

### 7.4 工具触发率是日常使用的真问题

12 题里仅 1 题主动检索。多数问题模型直接用自身知识回答：

- 第 1、4、5、6 题**答对了关键事实**（三级 / 10.0.0.11 / 钉钉 / 250），但**没查库**
- 第 2、3 题答错，同样没查库

> 也就是说：**知识库建好了，但模型在日常提问时往往不去用它。**
> 这不是崩溃问题，而是**触发策略问题** —— 对「知识库提升」的实际效果影响很大。

### 7.5 持续使用观察

新开会话再问 3 题 + 切换一次插件 + 再问 1 题：

| 动作 | 状态 | 是否检索 |
|---|---|---|
| 「知识库里关于等级保护的定级要求是怎么写的」 | ok | **是（1 次）** |
| 「Zabbix 触发器怎么设置」 | ok | 否 |
| 「VLAN 的 trunk 和 access 有什么区别」 | ok | 否 |
| `kb` disable → enable 后「入侵检测系统包括哪些模块」 | ok | 否 |

**4 次全部 `ok`，无崩溃。** 主动问「知识库里……」时，模型会去检索。

### 7.6 会话末段的真实状态：老进程可用、新进程起不来

跑完约 20 轮对话后：

```
plugin.selftest : ok=false  closed_attempts=6  elapsed_ms=106
spawn_probe     : no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5
job             : active=11  total=109  terminated=0

插件状态：
  provider-ollama  ready
  tool             ready
  storage          ready
```

**关键现象：**

- **已经在运行的三个插件全部 `ready`，对话照常可用**
- 但**任何「新起一个进程」的操作都会失败**（selftest、被停掉的插件、首次懒加载的插件）

> 这解释了为什么日常用起来「大部分时候没事，偶尔某个操作突然报错」：
> 崩的不是正在跑的插件，而是**创建新进程这条通道**。

### 7.7 日常使用结论

| 维度 | 结果 |
|---|---|
| 连续对话稳定性 | ✅ **20 轮左右无崩溃**（重启后） |
| 建库后直接使用 | 🔴 **必失败，须重启内核** |
| 平均响应 | 41.4 秒/轮（qwen3.5:4b，本机 GPU） |
| 上下文占用 | 平均 2,615 tokens，峰值 5,151 |
| 检索触发率 | ⚠️ **1/12**（主动说"知识库"时才会检索） |
| 长会话末段 | ⚠️ **老插件可用、新插件起不来** |

> **日常使用的体验是「能连续聊，但有两个坎」**：
> 一是建库/重负载后必须重启；二是跑久了之后，需要新起进程的操作会失败。
> 对话本身不会中断 —— 这是与「一崩全崩」的极端场景最大的区别。
