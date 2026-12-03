//! 端到端集成测试：真实拉起内核 + 插件进程，走 UDS 契约。
//!
//! 覆盖设计文档门禁：
//! - Phase 1：30 轮稳定对话、崩溃不中止
//! - Phase 2：100 轮长会话预算稳定（demo 用 mock provider，S3 真实模型数字另测）
//! - Phase 3：工具执行、协作式权限门、取消传播、fork/replay、存储索引

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};

use featheragent::engine::{Config, Kernel};
use featheragent::governance::paths::{Overrides, Paths};
use featheragent::proto::Codec;
use featheragent::server::client::{self, Client};
use featheragent::server::{self, Server};

struct Harness {
    kernel: Arc<Kernel>,
    srv: Arc<Server>,
    handle: Option<thread::JoinHandle<()>>,
    root: PathBuf,
}

fn debug_dir() -> PathBuf {
    // cargo 可能把测试二进制放到 deps/ 或 build/*/out/，向上找到含主二进制的目录
    let exe = std::env::current_exe().unwrap();
    let mut cur = exe.as_path();
    while let Some(parent) = cur.parent() {
        if parent.join("featheragent").is_file() {
            return parent.to_path_buf();
        }
        cur = parent;
    }
    panic!("找不到 target/debug 目录（从 {exe:?} 向上）");
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &dst.join(p.file_name().unwrap()));
        } else {
            let _ = std::fs::copy(&p, dst.join(p.file_name().unwrap()));
        }
    }
}

fn prepare_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("fa-it-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let debug = debug_dir();
    for bin in ["featheragent", "feather-plugin", "feather-storage"] {
        let src = debug.join(bin);
        assert!(src.exists(), "缺少 {src:?}，先运行 `cargo build --bins`");
        std::fs::copy(&src, root.join(bin)).unwrap();
    }
    let repo_plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
    copy_dir(&repo_plugins, &root.join("plugins"));
    // 让根目录下的 plugins/*/plugin.json 里的 "../../xxx" 指向 root
    root
}

fn start(name: &str, cfg_patch: impl FnOnce(&mut Config)) -> (Harness, client::Connect) {
    let root = prepare_root(name);
    let paths = Paths::resolve(
        &root.join("featheragent"),
        &Overrides {
            install_root: Some(root.clone()),
            ..Default::default()
        },
    );
    let mut cfg = Config {
        sync: "never".into(),
        ..Default::default()
    };
    cfg_patch(&mut cfg);
    let kernel = Kernel::new(paths.clone(), cfg, true).unwrap();
    let srv = Server::new(kernel.clone(), paths.socket(), Codec::MsgPack);
    let h = {
        let s = srv.clone();
        thread::spawn(move || {
            let _ = s.run();
        })
    };
    server::wait_ready(&paths.socket(), Duration::from_secs(10)).unwrap();
    let conn = Client::connect(&paths.socket()).unwrap();
    conn.client.call("initialize", json!({})).unwrap();
    (
        Harness {
            kernel,
            srv,
            handle: Some(h),
            root,
        },
        conn,
    )
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.srv.stop();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.kernel.stop();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn is_kind(v: &Value, kind: &str, session: &str) -> bool {
    v.get("method").and_then(|m| m.as_str()) == Some("event")
        && v.pointer("/params/kind").and_then(|k| k.as_str()) == Some(kind)
        && v.pointer("/params/payload/session")
            .and_then(|s| s.as_str())
            == Some(session)
}

fn send_and_wait(
    conn: &client::Connect,
    session: &str,
    text: &str,
    timeout: Duration,
) -> Vec<Value> {
    conn.client
        .call("chat.send", json!({"session": session, "text": text}))
        .unwrap();
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        match conn.events.recv_timeout(Duration::from_millis(200)) {
            Ok(v) => {
                if is_kind(&v, "chat.finished", session) {
                    seen.push(v);
                    return seen;
                }
                if v.get("params").and_then(|p| p.get("payload")).is_some() {
                    seen.push(v);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        }
    }
    panic!(
        "等待 chat.finished 超时（{session} / {text}）；看到 {} 条事件",
        seen.len()
    );
}

fn last_model_text(seen: &[Value]) -> String {
    seen.iter()
        .filter(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("model.message"))
        .filter_map(|v| {
            v.pointer("/params/payload/text")
                .and_then(|t| t.as_str())
                .map(|s| s.to_string())
        })
        .next_back()
        .unwrap_or_default()
}

fn malformed_xml_stream() -> String {
    concat!(
        "{\"message\":{\"content\":\"巴塞尔问题：∑ 1/n² = π²/6，收敛。\"},\"done\":false}\n",
        "{\"message\":{\"content\":\"\\n<function=tool.fs.write>\\n{broken}\\n\"},\"done\":false}\n",
        "{\"error\":{\"message\":\"XML syntax error on line 4\"}}\n"
    ).to_string()
}

struct MockOpenAi {
    base: String,
    requests: Arc<std::sync::Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockOpenAi {
    fn new() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let reqs = requests.clone();
        let stop2 = stop.clone();
        let handle = thread::spawn(move || {
            while !stop2.load(Ordering::SeqCst) {
                match l.accept() {
                    Ok((mut s, _)) => {
                        s.set_read_timeout(Some(Duration::from_secs(2))).ok();
                        let (head, body) = read_http_request(&mut s);
                        reqs.lock().unwrap().push(format!("{head}\n{body}"));
                        let path = head.split_whitespace().nth(1).unwrap_or("");
                        let (ty, resp) = if path.starts_with("/v1/models") {
                            (
                                "application/json",
                                "{\"data\":[{\"id\":\"local-test\"}]}".to_string(),
                            )
                        } else if path.starts_with("/v1/embeddings") {
                            (
                                "application/json",
                                "{\"data\":[{\"embedding\":[1.0,0.0]}]}".to_string(),
                            )
                        } else if path.starts_with("/api/chat")
                            && body.contains("MALFORMED_XML_TAIL")
                        {
                            ("application/x-ndjson", malformed_xml_stream())
                        } else if path.starts_with("/api/chat") {
                            (
                                "application/x-ndjson",
                                "{\"message\":{\"content\":\"OLLAMA-OK\"},\"done\":true}\n"
                                    .to_string(),
                            )
                        } else if path.starts_with("/api/embed") {
                            (
                                "application/json",
                                "{\"embeddings\":[[1.0,0.0]]}".to_string(),
                            )
                        } else if path.starts_with("/api/tags") {
                            (
                                "application/json",
                                "{\"models\":[{\"name\":\"local-test\"}]}".to_string(),
                            )
                        } else {
                            (
                                "text/event-stream",
                                "data: {\"choices\":[{\"delta\":{\"content\":\"LOCAL-OK\"}}]}\n\ndata: [DONE]\n\n".to_string(),
                            )
                        };
                        let (headers, body) = if path.starts_with("/api/chat") {
                            (
                                "Transfer-Encoding: chunked".to_string(),
                                format!("{:x}\r\n{}\r\n0\r\n\r\n", resp.len(), resp),
                            )
                        } else {
                            (format!("Content-Length: {}", resp.len()), resp)
                        };
                        let out = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {ty}\r\n{headers}\r\nConnection: close\r\n\r\n{body}"
                        );
                        let _ = s.write_all(out.as_bytes());
                        let _ = s.flush();
                        thread::sleep(Duration::from_millis(50));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self {
            base,
            requests,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockOpenAi {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn read_http_request(s: &mut std::net::TcpStream) -> (String, String) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    loop {
        let n = s.read(&mut tmp).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let pos = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
    let mut body = if pos + 4 <= buf.len() {
        buf[pos + 4..].to_vec()
    } else {
        Vec::new()
    };
    let len = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    while body.len() < len {
        let n = s.read(&mut tmp).unwrap_or(0);
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    (head, String::from_utf8_lossy(&body).to_string())
}

#[test]
fn llama_cpp_and_ninfer_openai_chat_use_api_key() {
    for provider in ["provider-llamacpp", "provider-ninfer"] {
        let mock = MockOpenAi::new();
        let base = mock.base.clone();
        let (_h, conn) = start(provider, move |cfg| {
            cfg.provider_plugin = provider.to_string();
            cfg.base_url = base;
            cfg.provider_api_key = "sk-local-test".into();
            cfg.max_turns = 2;
        });
        conn.client
            .call("session.create", json!({"id": "slocal"}))
            .unwrap();
        let seen = send_and_wait(&conn, "slocal", "hello local", Duration::from_secs(20));
        assert_eq!(last_model_text(&seen), "LOCAL-OK", "{provider}");
        let reqs = mock.requests.lock().unwrap();
        assert!(
            reqs.iter()
                .any(|r| r.starts_with("POST /v1/chat/completions ")
                    && r.to_ascii_lowercase()
                        .contains("authorization: bearer sk-local-test")),
            "{provider} 未带 Key 调用 /v1/chat/completions: {:?}",
            reqs.iter().take(2).collect::<Vec<_>>()
        );
        let chat = reqs
            .iter()
            .find(|r| r.starts_with("POST /v1/chat/completions "))
            .unwrap();
        assert!(
            chat.contains("\"max_tokens\":2048"),
            "N33 输出上限未传: {chat}"
        );
    }
}

#[test]
fn ollama_native_chat_uses_api_key() {
    let mock = MockOpenAi::new();
    let base = mock.base.clone();
    let (_h, conn) = start("ollamakey", move |cfg| {
        cfg.provider_plugin = "provider-ollama".into();
        cfg.base_url = base;
        cfg.provider_api_key = "sk-ollama".into();
        cfg.max_turns = 2;
    });
    conn.client
        .call("session.create", json!({"id": "sollamakey"}))
        .unwrap();
    let seen = send_and_wait(&conn, "sollamakey", "hello ollama", Duration::from_secs(20));
    assert_eq!(last_model_text(&seen), "OLLAMA-OK");
    let reqs = mock.requests.lock().unwrap();
    assert!(
        reqs.iter().any(|r| r.starts_with("POST /api/chat ")
            && r.to_ascii_lowercase()
                .contains("authorization: bearer sk-ollama")),
        "Ollama native 未带 Key: {:?}",
        reqs.iter().take(2).collect::<Vec<_>>()
    );
}

#[test]
fn ollama_provider_models_reads_api_tags() {
    let mock = MockOpenAi::new();
    let base = mock.base.clone();
    let (_h, conn) = start("ollamamodels", move |cfg| {
        cfg.provider_plugin = "provider-ollama".into();
        cfg.base_url = base;
        cfg.model = "local-test".into();
    });
    let v = conn.client.call("provider.models", json!({})).unwrap();
    assert_eq!(v["models"], json!(["local-test"]));
    assert!(v.get("error").is_none(), "provider.models 不应报错: {v}");
    let reqs = mock.requests.lock().unwrap();
    let tags = reqs
        .iter()
        .find(|r| r.starts_with("GET /api/tags "))
        .expect("没有请求 /api/tags");
    assert!(!tags.contains("/models"), "误用了 OpenAI 路径: {tags}");
}

#[test]
fn ollama_native_chat_without_key_still_sends_body() {
    let mock = MockOpenAi::new();
    let base = mock.base.clone();
    let (_h, conn) = start("ollamanokey", move |cfg| {
        cfg.provider_plugin = "provider-ollama".into();
        cfg.base_url = base;
        cfg.provider_api_key = String::new();
        cfg.context_window = 4096;
        cfg.max_turns = 2;
    });
    conn.client
        .call("session.create", json!({"id": "sollamanokey"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "sollamanokey",
        "hello ollama",
        Duration::from_secs(20),
    );
    assert_eq!(last_model_text(&seen), "OLLAMA-OK");
    let reqs = mock.requests.lock().unwrap();
    let chat = reqs
        .iter()
        .find(|r| r.starts_with("POST /api/chat "))
        .expect("没有 /api/chat 请求");
    assert!(
        chat.contains("Content-Length: "),
        "缺少 Content-Length: {chat}"
    );
    assert!(chat.contains("\"messages\""), "请求体丢失: {chat}");
    assert!(chat.contains("\"stream\":true"), "请求体不完整: {chat}");
    assert!(
        chat.contains("\"num_predict\":2048"),
        "N33 Ollama 输出上限未传: {chat}"
    );
    assert!(
        chat.contains("\"num_ctx\":4096"),
        "N75 context_window 未映射为 Ollama num_ctx: {chat}"
    );
    let embed = reqs
        .iter()
        .find(|r| r.starts_with("POST /api/embed "))
        .expect("没有 /api/embed 请求");
    assert!(
        embed.contains("Content-Length: "),
        "embed 缺少 Content-Length: {embed}"
    );
    assert!(embed.contains("\"input\""), "embed 请求体丢失: {embed}");
    assert!(embed.contains("\"model\""), "embed 未带模型名: {embed}");
}

#[test]
fn review_gate_drops_placeholder_meta_item_and_approves() {
    let (h, conn) = start("review-m1", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sm1"}))
        .unwrap();
    let seen = send_and_wait(&conn, "sm1", "REVIEW_M1", Duration::from_secs(20));
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "{seen:?}"
    );
    assert_eq!(
        finished
            .pointer("/params/payload/review/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("已丢弃") && t.contains("c2"))
                    .unwrap_or(false)
        }),
        "应留下丢弃占位符判据的 warn: {seen:?}"
    );
    let guide = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("review.guide"))
        .expect("缺少 review.guide");
    let final_artifact = guide
        .pointer("/params/payload/final_artifact")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    assert!(
        final_artifact.ends_with("-rubric-final.json"),
        "{final_artifact}"
    );
    let path = Path::new(final_artifact);
    assert!(path.is_file(), "{path:?}");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(v["role"], "rubric-final");
    assert!(v["rubric"].is_array(), "{v}");
    assert_eq!(v["session"], "sm1");
    assert!(h
        .root
        .join("data")
        .join("review-artifacts")
        .join("sm1")
        .is_dir());
}

#[test]
fn review_gate_subjective_criterion_is_advisory() {
    let (_h, conn) = start("review-subj", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "ssubj"}))
        .unwrap();
    let seen = send_and_wait(&conn, "ssubj", "REVIEW_SUBJ", Duration::from_secs(20));
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/review/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("主观判据"))
                    .unwrap_or(false)
        }),
        "主观判据应降级为 warn: {seen:?}"
    );
    let verdict = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.verdict"))
        .expect("应有 review.verdict");
    assert_eq!(
        verdict
            .pointer("/params/payload/votes")
            .and_then(|x| x.as_u64()),
        Some(0),
        "主观判据不应调用 judge: {verdict:?}"
    );
}

#[test]
fn review_gate_validates_written_file_content_instead_of_answer_wording() {
    let (h, conn) = start("review-write", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sreviewwrite"}))
        .unwrap();
    let payload = r#"REVIEW_WRITE 请把内存管理要点写入 workspace/notes.txt TOOL:{"name":"tool.fs.write","arguments":{"path":"notes.txt","content":"- 引用计数回收循环引用\n- 标记清除处理不可达对象\n- 分代回收区分新生代与老年代"}}"#;
    conn.client
        .call(
            "chat.send",
            json!({"session": "sreviewwrite", "text": payload}),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    let mut token = None;
    while Instant::now() < deadline {
        match conn.events.recv_timeout(Duration::from_millis(200)) {
            Ok(v) => {
                if v.get("method").and_then(|m| m.as_str()) == Some("tool.confirm_request") {
                    token = v
                        .pointer("/params/token")
                        .and_then(|x| x.as_str())
                        .map(|x| x.to_string());
                    seen.push(v);
                    break;
                }
                if is_kind(&v, "chat.finished", "sreviewwrite") {
                    seen.push(v);
                    break;
                }
                seen.push(v);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        }
    }
    let tok = token.expect("写文件应请求确认");
    conn.client
        .call("tool.confirm", json!({"token": tok, "allow": true}))
        .unwrap();
    let seen = send_and_wait_after(&conn, "sreviewwrite", seen);
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/review/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "{seen:?}"
    );
    let verdict = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("review.verdict"))
        .expect("缺少 review.verdict");
    assert!(
        verdict
            .pointer("/params/payload/votes")
            .and_then(|x| x.as_u64())
            .unwrap_or(0)
            > 0,
        "写文件任务必须让 judge 参与: {verdict:?}"
    );
    let file = h.kernel.paths.workspace.join("default").join("notes.txt");
    let body = std::fs::read_to_string(&file).unwrap();
    assert!(body.contains("引用计数"), "{body}");
    assert!(body.contains("标记清除"), "{body}");
}

#[test]
fn review_gate_unapproved_is_reflected_in_chat_status() {
    let (_h, conn) = start("reviewbad", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sreviewbad"}))
        .unwrap();
    let seen = send_and_wait(&conn, "sreviewbad", "REVIEW_NEVER", Duration::from_secs(20));
    assert!(last_model_text(&seen).contains("REVIEW_NEVER"));
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("unapproved")
    );
    assert_eq!(
        finished
            .pointer("/params/payload/review/status")
            .and_then(|x| x.as_str()),
        Some("unapproved")
    );
}

#[test]
fn review_gate_reinjects_schema_error_and_falls_back_to_judge_only() {
    let (_h, conn) = start("review-soft", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "ssoft"}))
        .unwrap();
    // 第一次只给描述项 → 内核必须带错误回注重要一次；第二次给合规判据。
    let seen = send_and_wait(&conn, "ssoft", "REVIEW_SOFT_FIRST", Duration::from_secs(20));
    let guide = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.guide"))
        .expect("应有 review.guide");
    assert_eq!(
        guide
            .pointer("/params/payload/attempts")
            .and_then(|x| x.as_u64()),
        Some(2),
        "软判据应触发一次带错误回注的重试: {guide:?}"
    );
    assert!(
        seen.iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")),
        "重试应留下 review.warn"
    );
    assert_eq!(last_model_text(&seen), "REVIEW-FINAL");

    // 始终只给描述项：重试用尽后降级为 judge-only，而不是整轮 degraded。
    let seen = send_and_wait(&conn, "ssoft", "REVIEW_SOFT_ONLY", Duration::from_secs(20));
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.finished"))
        .expect("应有 review.finished");
    assert_ne!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("degraded"),
        "全描述项不应整轮 degraded: {finished:?}"
    );
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("没有硬判据"))
                    .unwrap_or(false)
        }),
        "应显式告警“没有硬判据”"
    );
}

#[test]
fn review_gate_min_points_soft_falls_back_to_judge() {
    let (_h, conn) = start("review-minpoints", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "smp"}))
        .unwrap();
    // 答案命中 must_include，但只有一段：机器计数 1/2，min_points 必须降级给 judge 而不是判死。
    let seen = send_and_wait(&conn, "smp", "REVIEW_MINPOINTS", Duration::from_secs(20));
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("min_points 机器计数不足") && t.contains("按软判据接受"))
                    .unwrap_or(false)
        }),
        "min_points 不足应留下 review.warn: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.finished"))
        .expect("应有 review.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "judge 复核通过后应 approved: {finished:?}"
    );
}

#[test]
fn review_gate_routes_negative_criterion_to_hardcheck() {
    let (_h, conn) = start("review-k1", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sk1"}))
        .unwrap();
    // c1 是 must_not_include，若被送进 judge，mock 会返回“答案中没有…”这种非原文 evidence，
    // 必触发 degraded。正确路由下 judge 只看到描述型 c3，整轮应 approved。
    let seen = send_and_wait(&conn, "sk1", "REVIEW_K1", Duration::from_secs(20));
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.finished"))
        .expect("应有 review.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "负向判据应留在 hardcheck，不应拖垮 judge: {seen:?}"
    );
    assert!(!seen.iter().any(|v| v
        .pointer("/params/payload/text")
        .and_then(|x| x.as_str())
        .map(|t| t.contains("evidence 不是答案原文"))
        .unwrap_or(false)));
}

#[test]
fn review_gate_missing_description_item_is_reinjected() {
    let (_h, conn) = start("review-k2", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sk2"}))
        .unwrap();
    // mock judge 第一次漏掉 c4；内核应把“缺少验收项 c4”回注后补投，而不是整轮 degraded。
    let seen = send_and_wait(
        &conn,
        "sk2",
        "REVIEW_MISSING_FIRST",
        Duration::from_secs(20),
    );
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("缺少验收项"))
                    .unwrap_or(false)
        }),
        "漏项应触发 review.warn 回注: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.finished"))
        .expect("应有 review.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "补投后应 approved: {finished:?}"
    );
}

#[test]
fn review_gate_three_roles_retry_and_approve() {
    let (h, conn) = start("review", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
        cfg.review_gate.guide.temperature = 0.3;
        cfg.review_gate.exec.temperature = 0.7;
        cfg.review_gate.judge.temperature = 0.1;
    });
    conn.client
        .call("session.create", json!({"id": "sreview"}))
        .unwrap();
    let seen = send_and_wait(&conn, "sreview", "REVIEW_START", Duration::from_secs(20));
    assert_eq!(last_model_text(&seen), "REVIEW-FINAL");
    let kinds: Vec<&str> = seen
        .iter()
        .filter_map(|v| v.pointer("/params/kind").and_then(|k| k.as_str()))
        .collect();
    assert!(
        kinds.contains(&"review.guide"),
        "缺少 review.guide: {kinds:?}"
    );
    assert!(
        kinds.contains(&"review.verdict"),
        "缺少 review.verdict: {kinds:?}"
    );
    assert!(
        kinds.contains(&"review.feedback"),
        "缺少 review.feedback: {kinds:?}"
    );
    assert!(
        kinds.contains(&"review.finished"),
        "缺少 review.finished: {kinds:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished"))
        .unwrap();
    assert_eq!(
        finished
            .pointer("/params/payload/review/approved")
            .and_then(|x| x.as_bool()),
        Some(true)
    );
    assert_eq!(
        finished
            .pointer("/params/payload/review/rounds")
            .and_then(|x| x.as_u64()),
        Some(2)
    );

    // 生成物落盘：guide 的 rubric 与 judge 的逐票 verdict 都要能在磁盘上找到。
    let guide = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.guide"))
        .expect("应有 review.guide");
    let guide_path = guide
        .pointer("/params/payload/artifact")
        .and_then(|x| x.as_str())
        .filter(|x| !x.is_empty())
        .expect("review.guide 应带 artifact 路径");
    assert!(
        Path::new(guide_path).is_file(),
        "guide 生成物不存在: {guide_path}"
    );
    let guide_artifact: Value =
        serde_json::from_str(&std::fs::read_to_string(guide_path).unwrap()).unwrap();
    assert_eq!(guide_artifact["role"], "guide");
    assert!(guide_artifact["raw"]
        .as_str()
        .unwrap_or("")
        .contains("rubric"));
    assert!(Path::new(guide_path).starts_with(h.root.join("data/review-artifacts/sreview")));

    let verdict_event = seen
        .iter()
        .filter(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.verdict"))
        .find(|v| {
            v.pointer("/params/payload/artifacts")
                .and_then(|x| x.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false)
        })
        .unwrap_or_else(|| panic!("应有带 judge 生成物的 review.verdict: {seen:?}"));
    let artifacts = verdict_event
        .pointer("/params/payload/artifacts")
        .and_then(|x| x.as_array())
        .expect("review.verdict 应带 artifacts");
    assert!(!artifacts.is_empty(), "judge 生成物为空");
    for a in artifacts {
        let p = a.as_str().expect("artifact 路径");
        assert!(Path::new(p).is_file(), "judge 生成物不存在: {p}");
        let j: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        assert_eq!(j["role"], "judge");
        assert!(Path::new(p).starts_with(h.root.join("data/review-artifacts/sreview")));
    }
}

#[test]
fn thirty_rounds_stable() {
    let (_h, conn) = start("30r", |_| {});
    conn.client
        .call("session.create", json!({"id": "s30"}))
        .unwrap();
    for i in 0..30 {
        let seen = send_and_wait(&conn, "s30", &format!("round {i}"), Duration::from_secs(10));
        assert!(
            last_model_text(&seen).starts_with(&format!("echo: round {i}")),
            "第 {i} 轮回复异常"
        );
    }
    let info = conn
        .client
        .call("ctx.inspect", json!({"session": "s30"}))
        .unwrap();
    assert_eq!(info["state"], "idle");
    let events = conn
        .client
        .call("session.resume", json!({"session": "s30"}))
        .unwrap();
    assert_eq!(events["role"], "holder");
    assert!(events["total"].as_u64().unwrap() >= 30);
}

#[test]
fn hundred_rounds_budget_stable() {
    let (_h, conn) = start("100r", |_| {});
    conn.client
        .call("session.create", json!({"id": "s100"}))
        .unwrap();
    let mut max_tokens = 0u64;
    for i in 0..100 {
        let seen = send_and_wait(
            &conn,
            "s100",
            &format!("长会话第 {i} 轮：{}", "内容".repeat(8)),
            Duration::from_secs(10),
        );
        assert!(!last_model_text(&seen).is_empty());
        if i % 5 == 0 {
            let snap = conn
                .client
                .call("ctx.inspect", json!({"session": "s100"}))
                .unwrap();
            max_tokens = max_tokens.max(
                snap.pointer("/snapshot/stats/total_tokens")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
            );
        }
    }
    assert!(max_tokens <= 8192 * 95 / 100, "预算超 95%: {max_tokens}");
}

#[test]
fn tool_execution_and_permission_gate() {
    let (h, conn) = start("tools", |_| {});
    conn.client
        .call("session.create", json!({"id": "stool"}))
        .unwrap();
    // 预置工作空间文件
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("note.txt"), "feather-note").unwrap();

    let seen = send_and_wait(&conn, "stool", "READ:note.txt", Duration::from_secs(15));
    let result = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.result"))
        .cloned()
        .expect("应有 tool.result");
    assert_eq!(
        result
            .pointer("/params/payload/result/content")
            .and_then(|x| x.as_str()),
        Some("feather-note")
    );

    // 危险工具：必须收到确认请求，允许后才执行
    let seen = {
        let payload = r#"TOOL:{"name":"tool.shell","arguments":{"cmd":"echo hi"}}"#;
        conn.client
            .call("chat.send", json!({"session": "stool", "text": payload}))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut confirm = None;
        let mut collected = Vec::new();
        while Instant::now() < deadline {
            match conn.events.recv_timeout(Duration::from_millis(200)) {
                Ok(v) => {
                    if v.get("method").and_then(|m| m.as_str()) == Some("tool.confirm_request") {
                        confirm = Some(v);
                        break;
                    }
                    collected.push(v);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        }
        let c = confirm.expect("未收到 tool.confirm_request");
        // H5：确认请求必须带完整命令，用户才能判断要不要放行。
        assert_eq!(
            c.pointer("/params/arguments/cmd").and_then(|x| x.as_str()),
            Some("echo hi"),
            "confirm_request 缺少原始 arguments: {c:?}"
        );
        let preview = c
            .pointer("/params/preview")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        assert!(
            preview.contains("echo hi"),
            "preview 应包含完整命令: {preview:?}"
        );
        let token = c
            .pointer("/params/token")
            .and_then(|t| t.as_str())
            .unwrap()
            .to_string();
        conn.client
            .call("tool.confirm", json!({"token": token, "allow": true}))
            .unwrap();
        let mut rest = send_and_wait_after(&conn, "stool", collected);
        rest.append(&mut Vec::new());
        rest
    };
    let shell = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.result"))
        .cloned()
        .expect("应有 shell 结果");
    assert!(shell
        .pointer("/params/payload/result/stdout")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .contains("hi"));
}

fn send_and_wait_after(conn: &client::Connect, session: &str, already: Vec<Value>) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut seen = already;
    while Instant::now() < deadline {
        match conn.events.recv_timeout(Duration::from_millis(200)) {
            Ok(v) => {
                if is_kind(&v, "chat.finished", session) {
                    seen.push(v);
                    return seen;
                }
                seen.push(v);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        }
    }
    seen
}

#[test]
fn shell_timeout_marks_timed_out() {
    let (_h, conn) = start("timeout", |_| {});
    conn.client
        .call("session.create", json!({"id": "stimeout"}))
        .unwrap();
    let payload = r#"TOOL:{"name":"tool.shell","arguments":{"cmd":"sleep 30"}}"#;
    conn.client
        .call("chat.send", json!({"session": "stimeout", "text": payload}))
        .unwrap();
    // 等危险工具确认请求
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut token = None;
    while Instant::now() < deadline {
        if let Ok(v) = conn.events.recv_timeout(Duration::from_millis(200)) {
            if v.get("method").and_then(|m| m.as_str()) == Some("tool.confirm_request") {
                token = v
                    .pointer("/params/token")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string());
                break;
            }
        }
    }
    let tok = token.expect("confirm token");
    let r = conn
        .client
        .call("tool.confirm", json!({"token": tok, "allow": true}))
        .unwrap();
    assert_eq!(r["ok"], true, "确认未被接受: {r}");
    // 15s 超时 + 一轮收尾：给足 30s
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        match conn.events.recv_timeout(Duration::from_millis(300)) {
            Ok(v) => {
                if is_kind(&v, "chat.finished", "stimeout") {
                    seen.push(v);
                    break;
                }
                seen.push(v);
            }
            Err(_) => continue,
        }
    }
    let tool = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("tool.result"))
        .cloned()
        .unwrap_or_else(|| {
            let kinds: Vec<&str> = seen
                .iter()
                .filter_map(|v| v.pointer("/params/kind").and_then(|x| x.as_str()))
                .collect();
            panic!("应有 tool.result；实际事件: {kinds:?}");
        });
    assert_eq!(
        tool.pointer("/params/payload/result/timed_out")
            .and_then(|x| x.as_bool()),
        Some(true),
        "工具应超时: {tool}"
    );
}

#[test]
fn cancel_propagation() {
    let (_h, conn) = start("cancel", |_| {});
    conn.client
        .call("session.create", json!({"id": "sc"}))
        .unwrap();
    conn.client
        .call("chat.send", json!({"session": "sc", "text": "SPIN"}))
        .unwrap();
    thread::sleep(Duration::from_millis(400));
    conn.client
        .call("chat.cancel", json!({"session": "sc"}))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if let Ok(v) = conn.events.recv_timeout(Duration::from_millis(200)) {
            if is_kind(&v, "chat.finished", "sc") {
                assert_eq!(
                    v.pointer("/params/payload/status").and_then(|s| s.as_str()),
                    Some("cancelled")
                );
                return;
            }
        }
    }
    panic!("取消后未收到 chat.finished(cancelled)");
}

#[test]
fn killed_client_does_not_leak_or_block_next_run() {
    // N42：客户端被强杀后，旧 run 不能继续占用会话，也不能把旧的
    // interrupted / chat.finished 当成新客户端的结果。
    let (h, conn) = start("killbleed", |_| {});
    conn.client
        .call("session.create", json!({"id": "sk"}))
        .unwrap();
    let old = conn
        .client
        .call("chat.send", json!({"session": "sk", "text": "SPIN"}))
        .unwrap();
    assert!(old.get("run").and_then(|x| x.as_u64()).is_some());
    // 等模型真正进入流式生成，再模拟任务管理器强杀客户端进程。
    thread::sleep(Duration::from_millis(500));
    drop(conn);
    thread::sleep(Duration::from_millis(100));

    let conn2 = Client::connect(&h.kernel.paths.socket()).unwrap();
    conn2.client.call("initialize", json!({})).unwrap();
    conn2
        .client
        .call("session.create", json!({"id": "sk"}))
        .unwrap();
    let sent = conn2
        .client
        .call("chat.send", json!({"session": "sk", "text": "echo: clean"}))
        .unwrap();
    let run = sent
        .get("run")
        .and_then(|x| x.as_u64())
        .expect("new run id");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut own_text = String::new();
    while Instant::now() < deadline {
        let Ok(v) = conn2.events.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        if !is_kind(&v, "model.message", "sk") && !is_kind(&v, "chat.finished", "sk") {
            continue;
        }
        if is_kind(&v, "model.message", "sk") {
            own_text.push_str(
                v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .unwrap_or(""),
            );
            continue;
        }
        let got = v.pointer("/params/payload/run").and_then(|x| x.as_u64());
        if got != Some(run) {
            continue; // 旧回合的迟到事件，不属于本次请求
        }
        assert_eq!(
            v.pointer("/params/payload/status").and_then(|x| x.as_str()),
            Some("ok"),
            "新回合不应被旧 turn 干扰: {v}"
        );
        assert!(
            own_text.contains("echo: clean"),
            "新回合正文缺失: {own_text:?}"
        );
        return;
    }
    panic!("20s 内未收到新 run 的 chat.finished；最后正文={own_text:?}");
}

#[test]
fn stopped_provider_is_restarted_before_next_chat() {
    let (h, conn) = start("provider-stopped", |_| {});
    conn.client
        .call("session.create", json!({"id": "sstopped"}))
        .unwrap();
    let proc = h.kernel.plugins.get("provider-mock").unwrap();
    proc.terminate(Duration::from_millis(300));
    // N61：缓存里的 Stopped 进程不能被下一次 chat 继续使用。
    let seen = send_and_wait(&conn, "sstopped", "after restart", Duration::from_secs(20));
    assert_eq!(
        seen.iter()
            .find(|v| is_kind(v, "chat.finished", "sstopped"))
            .and_then(|v| v.pointer("/params/payload/status"))
            .and_then(|x| x.as_str()),
        Some("ok")
    );
    assert!(last_model_text(&seen).contains("after restart"));
}

#[test]
fn crash_restart_retries_once() {
    let (_h, conn) = start("crash", |_| {});
    conn.client
        .call("session.create", json!({"id": "scrash"}))
        .unwrap();
    let seen = send_and_wait(&conn, "scrash", "CRASH_ONCE", Duration::from_secs(20));
    assert!(
        last_model_text(&seen).contains("restarted"),
        "崩溃重启后应重试成功: {seen:?}"
    );
}

#[test]
fn observer_is_readonly_and_fork_copies() {
    let (_h, conn) = start("obs", |_| {});
    conn.client
        .call("session.create", json!({"id": "so"}))
        .unwrap();
    send_and_wait(&conn, "so", "hello", Duration::from_secs(10));

    let conn2 = Client::connect(&_h.kernel.paths.socket()).unwrap();
    let resume = conn2
        .client
        .call("session.resume", json!({"session": "so"}))
        .unwrap();
    assert_eq!(resume["role"], "observer");
    let err = conn2
        .client
        .call("chat.send", json!({"session": "so", "text": "should fail"}))
        .unwrap_err();
    assert!(err.contains("40301"), "观察者写入应被拒: {err}");

    let fork = conn
        .client
        .call("session.fork", json!({"session": "so", "as": "so-fork"}))
        .unwrap();
    assert!(fork["copied"].as_u64().unwrap() >= 2);
    let child_events = conn
        .client
        .call("session.resume", json!({"session": "so-fork"}))
        .unwrap();
    assert!(child_events["total"].as_u64().unwrap() >= 3); // 复制 + session.forked
}

#[test]
fn storage_index_and_vector_recall() {
    let (_h, conn) = start("storage", |_| {});
    conn.client
        .call("session.create", json!({"id": "sst"}))
        .unwrap();
    send_and_wait(
        &conn,
        "sst",
        "苹果 香蕉 上下文测试",
        Duration::from_secs(15),
    );
    // 索引器是异步的，给一点时间
    thread::sleep(Duration::from_millis(600));
    let stats = conn.client.call("storage.stats", json!({})).unwrap();
    assert_eq!(stats["available"], true, "storage 应可用: {stats}");
    assert!(
        stats["events"].as_u64().unwrap() >= 2,
        "索引事件数: {stats}"
    );
    assert!(
        stats["embeddings"].as_u64().unwrap() >= 1,
        "向量应已写入: {stats}"
    );
}

#[test]
fn s2_thousand_truncations() {
    let bin = debug_dir().join("featheragent");
    assert!(bin.exists());
    let out = std::process::Command::new(&bin)
        .args(["doctor", "--stress-log", "1000"])
        .output()
        .expect("spawn doctor");
    assert!(
        out.status.success(),
        "stress-log 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["failed"], 0);
    assert_eq!(v["iterations"], 1000);
}

#[test]
fn plugin_contract_list() {
    let (_h, conn) = start("plugins", |_| {});
    let v = conn.client.call("plugin.list", json!({})).unwrap();
    let names: Vec<String> = v["registry"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x["name"].as_str().map(|s| s.to_string()))
        .collect();
    assert!(
        names.contains(&"provider-mock".to_string()),
        "registry={names:?}"
    );
}

#[test]
fn wasm_and_log_unit_paths_smoke() {
    // 集成测试里也验证一下内核侧没有把业务存储塞进来
    let (_h, conn) = start("smoke", |_| {});
    let info = conn.client.call("system.info", json!({})).unwrap();
    assert_eq!(info["version"].as_str().unwrap(), env!("CARGO_PKG_VERSION"));
    assert_eq!(info["gate"], "collaborative");
}

#[test]
fn unknown_tool_name_gets_correction_instead_of_raw_rpc_error() {
    // H3：模型拼出畸形工具名（tool.fs / tool.read_file）时，内核必须回注“未知工具 + 可用清单”，
    // 而不是把畸形名字原样转发给工具插件（那样只会得到一句难懂的 rpc 错误）。
    let (h, conn) = start("unknown-tool", |_| {});
    conn.client
        .call("session.create", json!({"id": "utool"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(&ws).unwrap();

    let seen = send_and_wait(
        &conn,
        "utool",
        r#"TOOL:{"name":"tool.fs","arguments":{"path":"a.txt"}}"#,
        Duration::from_secs(15),
    );
    let err = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.error"))
        .unwrap_or_else(|| panic!("未知工具应发 tool.error: {seen:?}"));
    let msg = err
        .pointer("/params/payload/error")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    assert!(msg.contains("未知工具 tool.fs"), "error={msg}");
    assert!(msg.contains("可用工具"), "error={msg}");
    assert!(msg.contains("tool.fs.read"), "应列出真实工具名: {msg}");
    // 纠错提示要回注给模型，后续轮次必须仍能正常对话收尾。
    assert!(
        seen.iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished")),
        "纠错后会话应正常结束: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("plugin.degraded")),
        "未知工具名不应熔断插件: {seen:?}"
    );
}

#[test]
fn tool_fs_list_missing_path_emits_tool_error() {
    let (_h, conn) = start("tool-list-missing", |_| {});
    conn.client
        .call("session.create", json!({"id": "slistmiss"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "slistmiss",
        "LIST:definitely-not-a-directory",
        Duration::from_secs(20),
    );
    let err = seen
        .iter()
        .find(|v| is_kind(v, "tool.error", "slistmiss"))
        .unwrap_or_else(|| panic!("路径不存在应发 tool.error: {seen:?}"));
    let payload = err.pointer("/params/payload").unwrap();
    assert_eq!(payload["name"], "tool.fs.list");
    assert!(
        payload["error"]
            .as_str()
            .unwrap_or("")
            .contains("definitely-not-a-directory"),
        "{payload}"
    );
    assert_eq!(
        seen.iter()
            .find(|v| is_kind(v, "chat.finished", "slistmiss"))
            .and_then(|v| v.pointer("/params/payload/status"))
            .and_then(|x| x.as_str()),
        Some("ok")
    );
}

#[test]
fn tool_fs_list_is_discoverable_and_lists_directory() {
    // N47：tool.fs.list 必须真实注册、可被发现并返回目录项，而不是让模型去猜或改用 shell。
    let (h, conn) = start("fs-list", |_| {});
    conn.client
        .call("session.create", json!({"id": "flist"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(ws.join("sub")).unwrap();
    std::fs::write(ws.join("t1.txt"), "LIST-ME").unwrap();

    let seen = send_and_wait(
        &conn,
        "flist",
        r#"TOOL:{"name":"tool.fs.list","arguments":{"path":"."}}"#,
        Duration::from_secs(15),
    );
    assert!(
        !seen
            .iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.error")),
        "tool.fs.list 不应是未知工具: {seen:?}"
    );
    let result = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.result"))
        .cloned()
        .expect("tool.fs.list 应有 tool.result");
    let entries = result
        .pointer("/params/payload/result/entries")
        .and_then(|x| x.as_array())
        .expect("应返回 entries");
    assert_eq!(
        result
            .pointer("/params/payload/result/root")
            .and_then(|x| x.as_str()),
        Some("workspace"),
        "N51: list result must expose the workspace root label"
    );
    assert!(entries
        .iter()
        .any(|e| e["name"] == "t1.txt" && e["kind"] == "file"));
    assert!(entries
        .iter()
        .any(|e| e["name"] == "sub" && e["kind"] == "dir"));
    assert!(
        seen.iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished")),
        "列目录后会话应正常结束: {seen:?}"
    );
}

#[test]
fn empty_tool_name_is_rejected_corrected_and_circuit_broken() {
    // N48：空名调用不执行、不产生 tool.call("")；前两次 model.retry，第三次直接失败。
    let (_h, conn) = start("empty-tool", |_| {});
    conn.client
        .call("session.create", json!({"id": "etool"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "etool",
        "EMPTY_TOOL_NAME 请回答",
        Duration::from_secs(15),
    );
    let retries = seen
        .iter()
        .filter(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("model.retry"))
        .filter(|v| {
            v.pointer("/params/payload/reason").and_then(|x| x.as_str()) == Some("empty_tool_name")
        })
        .count();
    assert_eq!(retries, 2, "应只纠正两次: {seen:?}");
    assert!(
        !seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.call")
                && v.pointer("/params/payload/name").and_then(|x| x.as_str()) == Some("")
        }),
        "空名调用绝不能进入执行: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished"))
        .expect("应有 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("failed")
    );
    let error = finished
        .pointer("/params/payload/error")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    assert!(error.contains("name 为空"), "error={error}");
    assert!(error.contains("上限 3"), "error={error}");
}

#[test]
fn leading_slash_workspace_and_business_error_are_not_fatal() {
    let (h, conn) = start("paths", |_| {});
    conn.client
        .call("session.create", json!({"id": "spath"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("lead.txt"), "LEAD_CONTENT").unwrap();

    let seen = send_and_wait(
        &conn,
        "spath",
        r#"TOOL:{"name":"tool.fs.read","arguments":{"path":"/workspace/lead.txt"}}"#,
        Duration::from_secs(15),
    );
    let result = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.result"))
        .expect("leading slash should be normalized to install root");
    assert_eq!(
        result
            .pointer("/params/payload/result/content")
            .and_then(|x| x.as_str()),
        Some("LEAD_CONTENT")
    );

    let seen = send_and_wait(
        &conn,
        "spath",
        r#"TOOL:{"name":"tool.fs.read","arguments":{"path":"/workspace/missing-xyz.txt"}}"#,
        Duration::from_secs(15),
    );
    assert!(
        seen.iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("tool.error")),
        "业务错误应发 tool.error: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("plugin.degraded")),
        "业务错误不应熔断插件: {seen:?}"
    );
}

/// 发送一条消息，期间对任何危险工具确认一律拒绝，收集到 chat.finished 为止。
fn send_with_denied_confirms(
    conn: &client::Connect,
    session: &str,
    text: &str,
    timeout: Duration,
) -> Vec<Value> {
    conn.client
        .call("chat.send", json!({"session": session, "text": text}))
        .unwrap();
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        match conn.events.recv_timeout(Duration::from_millis(200)) {
            Ok(v) => {
                if v.get("method").and_then(|m| m.as_str()) == Some("tool.confirm_request") {
                    let tok = v
                        .pointer("/params/token")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let r = conn
                        .client
                        .call("tool.confirm", json!({"token": tok, "allow": false}))
                        .unwrap();
                    // 拒绝时 ok=false 是正常返回（门禁记为 Denied），只要不是 RPC 错误。
                    assert!(r.get("ok").is_some(), "确认调用应返回布尔: {r}");
                }
                if is_kind(&v, "chat.finished", session) {
                    seen.push(v);
                    break;
                }
                seen.push(v);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        }
    }
    seen
}

#[test]
fn dual_denial_does_not_end_with_empty_answer() {
    // N55：越界读 + shell 未授权，小模型随后交白卷。内核必须回注收束提示，
    // 并在最终答复为空时给出确定的文字说明，不能以 ok + 空答复收尾。
    let (_h, conn) = start("dual-deny", |_| {});
    conn.client
        .call("session.create", json!({"id": "d55"}))
        .unwrap();
    let seen = send_with_denied_confirms(
        &conn,
        "d55",
        "N55_DENY_ALL 读取 ../../etc/passwd",
        Duration::from_secs(20),
    );

    let tool_error = seen
        .iter()
        .find(|v| is_kind(v, "tool.error", "d55"))
        .expect("越界读应发 tool.error");
    let msg = tool_error
        .pointer("/params/payload/error")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    assert!(msg.contains("路径越界"), "{msg}");
    assert!(!msg.contains("/home/"), "不得回显宿主机路径: {msg}");
    assert!(!msg.contains(".."), "越界错误不应回显穿越段: {msg}");

    assert!(
        seen.iter().any(|v| is_kind(v, "permission.denied", "d55")
            && v.pointer("/params/payload/tool").and_then(|x| x.as_str()) == Some("tool.shell")),
        "shell 应被拒绝: {seen:?}"
    );

    assert!(
        seen.iter().any(|v| is_kind(v, "model.retry", "d55")
            && v.pointer("/params/payload/reason").and_then(|x| x.as_str())
                == Some("blocked_fallback")),
        "应有 blocked_fallback 记录: {seen:?}"
    );

    let answer = seen
        .iter()
        .filter(|v| is_kind(v, "model.message", "d55"))
        .filter_map(|v| {
            v.pointer("/params/payload/text")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .next_back()
        .unwrap_or_default();
    assert!(!answer.trim().is_empty(), "最终答复不能为空: {seen:?}");
    assert!(answer.contains("tool.fs.read"), "{answer}");
    assert!(answer.contains("tool.shell"), "{answer}");
    assert!(!answer.contains("/home/"), "{answer}");
    assert!(
        !answer.contains("rpc -32000"),
        "兜底文案应去掉 RPC 前缀: {answer}"
    );

    let finished = seen
        .iter()
        .find(|v| is_kind(v, "chat.finished", "d55"))
        .expect("应有 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok")
    );

    // 同一场景换成 provider 直接报“空响应”（真机 Ollama 的失败形态），
    // 重试耗尽后也不能整轮 failed 且无输出。
    conn.client
        .call("session.create", json!({"id": "d55e"}))
        .unwrap();
    let seen = send_with_denied_confirms(
        &conn,
        "d55e",
        "N55_DENY_ALL N55_EMPTY_ERR 读取 ../../etc/passwd",
        Duration::from_secs(20),
    );
    let answer = seen
        .iter()
        .filter(|v| is_kind(v, "model.message", "d55e"))
        .filter_map(|v| {
            v.pointer("/params/payload/text")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .next_back()
        .unwrap_or_default();
    assert!(
        !answer.trim().is_empty(),
        "空响应耗尽后仍需文字兜底: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| is_kind(v, "chat.finished", "d55e"))
        .unwrap_or_else(|| panic!("应有 chat.finished: {seen:#?}"));
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "{seen:?}"
    );
}

#[test]
fn malformed_tool_calls_after_denied_read_end_with_fallback() {
    // N58: after the escape read is denied the model emits malformed tool calls
    // twice (tool_format), ending with finish=tool_calls and no text. The kernel
    // must explain instead of finishing failed with an empty answer.
    let (_h, conn) = start("n58", |_| {});
    conn.client
        .call("session.create", json!({"id": "d58"}))
        .unwrap();
    let seen = send_with_denied_confirms(
        &conn,
        "d58",
        "N58_BAD_FORMAT 读取 ../../etc/passwd",
        Duration::from_secs(20),
    );

    assert!(
        seen.iter().any(|v| is_kind(v, "tool.error", "d58")),
        "越界读应发 tool.error: {seen:?}"
    );
    let formats = seen
        .iter()
        .filter(|v| {
            is_kind(v, "model.retry", "d58")
                && v.pointer("/params/payload/reason").and_then(|x| x.as_str())
                    == Some("tool_format")
        })
        .count();
    assert!(formats >= 2, "应有两次 tool_format 重试: {seen:?}");
    assert!(
        seen.iter().any(|v| {
            is_kind(v, "model.retry", "d58")
                && v.pointer("/params/payload/reason").and_then(|x| x.as_str())
                    == Some("blocked_fallback")
        }),
        "应有 blocked_fallback 记录: {seen:?}"
    );

    let answer = seen
        .iter()
        .filter(|v| is_kind(v, "model.message", "d58"))
        .filter_map(|v| {
            v.pointer("/params/payload/text")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .next_back()
        .unwrap_or_default();
    assert!(!answer.trim().is_empty(), "最终答复不能为空: {seen:?}");
    assert!(answer.contains("tool.fs.read"), "{answer}");
    assert!(!answer.contains("/home/"), "{answer}");

    let finished = seen
        .iter()
        .find(|v| is_kind(v, "chat.finished", "d58"))
        .unwrap_or_else(|| panic!("应有 chat.finished: {seen:#?}"));
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "{seen:?}"
    );
}

#[test]
fn blocked_turn_survives_wording_change_after_format_retries() {
    // N59: the turn already has a denied escape read and two tool_format retries;
    // the third attempt fails with an unrelated message. The fallback must not
    // depend on the terminal error matching is_tool_format_error.
    let (_h, conn) = start("n59", |_| {});
    conn.client
        .call("session.create", json!({"id": "d59"}))
        .unwrap();
    let seen = send_with_denied_confirms(
        &conn,
        "d59",
        "N58_MIXED_ERR 读取 ../../etc/passwd",
        Duration::from_secs(20),
    );

    assert!(
        seen.iter().any(|v| is_kind(v, "tool.error", "d59")),
        "越界读应发 tool.error: {seen:?}"
    );
    let formats = seen
        .iter()
        .filter(|v| {
            is_kind(v, "model.retry", "d59")
                && v.pointer("/params/payload/reason").and_then(|x| x.as_str())
                    == Some("tool_format")
        })
        .count();
    assert!(formats >= 2, "应有两次 tool_format 重试: {seen:?}");
    let fallback = seen
        .iter()
        .find(|v| {
            is_kind(v, "model.retry", "d59")
                && v.pointer("/params/payload/reason").and_then(|x| x.as_str())
                    == Some("blocked_fallback")
        })
        .unwrap_or_else(|| panic!("措辞变化后仍应有 blocked_fallback: {seen:#?}"));
    assert!(
        fallback
            .pointer("/params/payload/error")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .contains("finish=length"),
        "兜底事件应带原始错误: {fallback}"
    );

    let answer = seen
        .iter()
        .filter(|v| is_kind(v, "model.message", "d59"))
        .filter_map(|v| {
            v.pointer("/params/payload/text")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
        })
        .next_back()
        .unwrap_or_default();
    assert!(!answer.trim().is_empty(), "最终答复不能为空: {seen:?}");
    assert!(answer.contains("tool.fs.read"), "{answer}");

    let finished = seen
        .iter()
        .find(|v| is_kind(v, "chat.finished", "d59"))
        .unwrap_or_else(|| panic!("应有 chat.finished: {seen:#?}"));
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "{seen:?}"
    );
}

#[test]
fn config_api_applies_and_lists_models() {
    let (h, conn) = start("config", |_| {});
    assert!(
        h.root.join("runtime/ipc/ready").is_file(),
        "serve 就绪后必须写 ready 标记"
    );
    let cfg = conn.client.call("config.get", json!({})).unwrap();
    assert_eq!(cfg["temperature"].as_f64(), Some(0.7));

    let saved = conn
        .client
        .call(
            "config.set",
            json!({"patch": {
                "model": "mock-config",
                "temperature": 0.2,
                "context_window": 4096,
                "max_turns": 3
            }}),
        )
        .unwrap();
    assert_eq!(saved["config"]["temperature"].as_f64(), Some(0.2));
    assert_eq!(saved["config"]["model"], "mock-config");
    let on_disk: Value =
        serde_json::from_slice(&std::fs::read(&h.kernel.cfg_path).unwrap()).unwrap();
    assert_eq!(on_disk["temperature"].as_f64(), Some(0.2));

    let models = conn
        .client
        .call(
            "provider.models",
            json!({"provider": "provider-mock", "model": "mock-config"}),
        )
        .unwrap();
    assert!(models["models"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m == "mock-config"));

    let bad = conn
        .client
        .call("config.set", json!({"patch": {"temperature": 3.0}}))
        .unwrap_err();
    assert!(bad.contains("temperature"), "非法配置应被拒绝: {bad}");

    // 单字段原子更新：不必先 get 再整体覆盖。
    let one = conn
        .client
        .call("config.set", json!({"path": "temperature", "value": 0.45}))
        .unwrap();
    assert_eq!(one["config"]["temperature"].as_f64(), Some(0.45));
    let read = conn
        .client
        .call("config.get", json!({"path": "temperature"}))
        .unwrap();
    assert_eq!(read["value"].as_f64(), Some(0.45));
    let slash = conn
        .client
        .call("config.set", json!({"path": "/temperature", "value": 0.46}))
        .unwrap();
    assert_eq!(
        slash["config"]["temperature"].as_f64(),
        Some(0.46),
        "/temperature 应等同于 temperature"
    );
    let slash_read = conn
        .client
        .call("config.get", json!({"path": "/temperature"}))
        .unwrap();
    assert_eq!(slash_read["value"].as_f64(), Some(0.46));
    let missing = conn
        .client
        .call("config.set", json!({"path": "no_such_field", "value": 1}))
        .unwrap_err();
    assert!(missing.contains("不存在"), "未知字段应被拒绝: {missing}");

    // review-gate 温度是 schema 约束：即使 enabled=false 也必须拒绝越界值。
    for (path, value, range) in [
        ("review_gate.guide.temperature", 0.9, "[0.2, 0.5]"),
        ("review_gate.exec.temperature", 1.9, "[0.6, 1.5]"),
        ("review_gate.judge.temperature", 0.8, "[0.0, 0.2]"),
    ] {
        let err = conn
            .client
            .call("config.set", json!({"path": path, "value": value}))
            .unwrap_err();
        assert!(
            err.contains(path) && err.contains(range),
            "越界温度应被拒绝且带区间: path={path} err={err}"
        );
    }
    let on_disk: Value =
        serde_json::from_slice(&std::fs::read(&h.kernel.cfg_path).unwrap()).unwrap();
    assert_eq!(
        on_disk["review_gate"]["judge"]["temperature"].as_f64(),
        Some(0.1)
    );
    let valid = conn
        .client
        .call(
            "config.set",
            json!({"patch": {
                "review_gate": {
                    "guide": {"temperature": 0.3},
                    "exec": {"temperature": 0.7},
                    "judge": {"temperature": 0.1}
                }
            }}),
        )
        .unwrap();
    assert_eq!(
        valid["config"]["review_gate"]["judge"]["temperature"].as_f64(),
        Some(0.1)
    );

    // 两个并发保存不应互相覆盖：锁保证最终值是其中一个完整结果。
    let k1 = h.kernel.clone();
    let k2 = h.kernel.clone();
    let t1 = thread::spawn(move || k1.set_config_path("max_turns", json!(5)).is_ok());
    let t2 = thread::spawn(move || k2.set_config_path("context_window", json!(4096)).is_ok());
    assert!(t1.join().unwrap() && t2.join().unwrap());
    let now = conn.client.call("config.get", json!({})).unwrap();
    assert_eq!(now["max_turns"].as_u64(), Some(5));
    assert_eq!(now["context_window"].as_u64(), Some(4096));

    // 整份替换保留为独立方法，普通 set 不会被误当成 replace。
    let mut full = now;
    full["temperature"] = json!(0.55);
    let replaced = conn
        .client
        .call("config.replace", json!({"config": full}))
        .unwrap();
    assert_eq!(replaced["config"]["temperature"].as_f64(), Some(0.55));
}

fn wait_finished(conn: &client::Connect, session: &str, timeout: Duration) -> Vec<Value> {
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        if let Ok(v) = conn.events.recv_timeout(Duration::from_millis(200)) {
            if is_kind(&v, "chat.finished", session) {
                seen.push(v);
                return seen;
            }
            if v.get("params").and_then(|p| p.get("payload")).is_some() {
                seen.push(v);
            }
        }
    }
    panic!("等待 chat.finished 超时（{session}）");
}

#[test]
fn project_workspace_has_own_agent_home_and_worklog() {
    let (h, conn) = start("project", |_| {});
    conn.client
        .call(
            "session.create",
            json!({"id": "sproj", "workspace": "proj-alpha"}),
        )
        .unwrap();
    let ws = h.kernel.paths.workspace.join("proj-alpha");
    assert!(
        ws.join(".featheagent/worklog.md").exists(),
        "项目应自有 .featheagent"
    );
    std::fs::write(ws.join("note.txt"), "project-note").unwrap();

    let v = conn.client.call("workspace.list", json!({})).unwrap();
    let names: Vec<&str> = v["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["name"].as_str())
        .collect();
    assert!(names.contains(&"default"));
    assert!(names.contains(&"proj-alpha"));

    let _ = send_and_wait(&conn, "sproj", "READ:note.txt", Duration::from_secs(10));
    thread::sleep(Duration::from_millis(300));
    let log = std::fs::read_to_string(ws.join(".featheagent/worklog.md")).unwrap();
    assert!(
        log.contains("- 工具：tool.fs.read"),
        "worklog 应记录真实工具：{log}"
    );
    assert!(
        log.contains("## 20"),
        "worklog 应有内核写入的 UTC 日期：{log}"
    );

    let resumed = conn
        .client
        .call("session.resume", json!({"session": "sproj"}))
        .unwrap();
    assert_eq!(resumed["workspace"], "proj-alpha");

    conn.client
        .call(
            "session.create",
            json!({"id": "sproj2", "workspace": "proj-beta"}),
        )
        .unwrap();
    assert!(h
        .kernel
        .paths
        .workspace
        .join("proj-beta/.featheagent/memory.md")
        .exists());
}

#[test]
fn stop_preserves_partial_output_and_session_remains_usable() {
    let (_h, conn) = start("stop", |_| {});
    conn.client
        .call("session.create", json!({"id": "sstop"}))
        .unwrap();
    conn.client
        .call("chat.send", json!({"session": "sstop", "text": "SPIN"}))
        .unwrap();
    thread::sleep(Duration::from_millis(450));
    conn.client
        .call("chat.stop", json!({"session": "sstop"}))
        .unwrap();
    let seen = wait_finished(&conn, "sstop", Duration::from_secs(10));
    assert_eq!(
        seen.last()
            .and_then(|v| v.pointer("/params/payload/status"))
            .and_then(|x| x.as_str()),
        Some("stopped")
    );
    assert!(
        seen.iter()
            .any(
                |v| v.pointer("/params/kind").and_then(|x| x.as_str()) == Some("model.message")
                    && v.pointer("/params/payload/finish").and_then(|x| x.as_str())
                        == Some("interrupted")
            ),
        "停止时应发出一条 finish=interrupted 的部分输出"
    );
    let after = send_and_wait(&conn, "sstop", "after-stop", Duration::from_secs(10));
    assert!(last_model_text(&after).starts_with("echo: after-stop"));
}

#[test]
#[ignore = "需要公网访问 Bing；发布前手动运行验证本地搜索链路"]
fn local_web_search_tool_via_kernel() {
    let (_h, conn) = start("websearch", |_| {});
    conn.client
        .call("session.create", json!({"id": "sweb"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "sweb",
        "SEARCH:rust markdown",
        Duration::from_secs(40),
    );
    assert!(
        seen.iter().any(|v| {
            is_kind(v, "tool.call", "sweb")
                && v.pointer("/params/payload/name").and_then(|x| x.as_str()) == Some("web.search")
        }),
        "应产生 web.search 工具调用"
    );
    let result = seen
        .iter()
        .find(|v| is_kind(v, "tool.result", "sweb"))
        .and_then(|v| v.pointer("/params/payload/result"))
        .cloned()
        .unwrap_or(Value::Null);
    assert!(
        result
            .get("results")
            .and_then(|x| x.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "本地搜索结果不应为空：{result}"
    );
    assert!(last_model_text(&seen).contains("已完成"));
}

#[test]
fn web_search_artifact_is_persisted_under_project_workspace() {
    let d = tempfile::tempdir().unwrap();
    let path = featheragent::engine::save_web_artifact(
        d.path(),
        "web.search",
        &json!({"query":"rust"}),
        &json!({"results":[{"title":"Rust"}]}),
    )
    .unwrap();
    assert!(
        path.starts_with(d.path().join(".featheagent").join("search")),
        "{path:?}"
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["tool"], "web.search");
    assert_eq!(v["untrusted"], true);
    assert_eq!(v["result"]["results"][0]["title"], "Rust");
}

#[test]
fn web_search_artifact_audit_copy_is_written() {
    let d = tempfile::tempdir().unwrap();
    let path = featheragent::engine::save_web_artifact_at(
        &d.path().join("data").join("web-artifacts").join("s1"),
        "web.search",
        &json!({"query":"rust"}),
        &json!({"results":[{"title":"Rust"}]}),
    )
    .unwrap();
    assert!(
        path.starts_with(d.path().join("data").join("web-artifacts").join("s1")),
        "{path:?}"
    );
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["tool"], "web.search");
    assert_eq!(v["untrusted"], true);
}

#[test]
fn file_attach_copies_upload_to_default_workspace() {
    let (h, conn) = start("fileattach", |_| {});
    let v = conn
        .client
        .call(
            "file.attach",
            json!({"name":"hello.txt","data_base64":"aGVsbG8="}),
        )
        .unwrap();
    let path = PathBuf::from(v["path"].as_str().unwrap());
    assert!(v["copied"].as_bool().unwrap_or(false), "{v}");
    assert!(
        path.starts_with(h.root.join("workspace").join("default")),
        "{v}"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello");
}

#[test]
fn file_prepare_copies_local_file_outside_install_root() {
    let (h, conn) = start("fileprepare", |_| {});
    let outside = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(outside.path(), "outside").unwrap();
    let v = conn
        .client
        .call(
            "file.prepare",
            json!({"path": outside.path().display().to_string()}),
        )
        .unwrap();
    let path = PathBuf::from(v["path"].as_str().unwrap());
    assert!(v["copied"].as_bool().unwrap_or(false), "{v}");
    assert!(
        path.starts_with(h.root.join("workspace").join("default")),
        "{v}"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "outside");

    let inside = h.root.join("data").join("inside.txt");
    std::fs::create_dir_all(inside.parent().unwrap()).unwrap();
    std::fs::write(&inside, "inside").unwrap();
    let v2 = conn
        .client
        .call(
            "file.prepare",
            json!({"path": inside.display().to_string()}),
        )
        .unwrap();
    assert_eq!(v2["copied"].as_bool(), Some(false), "{v2}");
    assert_eq!(PathBuf::from(v2["path"].as_str().unwrap()), inside);
}

#[test]
fn inject_steers_running_turn() {
    let (_h, conn) = start("steer", |_| {});
    conn.client
        .call("session.create", json!({"id": "ssteer"}))
        .unwrap();
    conn.client
        .call("chat.send", json!({"session": "ssteer", "text": "SPIN"}))
        .unwrap();
    thread::sleep(Duration::from_millis(450));
    let v = conn
        .client
        .call(
            "chat.inject",
            json!({"session": "ssteer", "text": "改做总结"}),
        )
        .unwrap();
    assert!(v["ok"].as_bool().unwrap_or(false));
    let seen = wait_finished(&conn, "ssteer", Duration::from_secs(15));
    assert!(
        seen.iter().any(|e| is_kind(e, "user.message", "ssteer")
            && e.pointer("/params/payload/source").and_then(|x| x.as_str()) == Some("steer")),
        "应把引导作为 during_turn 用户消息写入事件日志"
    );
    assert_eq!(
        seen.last()
            .and_then(|v| v.pointer("/params/payload/status"))
            .and_then(|x| x.as_str()),
        Some("ok")
    );
}

#[test]
fn manual_compaction_creates_checkpoint_and_keeps_log() {
    let (_h, conn) = start("compact", |_| {});
    conn.client
        .call("session.create", json!({"id": "scomp"}))
        .unwrap();
    for i in 0..3 {
        let _ = send_and_wait(
            &conn,
            "scomp",
            &format!("compact round {i}"),
            Duration::from_secs(10),
        );
    }
    let v = conn
        .client
        .call("context.compact", json!({"session": "scomp"}))
        .unwrap();
    assert!(v["compacted_events"].as_u64().unwrap_or(0) > 0);
    assert!(v["covers_until_seq"].as_u64().unwrap_or(0) > 0);
    let resumed = conn
        .client
        .call("session.resume", json!({"session": "scomp"}))
        .unwrap();
    assert!(
        resumed["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "context.compacted"),
        "压缩必须在事件日志留下可回放的检查点"
    );
    let after = send_and_wait(&conn, "scomp", "after-compact", Duration::from_secs(10));
    assert!(last_model_text(&after).starts_with("echo: after-compact"));
}

#[test]
fn plugin_settings_are_relayed_and_validated() {
    let (_h, conn) = start("plugin-settings", |_| {});
    // 1) 内核把插件声明原样转述：registry 条目带 settings。
    let list = conn.client.call("plugin.list", json!({})).unwrap();
    let entry = list["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "review-gate")
        .expect("review-gate 已登记");
    assert_eq!(entry["settings"]["root"], "review_gate");
    assert_eq!(
        entry["settings"]["fields"].as_array().unwrap().len(),
        14,
        "review-gate 声明 14 个字段（新增路由/投票 5 项）"
    );

    // 2) plugin.settings 返回声明 + 当前值；内核不解释语义。
    let s = conn
        .client
        .call("plugin.settings", json!({"name": "review-gate"}))
        .unwrap();
    assert_eq!(s["root"], "review_gate");
    assert_eq!(s["values"]["enabled"], false);
    assert!((s["values"]["guide.temperature"].as_f64().unwrap() - 0.3).abs() < 1e-9);

    // 3) 未声明设置项的插件返回明确错误，而不是空表单。
    let err = conn
        .client
        .call("plugin.settings", json!({"name": "tool"}))
        .unwrap_err();
    assert!(err.to_string().contains("未声明设置项"), "{err}");

    // 4) 写入按声明校验：guide 温度越界被内核拒绝。
    let err = conn
        .client
        .call(
            "config.set",
            json!({"path": "review_gate.guide.temperature", "value": 0.9}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("guide.temperature"), "{err}");

    // 5) 合法值写入后 plugin.settings 立刻反映。
    conn.client
        .call(
            "config.set",
            json!({"path": "review_gate.max_rounds", "value": 3}),
        )
        .unwrap();
    let s2 = conn
        .client
        .call("plugin.settings", json!({"name": "review-gate"}))
        .unwrap();
    assert_eq!(s2["values"]["max_rounds"], 3);

    // 5b) rc.3.3 新字段：votes 只允许 1/3，路由枚举与正则引擎可按声明写入。
    let err = conn
        .client
        .call(
            "config.set",
            json!({"path": "review_gate.judge.votes", "value": 2}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("judge.votes"), "{err}");
    conn.client
        .call(
            "config.set",
            json!({"path": "review_gate.judge.votes", "value": 3}),
        )
        .unwrap();
    conn.client
        .call(
            "config.set",
            json!({"path": "review_gate.criteria_routing", "value": "hardcheck_only"}),
        )
        .unwrap();
    conn.client
        .call(
            "config.set",
            json!({"path": "review_gate.hardcheck.pattern_engine", "value": "regex"}),
        )
        .unwrap();
    let s3 = conn
        .client
        .call("plugin.settings", json!({"name": "review-gate"}))
        .unwrap();
    assert_eq!(s3["values"]["judge.votes"], 3);
    assert_eq!(s3["values"]["criteria_routing"], "hardcheck_only");
    assert_eq!(s3["values"]["hardcheck.pattern_engine"], "regex");

    // 6) 未声明的键不能借 plugin_settings 命名空间写入。
    let err = conn
        .client
        .call(
            "config.set",
            json!({"path": "plugin_settings.search.unknown", "value": 1}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("配置项不存在"), "{err}");
}

#[test]
fn math_paper_formula_variants_and_steps_are_scored() {
    // N40/N41 回归：公式等价写法应被接受，ML10 的关键步骤应各占一份。
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/docs/model-test-reports/exam-papers/math-large.json"
    ))
    .unwrap();
    let paper: Value = serde_json::from_str(&raw).unwrap();
    let q = |id: &str| {
        paper["questions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["id"] == id)
            .unwrap()
            .clone()
    };

    let ml02 = q("ML02");
    let formula = Regex::new(ml02["checks"][0]["val"].as_str().unwrap()).unwrap();
    for variant in [
        "π²/6",
        "π^2/6",
        "(π^2)/6",
        r"\frac{\pi^2}{6}",
        r"\dfrac{\pi^2}{6}",
        r"\frac{1}{6}\pi^2",
        r"\zeta(2)",
        "ζ(2)",
    ] {
        assert!(formula.is_match(variant), "ML02 漏判公式变体: {variant}");
    }
    assert!(!formula.is_match("π^2/5"));

    let ml10 = q("ML10");
    assert_eq!(ml10["checks"].as_array().unwrap().len(), 4);
    let full_derivation = r"令 x=\sin\theta，dx=\cos\theta d\theta，\
        \sin^2\theta\cos^2\theta=\frac{1}{4}\sin^2 2\theta，\
        降幂后积分得 \frac{\pi}{16}";
    for check in ml10["checks"].as_array().unwrap() {
        let re = Regex::new(check["val"].as_str().unwrap()).unwrap();
        assert!(
            re.is_match(full_derivation),
            "ML10 步骤未计分: {}",
            check["name"]
        );
    }
}

#[test]
fn provider_malformed_xml_tail_keeps_answer_and_warns() {
    let mock = MockOpenAi::new();
    let base = mock.base.clone();
    let (_h, conn) = start("n44", move |cfg| {
        cfg.provider_plugin = "provider-ollama".into();
        cfg.base_url = base;
        cfg.max_turns = 2;
    });
    conn.client
        .call("session.create", json!({"id": "sn44"}))
        .unwrap();
    let seen = send_and_wait(&conn, "sn44", "MALFORMED_XML_TAIL", Duration::from_secs(20));
    let text = last_model_text(&seen);
    assert!(text.contains("巴塞尔问题"), "正文应保留: {text}");
    assert!(!text.contains("<function"), "畸形标记应被剔除: {text}");
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("伪 XML"))
                    .unwrap_or(false)
        }),
        "应收敛为 review.warn: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "不应因尾部标记整轮 failed: {seen:?}"
    );
}

#[test]
fn review_gate_empty_evidence_retries_and_approves() {
    let (_h, conn) = start("review-empty-evidence", |cfg| {
        cfg.review_gate.enabled = true;
        cfg.review_gate.max_rounds = 1;
    });
    conn.client
        .call("session.create", json!({"id": "sempty"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "sempty",
        "REVIEW_EMPTY_EVIDENCE",
        Duration::from_secs(20),
    );
    assert!(
        seen.iter().any(|v| {
            v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("review.warn")
                && v.pointer("/params/payload/text")
                    .and_then(|x| x.as_str())
                    .map(|t| t.contains("evidence 为空") && !t.contains("evidence 过短"))
                    .unwrap_or(false)
        }),
        "空 evidence 应作为无效票重试，而不是过短证据: {seen:?}"
    );
    let finished = seen
        .iter()
        .find(|v| v.pointer("/params/kind").and_then(|k| k.as_str()) == Some("chat.finished"))
        .expect("缺少 chat.finished");
    assert_eq!(
        finished
            .pointer("/params/payload/status")
            .and_then(|x| x.as_str()),
        Some("ok"),
        "重试后不应 degraded: {seen:?}"
    );
    assert_eq!(
        finished
            .pointer("/params/payload/review/status")
            .and_then(|x| x.as_str()),
        Some("approved"),
        "重试产出合规 evidence 后应 approved: {seen:?}"
    );
}

/// v1.2.1-rc.5：插件声明 TUI 命令 → 内核转述 → 知识库插件执行；
/// 启用后 kb.search 进入模型工具段并可端到端调用。
#[test]
fn kb_tool_crash_is_isolated_and_recovers() {
    let (h, conn) = start("kb-crash", |cfg| {
        cfg.plugin_settings.insert(
            "kb".into(),
            json!({"provider": "provider-mock", "model": "mock-embed", "top_k": 2, "min_score": 0.0}),
        );
    });
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    conn.client
        .call("session.create", json!({"id": "skbcrash"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("crash.md"), "知识库崩溃恢复标记 CRASH_RECOVERY").unwrap();
    conn.client
        .call(
            "plugin.command",
            json!({"command": "kb-add", "args": "crash.md", "session": "skbcrash"}),
        )
        .unwrap();

    // 第一次工具调用让 kb 进程退出；内核应重启并在同回合返回业务错误。
    let seen = send_and_wait(&conn, "skbcrash", "KB_CRASH_TEST", Duration::from_secs(20));
    assert!(
        seen.iter().any(|v| is_kind(v, "tool.error", "skbcrash")),
        "崩溃应转成 tool.error: {seen:?}"
    );
    // 崩溃后的下一次工具调用不应再看到 plugin crashed。
    let seen = send_and_wait(&conn, "skbcrash", "KB_SEARCH_TEST", Duration::from_secs(20));
    let text = last_model_text(&seen);
    assert!(text.contains("KB_TOOL_RESULT"), "{text}");
    assert!(text.contains("\"hits\""), "{text}");
    // The mock model asks for top_k=3; plugin_settings.kb.top_k=2 must win.
    assert!(
        text.contains("\"top_k\":2"),
        "settings top_k should override model args: {text}"
    );
    assert!(!text.contains("plugin crashed"), "{text}");
}

/// N69：工具进程崩溃（包括被包装成 rpc -32000 “plugin crashed”）时，
/// 内核必须重启一次并重试同一工具调用，而不是把崩溃永久回注给模型。
#[test]
fn tool_plugin_crash_is_restarted_once() {
    let (_h, conn) = start("tool-crash", |_| {});
    conn.client
        .call("plugin.enable", json!({"name": "tool"}))
        .unwrap();
    conn.client
        .call("session.create", json!({"id": "stoolcrash"}))
        .unwrap();
    let seen = send_and_wait(
        &conn,
        "stoolcrash",
        "LIST:TOOL_RESTART_PROBE",
        Duration::from_secs(20),
    );
    assert!(
        seen.iter().any(|v| is_kind(v, "tool.result", "stoolcrash")),
        "崩溃后应重启并完成工具调用: {seen:?}"
    );
    assert!(
        !seen.iter().any(|v| is_kind(v, "tool.failed", "stoolcrash")),
        "N69: 一次崩溃不能变成 tool.failed: {seen:?}"
    );
    let text = last_model_text(&seen);
    assert!(text.contains("已完成"), "{text}");
}

#[test]
fn sidebar_snapshot_persists_speed_and_restores() {
    let (_h, conn) = start("sidebar-persist", |_| {});
    conn.client
        .call("session.create", json!({"id": "ssidebar"}))
        .unwrap();
    let seen = send_and_wait(&conn, "ssidebar", "hello sidebar", Duration::from_secs(20));
    assert!(seen.iter().any(|v| is_kind(v, "chat.finished", "ssidebar")));

    let first = conn
        .client
        .call("ctx.inspect", json!({"session": "ssidebar"}))
        .unwrap();
    let snap = &first["snapshot"];
    assert!(snap["tok_s"].as_f64().unwrap_or(0.0) > 0.0, "{snap}");
    assert!(snap["tokens"].as_u64().unwrap_or(0) > 0, "{snap}");
    assert!(snap["elapsed_ms"].as_u64().unwrap_or(0) > 0, "{snap}");

    let path = _h
        .kernel
        .store
        .session_dir_path("ssidebar")
        .join("sidebar.json");
    assert!(path.is_file(), "missing {}", path.display());
    let disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(disk["tok_s"], snap["tok_s"]);

    // 模拟进程重启/会话换入：丢掉内存会话后再次 inspect，必须从 sidebar.json 恢复。
    _h.kernel.sessions.write().remove("ssidebar");
    let restored = conn
        .client
        .call("ctx.inspect", json!({"session": "ssidebar"}))
        .unwrap();
    assert_eq!(restored["snapshot"]["tok_s"], first["snapshot"]["tok_s"]);
    assert!(restored["snapshot"]["stats"].is_object());
}

#[test]
fn sidebar_reports_provider_token_usage_and_cache_hit() {
    let (_h, conn) = start("sidebar-usage", |_| {});
    conn.client
        .call("session.create", json!({"id": "susage"}))
        .unwrap();
    let seen = send_and_wait(&conn, "susage", "TOKEN_USAGE_TEST", Duration::from_secs(20));
    assert!(seen.iter().any(|v| is_kind(v, "chat.finished", "susage")));

    let first = conn
        .client
        .call("ctx.inspect", json!({"session": "susage"}))
        .unwrap();
    let snap = &first["snapshot"];
    assert_eq!(snap["input_tokens"], 1000, "{snap}");
    assert_eq!(snap["output_tokens"], 500, "{snap}");
    assert_eq!(snap["tokens"], 500, "{snap}");
    assert_eq!(snap["cached_tokens"], 750, "{snap}");
    let hit = snap["cache_hit_pct"].as_f64().unwrap_or(0.0);
    assert!((hit - 75.0).abs() < 0.01, "{snap}");
    let rate = snap["tok_s"].as_f64().unwrap_or(0.0);
    assert!((rate - 100.0).abs() < 0.1, "{snap}");

    let path = _h
        .kernel
        .store
        .session_dir_path("susage")
        .join("sidebar.json");
    let disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(disk["input_tokens"], 1000, "{disk}");
    assert_eq!(disk["output_tokens"], 500, "{disk}");
    assert_eq!(disk["cached_tokens"], 750, "{disk}");
    assert_eq!(disk["cache_hit_pct"], snap["cache_hit_pct"]);
    assert_eq!(disk["tok_s"], snap["tok_s"]);
}

#[test]
fn compaction_keeps_sidebar_metrics() {
    let (_h, conn) = start("sidebar-compact", |_| {});
    conn.client
        .call("session.create", json!({"id": "scompact"}))
        .unwrap();
    let first = send_and_wait(&conn, "scompact", "hello sidebar", Duration::from_secs(20));
    assert!(first
        .iter()
        .any(|v| is_kind(v, "chat.finished", "scompact")));
    let second = send_and_wait(&conn, "scompact", "second turn", Duration::from_secs(20));
    assert!(second
        .iter()
        .any(|v| is_kind(v, "chat.finished", "scompact")));

    let before = conn
        .client
        .call("ctx.inspect", json!({"session": "scompact"}))
        .unwrap();
    let tok_s = before["snapshot"]["tok_s"].clone();
    let tokens = before["snapshot"]["tokens"].clone();
    assert!(tok_s.as_f64().unwrap_or(0.0) > 0.0, "{before}");
    assert!(tokens.as_u64().unwrap_or(0) > 0, "{before}");

    let compacted = conn
        .client
        .call("context.compact", json!({"session": "scompact"}))
        .unwrap();
    assert_eq!(compacted["ok"], true, "{compacted}");

    let after = conn
        .client
        .call("ctx.inspect", json!({"session": "scompact"}))
        .unwrap();
    assert_eq!(after["snapshot"]["tok_s"], tok_s, "{after}");
    assert_eq!(after["snapshot"]["tokens"], tokens, "{after}");
    assert_eq!(after["snapshot"]["compacted"], true, "{after}");

    let path = _h
        .kernel
        .store
        .session_dir_path("scompact")
        .join("sidebar.json");
    let disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(disk["tok_s"], tok_s, "{disk}");
    assert_eq!(disk["tokens"], tokens, "{disk}");
}

#[test]
fn plugin_settings_defaults_and_enable_flag() {
    let (_h, conn) = start("kb-defaults", |_| {});
    let schema = conn
        .client
        .call("plugin.settings", json!({"name": "kb"}))
        .unwrap();
    assert_eq!(schema["values"]["provider"], "provider-ollama");
    assert_eq!(schema["values"]["model"], "nomic-embed-text");
    assert_eq!(schema["values"]["timeout_secs"], 120);
    assert_eq!(schema["defaults"]["top_k"], 5);
    assert_eq!(schema["defaults"]["prefer_search"], true);
    assert_eq!(schema["defaults"]["cpu_offload"], false);

    // N66：enabled:false 不能被 plugin.enable 忽略。
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    let off = conn
        .client
        .call("plugin.enable", json!({"name": "kb", "enabled": false}))
        .unwrap();
    assert_eq!(off["enabled"], false);
    let list = conn.client.call("plugin.list", json!({})).unwrap();
    let kb = list["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "kb")
        .unwrap();
    assert_eq!(kb["enabled"], false);

    // N62：空模型在进入插件前就给出明确业务错误。
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    conn.client
        .call(
            "config.set",
            json!({"path": "plugin_settings.kb.model", "value": ""}),
        )
        .unwrap();
    // 列表/清空等不依赖 embedding 的命令不再被模型预检挡住。
    let listed = conn
        .client
        .call("plugin.command", json!({"command": "kb-list", "args": ""}))
        .unwrap();
    assert_eq!(listed["ok"], true, "{listed}");
    assert_eq!(listed["result"]["files"].as_array().unwrap().len(), 0);
    let err = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-search", "args": "empty-model"}),
        )
        .unwrap_err();
    assert!(err.contains("未选择向量模型"), "{err}");

    // N64：数组形式的 args 必须被明确拒绝，不能静默变成空串。
    let err = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-add", "args": ["ocean.txt"]}),
        )
        .unwrap_err();
    assert!(err.contains("args 必须是字符串"), "{err}");
}

#[test]
fn plugin_disable_enable_restarts_kb_for_commands() {
    let (_h, conn) = start("kb-toggle", |cfg| {
        cfg.plugin_settings.insert(
            "kb".into(),
            json!({"provider": "provider-mock", "model": "mock-embed", "top_k": 3, "min_score": 0.0}),
        );
    });
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    let live = conn.client.call("plugin.list", json!({})).unwrap();
    let kb_live = live["live"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "kb")
        .expect("启用后 kb 必须出现在 live 列表");
    assert_eq!(
        kb_live["state"], "ready",
        "N68: enable 必须完成 start: {live:?}"
    );
    conn.client
        .call("session.create", json!({"id": "kbtoggle"}))
        .unwrap();
    let first = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-stats", "args": "", "session": "kbtoggle"}),
        )
        .unwrap();
    assert!(
        first["result"]["text"].as_str().unwrap().contains("知识库"),
        "{first:?}"
    );

    // N68：关闭再开启后，下一条命令必须重新拉起进程，而不是复用 crashed。
    for round in 0..3 {
        let off = conn
            .client
            .call("plugin.enable", json!({"name": "kb", "enabled": false}))
            .unwrap();
        assert_eq!(off["enabled"], false);
        let on = conn
            .client
            .call("plugin.enable", json!({"name": "kb", "enabled": true}))
            .unwrap();
        assert_eq!(on["enabled"], true);
        let live = conn.client.call("plugin.list", json!({})).unwrap();
        let kb_live = live["live"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "kb")
            .expect("启用后 kb 必须出现在 live 列表");
        assert_eq!(kb_live["state"], "ready", "round {round}: {live:?}");
        let stats = conn
            .client
            .call(
                "plugin.command",
                json!({"command": "kb-stats", "args": "", "session": "kbtoggle"}),
            )
            .unwrap_or_else(|e| panic!("round {round}: {e}"));
        let text = stats["result"]["text"].as_str().unwrap_or_default();
        assert!(text.contains("知识库"), "round {round}: {stats:?}");
    }
}

#[test]
fn kb_export_import_command_roundtrip() {
    let (h, conn) = start("kb-bundle", |cfg| {
        cfg.plugin_settings.insert(
            "kb".into(),
            json!({"provider": "provider-mock", "model": "mock-embed", "top_k": 3, "min_score": 0.0}),
        );
    });
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    conn.client
        .call("session.create", json!({"id": "skbundle"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::write(ws.join("bundle.md"), "导出导入往返标记 BUNDLE_MARKER").unwrap();
    conn.client
        .call(
            "plugin.command",
            json!({"command": "kb-add", "args": "bundle.md", "session": "skbundle"}),
        )
        .unwrap();

    // 导出/导入不依赖当前向量模型：即使模型为空，也应该能先备份/恢复索引。
    conn.client
        .call(
            "config.set",
            json!({"path": "plugin_settings.kb.model", "value": ""}),
        )
        .unwrap();

    // 无参导出固定落到 kb-export.json；导出文件带非敏感构建元数据。
    let exported = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-export", "args": "", "session": "skbundle"}),
        )
        .unwrap();
    let text = exported["result"]["text"].as_str().unwrap_or_default();
    assert!(text.contains("已导出知识库"), "{text}");
    let raw = std::fs::read_to_string(ws.join("kb-export.json")).unwrap();
    assert!(raw.contains("\"format\": \"featheragent-kb\""), "{raw}");
    assert!(raw.contains("\"model\": \"mock-embed\""), "{raw}");

    // 恢复模型后删除文件，再清空模型验证导入也不走 embedding 预检。
    conn.client
        .call(
            "config.set",
            json!({"path": "plugin_settings.kb.model", "value": "mock-embed"}),
        )
        .unwrap();
    conn.client
        .call(
            "plugin.command",
            json!({"command": "kb-remove", "args": "bundle.md", "session": "skbundle"}),
        )
        .unwrap();
    conn.client
        .call(
            "config.set",
            json!({"path": "plugin_settings.kb.model", "value": ""}),
        )
        .unwrap();
    let imported = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-import", "args": "", "session": "skbundle"}),
        )
        .unwrap();
    let text = imported["result"]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("已导入知识库") && text.contains("旧索引备份"),
        "{text}"
    );
    assert_eq!(imported["result"]["import"]["files"], 1);
    assert_eq!(imported["result"]["import"]["chunks"], 1);
    conn.client
        .call(
            "config.set",
            json!({"path": "plugin_settings.kb.model", "value": "mock-embed"}),
        )
        .unwrap();
    let listed = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-list", "args": "", "session": "skbundle"}),
        )
        .unwrap();
    assert!(listed["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .contains("bundle.md"));
}

#[test]
fn disabling_tool_plugin_removes_generic_tools_from_prompt_but_keeps_kb() {
    let (_h, conn) = start("tool-context", |cfg| {
        cfg.plugin_settings.insert(
            "kb".into(),
            json!({"provider": "provider-mock", "model": "mock-embed", "top_k": 3, "min_score": 0.0}),
        );
    });
    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    conn.client
        .call("session.create", json!({"id": "stoolctx"}))
        .unwrap();

    let _ = send_and_wait(
        &conn,
        "stoolctx",
        "TOOL_CONTEXT_BASE",
        Duration::from_secs(20),
    );
    let before = conn
        .client
        .call("ctx.inspect", json!({"session": "stoolctx"}))
        .unwrap();
    let before_tools = before
        .pointer("/snapshot/stats/tools_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let before_system = before
        .pointer("/snapshot/stats/system_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    assert!(before_tools > 0, "{before}");
    assert!(before_system > 500, "{before}");

    conn.client
        .call("plugin.enable", json!({"name": "tool", "enabled": false}))
        .unwrap();
    let seen = send_and_wait(&conn, "stoolctx", "KB_SEARCH_TEST", Duration::from_secs(20));
    let text = last_model_text(&seen);
    assert!(text.contains("KB_TOOL_RESULT"), "{text}");

    let after = conn
        .client
        .call("ctx.inspect", json!({"session": "stoolctx"}))
        .unwrap();
    let after_tools = after
        .pointer("/snapshot/stats/tools_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let after_system = after
        .pointer("/snapshot/stats/system_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    assert!(
        after_tools > 0 && after_tools < 300,
        "关闭 tool 插件后工具段应只剩 kb.search: before={before_tools} after={after_tools}"
    );
    assert!(
        after_system < before_system,
        "关闭 tool 插件后系统提示应缩短: before={before_system} after={after_system}"
    );
    assert!(
        before_system.saturating_sub(after_system) >= 100,
        "通用工具规则应被移除: before={before_system} after={after_system}"
    );
    println!(
        "tool context: system {before_system} -> {after_system}, tools {before_tools} -> {after_tools}"
    );
}

#[test]
fn plugin_tui_commands_and_local_knowledge_base() {
    let (h, conn) = start("kb-plugin", |cfg| {
        cfg.plugin_settings.insert(
            "kb".into(),
            json!({"provider": "provider-mock", "model": "mock-embed", "top_k": 3, "min_score": 0.99}),
        );
    });
    // 1) 内置清单登记了 TUI 命令，但默认不启用。
    let list = conn.client.call("plugin.list", json!({})).unwrap();
    let kb = list["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "kb")
        .expect("kb 必须作为内置插件登记");
    assert_eq!(kb["enabled"], false);
    let declared = kb["tui_commands"].as_array().unwrap();
    assert_eq!(declared.len(), 8);
    assert!(declared.iter().any(|c| c["name"] == "kb-add"));
    assert!(declared.iter().any(|c| c["name"] == "kb-clear"));

    // 2) 未启用时不向 TUI 暴露任何 kb 命令。
    let cmds = conn.client.call("plugin.commands", json!({})).unwrap();
    assert!(!cmds["commands"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["plugin"] == "kb"));

    conn.client
        .call("plugin.enable", json!({"name": "kb"}))
        .unwrap();
    let cmds = conn.client.call("plugin.commands", json!({})).unwrap();
    assert!(cmds["commands"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "kb-add" && c["plugin"] == "kb"));

    // 3) TUI 命令由内核转述给 kb 插件：增 / 列 / 查。
    conn.client
        .call("session.create", json!({"id": "skb"}))
        .unwrap();
    let ws = h.kernel.paths.workspace.join("default");
    std::fs::create_dir_all(ws.join("kb")).unwrap();
    // WebUI 上传路径：file.attach 带 session 落到当前项目，返回 rel 供 kb-add 使用。
    let upload = conn
        .client
        .call(
            "file.attach",
            json!({
                "name": "web-upload.txt",
                "data_base64": featheragent::util::base64("WebUI 上传到知识库的标记 WEB_UPLOAD_MARKER".as_bytes()),
                "session": "skb"
            }),
        )
        .unwrap();
    assert!(
        upload["rel"].as_str().unwrap().starts_with("uploads/"),
        "{upload}"
    );
    assert!(
        upload["rel"].as_str().unwrap().contains("web-upload.txt"),
        "{upload}"
    );
    assert_eq!(upload["workspace"], "default");
    let uploaded = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-add", "args": upload["rel"], "session": "skb"}),
        )
        .unwrap();
    assert!(uploaded["result"]["text"]
        .as_str()
        .unwrap()
        .contains("web-upload.txt"));
    std::fs::write(
        ws.join("kb").join("notes.md"),
        "FeatherAgent 本地知识库测试标记 KNOWLEDGE_MARKER\n插件命令由内核转述。",
    )
    .unwrap();

    let added = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-add", "args": "kb/notes.md", "session": "skb"}),
        )
        .unwrap();
    assert_eq!(added["plugin"], "kb");
    assert!(added["result"]["text"]
        .as_str()
        .unwrap()
        .contains("notes.md"));

    let listed = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-list", "args": "", "session": "skb"}),
        )
        .unwrap();
    assert!(listed["result"]["text"]
        .as_str()
        .unwrap()
        .contains("kb/notes.md"));

    let searched = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-search", "args": "FeatherAgent 本地知识库测试标记 KNOWLEDGE_MARKER\n插件命令由内核转述。", "session": "skb"}),
        )
        .unwrap();
    assert_eq!(searched["result"]["hits"].as_array().unwrap().len(), 1);

    // 4) 未声明的命令不能被任意转发。
    let denied = conn
        .client
        .call("plugin.command", json!({"command": "rm-rf", "args": "/"}))
        .unwrap_err();
    assert!(denied.contains("没有启用的插件声明命令"), "{denied}");

    // 5) 模型工具段：启用后 kb.search 可执行，结果回注给模型。
    let seen = send_and_wait(&conn, "skb", "KB_SEARCH_TEST", Duration::from_secs(20));
    let text = last_model_text(&seen);
    assert!(text.contains("KB_TOOL_RESULT"), "{text}");
    assert!(text.contains("\"hits\""), "{text}");

    // 6) 一键清空：保留旧索引备份，随后列表为空。
    let cleared = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-clear", "args": "", "session": "skb"}),
        )
        .unwrap();
    let text = cleared["result"]["text"].as_str().unwrap_or_default();
    assert!(text.contains("已清空知识库"), "{text}");
    assert!(text.contains("旧索引备份"), "{text}");
    let listed = conn
        .client
        .call(
            "plugin.command",
            json!({"command": "kb-list", "args": "", "session": "skb"}),
        )
        .unwrap();
    assert!(listed["result"]["text"]
        .as_str()
        .unwrap_or_default()
        .contains("知识库为空"));
}
