# FeatherAgent v1.2.1-rc.5.4 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测包：`FeatherAgent-1.2.1-rc.5.4-windows-x64`
> **使用试卷**：N68 / N69 / N70 / N71 定向核验
> 对照：`Windows真机复测报告-v1.2.1-rc.5.3.md`

---

## 1. 测试环境

| 项目 | 配置 |
|---|---|
| **GPU（独显）** | **NVIDIA GeForce RTX 5060 Laptop GPU · 8151 MiB 显存 · 驱动 621.01** |
| CPU | 13th Gen Intel(R) Core(TM) i7-13650HX · 14 核 / 20 线程 |
| 内存 | 15.7 GB |
| 操作系统 | Windows 11 家庭版 中文版 · build 26200 |
| 推理后端 | Ollama 0.32.9 · GPU 推理 |
| 聊天模型 | `qwen3.5:4b` |

---

## 2. 结论

| # | 项 | rc.5.3 | **rc.5.4** |
|---|---|---|---|
| **N68** | `disable → enable` ×3 | 🔴 3/3 启动失败 | ✅ **3/3 `ready`** |
| **N69** | 插件崩溃后自愈 | 🔴 `tool` 永久 `stopped` | ✅ **崩溃后 `fs.list` / `kb.search` 均恢复** |
| **N70** | 崩溃无日志 | 🟠 无记录 | ✅ **`[plugin] … 意外退出` + `last_exit`** |
| **N71** | 导出元数据缺失 | 🟡 `app_version: null` | ✅ **`app_version: '1.2.1-rc.5.4'` + `normalized: true`** |
| **N72** | *（新，偶发）* | — | 🟡 **一次未能复现的 `provider 崩溃`** |

**四条修复全部确认，插件生命周期这一块基本闭环了。**

---

## 3. N68：`disable → enable` ×3 ✅

```
第1轮 disable=False enable=True state=ready → ✅ files=0 chunks=0 dim=0
第2轮 disable=False enable=True state=ready → ✅
第3轮 disable=False enable=True state=ready → ✅
```

**3/3 全部 `ready` 且命令可用**（rc.5.3 是 3/3 `启动失败: plugin crashed`）。

---

## 4. N69：崩溃后自愈 ✅

### 4.1 外部杀进程 → 状态与日志

```
taskkill /F /IM feather-plugin.exe

plugin.list：
  provider-ollama  state=crashed  last_exit={"at_ms":…,"code":1,"success":false}
  kb               state=crashed  last_exit={"at_ms":…,"code":1,"success":false}
  tool             state=crashed  last_exit={"at_ms":…,"code":1,"success":false}

内核日志：
  [plugin] tool 意外退出: ExitStatus(ExitStatus(1))
  [plugin] kb 意外退出: ExitStatus(ExitStatus(1))
  [plugin] provider-ollama 意外退出: ExitStatus(ExitStatus(1))
```

### 4.2 崩溃后立即调用

| 场景 | 结果 |
|---|---|
| 杀进程 → `fs.list` | ✅ `ok`，`count=1`（自动重启并重试） |
| 等 3 秒再 `fs.list` | ✅ `ok`，`count=1` |
| 再杀 → `fs.list`（第 2 轮） | ✅ `ok`，`count=1` |
| 杀 → `kb.search`（第 1 轮） | ✅ `ok` |
| 再杀 → `kb.search`（第 2 轮） | ✅ `ok` |

**连续两轮崩溃都能自愈**，`tool.*` 与 `kb.search` 两条路径都覆盖。

---

## 5. N70：崩溃日志与 `last_exit` ✅

| 能力 | 实测 |
|---|---|
| 内核日志记录退出 | ✅ `[plugin] <name> 意外退出: ExitStatus(ExitStatus(1))` |
| 退出码 | ✅ `code: 1` |
| 时间戳 | ✅ `at_ms` |
| `plugin.list.live[].last_exit` | ✅ 字段存在，未崩溃时为 `null` |

日志里还能看到重试轨迹：

```
[plugin] provider-ollama 启动失败（第 1 次），100–300ms 后重试
[plugin] provider-ollama 初始化失败: plugin crashed
```

> 这正是 rc.5.3 那份报告缺的东西 —— 现在出问题能直接从日志看出"谁死的、退出码几、重试了几次"。

---

## 6. N71：导出元数据 ✅

```json
app_version = '1.2.1-rc.5.4'
embedding   = {"chunk_chars": 1200, "dim": 0, "index_version": "1",
               "metric": "cosine", "model": "nomic-embed-text",
               "normalized": true, "overlap": 200,
               "provider": "provider-ollama"}
```

- `app_version` **已填真实版本号** ✅
- 字段统一为 `normalized: true`（不再出现 `normalization`）✅

> `dim: 0` 是因为本包索引为空（0 文件），非缺陷。

---

## 7. 🟡 N72：一次未能复现的 `provider 崩溃`

### 7.1 现象

在一台**已经历过「N68 三轮 toggle + export + 一次杀进程」**的内核上，第二次杀进程之后：

```
chat --allow kb.search → status=failed, error="provider 崩溃（plugin crashed）"
后续 fs.list          → status=failed
```

日志显示重试三次全部失败：

```
[plugin] provider-ollama 启动失败（第 2 次），100–300ms 后重试
[plugin] provider-ollama 初始化失败: plugin crashed
[plugin] provider-ollama 初始化失败: plugin crashed
```

状态：`provider-ollama=stopped`、`tool=crashed`、`kb=crashed`、`storage=ready`。**只能重启内核**。

### 7.2 复现尝试（未成功）

随后用**全新内核 + 同样的两轮 kill**，分别测 `fs.list` 与 `kb.search`：

| 组 | 第 1 轮崩溃后 | 第 2 轮崩溃后 |
|---|---|---|
| `fs.list` | ✅ ok, count=1 | ✅ ok, count=1 |
| `kb.search` | ✅ ok | ✅ ok |

**四组全部恢复，未能复现 N72。** 因此只能记为偶发，可能与"脏内核"（多次 toggle + 异常）叠加有关。

### 7.3 建议

若后续再遇到，重点看这三点：
1. `[plugin] provider-ollama 初始化失败` 的 **stderr 尾部**（rc.5.4 已会打印）
2. 重试三次**全部失败**时的 `last_exit.code` 是否一致（本次均为 1）
3. 崩溃前是否有 `storage` 先失败（本次日志里 `storage 初始化失败` 出现过）

---

## 8. 问题清单

| # | 严重度 | 问题 | 建议 |
|---|---|---|---|
| **N72** | 🟡 | 脏内核下第二次崩溃后 `provider-ollama` 重试 3 次全失败，需重启内核（未能复现） | 收 stderr 尾部；考虑重试失败后自动降级或延迟重建 |
| — | ✅ | ~~N68 disable→enable 启动失败~~ | **已修**（3/3 ready） |
| — | ✅ | ~~N69 插件崩溃后无法恢复~~ | **已修**（fs.list / kb.search 各 2 轮崩溃后均恢复） |
| — | ✅ | ~~N70 崩溃无日志~~ | **已修**（日志 + `last_exit`） |
| — | ✅ | ~~N71 导出元数据缺失~~ | **已修** |

---

## 9. 未验证项

| 项 | 说明 |
|---|---|
| `kb-export` / `kb-import` 完整往返 | 本轮只验了导出元数据（索引为空，往返无意义）；rc.5.3 已验证无损 |
| `kb-import` 的负向检查（维度/越界/库容） | 未测 |
| `timeout_secs` 小值行为 | 未测 |
| N42 / N48 / N50 常规回归 | 本轮聚焦插件生命周期 |

---

## 10. 复现命令

```powershell
cd FeatherAgent-1.2.1-rc.5.4-windows-x64
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b

# N68：RPC 连续 disable → enable ×3，每轮查 plugin.list 的 kb.state 应为 ready

# N69/N70：外部杀掉插件进程，再看 plugin.list
taskkill /F /IM feather-plugin.exe
#   期望：state=crashed + last_exit 有值；内核日志出现 “[plugin] … 意外退出”
#   随后直接 chat 调工具 → 应自动重启并成功
```

---

## 11. 演进总览

| 指标 | rc.5.3 | **rc.5.4** |
|---|---|---|
| `disable → enable` ×3 | 🔴 3/3 失败 | **✅ 3/3 ready** |
| 崩溃后 `fs.list` | 🔴 永久 `plugin crashed` | **✅ 2 轮崩溃后均恢复** |
| 崩溃后 `kb.search` | — | **✅ 2 轮崩溃后均恢复** |
| 崩溃可观测性 | 🟠 无日志 | **✅ 日志 + `last_exit`（code/时间）** |
| 导出元数据 | 🟡 `app_version: null` | **✅ 真实版本 + `normalized`** |
| 偶发问题 | — | 🟡 N72（未复现） |

> **这一版把"插件宿主"从"一碰就死"修成了"能扛两轮崩溃"。**
>
> 最有价值的不是修好了哪条，而是 **N70 补上的可观测性**：以前插件死了内核一声不吭，
> 现在有退出码、时间、重试次数。下次再出 N72 这类偶发，就能拿日志说话，不用靠猜。
