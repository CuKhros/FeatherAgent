# 本地模型工具能力复测报告（ov1.2.1-IV · 新增模型）

> 测试机：Windows x64 · Ollama 0.32.9（GPU 推理，RTX 5060 Laptop 8 GB）
> 复测时间：2026-11-30
> 被测版本：**`ov1.2.1-IV`**（= rc.4.11，md5 `8d6a3b55…`）
> 试卷：`tool-small`（6 题 / 18 分）
> 说明：本轮只测**新拉取的 3 个非向量模型**；其余 8 个沿用同包基线（二进制一致，无需重跑）

---

## 1. 新增 3 个模型

| 模型 | 体量 | 参数 | 家族 | 结果 |
|---|---|---|---|---|
| `gemma4:e2b` | 4.59 GB | 4.6B | gemma4 | **14/18**（103s） |
| `translategemma:4b` | 3.30 GB | 4.3B | gemma3 | 0/18（26s） |
| `eriktonon/deepseek-v4.1-flash-1017:9b` | 5.63 GB | 9.0B | qwen35 | 0/18（3s） |

---

## 2. 全量表（ov1.2.1-IV，11 个非向量模型）

| 模型 | 得分 | 用时 | T1 写 | T2 读 | T3 列 | T4 覆盖 | T5 错误 | T6 多步 |
|---|---|---|---|---|---|---|---|---|
| **`qwen3.5:4b`** | **18/18** | 108s | 3 | 3 | 3 | 3 | 3 | 3 |
| `qwen2.5-coder:7b` | 17/18 | **54s** | 3 | 3 | 3 | 3 | 2 | 3 |
| `qwen3-vl:4b` | 17/18 | 234s | 3 | 3 | 3 | 3 | 2 | 3 |
| `qwen3.5:9b-q4_K_M` | 17/18 | 129s | 3 | 3 | 3 | 3 | 3 | 2 |
| **`gemma4:e2b`** | **14/18** | 103s | 3 | **1** | **1** | 3 | 3 | 3 |
| `qwen2.5:7b` | 11/18 | 65s | 3 | 3 | 3 | 0 | 0 | 2 |
| `deepseek-r1:7b` | 0/18 | 34s | 0 | 0 | 0 | 0 | 0 | 0 |
| `deepseek-r1:1.5b` | 0/18 | 17s | 0 | 0 | 0 | 0 | 0 | 0 |
| **`eriktonon/deepseek-v4.1-flash-1017:9b`** | **0/18** | 3s | 0 | 0 | 0 | 0 | 0 | 0 |
| **`translategemma:4b`** | **0/18** | 26s | 0 | 0 | 0 | 0 | 0 | 0 |
| `qwen3:4b` | 0/18 | 276s | 0 | 0 | 0 | 0 | 0 | 0 |

---

## 3. `gemma4:e2b`：14/18 —— 会用工具，但答案组织偏弱

### 3.1 逐题

| 题 | 得分 | 实际调用 | 说明 |
|---|---|---|---|
| T1 写入 | 3/3 | `tool.fs.write` ×6 | 反复写，最终对 |
| **T2 读取** | **1/3** | `tool.fs.read` | **工具选对了，但内容没答对** |
| **T3 列目录** | **1/3** | `tool.fs.list` | **工具选对了，答案不对** |
| T4 覆盖写 | 3/3 | `tool.fs.write` ×6 | ✅ |
| T5 错误处理 | 3/3 | `tool.fs.read` | ✅ |
| T6 多步组合 | 3/3 | `read` → `write` → `read`×4 | ✅ |

### 3.2 结论

`gemma4:e2b` 的**工具选择能力是好的**（6 题全部选中了正确工具，包括 `tool.fs.list`），
**失分点在"把工具返回正确转述成答案"**（T2/T3 各丢 2 分）。

> 另外它调用偏"多动"：T1/T4 各写了 6 次（其他模型一般 1~3 次），但没有影响结果。

---

## 4. `eriktonon/deepseek-v4.1-flash-1017:9b`：模型侧不支持 tools

### 4.1 现象

每题 **0.5 秒**即失败（总耗时 3 秒），`calls=[]`。

### 4.2 根因（已定位）

```
chat.finished → error: HTTP 500:
{"error":"Failed to parse tools: Unsupported tool type:
 {\"type\":\"\",\"function\":{\"name\":\"\",\"parameters\":{\"type\":\"\",...
```

**Ollama 在解析该模型的 tools 请求时直接 500** —— 是模型侧不支持工具调用，**不是 FA 的问题**。

### 4.3 对照

同一模型不走 tools 的普通对话是正常的：

```json
{"message":{"role":"assistant","content":"The air was thick with the scent of ozone..."}}
```

> 顺带一提：这个模型对 `hi` 回了一段小说式描写，偏向角色扮演/创作类微调，
> **本来也不适合当工具型 agent**。

---

## 5. `translategemma:4b`：0/18

纯翻译模型（gemma3 基座），每题 0.5~0.7 秒、`calls=[]`，**完全不发起工具调用**。

> 符合预期 —— 它不是通用指令模型，工具场景不应考虑。

---

## 6. 结论与选型

### 6.1 当前最优

| 场景 | 推荐 |
|---|---|
| **默认 exec** | **`qwen3.5:4b`** —— 18/18、108s、3.32 GB |
| 追求速度 | `qwen2.5-coder:7b` —— 17/18、**54s（全场最快）** |
| 想要更大参数 | `qwen3.5:9b` —— 17/18，仅 T6 缺 1 分 |
| 尝鲜 / 多语言 | `gemma4:e2b` —— 14/18，工具选择全对但转述偏弱 |

### 6.2 不建议用于工具场景

| 模型 | 原因 |
|---|---|
| `deepseek-r1:7b` / `1.5b` | 不支持 tools |
| `eriktonon/deepseek-v4.1-flash-1017:9b` | **Ollama 解析 tools 直接 500** |
| `translategemma:4b` | 纯翻译模型，不发起工具调用 |
| `qwen3:4b` | 格式不兼容、空转（276s 全 0） |

### 6.3 一条观察

**"工具选择对"和"答案对"是两件事。**
`gemma4:e2b` 六题工具全选对，但 T2/T3 答错；而 `qwen2.5:7b` 在 T4/T5 干脆不调工具。
评测里把这两项分开计分（工具 1 分 + 答案 2 分）是合理的，能看出差别。

---

## 7. 复现

```powershell
cd exam_papers
python common.py                                  # 应显示 包目录=ov1.2.1-IV
python tool_run2.py "gemma4:e2b"
python tool_run2.py "translategemma:4b"
python tool_run2.py "eriktonon/deepseek-v4.1-flash-1017:9b"
```

> 本轮顺手修了 `tool_run2.py` 的文件名生成：模型名里的 `/` 之前没被替换，
> 导致 `eriktonon/...` 这类带命名空间的模型保存失败。现在 `:` 和 `/` 都会转成 `_`。

---

## 8. 结果文件

`exam_papers/tool_results/ov1.2.1-IV/`（11 个模型）
- 新增：`tool-small__gemma4_e2b.json`、`tool-small__translategemma_4b.json`、
  `tool-small__eriktonon_deepseek-v4.1-flash-1017_9b.json`
- 历史：`tool_results/v4.9/`（rc.4.9 的 8 个模型基线）
