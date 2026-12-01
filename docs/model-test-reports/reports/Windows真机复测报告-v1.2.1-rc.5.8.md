# FeatherAgent v1.2.1-rc.5.8 · Windows 真机复测报告

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-12-01
> 被测包：`FeatherAgent-1.2.1-rc.5.8-windows-x64`
> **使用试卷**：旧 `data/` 是否能在同一内核连续两轮 soak 通过
> 对照：`Windows真机复测报告-v1.2.1-rc.5.7.md`

---

## 1. 结论

| 项 | 结果 |
|---|---|
| **旧 `data/` + 两轮 soak** | 🔴 **第 1 轮即失败（0/3 toggle），随后全盘崩溃** |
| **N72** | 🔴 **仍开放**（按交接判据未通过） |
| 陈旧注册表路径修复 | ✅ **生效**（12/12 条被修复） |
| 新 `data/` + 两轮 soak | ✅ **两轮全过**（3/3 + 3/3，最终 selftest ok=True） |
| 新增诊断 | ✅ `[plugin] Windows Job …（终止计数为 0，可能存在句柄泄漏）` |

> **rc.5.8 修的那一环确实修好了（路径），但旧数据仍能触发同样的 `退出码 5`。**
> 干净数据下这个包完全正常 —— 两轮 soak 一次通过。

---

## 2. 测试构造：把故障状态搬进来

旧 `data/` 来自 rc.5.7（158 KB，含 `archive / config.json / index / plugins / sessions`），
移植到 rc.5.8 目录下。

### 2.1 移植后的注册表状态

```
插件条目数: 12
指向 rc.5.7 的条目（对 5.8 而言是陈旧路径）: 12/12
```

**12/12 全是陈旧路径** —— 正好命中 rc.5.8 的修复目标。

---

## 3. 路径修复：✅ 生效

### 3.1 启动日志

```
[init] 修复内置插件 kb 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-llamacpp 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-lmstudio 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-mock 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-ninfer 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-ollama 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-openai 的旧注册表路径（enabled=true）
[init] 修复内置插件 provider-vllm 的旧注册表路径（enabled=true）
[init] 修复内置插件 review-gate 的旧注册表路径（enabled=true）
[init] 修复内置插件 search 的旧注册表路径（enabled=true）
[init] 修复内置插件 storage 的旧注册表路径（enabled=true）
[init] 修复内置插件 tool 的旧注册表路径（enabled=true）
serve: 内核初始化完成（486 ms）
```

### 3.2 修复后校验

```
仍指向 5.7: 0   已指向 5.8: 12   共 12
```

**修复完整、`enabled` 标志保留** —— 这一环没有问题。

---

## 4. 🆕 新增的可观测性

启动时就会打印：

```
[plugin] Windows Job 活动进程 8/无上限，累计 45，已终止 0（终止计数为 0，可能存在句柄泄漏）
```

- 把 Job 的 `活动 / 累计 / 已终止` 三个数直接打出来
- 并明确指出"终止计数为 0"这一异常

> 这条对定位很有价值：**本次三次采样中 `已终止` 始终为 0**，而 `累计` 从 45 一路涨到 147。

---

## 5. 旧 data：两轮 soak 失败

### 5.1 基线（关键细节）

| 时点 | selftest |
|---|---|
| 基线第 1 次 | ✅ ok=True，total=107 |
| 基线第 2 次 | ✅ ok=True，total=113 |

**基线是好的** —— 探针插件能正常起。

### 5.2 第 1 轮：0/3

```
toggle 1: ❌ 插件 kb 启动失败: io: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭
toggle 2: ❌ 同上
toggle 3: ❌ 同上
toggle 成功: 0/3
export: ❌ 没有启用的插件声明命令 /kb-export
```

**第一次 `enable kb` 就失败**（探针能起、真实插件起不来）。
失败之后立刻扩散，连 `search` / `review-gate` / 探针全部 `退出码 5`：

```
selftest      : ❌ plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）
search        : ❌ 启动失败: io: plugin crashed（退出码 5 …）
review-gate   : ❌ 启动失败: io: plugin crashed（退出码 5 …）
kb            : ❌ 启动失败: io: plugin crashed（退出码 5 …）
```

### 5.3 日志

```
[plugin] kb 启动失败（第 1 次）: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭；200ms 后重试
[plugin] kb 意外退出: ExitStatus(ExitStatus(5))
[plugin] kb 初始化失败: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭
[plugin] kb 启动失败（第 2 次）… 400ms 后重试
[plugin] kb 启动失败（第 3 次）… 600ms 后重试
[plugin] kb 启动放弃（4 次）: plugin crashed（退出码 5 / ERROR_ACCESS_DENIED）；Child 句柄已关闭
```

重试 4 次全部失败，退出码恒为 5，`stderr` 空。

---

## 6. 新 data：两轮 soak ✅ 通过

同一台机器、同一个包、只把 `data/` 换成 rc.5.8 自带的干净目录：

```
=== round1 ===
  toggle 成功: 3/3
  export: ✅
  taskkill #1 完成
  taskkill #2 完成

=== round2 ===
  toggle 成功: 3/3
  export: ✅
  taskkill #1 完成
  taskkill #2 完成

[最终] ok=True closed=0 active=10 total=136 term=0 err=None
```

**连续两轮全过，selftest 最终 ok=True。**

---

## 7. 两种数据状态的对照

| 数据 | 第 1 轮 | 第 2 轮 | 最终 |
|---|---|---|---|
| **旧 data（rc.5.7 移植）** | 🔴 0/3 | — | 全盘 `退出码 5` |
| **新 data（rc.5.8 自带）** | ✅ 3/3 | ✅ 3/3 | ok=True |

**同一个二进制、同一台机器，差别只在 `data/`。**

---

## 8. 本次未收敛的部分

旧 `data/` 里究竟是哪一部分导致失败，**本轮没有定位到单文件**：

| 只保留 | 结果 |
|---|---|
| 完整旧 data | 🔴 基线 ok，但第 1 个 enable 即失败 |
| 旧 `plugins/registry.json`（放在空 data 里） | ✅ ok=True（但该次内核自动补齐了内置插件，样本不纯） |
| 旧 `config.json` | 内容正常（`workspace_root` 为空） |

此外观察到一条与数据无关的现象：**失败一旦发生，同一内核后续所有 spawn 都失败**，
即使换插件、换探针也无法恢复 —— 只能重启内核。

---

## 9. 结论汇总

| 指标 | rc.5.7 | **rc.5.8** |
|---|---|---|
| 陈旧注册表路径 | 不处理 | ✅ **12/12 自动修复** |
| Job 诊断 | 无 | ✅ **启动即打印活动/累计/终止** |
| 旧 data 两轮 soak | 🔴 失败 | 🔴 **仍失败（第 1 轮 0/3）** |
| 新 data 两轮 soak | ✅ 通过 | ✅ **通过（3/3 + 3/3）** |
| **N72** | 开放 | **仍开放** |

> rc.5.8 的两项改动都按设计工作了：**路径会修、Job 会报**。
> 但旧数据仍能把内核拖进 `退出码 5` 的不可恢复状态 —— 说明触发源不只是"注册表路径陈旧"。
