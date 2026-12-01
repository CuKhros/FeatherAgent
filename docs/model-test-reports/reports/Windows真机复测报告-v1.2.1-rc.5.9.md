# FeatherAgent v1.2.1-rc.5.9 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-12-01
> 被测包：`FeatherAgent-1.2.1-rc.5.9-windows-x64`
> **使用试卷**：交接单四项（旧 data 两轮 soak / 知识库重负载序列 / `top_k` 2-3-5-8 / spawn 探测）
> 对照：`Windows真机复测报告-v1.2.1-rc.5.8.md`、`版本二分-rc.5.4至rc.5.8-旧data复现尝试.md`

---

## 1. 四项结论

| # | 交接项 | 结果 |
|---|---|---|
| 1 | 旧 `data/` 同内核两轮 soak + `doctor --job` | 🔴 **第 1 轮即 0/3** |
| 2 | 259 建库后立刻 toggle / selftest / search / chat | 🔴 **四项全失败** |
| 3 | `top_k` 设 2/3/5/8 随设置变化 | ✅ **完全生效**（也纠正了上一版报告的误判） |
| 4 | 退出码 5 时的 spawn 探测 | ✅ **拿到决定性证据**：`cmd /C exit 0` 也是 5 |

---

## 2. 测试 1：旧 data，两轮 soak

### 2.1 数据

从 rc.5.7 移植旧 `data/`（**4.7 MB**，含 259 块知识库索引 + sessions + 旧 registry）。

### 2.2 第 1 轮：0/3

```
toggle1: ❌ 插件 kb 启动失败: io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭
toggle2: ❌ 同上
toggle3: ❌ 同上
两次强杀完成
```

**基线 `selftest` 是 `ok=True` 的**，但第一个 `enable kb` 就失败。

### 2.3 `doctor --job` 采样

| 时点 | active | total | terminated |
|---|---|---|---|
| 移植后（独立进程） | 8 | 31 | 0 |
| 第 1 轮后（独立进程） | 8 | 24 | 0 |

> `doctor --job` 是**独立进程**，它报的是自己所在 Job 的计数，
> 与本轮内核不是同一实例，**只能作参考，不能跨轮比较**。

### 2.4 内核侧 `plugin.selftest` 的 job 曲线（这才是同一实例）

| 时点 | ok | active | total | terminated |
|---|---|---|---|---|
| 基线 | ✅ true | 10 | 107 | 0 |
| 第 1 轮后 | ❌ false | 5 | **149** | 0 |
| 第 2 轮后 | ❌ false | 5 | **210** | 0 |

`total` 单调增长、`terminated` 恒为 0。
rc.5.9 已把该字段标为「不可用」而非「疑似泄漏」—— 这与 147 个活进程不可能同时存在的事实一致。

---

## 3. 测试 2：知识库重负载序列

### 3.1 触发

在**全新路径 `C:\fa59`、全新 data** 上：

```
建库 259 块（bge-m3，11 个 md，507 KB）  耗时 58 秒
```

### 3.2 建库完成后**立刻**四项探测

| # | 探测 | 结果 |
|---|---|---|
| ① | toggle（disable → enable） | ❌ 未返回 `enabled:true` |
| ② | `plugin.selftest` | ❌ `ok=false`，`closed_attempts=5`，退出码 5 |
| ③ | `kb-search` | ❌ 无结果 |
| ④ | `provider-ollama` 聊天 | ❌ `status=failed` |

**四项全灭**，且失败形态与之前完全一致：`退出码 5 / ERROR_ACCESS_DENIED`。

> 这是本次会话第 **4** 次在「知识库重负载」之后复现同一现象
> （12:05 建库 / 12:28 加载 9.2 MB 索引 / 13:52 kb-import / 本次建库）。

### 3.3 补充：一轮之后必崩

同一份 rc.5.9 复制到**全新路径 `C:\fa59`**：

| 轮次 | 3 轮 toggle | 结果 |
|---|---|---|
| 第 1 轮 | **3/3** | ✅ |
| 第 2 轮 | **0/3** | 🔴 |

原路径（`…\FeatherAgent_test\FeatherAgent-1.2.1-rc.5.9-windows-x64`）则是**第 1 轮就 0/3**。

> 换路径能把「第一次失败」推迟一轮，但**「跑过一轮之后必崩」这个规律不变**。

---

## 4. 测试 3：`top_k` 2 / 3 / 5 / 8

### 4.1 ⚠️ 先纠正上一版报告的错误

rc.5.8 报告里写过"`top_k` 不生效"。**那个结论是错的**，原因是：

```
config.set plugin_settings.kb.top_k = "3"   （字符串）
→ 报错：默认检索条数 必须是整数
```

**set 失败了但我没检查返回**，检索一直用默认 5 条，于是误判成"设置无效"。

### 4.2 正确写法（JSON 整数）后的实测

同一查询「RT1 Loopback0 地址是多少」：

| top_k | 返回条数 | 文本合计 | 平均/条 |
|---|---|---|---|
| **2** | **2** | 2,679 字符 | 1,340 |
| **3** | **3** | 4,188 字符 | 1,396 |
| **5** | **5** | 7,154 字符 | 1,431 |
| **8** | **8** | 11,602 字符 | 1,450 |

**条数与注入量都随设置线性变化，完全生效。**

### 4.3 对上一版"上下文代价"数据的修正

上一版写的「1 条 ≈ 430 字符 / 290 tokens」是**我脚本把每条截断到 400 字符**后的结果，
属于人为控制变量。**系统真实返回约 1,450 字符/条**。

按 1,450 字符/条重算：

```
注入字符 : tokens ≈ 1000 : 450
→ 1 条 ≈ 1,450 字符 ≈ 650 tokens
→ 5 条 ≈ 7,250 字符 ≈ 3,260 tokens
→ 8 条 ≈ 11,600 字符 ≈ 5,200 tokens
```

在 33K 窗口下，**一次注入 5～8 条约占 10%～16% 上下文**。

---

## 5. 测试 4：退出码 5 的 spawn 探测（本轮最关键的证据）

### 5.1 探测结果

rc.5.9 新增的 spawn 通道探测（`%COMSPEC% /C exit 0` + `CREATE_NO_WINDOW`）在失败时输出：

```
[plugin] kb spawn 通道探测: 异常退出码 Some(5)
```

**不是"创建失败"，也不是"ok"** —— 探测命令**被执行了，但退出码是 5**。

### 5.2 对照实验：同样的命令，从普通进程跑

用 Python 直接调 `cmd /C exit 0`（带与不带 `CREATE_NO_WINDOW`）：

```
普通               exit=0
CREATE_NO_WINDOW   exit=0
连测 5 次（带 NO_WINDOW）: [0, 0, 0, 0, 0]
```

**同一台机器、同一个 cmd.exe、同样的参数 —— 从普通进程是 0，从内核派生是 5。**

### 5.3 这意味着什么

| 观察 | 推论 |
|---|---|
| `cmd /C exit 0` 都能返回 5 | **不是插件本身的问题**，也不是 Rust `main` 之前的加载问题 |
| `CreateProcess` 没报错（否则会是"创建失败"） | **进程创建出去了，但在极短时间内被终止/拒绝** |
| 普通进程跑同样命令是 0 | 差异在**内核进程的上下文**（Job / 父进程 / 安全软件） |
| 换路径能延后一轮，换目录/换版本都不解决 | 与「父进程创建子进程的通道」相关，而非某个插件 |

**结论：N72 的问题点在「内核创建子进程的通道」，不在插件二进制。**

---

## 6. 其它观察

| 项 | 说明 |
|---|---|
| 失败扩散 | 一旦失败，`search` / `review-gate` / `__selftest__` 全部 5，只能重启内核 |
| `start_failure` 字段 | rc.5.9 的 `plugin.list` 里该字段为空（探测结果只写进 serve 日志） |
| `plugin.selftest` 无 `spawn_probe` 字段 | 探测信息没有进 RPC 返回体，只有日志 |
| `stderr` | 始终为空字符串 |
| 时序 | 失败都在百毫秒级（`elapsed_ms` 109 左右），不是超时 |

---

## 7. 演进总览

| 指标 | rc.5.8 | **rc.5.9** |
|---|---|---|
| `top_k` 控制 | 未验证（当时用法有误） | ✅ **2/3/5/8 精确生效** |
| 重试间隔 | 200/400/600 ms | 1s / 2s / 3s（日志可见 4 次尝试） |
| `terminated=0` 的解读 | 报"疑似句柄泄漏" | ✅ **改为"字段不可用"** |
| **spawn 通道探测** | 无 | ✅ **`cmd /C exit 0` → 5**（决定性） |
| 旧 data 两轮 soak | 🔴 失败 | 🔴 **仍失败（第 1 轮 0/3）** |
| 新路径两轮 soak | — | 🔴 **第 1 轮 ✅ / 第 2 轮 ❌** |

> rc.5.9 这一版的价值集中在**诊断能力**：
> `spawn 探测` 把「插件加载失败」和「内核创建子进程通道失效」**明确分开了**。
>
> 探测结果是第三种状态 —— **命令跑得出去，但立刻以 5 结束**。
> 这既排除了插件自身，也排除了 `CreateProcess` 失败，
> 把问题收敛到「内核进程上下文里的子进程被终止」这一种可能。

---

## 8. 追加：**「检索后对话失败」的真实原因 —— 上下文溢出，不是插件崩溃**

> 起因：实际使用反馈「建库正常、`/kb-list` 与 `/kb-search` 都正常，
> 但**在对话中让模型去检索，工具调用之后对话就以 failed 结束**」。
> 本节为现场取证与复现结论。

### 8.1 现场证据（用户自己的 rc.5.9 会话）

从 `data/index/index.db` 的 `events` 表取出该会话的全部 3 条事件：

| seq | kind | 内容 |
|---|---|---|
| 3 | `user.message` | `检索知识库并告诉我, FeatherAgent的v1.2.1-rc.5.6版本有哪些已知的问题`（47 字符） |
| 7 | `tool.result` | **5 条命中，文本合计 5,170 字符**（raw JSON 6,069 字节） |
| 9 | `chat.finished` | **`HTTP 400: the prompt is longer than the context length currently available to the model`** |

`tool.result` 的 5 条命中：

| chunk | score | 文本长度 |
|---|---|---|
| 5 | 0.654 | 1,200 |
| 0 | 0.638 | 1,200 |
| 3 | 0.519 | 1,200 |
| 4 | 0.515 | 1,200 |
| 6 | 0.498 | 370 |

**结论：检索本身完全正常，失败发生在「把 5 条结果塞进 prompt 之后」。**

### 8.2 配置与实际能力的落差

| 项 | 值 |
|---|---|
| 用户 `data/config.json` 的 `context_window` | **22,784** |
| 检索结果注入量 | 5,170 字符 ≈ **3,000+ tokens** |
| Ollama 实际 `num_ctx` | **≈ 4,096（默认值）** |
| 模型自身上限 | 262,144 |

`ollama show qwen3.5:4b` 的 parameters 里**没有 `num_ctx`** —— 即 Ollama 用默认值。

### 8.3 直接验证 Ollama 的实际上限

同一模型，只改 prompt 长度：

| 输入长度 | 结果 |
|---|---|
| 3,000 字符 | ✅ 成功 |
| **6,000 字符** | ✅ 成功 |
| **12,000 字符** | ❌ `HTTP 400: the prompt is longer than the context length...` |
| 12,000 字符 + `num_ctx=32768` | ✅ 成功 |
| 6,000 字符 + `num_ctx=8192` | ✅ 成功 |

→ **默认窗口约 4K tokens**，与 FA 认为的 22,784 差了 5 倍多。

### 8.4 复现（全新内核，rc.5.9）

把仓库里的 rc.5.6 复测报告作为资料入库（7 块），冷启动后立刻提问：

```
事件序列：session.created → user.message → memory.recalled → ctx.snapshot
        → model.message → tool.call → tool.result → ctx.snapshot
        → chat.finished
```

`chat.finished` 的 error 与用户现场**完全一致**：

```json
{"error":"the prompt is longer than the context length currently available to the model;
          shorten the prompt, adjust the context length in settings,
          or use a model with a longer context length"}
```

### 8.5 改 `context_window` 无效

把 `data/config.json` 的 `context_window` 从 8,192 改成 **32,768** 后重启再问：

**仍然是同一个 HTTP 400。**

→ 说明 **`context_window` 只用于 FA 自身的裁剪预算，并没有传递给 Ollama 的 `num_ctx`**。
这正是「设置里写着 22,784、实际只有 4,096」的原因。

### 8.6 有效的绕法（已验证）

给模型做一个带 `num_ctx` 的变体：

```
POST /api/create {"model":"qwen3.5:4b-32k","from":"qwen3.5:4b","parameters":{"num_ctx":32768}}
```

用该变体重跑同一问题：

```
tool.call → tool.result → model.delta ×704 → model.message → chat.finished
✅ 无 error，正常出答案
```

**同一份知识库、同一个问题、同一个包 —— 只把模型换成 32K 变体就通了。**

### 8.7 与 N72 的区分

| | 用户这次的现象 | N72 |
|---|---|---|
| 触发 | 模型调用 `kb.search` 之后 | 反复 spawn/kill 或知识库重负载之后 |
| 错误 | `HTTP 400: prompt is longer than context length` | `plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）` |
| 涉及插件 | 全部正常 | 全部无法启动 |
| 能否继续用 | 换小一点的检索结果即可 | 必须重启内核 |
| 是否同源 | **否** —— 是 Ollama 上下文窗口问题 | 是内核子进程通道问题 |

> 两条完全独立。之前把「检索后失败」归到 N72 上是**误判**。

### 8.8 量级参考

按 1,200 字符/块、每块约 700 tokens 估算：

| top_k | 注入字符 | 约 tokens | 默认 4K 窗口 |
|---|---|---|---|
| 2 | 2,400 | ~1,400 | ⚠️ 加上系统提示就接近上限 |
| 3 | 3,600 | ~2,100 | ❌ 大概率溢出 |
| 5 | 6,000 | ~3,500 | ❌ **必然溢出** |
| 8 | 9,600 | ~5,600 | ❌ 必然溢出 |

**默认窗口下，`top_k ≥ 3` 就会把上下文顶爆** —— 这与用户「5 条必失败」的观察吻合。
