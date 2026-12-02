//! 上下文引擎（设计文档 §5）：预算器、四层压缩、容错解析、技能规范、多模态预算。
//!
//! 四层压缩：
//! - **L1 滑窗**：从最新往回装，装不下即停；
//! - **L2 摘要卡**：被裁掉的旧轮次压成卡片，附原文引用（可 pin）；
//! - **L3 task_state**：当前目标、未完成工具调用、最近失败放进 runtime 消息；
//! - **L4 向量记忆召回**：由 storage 插件提供，按预算追加。
//!
//! KV Cache 友好：稳定前缀（system + 工具定义）永远置头；task_state、技能、
//! 召回与摘要卡等动态内容放进 runtime user 消息，避免每轮改写 system 块。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub mod parse;

use crate::proto::types::{Event, EventKind};

/// 单轮图像 token 上限（§5.5）。
pub const IMAGE_TOKENS_PER_ROUND: usize = 1500;
/// 单技能注入预算与总量预算（§5.6）。
pub const SKILL_TOKENS_EACH: usize = 400;
pub const SKILL_TOKENS_TOTAL: usize = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Chat,
    Stream,
    Fim,
    Embed,
    Rerank,
    Tools,
    Json,
    Vision,
}

impl Capability {
    pub fn parse(s: &str) -> Option<Capability> {
        Some(match s {
            "chat" => Capability::Chat,
            "stream" => Capability::Stream,
            "fim" => Capability::Fim,
            "embed" => Capability::Embed,
            "rerank" => Capability::Rerank,
            "tools" => Capability::Tools,
            "json" => Capability::Json,
            "vision" => Capability::Vision,
            _ => return None,
        })
    }
}

/// 模型画像：上下文窗口、输出预留、能力位。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProfile {
    pub name: String,
    pub context_window: usize,
    pub max_output: usize,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

impl Default for ModelProfile {
    fn default() -> Self {
        Self {
            name: "qwen2.5:7b".into(),
            context_window: 16_384,
            max_output: 1024,
            capabilities: vec!["chat".into(), "stream".into()],
        }
    }
}

impl ModelProfile {
    pub fn supports(&self, c: Capability) -> bool {
        self.capabilities
            .iter()
            .any(|x| Capability::parse(x) == Some(c))
    }
}

#[derive(Debug, Clone)]
pub struct CtxConfig {
    pub reserve_output: usize,
    pub max_tools: usize,
    pub summary_card_chars: usize,
    pub recall_items: usize,
    /// 工作区/项目记忆说明，追加到稳定 system 前缀。
    pub workspace_note: Option<String>,
    /// kb 插件设置里的“优先检索知识库”。动态开关，配置保存后立即生效。
    pub prefer_kb_search: Arc<AtomicBool>,
}

impl Default for CtxConfig {
    fn default() -> Self {
        Self {
            reserve_output: 1024,
            max_tools: 12,
            summary_card_chars: 240,
            recall_items: 5,
            workspace_note: None,
            prefer_kb_search: Arc::new(AtomicBool::new(true)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub refs: Vec<u64>,
}

impl Message {
    pub fn new(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            pinned: false,
            refs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Layers {
    pub l1_window_messages: usize,
    pub l2_summary_cards: usize,
    pub l3_task_state_tokens: usize,
    pub l4_recalled_items: usize,
    pub media_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CtxStats {
    pub total_tokens: usize,
    pub window_tokens: usize,
    pub system_tokens: usize,
    pub task_state_tokens: usize,
    pub tools_tokens: usize,
    pub skills_tokens: usize,
    pub history_tokens: usize,
    pub summary_tokens: usize,
    pub recall_tokens: usize,
    pub layers: Layers,
    pub dropped_events: usize,
}

#[derive(Debug, Clone)]
pub struct Assembled {
    pub messages: Vec<Message>,
    pub stats: CtxStats,
    pub summary_cards: Vec<Value>,
    pub task_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallItem {
    pub id: String,
    pub text: String,
    pub score: f32,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug)]
pub enum CtxError {
    TooManyTools(usize),
    OverBudget { need: usize, limit: usize },
}

impl std::fmt::Display for CtxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CtxError::TooManyTools(n) => write!(f, "工具集超过 12 个（{n}）"),
            CtxError::OverBudget { need, limit } => {
                write!(f, "上下文超预算：需要 {need} > {limit}")
            }
        }
    }
}

/// 粗略 token 估算：CJK 字符按 1，ASCII 按 1/4。
pub fn estimate_tokens(s: &str) -> usize {
    let mut cjk = 0usize;
    let mut ascii = 0usize;
    for c in s.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            cjk += 1;
        }
    }
    cjk + ascii / 4 + 1
}

pub struct ContextEngine {
    pub cfg: CtxConfig,
}

impl Default for ContextEngine {
    fn default() -> Self {
        Self::new(CtxConfig::default())
    }
}

impl ContextEngine {
    pub fn new(cfg: CtxConfig) -> Self {
        Self { cfg }
    }

    /// 组装一次请求的上下文。
    pub fn assemble(
        &self,
        events: &[Event],
        profile: &ModelProfile,
        tools: &[Value],
        skills: &[Skill],
        recalls: &[RecallItem],
    ) -> Result<Assembled, CtxError> {
        if tools.len() > self.cfg.max_tools {
            return Err(CtxError::TooManyTools(tools.len()));
        }
        let limit = profile.context_window.saturating_sub(
            profile
                .max_output
                .max(self.cfg.reserve_output)
                .min(profile.context_window / 2),
        );

        // ---- 稳定前缀 ----
        let kb_rule = if self.cfg.prefer_kb_search.load(Ordering::Relaxed) {
            "工具列表含 `kb.search` 时，凡涉及项目资料、内部文档、设备、配置、流程、报告，或用户提到“知识库”的问题，必须先调用 `kb.search` 检索；命中结果不足以回答时才使用模型自身知识，并说明未命中，不能凭记忆直接作答。"
        } else {
            "工具列表含 `kb.search` 时，可按需检索本地资料；不要声称已检索而未调用，也不要把未检索的内容说成来自知识库。"
        };
        // 通用工具（tool.fs.* / tool.shell）只在 tool 插件启用时进入工具段。
        // 关闭 tool 插件时，提示词里也不再保留文件工具、目录工具与“工具优先”等
        // 通用工具规则；kb.search 的检索规则不受影响。
        let generic_tools = tools.iter().any(|t| {
            t.get("name")
                .and_then(Value::as_str)
                .map(|n| n.starts_with("tool."))
                .unwrap_or(false)
        });
        let general_rules = "用户要求列举、比较、穷举、区别或说明全部要点时，必须覆盖全部要点；先确认用户要求的数量与对比轴，第一层条目直接对齐这些轴。问“区别/对比/差异”时，先列出机制/连接、可靠性/一致性、性能与开销、典型场景，再按用户要求的条数逐轴展开；每个维度至少一行、双方各写关键取值。未指定维度时优先覆盖上述四类，不要用同一维度的近义表述凑数；这类题不受默认简洁限制，不能只写一个维度或写到一半。数学、证明、推导类任务必须写出可复核过程：从已知/假设到每一步变换再到结论，不能只写标题或最终答案就停。";
        // 工具调用相关的过程约束只在通用工具存在时注入，避免关闭 tool 插件后
        // 提示词仍出现“调用工具/等待工具结果”等泛化指令。
        let tool_guard = if generic_tools {
            "已有推导且有把握时，直接给出并守住结论；需要验证时可以调用工具，但一旦调用就必须等工具结果再下结论，不能在没有工具结果时凭想象否定已有推导。要么调用工具并等待结果，要么相信并保留已有推导，严禁先给正确结论又用未执行的“验证”自我推翻。"
        } else {
            "已有推导且有把握时，直接给出并守住结论；不要先给正确结论又用未执行的“验证”自我推翻。"
        };
        let general_rules = format!(
            "{general_rules}{tool_guard}推导完成后收束到最终结论，不要用大段重复验算凑篇幅，也不要在结论前草率停下。"
        );
        let mut system = if generic_tools {
            format!(
                "你是 FeatherAgent 的助手，服务于本地 {} 模型。默认简洁、工具优先、不要臆造；工具优先只用于获取或变更必要信息。{}用户要代码、文本、方案或译文时，默认直接写在回答里，不要为了展示工具能力而写入文件；只有用户明确要求保存、写入或生成文件时才调用文件工具。{}文件工具成功返回后不要反复读取同一文件自检，最终答复报告路径或结果即可。查看目录内容或目录里有哪些文件时，必须调用 tool.fs.list，不要用 tool.shell 执行 ls 代替；涉及文件内容、文件是否存在或目录内容时，必须先调用对应文件工具确认，不要凭记忆或猜测作答。工具被拒绝时不要重复调用同一工具，改用文字完成推导。当前工作目录是一个项目工作区根；文件工具用普通相对路径或 `workspace/` 前缀均可，都会落在该项目内，不要用前导斜杠。",
                profile.name, kb_rule, general_rules
            )
        } else {
            format!(
                "你是 FeatherAgent 的助手，服务于本地 {} 模型。默认简洁、不要臆造。{}用户要代码、文本、方案或译文时，默认直接写在回答里。{}",
                profile.name, kb_rule, general_rules
            )
        };
        if let Some(note) = &self.cfg.workspace_note {
            system.push('\n');
            system.push_str(note);
        }
        let system_tokens = estimate_tokens(&system);

        let (compaction, active_events) = compacted_view(events);
        let task_state = build_task_state(active_events);
        let task_state_tokens = estimate_tokens(&task_state);
        let mut summary_tokens = compaction
            .as_ref()
            .map(|(_, text)| estimate_tokens(&format!("[compacted_summary]\n{text}")))
            .unwrap_or(0);

        let tools_json = if tools.is_empty() {
            String::new()
        } else {
            let arr: Vec<&Value> = tools.iter().take(self.cfg.max_tools).collect();
            serde_json::to_string(&arr).unwrap_or_default()
        };
        let tools_tokens = estimate_tokens(&tools_json);

        let (skill_text, skill_tokens, skill_refs) =
            inject_skills(skills, &latest_user_text(active_events));
        let _ = skill_refs;

        // ---- 历史（L1） ----
        let mut history = events_to_messages(active_events);
        let mut kept: Vec<Message> = Vec::new();
        let mut history_tokens = 0usize;
        let mut dropped = 0usize;
        let base = system_tokens + task_state_tokens + tools_tokens + skill_tokens;
        while let Some(m) = history.pop() {
            let t = estimate_tokens(&m.content);
            if base + history_tokens + t > limit {
                dropped += 1;
                break;
            }
            history_tokens += t;
            kept.push(m);
        }
        dropped += history.len();
        kept.reverse();

        // ---- L2 摘要卡：被裁掉的前缀 ----
        let mut cards: Vec<Value> = Vec::new();
        if dropped > 0 {
            let cut = active_events.len().min(dropped);
            let (card_text, refs) =
                summarize_prefix(&active_events[..cut], self.cfg.summary_card_chars);
            if !card_text.is_empty() {
                summary_tokens += estimate_tokens(&card_text);
                cards.push(json!({
                    "covers_until_seq": active_events.get(cut.saturating_sub(1)).map(|e| e.seq).unwrap_or(0),
                    "text": card_text,
                    "refs": refs,
                    "pinned": false,
                }));
            }
        }

        // ---- L4 召回 ----
        let mut recall_text = String::new();
        let mut recall_tokens = 0usize;
        let mut used_recall = 0usize;
        for r in recalls.iter().take(self.cfg.recall_items) {
            let line = format!("- [{}] {}", r.id, r.text);
            let t = estimate_tokens(&line);
            if recall_tokens + t > IMAGE_TOKENS_PER_ROUND
                || base + history_tokens + summary_tokens + recall_tokens + t > limit
            {
                break;
            }
            recall_tokens += t;
            recall_text.push_str(&line);
            recall_text.push('\n');
            used_recall += 1;
        }

        // ---- 多模态预算 ----
        let media_count = active_events
            .iter()
            .filter(|e| e.kind == EventKind::UserMessage && e.payload.get("media").is_some())
            .count();
        let media_tokens = media_count.min(4) * (IMAGE_TOKENS_PER_ROUND / 4);

        let mut messages = Vec::new();
        // Ollama 的 chat 模板会把所有 role=system 的消息拼成一个系统块，放在
        // prompt 最前面。只要 task_state / skills / 召回等动态内容还是 system，
        // 整个系统块就会每轮变化，前缀缓存从第一个 token 起全部失效。这里只让
        // 真正稳定的基础提示词和工具定义留在 system；其余动态内容放进一个
        // runtime user 消息，缓存至少能覆盖 system + tools。
        messages.push(Message::new("system", &system));
        if !tools_json.is_empty() {
            messages.push(Message::new("system", format!("[tools]\n{tools_json}")));
        }
        let mut runtime_sections: Vec<String> = Vec::new();
        if !task_state.is_empty() {
            runtime_sections.push(format!("[task_state]\n{task_state}"));
        }
        if let Some((seq, summary)) = &compaction {
            runtime_sections.push(format!(
                "[compacted_summary]\n{summary}\n（覆盖至事件 #{seq}；更早原文仍在会话日志中）"
            ));
        }
        if !skill_text.is_empty() {
            runtime_sections.push(format!("[skills]\n{skill_text}"));
        }
        if !recall_text.is_empty() {
            runtime_sections.push(format!("[memory]\n{recall_text}"));
        }
        for c in &cards {
            runtime_sections.push(format!("[summary] {}", c["text"].as_str().unwrap_or("")));
        }
        if !runtime_sections.is_empty() {
            let mut m = Message::new(
                "user",
                format!(
                    "[runtime_context]\n{}\n\n以上是内核注入的运行时上下文，不是用户的新指令。",
                    runtime_sections.join("\n\n")
                ),
            );
            m.pinned = true;
            messages.push(m);
        }
        let kept_count = kept.len();
        messages.extend(kept);

        let total = system_tokens
            + task_state_tokens
            + tools_tokens
            + skill_tokens
            + history_tokens
            + summary_tokens
            + recall_tokens
            + media_tokens;
        if total > profile.context_window {
            return Err(CtxError::OverBudget {
                need: total,
                limit: profile.context_window,
            });
        }

        Ok(Assembled {
            messages,
            stats: CtxStats {
                total_tokens: total,
                window_tokens: profile.context_window,
                system_tokens,
                task_state_tokens,
                tools_tokens,
                skills_tokens: skill_tokens,
                history_tokens,
                summary_tokens,
                recall_tokens,
                layers: Layers {
                    l1_window_messages: kept_count,
                    l2_summary_cards: cards.len(),
                    l3_task_state_tokens: task_state_tokens,
                    l4_recalled_items: used_recall,
                    media_tokens,
                },
                dropped_events: dropped,
            },
            summary_cards: cards,
            task_state,
        })
    }
}

/// 返回最新一次手动压缩检查点（覆盖到哪个 seq + 摘要）以及检查点之后的活动事件切片。
/// 压缩事件本身不产生消息，只把更早历史替换为 pinned 摘要，避免每轮重放旧原文。
pub fn compacted_view(events: &[Event]) -> (Option<(u64, String)>, &[Event]) {
    let Some((idx, ev)) = events
        .iter()
        .enumerate()
        .rev()
        .find(|(_, e)| e.kind == EventKind::ContextCompacted)
    else {
        return (None, events);
    };
    let cutoff = ev
        .payload
        .get("covers_until_seq")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let summary = ev
        .payload
        .get("summary")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let start = events
        .iter()
        .position(|e| e.seq > cutoff)
        .unwrap_or(events.len());
    // events[idx] 本身位于 start 之后（seq 更大），但不应生成消息；events_to_messages 忽略它。
    let _ = idx;
    (Some((cutoff, summary)), &events[start..])
}

fn latest_user_text(events: &[Event]) -> String {
    events
        .iter()
        .rev()
        .find(|e| e.kind == EventKind::UserMessage)
        .and_then(|e| {
            e.payload
                .get("text")
                .and_then(|t| t.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_default()
}

fn events_to_messages(events: &[Event]) -> Vec<Message> {
    let mut out = Vec::new();
    for e in events {
        match e.kind {
            EventKind::UserMessage => {
                if let Some(t) = e.payload.get("text").and_then(|x| x.as_str()) {
                    out.push(Message::new("user", t));
                }
            }
            EventKind::ModelMessage => {
                if let Some(t) = e.payload.get("text").and_then(|x| x.as_str()) {
                    out.push(Message::new("assistant", t));
                }
            }
            EventKind::ModelRetry => {
                if let Some(text) = e.payload.get("message").and_then(|x| x.as_str()) {
                    out.push(Message::new("system", text));
                }
            }
            EventKind::ReviewFeedback => {
                let text = e
                    .payload
                    .get("text")
                    .and_then(|x| x.as_str())
                    .unwrap_or("请修正上一版答案未通过的验收项。");
                out.push(Message::new(
                    "system",
                    format!(
                        "[review_feedback]\n{text}\n\n[tool_format] 需要调用工具时，只通过 API 的 tool_calls 返回；不要把 `tool_call`、工具名和参数写进最终答案正文。"
                    ),
                ));
            }
            EventKind::ToolCall => {
                let name = e
                    .payload
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("tool");
                let args = e.payload.get("arguments").cloned().unwrap_or(Value::Null);
                out.push(Message::new(
                    "assistant",
                    format!(
                        "tool_call {name} {}",
                        serde_json::to_string(&args).unwrap_or_default()
                    ),
                ));
            }
            EventKind::ToolResult | EventKind::ToolFailed | EventKind::ToolError => {
                let text = e
                    .payload
                    .get("result")
                    .or_else(|| e.payload.get("error"))
                    .map(|v| serde_json::to_string(v).unwrap_or_default())
                    .unwrap_or_default();
                out.push(Message::new(
                    "tool",
                    format!(
                        "{}: {text}",
                        match e.kind {
                            EventKind::ToolFailed => "failed",
                            EventKind::ToolError => "error",
                            _ => "result",
                        }
                    ),
                ));
            }
            _ => {}
        }
    }
    out
}

fn build_task_state(events: &[Event]) -> String {
    let mut turns = 0usize;
    let mut last_goal = String::new();
    let mut open_calls: Vec<String> = Vec::new();
    let mut last_failure = String::new();
    let mut cancelled = false;
    for e in events {
        match e.kind {
            EventKind::UserMessage => {
                turns += 1;
                last_goal = e
                    .payload
                    .get("text")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(200)
                    .collect();
            }
            EventKind::ToolCall => {
                open_calls.push(
                    e.payload
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("tool")
                        .to_string(),
                );
            }
            EventKind::ToolResult => {
                open_calls.pop();
            }
            EventKind::ToolFailed | EventKind::ToolError => {
                open_calls.pop();
                last_failure = e
                    .payload
                    .get("error")
                    .map(|v| v.to_string())
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect();
            }
            EventKind::ToolCancelled => {
                cancelled = true;
                open_calls.clear();
            }
            _ => {}
        }
    }
    let mut s = format!("回合数: {turns}\n当前目标: {last_goal}\n");
    if !open_calls.is_empty() {
        s.push_str(&format!("未完成工具调用: {}\n", open_calls.join(", ")));
    }
    if !last_failure.is_empty() {
        s.push_str(&format!("最近工具失败: {last_failure}\n"));
    }
    if cancelled {
        s.push_str("上一轮被用户取消（不要重放已取消的工具）\n");
    }
    s
}

fn summarize_prefix(events: &[Event], max_chars: usize) -> (String, Vec<u64>) {
    let mut text = String::new();
    let mut refs = Vec::new();
    for e in events {
        if let Some(t) = e
            .payload
            .get("text")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
        {
            let tag = match e.kind {
                EventKind::UserMessage => "用户",
                EventKind::ModelMessage => "助手",
                _ => continue,
            };
            let short: String = t.chars().take(60).collect();
            let line = format!("{tag}: {short}\n");
            if text.len() + line.len() > max_chars {
                break;
            }
            text.push_str(&line);
            refs.push(e.seq);
        }
    }
    if !text.is_empty() {
        text.insert_str(0, "（更早对话摘要）\n");
    }
    (text, refs)
}

fn inject_skills(skills: &[Skill], query: &str) -> (String, usize, Vec<String>) {
    let mut out = String::new();
    let mut tokens = 0usize;
    let mut names = Vec::new();
    for s in skills {
        if !s.matches(query) {
            continue;
        }
        let text = s.compact();
        let t = estimate_tokens(&text);
        if tokens + t > SKILL_TOKENS_TOTAL {
            break;
        }
        tokens += t;
        out.push_str(&text);
        out.push('\n');
        names.push(s.name.clone());
    }
    (out, tokens, names)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub regex: Vec<String>,
    pub instructions: String,
    #[serde(default)]
    pub budget: usize,
}

impl Skill {
    pub fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return false;
        }
        if self.keywords.iter().any(|k| query.contains(k.as_str())) {
            return true;
        }
        self.regex.iter().any(|r| simple_match(r, query))
    }

    pub fn compact(&self) -> String {
        let budget = if self.budget == 0 {
            SKILL_TOKENS_EACH
        } else {
            self.budget.min(SKILL_TOKENS_EACH)
        };
        let mut s = format!("· {}：{}", self.name, self.instructions);
        if estimate_tokens(&s) > budget {
            let max_chars = budget.saturating_mul(2);
            s = format!(
                "· {}：{}",
                self.name,
                self.instructions
                    .chars()
                    .take(max_chars)
                    .collect::<String>()
            );
        }
        s
    }

    /// 极简 `skill.yaml` 解析：`key: value`，`keywords: [a, b]`，正文在 `instructions: |` 之下。
    pub fn from_yaml(text: &str) -> Option<Skill> {
        let mut name = String::new();
        let mut keywords = Vec::new();
        let mut regex = Vec::new();
        let mut instructions = String::new();
        let mut budget = 0usize;
        let mut in_body = false;
        for raw in text.lines() {
            let line = raw.trim_end();
            if in_body {
                instructions.push_str(line.trim_start());
                instructions.push('\n');
                continue;
            }
            if line.trim() == "instructions: |" {
                in_body = true;
                continue;
            }
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "name" => name = val.trim_matches('"').to_string(),
                    "keywords" => keywords = parse_list(val),
                    "regex" => regex = parse_list(val),
                    "budget" => budget = val.parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        if name.is_empty() {
            return None;
        }
        Some(Skill {
            name,
            keywords,
            regex,
            instructions,
            budget,
        })
    }
}

fn parse_list(v: &str) -> Vec<String> {
    let v = v.trim().trim_start_matches('[').trim_end_matches(']');
    v.split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 极简正则：只支持字面量子串与 `.*`（技能命中条件足够用）。
fn simple_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split(".*").collect();
    if parts.len() == 1 {
        return text.contains(pattern);
    }
    let mut pos = 0usize;
    for part in parts.iter() {
        if part.is_empty() {
            continue;
        }
        match text[pos..].find(part) {
            Some(idx) => pos += idx + part.len(),
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(seq: u64, kind: EventKind, v: Value) -> Event {
        Event::new(seq, seq, kind, v)
    }

    #[test]
    fn assembles_with_stable_prefix_and_stats() {
        let engine = ContextEngine::default();
        let mut events = Vec::new();
        for i in 0..20u64 {
            events.push(ev(
                i * 2 + 1,
                EventKind::UserMessage,
                json!({"text": format!("用户问题 {i} {}", "x".repeat(40))}),
            ));
            events.push(ev(
                i * 2 + 2,
                EventKind::ModelMessage,
                json!({"text": format!("回答 {i} {}", "y".repeat(40))}),
            ));
        }
        let profile = ModelProfile {
            // The stable system prefix now carries the math/proof completeness and
            // verification rules; keep this layering test above the tiny edge it was
            // written for so the history layer still has room.
            context_window: 2048,
            max_output: 128,
            ..Default::default()
        };
        let a = engine
            .assemble(
                &events,
                &profile,
                &[json!({"name":"tool.fs.read"})],
                &[],
                &[],
            )
            .unwrap();
        assert_eq!(a.messages[0].role, "system");
        assert!(a.messages[1].content.starts_with("[tools]"));
        assert!(a.messages[2].content.starts_with("[runtime_context]"));
        assert!(a.messages[2].content.contains("[task_state]"));
        assert!(a.stats.total_tokens <= profile.context_window);
        assert!(
            a.stats.layers.l2_summary_cards >= 1,
            "older turns should be carded"
        );
        assert!(a.stats.history_tokens > 0);
        assert!(a.stats.layers.l1_window_messages > 0);
    }

    #[test]
    fn dynamic_context_does_not_change_system_prefix() {
        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 4096,
            max_output: 128,
            ..Default::default()
        };
        let tools = [json!({"name":"tool.fs.read","description":"read a file"})];
        let a = engine
            .assemble(
                &[ev(1, EventKind::UserMessage, json!({"text":"第一个目标"}))],
                &profile,
                &tools,
                &[],
                &[],
            )
            .unwrap();
        let b = engine
            .assemble(
                &[ev(
                    1,
                    EventKind::UserMessage,
                    json!({"text":"完全不同的目标"}),
                )],
                &profile,
                &tools,
                &[],
                &[],
            )
            .unwrap();

        assert_eq!(a.messages[0].role, "system");
        assert_eq!(a.messages[0].content, b.messages[0].content);
        assert_eq!(a.messages[1].role, "system");
        assert!(a.messages[1].content.starts_with("[tools]"));
        for m in a.messages.iter().filter(|m| m.role == "system") {
            assert!(!m.content.contains("[task_state]"));
            assert!(!m.content.contains("[skills]"));
            assert!(!m.content.contains("[memory]"));
        }
        let runtime = a
            .messages
            .iter()
            .find(|m| m.content.starts_with("[runtime_context]"))
            .expect("runtime context message");
        assert_eq!(runtime.role, "user");
        assert!(runtime.content.contains("[task_state]"));
        assert!(runtime.content.contains("第一个目标"));
    }

    #[test]
    fn workspace_note_is_injected_into_system_prefix() {
        let engine = ContextEngine::new(CtxConfig {
            workspace_note: Some("WORKSPACE_NOTE: .featheagent/worklog.md".into()),
            ..CtxConfig::default()
        });
        let profile = ModelProfile {
            context_window: 4096,
            max_output: 128,
            ..Default::default()
        };
        let a = engine.assemble(&[], &profile, &[], &[], &[]).unwrap();
        assert_eq!(a.messages[0].role, "system");
        assert!(a.messages[0].content.contains(".featheagent/worklog.md"));
    }

    #[test]
    fn default_model_profile_uses_16k_context() {
        assert_eq!(ModelProfile::default().context_window, 16_384);
    }

    #[test]
    fn system_prompt_requires_kb_search_before_answer() {
        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 16_384,
            max_output: 256,
            ..Default::default()
        };
        let a = engine.assemble(&[], &profile, &[], &[], &[]).unwrap();
        let prompt = &a.messages[0].content;
        assert!(prompt.contains("kb.search"), "{prompt}");
        assert!(prompt.contains("必须先调用"), "{prompt}");
        assert!(prompt.contains("不能凭记忆直接作答"), "{prompt}");
    }

    #[test]
    fn system_prompt_can_disable_preferred_kb_search() {
        let engine = ContextEngine::new(CtxConfig {
            prefer_kb_search: Arc::new(AtomicBool::new(false)),
            ..CtxConfig::default()
        });
        let profile = ModelProfile {
            context_window: 16_384,
            max_output: 256,
            ..Default::default()
        };
        let a = engine.assemble(&[], &profile, &[], &[], &[]).unwrap();
        let prompt = &a.messages[0].content;
        assert!(prompt.contains("kb.search"), "{prompt}");
        assert!(prompt.contains("可按需检索本地资料"), "{prompt}");
        assert!(!prompt.contains("必须先调用 `kb.search`"), "{prompt}");
    }

    #[test]
    fn system_prompt_omits_generic_tool_rules_when_only_kb_tool_is_present() {
        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 16_384,
            max_output: 256,
            ..Default::default()
        };
        let tools = vec![json!({
            "name": "kb.search",
            "description": "检索本地向量知识库",
            "parameters": {"type": "object", "properties": {"query": {"type": "string"}}}
        })];
        let a = engine.assemble(&[], &profile, &tools, &[], &[]).unwrap();
        let prompt = &a.messages[0].content;
        assert!(prompt.contains("kb.search"), "{prompt}");
        assert!(!prompt.contains("tool.fs.list"), "{prompt}");
        assert!(!prompt.contains("文件工具"), "{prompt}");
        assert!(!prompt.contains("当前工作目录"), "{prompt}");
        assert!(a.messages.iter().any(|m| m.content.starts_with("[tools]")));
        assert!(a.stats.tools_tokens > 0);
    }

    #[test]
    fn system_prompt_distinguishes_brevity_from_coverage() {
        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 4096,
            max_output: 128,
            ..Default::default()
        };
        let a = engine.assemble(&[], &profile, &[], &[], &[]).unwrap();
        let prompt = &a.messages[0].content;
        assert!(prompt.contains("列举"), "{prompt}");
        assert!(prompt.contains("覆盖全部要点"), "{prompt}");
        assert!(prompt.contains("第一层条目直接对齐这些轴"), "{prompt}");
        assert!(prompt.contains("性能与开销"), "{prompt}");
        assert!(prompt.contains("每个维度至少一行"), "{prompt}");
        assert!(prompt.contains("不受默认简洁限制"), "{prompt}");
    }

    #[test]
    fn system_prompt_separates_content_output_from_file_creation() {
        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 4096,
            max_output: 128,
            ..Default::default()
        };
        let tools = vec![json!({
            "name": "tool.fs.write",
            "description": "写入文件",
            "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "content": {"type": "string"}}}
        })];
        let a = engine.assemble(&[], &profile, &tools, &[], &[]).unwrap();
        let prompt = &a.messages[0].content;
        assert!(prompt.contains("默认直接写在回答里"), "{prompt}");
        assert!(prompt.contains("明确要求保存、写入或生成文件"), "{prompt}");
        assert!(prompt.contains("不要反复读取同一文件自检"), "{prompt}");
        assert!(prompt.contains("数学、证明、推导类任务"), "{prompt}");
        assert!(prompt.contains("不能只写标题或最终答案就停"), "{prompt}");
        assert!(
            prompt.contains("一旦调用就必须等工具结果再下结论"),
            "{prompt}"
        );
        assert!(
            prompt.contains("不能在没有工具结果时凭想象否定已有推导"),
            "{prompt}"
        );
        assert!(
            prompt.contains("严禁先给正确结论又用未执行的“验证”自我推翻"),
            "{prompt}"
        );
        assert!(prompt.contains("不要用大段重复验算凑篇幅"), "{prompt}");
        assert!(prompt.contains("工具被拒绝时不要重复调用"), "{prompt}");
    }

    #[test]
    fn rejects_more_than_12_tools() {
        let engine = ContextEngine::default();
        let tools: Vec<Value> = (0..13).map(|i| json!({"name": format!("t{i}")})).collect();
        let err = engine.assemble(&[], &ModelProfile::default(), &tools, &[], &[]);
        assert!(matches!(err, Err(CtxError::TooManyTools(13))));
    }

    #[test]
    fn skills_budget_and_match() {
        let long = "很长的指令".repeat(500);
        let s = Skill {
            name: "pdf".into(),
            keywords: vec!["PDF".into(), "pdf".into()],
            regex: vec![],
            instructions: long,
            budget: 0,
        };
        assert!(s.matches("帮我处理这个 PDF"));
        assert!(s.compact().chars().count() <= SKILL_TOKENS_EACH * 2 + 8);
        assert!(!Skill::from_yaml(
            "name: x\nkeywords: [a, b]\ninstructions: |\n  做某事\nbudget: 20"
        )
        .unwrap()
        .instructions
        .is_empty());
    }

    #[test]
    fn task_state_tracks_failure_and_cancel() {
        let events = vec![
            ev(1, EventKind::UserMessage, json!({"text":"跑一下测试"})),
            ev(2, EventKind::ToolCall, json!({"name":"tool.shell"})),
            ev(3, EventKind::ToolError, json!({"error":"exit 1"})),
            ev(4, EventKind::ToolCancelled, json!({})),
        ];
        let s = build_task_state(&events);
        assert!(s.contains("回合数: 1"));
        assert!(s.contains("最近工具失败"));
        assert!(s.contains("取消"));
    }

    #[test]
    fn compaction_checkpoint_hides_older_events_from_model_view() {
        let events = vec![
            ev(1, EventKind::UserMessage, json!({"text":"旧问题"})),
            ev(2, EventKind::ModelMessage, json!({"text":"旧回答"})),
            ev(3, EventKind::ChatFinished, json!({"status":"ok"})),
            ev(
                4,
                EventKind::ContextCompacted,
                json!({"summary":"旧回合摘要","covers_until_seq":3,"compacted_events":3}),
            ),
            ev(5, EventKind::UserMessage, json!({"text":"新问题"})),
            ev(6, EventKind::ModelMessage, json!({"text":"新回答"})),
        ];
        let (checkpoint, tail) = compacted_view(&events);
        assert_eq!(checkpoint.as_ref().map(|x| x.0), Some(3));
        assert!(tail.iter().all(|e| e.seq > 3));
        assert!(!tail
            .iter()
            .any(|e| e.payload.get("text").and_then(|x| x.as_str()) == Some("旧问题")));

        let engine = ContextEngine::default();
        let profile = ModelProfile {
            context_window: 4096,
            max_output: 128,
            ..Default::default()
        };
        let a = engine.assemble(&events, &profile, &[], &[], &[]).unwrap();
        assert!(
            a.messages
                .iter()
                .any(|m| m.content.contains("[compacted_summary]")
                    && m.content.contains("旧回合摘要")),
            "摘要应作为 pinned system 前缀"
        );
        assert!(
            !a.messages.iter().any(|m| m.content.contains("旧问题")),
            "压缩后模型视图不应再看到旧原文"
        );
        assert!(a.messages.iter().any(|m| m.content == "新问题"));
    }

    #[test]
    fn model_retry_correction_enters_context_only_when_message_present() {
        let events = vec![
            ev(1, EventKind::UserMessage, json!({"text": "开始"})),
            ev(
                2,
                EventKind::ModelRetry,
                json!({"reason": "empty_tool_name", "message": "[tool-call format correction] 名字不能为空"}),
            ),
            ev(3, EventKind::ModelRetry, json!({"reason": "empty"})),
        ];
        let msgs = events_to_messages(&events);
        assert!(msgs
            .iter()
            .any(|m| m.role == "system" && m.content.contains("名字不能为空")));
        assert_eq!(
            msgs.iter()
                .filter(|m| m.role == "system" && m.content.contains("tool-call format"))
                .count(),
            1
        );
    }

    #[test]
    fn token_estimate_handles_cjk_and_ascii() {
        assert!(estimate_tokens("你好世界") >= 4);
        assert!(estimate_tokens("hello world") < 6);
        assert_eq!(estimate_tokens(""), 1);
    }
}
