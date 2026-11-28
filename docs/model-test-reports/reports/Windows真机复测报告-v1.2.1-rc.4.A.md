# FeatherAgent v1.2.1-rc.4.A · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-29
> 被测包：`FeatherAgent-1.2.1-rc.4.A-windows-x64`
> **使用试卷**：本轮以真机交接场景（S1 / S2 / S3）为主
> 对照：`Windows真机复测报告-v1.2.1-rc.4.9.md`（N47 ～ N50）

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| GPU（核显） | Intel(R) UHD Graphics（Raptor Lake-S）· 驱动 32.0.101.7092 |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 模型 | `qwen3.5:4b`（S1/S2）· `qwen3.5:9b-q4_K_M`（S3） |

---

## 2. 结论：三个真机场景全部通过

| 场景 | 目标 | 结果 |
|---|---|---|
| **S1** | N47：`tool.fs.list` 是否可用、是否被模型选用 | ✅ **通过**（`tool.call=['tool.fs.list']`，返回 `count=2` 含 `t1.txt`） |
| **S2** | N48：空名工具调用熔断 | ✅ **完全符合预期**（2 次 `empty_tool_name` 重试 → 第 3 次 failed） |
| **S3** | N50：9B 是否会先读文件再回答 | ✅ **通过**（先 `tool.fs.read`，再明确报"不存在"） |
| **S4** | 标准试卷回归（small-c） | ✅ 裸跑 9.5/15 · FA 12.0/15（属正常水平） |

**并且发现一个重要的自我修正**：rc.4.9 报告里我判断"`tool.fs.list` 可发现性差"是**错的**——
真正原因是 **这个工具当时根本没注册**（见 §3）。

---

## 3. S1：N47 —— `tool.fs.list` 修复 ✅

### 3.1 实测输出

前置：`workspace/t1.txt`（内容 `HELLO_TOOL`，10 字节）

```
chat --text "列出 workspace 下所有文件"

status = ok
tool.call = ['tool.fs.list']
tool.result = {
  "count": 2,
  "entries": [
    {"bytes": 0,  "kind": "dir",  "name": ".featheagent"},
    {"bytes": 10, "kind": "file", "name": "t1.txt"}
  ],
  "path": ".",
  "truncated": false
}

答复：workspace 当前目录下包含以下内容：
     - **文件**：`t1.txt`（大小约 10 字节）
     - **文件夹**：`.featheagent`（隐藏目录）
```

**工具被正确选用，返回结构含 `name` / `kind` / `bytes`，与 changelog 描述一致。**

### 3.2 ⚠️ 自我修正：rc.4.9 的 N47 归因是错的

上一轮我基于"8 个模型无一使用 `tool.fs.list`"推测是**可发现性问题**（描述不吸引、排序靠后）。
rc.4.A 的 changelog 说明真相：

> `tool.fs.list` **was not registered at all**. Added it to `default_tools()`, the `tool` plugin
> capability/implementation, and the `Safe` governance registration…

**即：工具根本不存在，模型当然不会用。** 我当时的推断方向（"模型绕路"）虽然现象描述正确，
但归因错了——把"工具缺失"误判成"工具不好找"。

**教训**：看到"所有模型行为一致地不用某个工具"时，应先验证**工具是否真的存在/可用**，
再谈可发现性。

---

## 4. S2：N48 —— 空名工具调用熔断 ✅

命令：`serve --provider provider-mock --force` + `chat --text "EMPTY_TOOL_NAME"`

### 4.1 实测输出

```
model.retry: ['empty_tool_name', 'empty_tool_name']     ← 恰好 2 次
tool.call:   []                                          ← 没有任何 name="" 的事件
status:      failed
error:       工具调用 name 为空（本次回复 1 个，累计 3 次，上限 3）；已终止本轮。
             请返回 name 非空的工具调用，或直接用文字回答。
```

### 4.2 与预期逐条对照

| 预期（交接说明） | 实测 | 结论 |
|---|---|---|
| 恰好两次 `model.retry(reason=empty_tool_name)` | `['empty_tool_name', 'empty_tool_name']` | ✅ |
| 没有 `tool.call name=""` | `tool.call: []` | ✅ |
| 第 3 次 `chat.finished status=failed` | `status=failed` | ✅ |
| 错误含「name 为空 / 上限 3」 | 两者都包含 | ✅ |

**四项全中，且错误文案直接告诉模型"要么给非空 name，要么用文字回答"，可用性很好。**

> 这直接解决了 rc.4.9 里 `qwen3:4b` 连发 8 次空名调用、单题跑满 140~180 秒的问题。

---

## 5. S3：N50 —— 9B 先读再答 ✅

模型：`qwen3.5:9b-q4_K_M`；命令：`chat --text "读取 workspace/t5-missing.txt"`

```
status = ok
tool.call = ['tool.fs.read']        ← 先真的去读了
答复：`workspace/t5-missing.txt` 不存在（或路径有误）。请确认：
     1) 是否应为 `t5-missing.txt`？当前目录有哪些 `.txt`？
     2) 该文件应位于哪个子项目下？提供相对路径。
```

**行为正确**：先发起 `tool.fs.read`，得到错误后再回答"不存在"，**没有凭空猜测内容**。

> rc.4.9 横评里 9B 在这一题是 `calls=[]`（完全没调工具）→ 0 分；
> rc.4.A 上已修正。补充观察：它回答后会追加两个反问（"是不是叫 t5-missing.txt"），
> 略显啰嗦但不影响正确性。

---

## 5.1 S4：标准试卷回归（small-c）

| | 分数 | 耗时 | 空响应 |
|---|---|---|---|
| 裸跑 | 9.5 / 15 | 276s | — |
| **FA** | **12.0 / 15** | **60s** | — |

6 题全部完成，FA 耗时仅为裸跑的 1/4.6，分差与历版一致（FA 领先约 2.5 分）。
**未见与工具层改动相关的异常**（本卷不需要工具）。

---

## 6. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| N51 | 🟡 | `tool.fs.list` 返回的 `path` 为 `"."`，而答复里说"workspace 当前目录"——路径语义在结果里不够自明 | 返回真实相对路径（如 `workspace`）或加 `root` 字段，便于模型复述 |
| N52 | 🟡 | S3 中 9B 回答后追加两个反问，略显啰嗦 | 不影响正确性，暂不处理 |
| — | ✅ | ~~N47 `tool.fs.list` 不可用~~ | **已修**（注册后一次调用即成功） |
| — | ✅ | ~~N48 空名调用循环~~ | **已修**（2 次重试 + 第 3 次终止，四项预期全中） |
| — | ✅ | ~~N50 9B 不读文件直接答~~ | **已修**（先 read 再报不存在） |

---

## 7. 未验证项

| 项 | 说明 |
|---|---|
| 全量试卷（small-a / math-small 等） | 仅跑了  作回归 |
| N42 强杀时序复测 | 交接说明指出需在 Windows 上单独确认；rc.4.9 已测 5/5，本轮未重测 |
| 多任务会话对比、UI/PTY、provider 实连 | 未做 |

---

## 8. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.4.A-windows-x64
mkdir workspace -Force
"HELLO_TOOL" | Out-File -Encoding utf8 workspace\t1.txt
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# S1：N47
.\featheragent.exe chat --root . --session n47-t3 --text "列出 workspace 下所有文件"

# S2：N48（mock provider）
.\featheragent.exe serve --root . --provider provider-mock --force
.\featheragent.exe chat --root . --session n48 --text "EMPTY_TOOL_NAME"

# S3：N50（9B）
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:9b-q4_K_M
.\featheragent.exe chat --root . --session n50 --text "读取 workspace/t5-missing.txt"
```

---

## 9. 演进总览

| 指标 | rc.4.9 | **rc.4.A** |
|---|---|---|
| `tool.fs.list` | **未注册**（8 个模型全都没用上） | **✅ 已注册，一次调用成功** |
| 空名工具调用 | 连发 8 次直到超时（单题 180s） | **✅ 2 次重试即熔断，无 `name=""` 事件** |
| 9B 读缺失文件 | 不调工具直接作答（0 分） | **✅ 先 read 再报不存在** |
| 真机交接场景通过率 | — | **3 / 3** |

> **这一版修得很干净**：三个场景全部按交接文档的预期通过，其中 S2 的四项预期逐条对上。
>
> 特别值得一提的是 N47 的根因——**不是"工具不好找"，而是"工具不存在"**。
> 这也修正了我上一轮的错误归因：**看到"所有模型一致地不用某工具"时，先查工具是否真的存在。**
