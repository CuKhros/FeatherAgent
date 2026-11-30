//! 内置本地向量知识库：分块、嵌入、索引持久化与相似度检索。
//!
//! 设计边界：
//! - 索引归知识库插件所有，落在 `data/knowledge-base/index.json`；内核不直接读写。
//! - 嵌入模型由插件设置显式选择（`provider + model`）；未选择时拒绝写入/检索。
//! - 文件必须位于当前项目工作区内，插件不读工作区外的文件。
//! - 当前只接受 UTF-8 文本（Markdown / 代码 / txt）；PDF 等二进制请先转换。

use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// 同一进程内的索引写操作串行化；插件按请求起线程，避免并发写坏文件。
static INDEX_LOCK: Mutex<()> = Mutex::new(());
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_CHUNKS_PER_FILE: usize = 4_000;
const MAX_TOTAL_CHUNKS: usize = 20_000;
const INDEX_VERSION: &str = "1";

fn default_provider() -> String {
    "provider-ollama".into()
}
fn default_model() -> String {
    "nomic-embed-text".into()
}
fn default_top_k() -> usize {
    5
}
fn default_chunk_chars() -> usize {
    1_200
}
fn default_overlap() -> usize {
    200
}
fn default_timeout_secs() -> u64 {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_top_k")]
    pub top_k: usize,
    #[serde(default = "default_chunk_chars")]
    pub chunk_chars: usize,
    #[serde(default = "default_overlap")]
    pub overlap: usize,
    #[serde(default)]
    pub min_score: f32,
    /// 单次等待向量模型的最长秒数；冷加载大模型时可能接近 60–90 秒。
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            model: default_model(),
            base_url: String::new(),
            api_key: String::new(),
            top_k: default_top_k(),
            chunk_chars: default_chunk_chars(),
            overlap: default_overlap(),
            min_score: 0.0,
            timeout_secs: default_timeout_secs(),
        }
    }
}

impl Settings {
    pub fn from_value(v: &Value) -> Self {
        let mut s: Settings = serde_json::from_value(v.clone()).unwrap_or_default();
        if s.base_url.trim().is_empty() {
            s.base_url = "http://127.0.0.1:11434".into();
        }
        s.base_url = s.base_url.trim().trim_end_matches('/').to_string();
        s.provider = s.provider.trim().to_string();
        s.model = s.model.trim().to_string();
        s
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.provider.is_empty() {
            return Err("知识库未选择向量 provider；请在插件设置里选择".into());
        }
        if self.model.is_empty() {
            return Err("知识库未选择向量模型；请在插件设置里选择 embedding 模型".into());
        }
        if self.chunk_chars < 200 || self.chunk_chars > 8_000 {
            return Err("chunk_chars 必须在 200..8000 之间".into());
        }
        if self.overlap >= self.chunk_chars {
            return Err("overlap 必须小于 chunk_chars".into());
        }
        if self.top_k == 0 || self.top_k > 20 {
            return Err("top_k 必须在 1..20 之间".into());
        }
        if self.timeout_secs < 5 || self.timeout_secs > 600 {
            return Err("timeout_secs 必须在 5..600 秒之间".into());
        }
        Ok(())
    }

    fn is_openai(&self) -> bool {
        let p = self.provider.to_ascii_lowercase();
        p.contains("openai")
            || p.contains("vllm")
            || p.contains("lmstudio")
            || p.contains("llamacpp")
            || p.contains("ninfer")
    }

    fn is_mock(&self) -> bool {
        self.provider.to_ascii_lowercase().contains("mock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    /// 相对当前项目工作区的路径，统一用 `/`。
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub chunks: usize,
    pub sha256: String,
    pub added_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Chunk {
    file: String,
    seq: usize,
    text: String,
    vector: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Index {
    version: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    dim: usize,
    #[serde(default)]
    files: Vec<FileEntry>,
    #[serde(default)]
    chunks: Vec<Chunk>,
}

impl Default for Index {
    fn default() -> Self {
        Self {
            version: INDEX_VERSION.into(),
            model: String::new(),
            dim: 0,
            files: Vec::new(),
            chunks: Vec::new(),
        }
    }
}

pub fn index_path(data: &Path) -> PathBuf {
    data.join("knowledge-base").join("index.json")
}

fn load(data: &Path) -> Result<Index, String> {
    let p = index_path(data);
    match std::fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b)
            .map_err(|e| format!("知识库索引损坏（{}）: {e}；可删除该文件后重建", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Index::default()),
        Err(e) => Err(format!("读取知识库索引失败: {e}")),
    }
}

fn save(data: &Path, idx: &Index) -> Result<(), String> {
    let p = index_path(data);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建知识库目录失败: {e}"))?;
    }
    let tmp = p.with_extension("json.tmp");
    let bytes = serde_json::to_vec(idx).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, bytes).map_err(|e| format!("写入知识库索引失败: {e}"))?;
    crate::util::replace_file(&tmp, &p).map_err(|e| format!("替换知识库索引失败: {e}"))?;
    Ok(())
}

/// 归一化工作区路径；不存在的根直接报错，避免相对路径逃逸。
fn resolve_input(workspace: &Path, arg: &str) -> Result<(PathBuf, String), String> {
    let arg = arg.trim();
    if arg.is_empty() {
        return Err("缺少文件路径".into());
    }
    let root = std::fs::canonicalize(workspace)
        .map_err(|e| format!("当前项目工作区不可用（{}）: {e}", workspace.display()))?;
    let raw = Path::new(arg);
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        root.join(raw)
    };
    let abs = std::fs::canonicalize(&candidate)
        .map_err(|e| format!("文件不存在或不可读（{}）: {e}", candidate.display()))?;
    if !abs.starts_with(&root) {
        return Err(format!(
            "只允许加入当前项目工作区内的文件：{}",
            root.display()
        ));
    }
    let rel = abs
        .strip_prefix(&root)
        .map_err(|_| "路径不在当前项目工作区内".to_string())?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return Err("路径包含非法片段".into()),
        }
    }
    if parts.is_empty() {
        return Err("不能把工作区根目录本身加入知识库".into());
    }
    Ok((abs, parts.join("/")))
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub path: String,
    pub chunk: usize,
    pub score: f32,
    pub text: String,
}

/// 按字符切块，块间保留 `overlap` 字符重叠；中文不会被截断在字节边界。
pub fn chunk_text(text: &str, chunk_chars: usize, overlap: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let step = chunk_chars.saturating_sub(overlap).max(1);
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = (start + chunk_chars).min(chars.len());
        let piece: String = chars[start..end].iter().collect();
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
        if end == chars.len() {
            break;
        }
        start += step;
    }
    out
}

fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

/// 调 embedding 端点；provider-mock 用确定性哈希，供测试与无模型环境。
pub fn embed(settings: &Settings, text: &str) -> Result<Vec<f32>, String> {
    settings.validate()?;
    if settings.is_mock() {
        let digest = *blake3::hash(text.as_bytes()).as_bytes();
        let mut v = Vec::with_capacity(32);
        for byte in digest {
            v.push(byte as f32 / 255.0);
        }
        return Ok(normalize(v));
    }
    let (url, body) = if settings.is_openai() {
        (
            format!("{}/embeddings", settings.base_url),
            json!({"model": settings.model, "input": text}),
        )
    } else {
        (
            format!("{}/api/embed", settings.base_url),
            json!({"model": settings.model, "input": text}),
        )
    };
    let key = settings.api_key.trim();
    let wait = Duration::from_secs(settings.timeout_secs);
    let r = crate::net::post_json_auth_timeout(
        &url,
        &body,
        if key.is_empty() { None } else { Some(key) },
        wait,
    )
    .map_err(|e| {
        format!(
            "等待向量模型超过 {} 秒（{}）；首次加载大模型可能较慢，可在 kb 插件设置里增大“等待向量模型最大时间”",
            settings.timeout_secs, e
        )
    })?;
    if r.status >= 400 {
        return Err(format!(
            "向量模型 HTTP {}（{}）: {}",
            r.status,
            settings.model,
            r.text()
        ));
    }
    let v: Value = r.json()?;
    let arr = if settings.is_openai() {
        v.pointer("/data/0/embedding").cloned()
    } else {
        v.get("embeddings").and_then(|e| e.get(0)).cloned()
    }
    .ok_or_else(|| "向量模型响应缺少 embedding 字段".to_string())?;
    let vec: Vec<f32> = arr
        .as_array()
        .ok_or_else(|| "embedding 不是数组".to_string())?
        .iter()
        .map(|x| x.as_f64().unwrap_or(0.0) as f32)
        .collect();
    if vec.is_empty() {
        return Err("向量模型返回空 embedding".into());
    }
    Ok(normalize(vec))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn add_file(
    data: &Path,
    workspace: &Path,
    arg: &str,
    settings: &Settings,
) -> Result<Value, String> {
    settings.validate()?;
    let (abs, rel) = resolve_input(workspace, arg)?;
    let meta = std::fs::metadata(&abs).map_err(|e| format!("读取文件信息失败: {e}"))?;
    if !meta.is_file() {
        return Err("只能加入单个文件；目录请逐个添加".into());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "文件超过 {} MB 上限（{} 字节）",
            MAX_FILE_BYTES / 1024 / 1024,
            meta.len()
        ));
    }
    let bytes = std::fs::read(&abs).map_err(|e| format!("读取文件失败: {e}"))?;
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| "只支持 UTF-8 文本文件（Markdown / 代码 / txt）".to_string())?;
    let pieces = chunk_text(&text, settings.chunk_chars, settings.overlap);
    if pieces.is_empty() {
        return Err("文件没有可索引的文本".into());
    }
    if pieces.len() > MAX_CHUNKS_PER_FILE {
        return Err(format!("文件分块数超过上限 {MAX_CHUNKS_PER_FILE}"));
    }
    let _guard = INDEX_LOCK.lock().map_err(|_| "知识库锁失效".to_string())?;
    let mut idx = load(data)?;
    if !idx.model.is_empty() && idx.model != settings.model && !idx.chunks.is_empty() {
        return Err(format!(
            "现有索引由向量模型 {} 建立，与当前选择的 {} 不一致；请换回原模型或清空索引后重建",
            idx.model, settings.model
        ));
    }
    let mut vectors = Vec::with_capacity(pieces.len());
    let mut dim = 0usize;
    for p in &pieces {
        let v = embed(settings, p)?;
        if dim == 0 {
            dim = v.len();
        } else if v.len() != dim {
            return Err("同一模型返回了不同维度的向量，已中止写入".into());
        }
        vectors.push(v);
    }
    if idx.dim != 0 && idx.dim != dim {
        return Err(format!(
            "向量维度不一致：索引 {}，当前模型 {}",
            idx.dim, dim
        ));
    }
    let existed = idx.files.iter().any(|f| f.path == rel);
    let old_total = idx.chunks.iter().filter(|c| c.file != rel).count();
    if old_total + pieces.len() > MAX_TOTAL_CHUNKS {
        return Err(format!("知识库总块数超过上限 {MAX_TOTAL_CHUNKS}"));
    }
    idx.files.retain(|f| f.path != rel);
    idx.chunks.retain(|c| c.file != rel);
    for (i, (p, v)) in pieces.iter().zip(vectors).enumerate() {
        idx.chunks.push(Chunk {
            file: rel.clone(),
            seq: i,
            text: p.clone(),
            vector: v,
        });
    }
    let entry = FileEntry {
        path: rel.clone(),
        name: Path::new(&rel)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| rel.clone()),
        bytes: meta.len(),
        chunks: pieces.len(),
        sha256: blake3::hash(&bytes).to_hex().to_string(),
        added_ms: now_ms(),
    };
    idx.files.push(entry.clone());
    idx.files.sort_by(|a, b| a.path.cmp(&b.path));
    idx.model = settings.model.clone();
    idx.dim = dim;
    idx.version = INDEX_VERSION.into();
    save(data, &idx)?;
    Ok(json!({
        "path": entry.path,
        "chunks": entry.chunks,
        "bytes": entry.bytes,
        "dim": idx.dim,
        "model": idx.model,
        "replaced": existed,
    }))
}

pub fn remove_file(data: &Path, arg: &str) -> Result<Value, String> {
    let key = arg.trim().trim_start_matches("./");
    if key.is_empty() {
        return Err("缺少要删除的文件路径或文件名".into());
    }
    let _guard = INDEX_LOCK.lock().map_err(|_| "知识库锁失效".to_string())?;
    let mut idx = load(data)?;
    let exact: Vec<FileEntry> = idx
        .files
        .iter()
        .filter(|f| f.path == key)
        .cloned()
        .collect();
    let matched = if exact.is_empty() {
        idx.files
            .iter()
            .filter(|f| f.name == key || f.path.ends_with(&format!("/{key}")))
            .cloned()
            .collect::<Vec<_>>()
    } else {
        exact
    };
    if matched.is_empty() {
        return Err(format!("知识库里没有 {key}"));
    }
    if matched.len() > 1 {
        let paths: Vec<String> = matched.iter().map(|f| f.path.clone()).collect();
        return Err(format!(
            "{key} 命中多个文件，请写完整相对路径：{}",
            paths.join(", ")
        ));
    }
    let target = matched[0].path.clone();
    idx.files.retain(|f| f.path != target);
    idx.chunks.retain(|c| c.file != target);
    if idx.chunks.is_empty() {
        idx.model.clear();
        idx.dim = 0;
    }
    save(data, &idx)?;
    Ok(json!({"removed": target, "chunks_left": idx.chunks.len()}))
}

pub fn list_files(data: &Path) -> Result<Value, String> {
    let idx = load(data)?;
    Ok(json!({
        "model": idx.model,
        "dim": idx.dim,
        "files": idx.files,
        "chunks": idx.chunks.len(),
    }))
}

pub fn search(
    data: &Path,
    query: &str,
    top_k: usize,
    settings: &Settings,
) -> Result<Value, String> {
    settings.validate()?;
    let query = query.trim();
    if query.is_empty() {
        return Err("缺少检索关键词".into());
    }
    let idx = load(data)?;
    if idx.chunks.is_empty() {
        return Ok(json!({"hits": [], "note": "知识库为空；先用 /kb-add 添加文件"}));
    }
    if !idx.model.is_empty() && idx.model != settings.model {
        return Err(format!(
            "知识库由向量模型 {} 建立，当前选择 {}；请改用原模型",
            idx.model, settings.model
        ));
    }
    let q = embed(settings, query)?;
    if idx.dim != 0 && q.len() != idx.dim {
        return Err(format!(
            "查询向量维度 {} 与索引 {} 不一致；请检查向量模型",
            q.len(),
            idx.dim
        ));
    }
    let mut scored: Vec<Hit> = idx
        .chunks
        .iter()
        .map(|c| Hit {
            path: c.file.clone(),
            chunk: c.seq,
            score: c.vector.iter().zip(&q).map(|(a, b)| a * b).sum(),
            text: c.text.clone(),
        })
        .filter(|h| h.score >= settings.min_score)
        .collect();
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    scored.truncate(top_k.clamp(1, 20));
    Ok(json!({
        "query": query,
        "model": idx.model,
        "top_k": top_k,
        "hits": scored,
    }))
}

pub fn stats(data: &Path) -> Result<Value, String> {
    let idx = load(data)?;
    Ok(json!({
        "files": idx.files.len(),
        "chunks": idx.chunks.len(),
        "model": idx.model,
        "dim": idx.dim,
        "bytes": idx.files.iter().map(|f| f.bytes).sum::<u64>(),
        "index": index_path(data).to_string_lossy(),
    }))
}

/// 插件 `tui.command` 的统一入口：解析参数并返回 `{text, ...}`。
pub fn tui_command(params: &Value) -> Result<Value, String> {
    let command = params
        .get("command")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim_start_matches('/');
    let args = params.get("args").and_then(|x| x.as_str()).unwrap_or("");
    let data = PathBuf::from(
        params
            .get("data")
            .and_then(|x| x.as_str())
            .ok_or_else(|| "缺少 data 路径".to_string())?,
    );
    let workspace = PathBuf::from(
        params
            .get("workspace")
            .and_then(|x| x.as_str())
            .ok_or_else(|| "缺少 workspace 路径".to_string())?,
    );
    let settings = Settings::from_value(&params.get("settings").cloned().unwrap_or(json!({})));
    match command {
        "kb-add" => {
            let v = add_file(&data, &workspace, args, &settings)?;
            Ok(json!({
                "text": format!(
                    "已加入知识库：{}（{} 块，{} 字节，向量 {} 维 / {}）",
                    v["path"].as_str().unwrap_or(""),
                    v["chunks"], v["bytes"], v["dim"], v["model"].as_str().unwrap_or("")
                ),
                "file": v,
            }))
        }
        "kb-remove" => {
            let v = remove_file(&data, args)?;
            Ok(json!({
                "text": format!("已从知识库删除：{}（剩余 {} 块）", v["removed"].as_str().unwrap_or(""), v["chunks_left"]),
                "removed": v["removed"],
            }))
        }
        "kb-list" => {
            let v = list_files(&data)?;
            let files = v["files"].as_array().cloned().unwrap_or_default();
            if files.is_empty() {
                return Ok(
                    json!({"text": "知识库为空；用 /kb-add <工作区内路径> 添加文件", "files": []}),
                );
            }
            let mut lines = vec![format!(
                "知识库：{} 个文件 / {} 块；模型 {}（{} 维）",
                files.len(),
                v["chunks"],
                v["model"].as_str().unwrap_or(""),
                v["dim"]
            )];
            for f in files {
                lines.push(format!(
                    "- {}（{} 块，{} 字节）",
                    f["path"].as_str().unwrap_or(""),
                    f["chunks"],
                    f["bytes"]
                ));
            }
            Ok(json!({"text": lines.join("\n"), "files": v["files"]}))
        }
        "kb-search" => {
            let v = search(&data, args, settings.top_k, &settings)?;
            let hits = v["hits"].as_array().cloned().unwrap_or_default();
            if hits.is_empty() {
                return Ok(json!({"text": "知识库没有命中；可换关键词或先添加文件", "hits": []}));
            }
            let mut lines = vec![format!("知识库检索「{}」：{} 条", args.trim(), hits.len())];
            for (i, h) in hits.iter().enumerate() {
                let text = h["text"].as_str().unwrap_or("");
                let brief: String = text.chars().take(160).collect();
                lines.push(format!(
                    "{}. {} #{} score={:.3}\n   {}",
                    i + 1,
                    h["path"].as_str().unwrap_or(""),
                    h["chunk"],
                    h["score"].as_f64().unwrap_or(0.0),
                    brief.replace('\n', " ")
                ));
            }
            Ok(json!({"text": lines.join("\n"), "hits": hits}))
        }
        "kb-stats" => {
            let v = stats(&data)?;
            Ok(json!({
                "text": format!(
                    "知识库：{} 个文件 / {} 块 / {} 字节；模型 {}（{} 维）\n索引：{}",
                    v["files"], v["chunks"], v["bytes"],
                    v["model"].as_str().unwrap_or(""), v["dim"],
                    v["index"].as_str().unwrap_or("")
                ),
                "stats": v,
            }))
        }
        _ => Err(format!("kb: 未知 TUI 命令 {command}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_settings() -> Settings {
        Settings {
            provider: "provider-mock".into(),
            model: "mock-embed".into(),
            ..Settings::default()
        }
    }

    #[test]
    fn mock_embedding_is_32_dimensions_and_deterministic() {
        let text = "固定文本";
        let a = embed(&mock_settings(), text).unwrap();
        let b = embed(&mock_settings(), text).unwrap();
        assert_eq!(a.len(), 32);
        assert_eq!(a, b);
        let n: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((n - 1.0).abs() < 1e-5, "norm={n}");
    }

    #[test]
    fn chunking_keeps_overlap_and_unicode() {
        let text = "一二三四五六七八九十".repeat(30);
        let chunks = chunk_text(&text, 100, 20);
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.chars().count() <= 100));
        assert!(
            chunks[1].chars().take(20).collect::<String>()
                == chunks[0].chars().skip(80).collect::<String>()
        );
    }

    #[test]
    fn add_search_remove_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(
            ws.join("notes.md"),
            "FeatherAgent 使用插件架构。\n知识库用于本地检索。",
        )
        .unwrap();
        let settings = mock_settings();
        let added = add_file(d.path(), &ws, "notes.md", &settings).unwrap();
        assert_eq!(added["chunks"], 1);
        let found = search(d.path(), "插件架构", 3, &settings).unwrap();
        assert!(!found["hits"].as_array().unwrap().is_empty());
        let listed = list_files(d.path()).unwrap();
        assert_eq!(listed["files"][0]["path"], "notes.md");
        remove_file(d.path(), "notes.md").unwrap();
        assert_eq!(
            list_files(d.path()).unwrap()["files"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn settings_default_timeout_and_empty_model_are_explicit() {
        let mut s = Settings::default();
        assert_eq!(s.timeout_secs, 120);
        assert!(s.validate().is_ok());
        s.model = String::new();
        let err = s.validate().unwrap_err();
        assert!(err.contains("未选择向量模型"), "{err}");
        s.model = "mock-embed".into();
        s.timeout_secs = 4;
        assert!(s.validate().unwrap_err().contains("timeout_secs"));
        s.timeout_secs = 601;
        assert!(s.validate().unwrap_err().contains("timeout_secs"));
    }

    #[test]
    fn rejects_path_outside_workspace() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let outside = d.path().join("secret.txt");
        std::fs::write(&outside, "secret").unwrap();
        let err = add_file(d.path(), &ws, outside.to_str().unwrap(), &mock_settings()).unwrap_err();
        assert!(err.contains("工作区"), "{err}");
    }
}
