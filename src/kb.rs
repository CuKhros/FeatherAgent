//! 内置本地向量知识库：分块、嵌入、索引持久化与相似度检索。
//!
//! 设计边界：
//! - 索引归知识库插件所有，落在 `data/knowledge-base/index.json`；内核不直接读写。
//! - 嵌入模型由插件设置显式选择（`provider + model`）；未选择时拒绝写入/检索。
//! - 文件必须位于当前项目工作区内，插件不读工作区外的文件。
//! - 当前只接受 UTF-8 文本（Markdown / 代码 / txt）；PDF 等二进制请先转换。

use std::collections::BTreeMap;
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
/// 知识库备份文件格式；`index` 内保持旧版索引的原字段，方便降级。
const EXPORT_FORMAT: &str = "featheragent-kb";
const EXPORT_FORMAT_VERSION: u64 = 1;
/// JSON 备份通常比原文大得多；这是导出的安全上限，不限制搜索。
const MAX_IMPORT_BYTES: u64 = 512 * 1024 * 1024;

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
    /// CPU 分担：Ollama 原生 /api/embed 使用 num_gpu=0 并常驻内存，
    /// 避免向量模型占用显存、与回答模型来回换入换出。
    #[serde(default)]
    pub cpu_offload: bool,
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
            cpu_offload: false,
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
        if self.cpu_offload && self.is_openai() {
            return Err(
                "CPU 分担模式仅支持 Ollama 原生 /api/embed；当前是 OpenAI 兼容端点，无法传递 num_gpu"
                    .into(),
            );
        }
        Ok(())
    }

    fn is_openai(&self) -> bool {
        let p = self.provider.to_ascii_lowercase();
        let b = self.base_url.trim_end_matches('/').to_ascii_lowercase();
        p.contains("openai")
            || p.contains("vllm")
            || p.contains("lmstudio")
            || p.contains("llamacpp")
            || p.contains("ninfer")
            || b.ends_with("/v1")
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

fn value_str<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = v.get(*key).and_then(|x| x.as_str()) {
            let s = s.trim();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn value_u64(v: &Value, keys: &[&str]) -> Option<u64> {
    for key in keys {
        if let Some(n) = v.get(*key).and_then(|x| x.as_u64()) {
            return Some(n);
        }
        if let Some(s) = v.get(*key).and_then(|x| x.as_str()) {
            if let Ok(n) = s.trim().parse::<u64>() {
                return Some(n);
            }
        }
    }
    None
}

fn value_usize(v: &Value, keys: &[&str]) -> Option<usize> {
    value_u64(v, keys).and_then(|n| usize::try_from(n).ok())
}

fn normalize_bundle_path(raw: &str) -> Result<String, String> {
    let mut p = raw.trim().replace('\\', "/");
    while let Some(rest) = p.strip_prefix("./") {
        p = rest.to_string();
    }
    if p.is_empty() {
        return Err("导出文件包含空路径".into());
    }
    if p.starts_with('/') {
        return Err(format!("导出文件包含绝对路径，已拒绝: {raw}"));
    }
    if p.len() >= 2 && p.as_bytes()[1] == b':' {
        return Err(format!("导出文件包含盘符路径，已拒绝: {raw}"));
    }
    let mut parts = Vec::new();
    for part in p.split('/') {
        match part {
            "" | "." => continue,
            ".." => return Err(format!("导出文件包含 .. 路径片段，已拒绝: {raw}")),
            _ if part.contains('\0') || part.contains(':') => {
                return Err(format!("导出文件包含非法路径片段，已拒绝: {raw}"))
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err("导出文件包含空路径".into());
    }
    Ok(parts.join("/"))
}

fn vector_from_value(v: &Value) -> Result<Vec<f32>, String> {
    let arr = v
        .as_array()
        .or_else(|| v.get("vector").and_then(|x| x.as_array()))
        .or_else(|| v.get("embedding").and_then(|x| x.as_array()))
        .or_else(|| v.get("values").and_then(|x| x.as_array()))
        .ok_or_else(|| "chunk 向量不是数组".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for x in arr {
        let n = x
            .as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
            .ok_or_else(|| "chunk 向量包含非数字元素".to_string())?;
        if !n.is_finite() {
            return Err("chunk 向量包含 NaN/Inf".into());
        }
        out.push(n as f32);
    }
    if out.is_empty() {
        return Err("chunk 向量为空".into());
    }
    Ok(out)
}

fn normalize_vector(mut v: Vec<f32>) -> Result<Vec<f32>, String> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !norm.is_finite() || norm <= 1e-12 {
        return Err("chunk 向量是零向量，无法归一化".into());
    }
    for x in &mut v {
        *x /= norm;
    }
    Ok(v)
}

fn utc_stamp(ms: u64) -> String {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Howard Hinnant's civil_from_days，只用于生成人类可读的备份文件名。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

fn rel_string(root: &Path, path: &Path) -> Result<String, String> {
    let rel = path
        .strip_prefix(root)
        .map_err(|_| "路径不在当前项目工作区内".to_string())?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return Err("路径包含非法片段".into()),
        }
    }
    if parts.is_empty() {
        return Err("路径指向工作区根目录".into());
    }
    Ok(parts.join("/"))
}

/// 解析导出目标；只允许写到当前工作区内，父目录必须已经存在。
fn resolve_output(workspace: &Path, arg: &str) -> Result<(PathBuf, String), String> {
    let root = std::fs::canonicalize(workspace)
        .map_err(|e| format!("当前项目工作区不可用（{}）: {e}", workspace.display()))?;
    let arg = arg.trim();
    let raw = if arg.is_empty() {
        "kb-export.json".to_string()
    } else {
        arg.to_string()
    };
    let candidate = if Path::new(&raw).is_absolute() {
        PathBuf::from(&raw)
    } else {
        root.join(&raw)
    };
    let parent = candidate
        .parent()
        .ok_or_else(|| "导出路径缺少父目录".to_string())?;
    let parent = std::fs::canonicalize(parent)
        .map_err(|e| format!("导出目录不可用（{}）: {e}", parent.display()))?;
    if !parent.starts_with(&root) {
        return Err("导出文件必须位于当前项目工作区内".into());
    }
    let name = candidate
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .ok_or_else(|| "导出路径缺少文件名".to_string())?;
    let path = parent.join(name);
    if path.exists() {
        let meta =
            std::fs::symlink_metadata(&path).map_err(|e| format!("读取导出目标信息失败: {e}"))?;
        if meta.file_type().is_symlink() {
            let real =
                std::fs::canonicalize(&path).map_err(|e| format!("导出目标符号链接不可用: {e}"))?;
            if !real.starts_with(&root) {
                return Err("导出目标符号链接指向工作区外".into());
            }
        }
        if meta.is_dir() {
            return Err("导出目标是目录，请指定 .json 文件".into());
        }
    }
    let rel = rel_string(&root, &path)?;
    Ok((path, rel))
}

fn parse_import(value: &Value) -> Result<(Index, Vec<String>, Value, u64), String> {
    let format = value
        .get("format")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let format_version = value
        .get("format_version")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if format_version > EXPORT_FORMAT_VERSION {
        return Err(format!(
            "导出格式版本 {format_version} 高于当前支持的最高版本 {EXPORT_FORMAT_VERSION}"
        ));
    }
    let root = ["index", "knowledge_base", "kb", "data"]
        .iter()
        .find_map(|key| {
            value.get(*key).filter(|v| {
                v.is_object()
                    && (v.get("chunks").is_some()
                        || v.get("vectors").is_some()
                        || v.get("files").is_some()
                        || v.get("documents").is_some())
            })
        })
        .unwrap_or(value);
    let mut embedding = value
        .get("embedding")
        .filter(|v| v.is_object())
        .or_else(|| {
            value
                .get("metadata")
                .and_then(|m| m.get("embedding"))
                .filter(|v| v.is_object())
        })
        .cloned()
        .unwrap_or_else(|| json!({}));
    // 旧包可能写 `normalization`；导入后的向量已统一归一化，对外只保留
    // `normalized: bool`，避免导出/导入字段名不一致（N71）。
    if let Some(obj) = embedding.as_object_mut() {
        let normalized = match obj.get("normalized").or_else(|| obj.get("normalization")) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => {
                !s.eq_ignore_ascii_case("none") && !s.eq_ignore_ascii_case("false")
            }
            _ => true,
        };
        obj.insert("normalized".into(), json!(normalized));
        obj.remove("normalization");
    }

    let mut warnings = Vec::new();
    if format != EXPORT_FORMAT || format_version == 0 {
        warnings.push("导出文件没有新版元数据，按旧版 index.json 兼容读取".to_string());
    }
    let model = value_str(root, &["model", "embedding_model"])
        .or_else(|| value_str(&embedding, &["model", "name"]))
        .or_else(|| {
            value
                .get("metadata")
                .and_then(|m| value_str(m, &["model", "embedding_model"]))
        })
        .unwrap_or("")
        .to_string();
    if model.is_empty() {
        warnings.push("导出文件没有模型名；导入后请确认插件向量模型与维度匹配".to_string());
    }
    let declared_dim = value_usize(root, &["dim", "dimension", "dimensions"])
        .or_else(|| value_usize(&embedding, &["dim", "dimension", "dimensions"]))
        .unwrap_or(0);

    let raw_chunks = root
        .get("chunks")
        .or_else(|| root.get("vectors"))
        .and_then(|x| x.as_array())
        .ok_or_else(|| "导出文件缺少 chunks 数组".to_string())?;
    if raw_chunks.len() > MAX_TOTAL_CHUNKS {
        return Err(format!(
            "导出文件有 {} 块，超过当前全库上限 {MAX_TOTAL_CHUNKS}",
            raw_chunks.len()
        ));
    }
    let mut chunks = Vec::with_capacity(raw_chunks.len());
    let mut dim = declared_dim;
    for (i, raw) in raw_chunks.iter().enumerate() {
        let file = value_str(raw, &["file", "path", "source", "document"])
            .ok_or_else(|| format!("第 {} 个 chunk 缺少文件路径", i + 1))?;
        let file = normalize_bundle_path(file)?;
        let seq = value_usize(raw, &["seq", "index", "position"]).unwrap_or(i);
        let text = value_str(raw, &["text", "content", "body"])
            .ok_or_else(|| format!("第 {} 个 chunk 缺少文本", i + 1))?;
        let vector = raw
            .get("vector")
            .or_else(|| raw.get("embedding"))
            .or_else(|| raw.get("vec"))
            .or_else(|| raw.get("values"))
            .ok_or_else(|| format!("第 {} 个 chunk 缺少向量", i + 1))?;
        let vector = normalize_vector(vector_from_value(vector)?)?;
        if dim == 0 {
            dim = vector.len();
        } else if dim != vector.len() {
            return Err(format!(
                "导出文件向量维度不一致：第 {} 个 chunk 为 {}，期望 {}",
                i + 1,
                vector.len(),
                dim
            ));
        }
        chunks.push(Chunk {
            file,
            seq,
            text: text.to_string(),
            vector,
        });
    }

    let mut file_meta: BTreeMap<String, Value> = BTreeMap::new();
    if let Some(files) = root
        .get("files")
        .or_else(|| root.get("documents"))
        .and_then(|x| x.as_array())
    {
        for raw in files {
            let path = if let Some(s) = raw.as_str() {
                s
            } else {
                match value_str(raw, &["path", "file", "name"]) {
                    Some(s) => s,
                    None => continue,
                }
            };
            let path = normalize_bundle_path(path)?;
            file_meta.insert(path, raw.clone());
        }
    } else {
        warnings.push("导出文件缺少文件清单，已按分块路径重建".to_string());
    }

    let mut grouped: BTreeMap<String, Vec<Chunk>> = BTreeMap::new();
    for chunk in chunks {
        grouped.entry(chunk.file.clone()).or_default().push(chunk);
    }
    let mut files = Vec::with_capacity(grouped.len());
    let mut output_chunks = Vec::new();
    for (path, mut group) in grouped {
        group.sort_by_key(|c| c.seq);
        for (i, chunk) in group.iter_mut().enumerate() {
            chunk.seq = i;
        }
        let meta = file_meta.get(&path);
        let bytes = meta
            .and_then(|m| value_u64(m, &["bytes", "size"]))
            .unwrap_or_else(|| group.iter().map(|c| c.text.len() as u64).sum());
        let sha256 = meta
            .and_then(|m| value_str(m, &["sha256", "hash"]))
            .unwrap_or("")
            .to_string();
        let added_ms = meta
            .and_then(|m| value_u64(m, &["added_ms", "added_at_ms"]))
            .unwrap_or_else(now_ms);
        files.push(FileEntry {
            path: path.clone(),
            name: Path::new(&path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone()),
            bytes,
            chunks: group.len(),
            sha256,
            added_ms,
        });
        output_chunks.extend(group);
    }
    let missing_files = file_meta
        .keys()
        .filter(|p| !files.iter().any(|f| &f.path == *p))
        .count();
    if missing_files > 0 {
        warnings.push(format!("{missing_files} 个文件条目没有对应分块，已跳过"));
    }
    let idx = Index {
        version: INDEX_VERSION.into(),
        model,
        dim,
        files,
        chunks: output_chunks,
    };
    Ok((idx, warnings, embedding, format_version))
}

fn backup_index(data: &Path, idx: &Index) -> Result<PathBuf, String> {
    let dir = index_path(data)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| data.join("knowledge-base"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建知识库备份目录失败: {e}"))?;
    let mut path = dir.join(format!("index.json.bak-{}", utc_stamp(now_ms())));
    if path.exists() {
        path = dir.join(format!(
            "index.json.bak-{}-{}",
            utc_stamp(now_ms()),
            crate::util::random_token(4)
        ));
    }
    let bytes = serde_json::to_vec_pretty(idx).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("写入知识库备份失败: {e}"))?;
    Ok(path)
}

/// 导出当前索引为单个 JSON；元数据只含非敏感设置，不写入 api_key。
pub fn export_bundle(
    data: &Path,
    workspace: &Path,
    arg: &str,
    settings: &Settings,
) -> Result<Value, String> {
    let _guard = INDEX_LOCK.lock().map_err(|_| "知识库锁失效".to_string())?;
    let idx = load(data)?;
    let (path, rel) = resolve_output(workspace, arg)?;
    let existed = path.exists();
    let model = if idx.model.is_empty() {
        settings.model.clone()
    } else {
        idx.model.clone()
    };
    let payload = json!({
        "format": EXPORT_FORMAT,
        "format_version": EXPORT_FORMAT_VERSION,
        "exported_at_ms": now_ms(),
        "app": {
            "name": "FeatherAgent",
            "version": env!("CARGO_PKG_VERSION"),
        },
        // 旧版/外部消费者常用扁平字段；保留嵌套 app 的同时给出可直接读取的版本。
        "app_version": env!("CARGO_PKG_VERSION"),
        "embedding": {
            "provider": settings.provider,
            "model": model,
            "dim": idx.dim,
            "metric": "cosine",
            "normalized": true,
            "chunk_chars": settings.chunk_chars,
            "overlap": settings.overlap,
            "index_version": idx.version,
        },
        "settings": {
            "top_k": settings.top_k,
            "min_score": settings.min_score,
            "timeout_secs": settings.timeout_secs,
        },
        "index": &idx,
    });
    let bytes =
        serde_json::to_vec_pretty(&payload).map_err(|e| format!("编码知识库导出失败: {e}"))?;
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("kb-export.json"),
        crate::util::random_token(4)
    ));
    if let Err(e) = std::fs::write(&tmp, &bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("写入知识库导出失败: {e}"));
    }
    if let Err(e) = crate::util::replace_file(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("替换知识库导出失败: {e}"));
    }
    Ok(json!({
        "path": rel,
        "bytes": bytes.len(),
        "files": idx.files.len(),
        "chunks": idx.chunks.len(),
        "model": model,
        "dim": idx.dim,
        "overwritten": existed,
    }))
}

/// 导入包：接受新版 `{format,index}`、旧版裸 `index.json`，以及常见字段别名。
pub fn import_bundle(data: &Path, workspace: &Path, arg: &str) -> Result<Value, String> {
    let arg = arg.trim();
    let arg = if arg.is_empty() {
        "kb-export.json"
    } else {
        arg
    };
    let (path, rel) = resolve_input(workspace, arg)?;
    let meta = std::fs::metadata(&path).map_err(|e| format!("读取导入文件信息失败: {e}"))?;
    if meta.len() > MAX_IMPORT_BYTES {
        return Err(format!(
            "导入文件超过 {} MiB 上限（{} 字节）",
            MAX_IMPORT_BYTES / 1024 / 1024,
            meta.len()
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("读取导入文件失败: {e}"))?;
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("导入文件不是合法 JSON: {e}"))?;
    let (idx, warnings, embedding, format_version) = parse_import(&value)?;
    let _guard = INDEX_LOCK.lock().map_err(|_| "知识库锁失效".to_string())?;
    let old = load(data)?;
    let backup = if index_path(data).exists() {
        Some(backup_index(data, &old)?)
    } else {
        None
    };
    save(data, &idx)?;
    Ok(json!({
        "path": rel,
        "files": idx.files.len(),
        "chunks": idx.chunks.len(),
        "bytes": idx.files.iter().map(|f| f.bytes).sum::<u64>(),
        "model": idx.model,
        "dim": idx.dim,
        "format_version": format_version,
        "embedding": embedding,
        "backup": backup.map(|p| p.to_string_lossy().into_owned()),
        "warnings": warnings,
    }))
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
            "只允许导入当前项目工作区内的文件：{}",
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

/// 构造 embedding 请求。CPU 分担只对 Ollama 原生生效：
/// - 开启：`num_gpu: 0` 强制向量模型在 CPU 上运行，`keep_alive: -1` 常驻；
/// - 关闭：显式 `num_gpu: 999` 要求全部层上 GPU。不能只省略 `num_gpu`：
///   Ollama 在显存不足时会自动把模型放到 CPU，造成“设置关着、实际在 CPU 慢跑”。
///   显存不够时让 Ollama 直接失败，比静默降级更符合设置。
///
/// OpenAI 兼容端点没有等价参数，validate 会提前拒绝 CPU 分担组合。
fn embed_request(settings: &Settings, text: &str) -> (String, Value) {
    if settings.is_openai() {
        (
            format!("{}/embeddings", settings.base_url),
            json!({"model": settings.model, "input": text}),
        )
    } else {
        let mut body = json!({"model": settings.model, "input": text});
        if settings.cpu_offload {
            body["options"] = json!({"num_gpu": 0});
            body["keep_alive"] = json!(-1);
        } else {
            body["options"] = json!({"num_gpu": 999});
        }
        (format!("{}/api/embed", settings.base_url), body)
    }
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
    let (url, body) = embed_request(settings, text);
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
        let body = r.text();
        let mut msg = format!("向量模型 HTTP {}（{}）: {}", r.status, settings.model, body);
        let lower = body.to_lowercase();
        if !settings.cpu_offload
            && (lower.contains("memory")
                || lower.contains("cuda")
                || lower.contains("gpu")
                || lower.contains("vram")
                || lower.contains("offload"))
        {
            msg.push_str(
                "\nCPU 分担已关闭：已要求 Ollama 把向量模型全部放入 GPU（num_gpu=999）。\
                 显存不足时 Ollama 会直接失败，不会自动改跑 CPU；请释放显存、换更小的向量模型，\
                 或在 kb 插件设置里显式开启 CPU 分担。",
            );
        }
        return Err(msg);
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

/// 清空知识库全部文件与向量块。清空前把旧索引备份到同目录，
/// 便于误操作后用 `/kb-import` 恢复；空知识库不重复备份。
pub fn clear(data: &Path) -> Result<Value, String> {
    let _guard = INDEX_LOCK.lock().map_err(|_| "知识库锁失效".to_string())?;
    let idx = load(data)?;
    if idx.files.is_empty() && idx.chunks.is_empty() {
        return Ok(json!({
            "already_empty": true,
            "files": 0,
            "chunks": 0,
        }));
    }
    let backup = if index_path(data).exists() {
        Some(backup_index(data, &idx)?)
    } else {
        None
    };
    let files = idx.files.len();
    let chunks = idx.chunks.len();
    save(data, &Index::default())?;
    Ok(json!({
        "already_empty": false,
        "files": files,
        "chunks": chunks,
        "backup": backup.map(|p| p.to_string_lossy().into_owned()),
    }))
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
        "kb-clear" => {
            let v = clear(&data)?;
            if v["already_empty"].as_bool() == Some(true) {
                return Ok(json!({"text": "知识库已经为空，无需清空", "cleared": v}));
            }
            let backup = v["backup"]
                .as_str()
                .map(|s| format!("\n旧索引备份：{s}"))
                .unwrap_or_default();
            Ok(json!({
                "text": format!(
                    "已清空知识库：删除 {} 个文件 / {} 块{backup}",
                    v["files"], v["chunks"]
                ),
                "cleared": v,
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
        "kb-export" => {
            let v = export_bundle(&data, &workspace, args, &settings)?;
            Ok(json!({
                "text": format!(
                    "已导出知识库：{}（{} 个文件 / {} 块 / {} 字节；模型 {}，{} 维）\n可用 /kb-import {} 恢复。",
                    v["path"].as_str().unwrap_or(""),
                    v["files"], v["chunks"], v["bytes"],
                    v["model"].as_str().unwrap_or(""), v["dim"],
                    v["path"].as_str().unwrap_or("")
                ),
                "export": v,
            }))
        }
        "kb-import" => {
            let v = import_bundle(&data, &workspace, args)?;
            let warnings = v["warnings"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| format!("\n注意：{s}"))
                        .collect::<String>()
                })
                .unwrap_or_default();
            let backup = v["backup"]
                .as_str()
                .map(|s| format!("\n旧索引备份：{s}"))
                .unwrap_or_default();
            Ok(json!({
                "text": format!(
                    "已导入知识库：{}（{} 个文件 / {} 块 / {} 字节；模型 {}，{} 维）{}{}",
                    v["path"].as_str().unwrap_or(""),
                    v["files"], v["chunks"], v["bytes"],
                    v["model"].as_str().unwrap_or(""), v["dim"],
                    backup, warnings
                ),
                "import": v,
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
    fn cpu_offload_uses_num_gpu_zero_and_keep_alive() {
        let mut s = mock_settings();
        s.provider = "provider-ollama".into();
        s.model = "bge-m3:latest".into();
        s.base_url = "http://127.0.0.1:11434".into();
        s.cpu_offload = true;
        let (url, body) = embed_request(&s, "CPU 分担");
        assert_eq!(url, "http://127.0.0.1:11434/api/embed");
        assert_eq!(body["options"]["num_gpu"], 0);
        assert_eq!(body["keep_alive"], -1);
        assert_eq!(body["model"], "bge-m3:latest");
    }

    #[test]
    fn cpu_offload_off_requires_full_gpu_offload() {
        let mut s = mock_settings();
        s.provider = "provider-ollama".into();
        s.model = "bge-m3:latest".into();
        s.base_url = "http://127.0.0.1:11434".into();
        assert!(!s.cpu_offload, "默认必须是关闭 CPU 分担");
        let (_url, body) = embed_request(&s, "GPU 优先");
        assert_eq!(body["options"]["num_gpu"], 999);
        assert!(
            body.get("keep_alive").is_none(),
            "关闭 CPU 分担时不应带 CPU 常驻参数: {body}"
        );
    }

    #[test]
    fn cpu_offload_rejects_openai_compatible_endpoint() {
        let mut s = mock_settings();
        s.provider = "provider-ollama".into();
        s.base_url = "http://127.0.0.1:11434/v1".into();
        s.cpu_offload = true;
        let err = s.validate().unwrap_err();
        assert!(err.contains("Ollama 原生"), "{err}");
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
    fn clear_backs_up_then_empties_and_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(
            ws.join("notes.md"),
            "清空测试 CLEAR_MARKER，本地向量知识库。",
        )
        .unwrap();
        add_file(d.path(), &ws, "notes.md", &mock_settings()).unwrap();
        assert_eq!(list_files(d.path()).unwrap()["chunks"], 1);

        let cleared = clear(d.path()).unwrap();
        assert_eq!(cleared["files"], 1);
        assert_eq!(cleared["chunks"], 1);
        assert!(cleared["backup"]
            .as_str()
            .unwrap()
            .contains("index.json.bak-"));
        assert_eq!(list_files(d.path()).unwrap()["chunks"], 0);
        assert_eq!(
            list_files(d.path()).unwrap()["files"]
                .as_array()
                .unwrap()
                .len(),
            0
        );

        let again = clear(d.path()).unwrap();
        assert_eq!(again["already_empty"], true);
        assert_eq!(again["files"], 0);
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

    #[test]
    fn export_import_roundtrip_preserves_index_and_metadata() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(
            ws.join("notes.md"),
            "导出导入标记 EXPORT_MARKER，向量知识库。",
        )
        .unwrap();
        let mut settings = mock_settings();
        settings.api_key = "must-not-leak".into();
        add_file(d.path(), &ws, "notes.md", &settings).unwrap();

        let exported = export_bundle(d.path(), &ws, "backup.json", &settings).unwrap();
        assert_eq!(exported["files"], 1);
        assert_eq!(exported["chunks"], 1);
        assert_eq!(exported["model"], "mock-embed");
        let raw = std::fs::read_to_string(ws.join("backup.json")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["format"], "featheragent-kb");
        assert_eq!(parsed["app_version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(parsed["app"]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(parsed["embedding"]["normalized"], true);
        assert!(parsed["embedding"].get("normalization").is_none());
        assert!(!raw.contains("must-not-leak"), "api_key 不得进入导出");

        remove_file(d.path(), "notes.md").unwrap();
        assert_eq!(list_files(d.path()).unwrap()["chunks"], 0);
        let imported = import_bundle(d.path(), &ws, "backup.json").unwrap();
        assert_eq!(imported["files"], 1);
        assert_eq!(imported["chunks"], 1);
        assert_eq!(imported["model"], "mock-embed");
        assert!(imported["backup"]
            .as_str()
            .unwrap()
            .contains("index.json.bak-"));
        let found = search(d.path(), "导出导入标记", 3, &settings).unwrap();
        assert!(!found["hits"].as_array().unwrap().is_empty(), "{found}");
    }

    #[test]
    fn import_accepts_legacy_bare_index_and_normalizes_vectors() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let legacy = json!({
            "version": "1",
            "model": "legacy-embed",
            "dim": 2,
            "embedding": {"normalization": null},
            "files": [{"path": "old.md", "name": "old.md", "bytes": 9, "chunks": 1, "sha256": "abc", "added_ms": 1}],
            "chunks": [{"file": "old.md", "seq": 0, "text": "旧版知识库", "vector": [3.0, 4.0]}]
        });
        std::fs::write(ws.join("legacy.json"), legacy.to_string()).unwrap();
        let imported = import_bundle(d.path(), &ws, "legacy.json").unwrap();
        assert_eq!(imported["files"], 1);
        assert_eq!(imported["dim"], 2);
        assert!(imported["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("旧版")));
        assert_eq!(imported["embedding"]["normalized"], true);
        assert!(imported["embedding"].get("normalization").is_none());
        let idx = load(d.path()).unwrap();
        assert!((idx.chunks[0].vector[0] - 0.6).abs() < 1e-5);
        assert!((idx.chunks[0].vector[1] - 0.8).abs() < 1e-5);
    }

    #[test]
    fn import_rejects_export_path_escape() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let err = export_bundle(d.path(), &ws, "../escape.json", &mock_settings()).unwrap_err();
        assert!(err.contains("工作区"), "{err}");
    }
}
