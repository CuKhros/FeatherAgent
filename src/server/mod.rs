//! 前端契约服务（设计文档 §7.2）。
//!
//! 传输分层是硬约束：**内核只提供 UDS / 命名管道**；HTTP/WS 归 WebUI 包的
//! `featheragent-webui` 桥接器，内核不实现任何 HTTP 服务（否则 8 MB 预算破功）。
//!
//! 最小方法集见文档 §7.2；帧为长度前缀 msgpack（v1 可退 JSON）。

pub mod client;

use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::{json, Value};

use crate::engine::{Kernel, SessionState};
use crate::proto::rpc::{self, Request};
use crate::proto::types::{EventKind, Role};
use crate::proto::{read_frame, write_frame, Codec};

pub struct Server {
    pub kernel: Arc<Kernel>,
    pub socket: PathBuf,
    pub codec: Codec,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn new(kernel: Arc<Kernel>, socket: PathBuf, codec: Codec) -> Arc<Self> {
        Arc::new(Self {
            kernel,
            socket,
            codec,
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        // 触发一次连接，唤醒阻塞中的 accept（Unix: connect UDS；Windows: 连命名管道）。
        // N23：Windows 上实例可能尚未重建，旧实现只给 5×50ms 一次性窗口；
        // 窗口内全部失败会让 handle.join() 永久卡住。改为 3 秒总预算短间隔重试。
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Ok(s) = crate::ipc::try_connect(&self.socket) {
                drop(s);
                break;
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// 阻塞运行；返回即表示停止。库/bench 使用，不向 stdout 打印。
    pub fn run(self: Arc<Self>) -> std::io::Result<()> {
        self.run_impl(false)
    }

    /// `serve` CLI 使用：额外把就绪信息打印到 stdout（bench 的 JSON 输出不受污染）。
    pub fn run_verbose(self: Arc<Self>) -> std::io::Result<()> {
        self.run_impl(true)
    }

    fn run_impl(self: Arc<Self>, announce: bool) -> std::io::Result<()> {
        let mut listener = crate::ipc::Listener::bind(&self.socket)?;
        // 把实际端点落盘，第三方前端无需自行复刻命名管道哈希；
        // ready 是“内核已开始监听”的显式标记，前端可据此区分启动中与真失败。
        if let Some(dir) = self.socket.parent() {
            let _ = std::fs::write(dir.join("endpoint"), crate::ipc::endpoint(&self.socket));
            let ready = json!({
                "state": "ready",
                "version": crate::VERSION,
                "contract": crate::proto::CONTRACT_API,
                "endpoint": crate::ipc::endpoint(&self.socket),
                "pid": std::process::id(),
                "ready_at_unix_ms": crate::util::now_ms() as u64,
            });
            let _ = std::fs::write(
                dir.join("ready"),
                serde_json::to_vec_pretty(&ready).unwrap_or_default(),
            );
            let _ = std::fs::remove_file(dir.join("starting"));
            if announce {
                // 显式 flush：Windows 下 stdout 重定向到日志文件时不能等进程退出。
                let mut out = std::io::stdout();
                let _ = writeln!(
                    out,
                    "serve ready: {}\n  endpoint={}\n  runtime={}",
                    crate::VERSION,
                    crate::ipc::endpoint(&self.socket),
                    dir.display()
                );
                let _ = out.flush();
            }
        }
        loop {
            if self.stop.load(Ordering::SeqCst) {
                break;
            }
            match listener.accept() {
                Ok(stream) => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let k = self.kernel.clone();
                    let codec = self.codec;
                    thread::spawn(move || {
                        if let Err(e) = handle_conn(k, stream, codec) {
                            eprintln!("conn error: {e}");
                        }
                    });
                }
                Err(e) => {
                    if self.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    // Windows 管道收尾竞争会产生 ERROR_NO_DATA(232)/ERROR_BROKEN_PIPE(109)；
                    // 这是正常的 stop/断连唤醒，不要作为错误刷屏。
                    #[cfg(windows)]
                    if matches!(e.raw_os_error(), Some(232) | Some(109)) {
                        thread::sleep(Duration::from_millis(20));
                        continue;
                    }
                    eprintln!("accept error: {e}");
                    thread::sleep(Duration::from_millis(20));
                }
            }
        }
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(&self.socket);
        }
        if let Some(dir) = self.socket.parent() {
            let _ = std::fs::remove_file(dir.join("ready"));
            let _ = std::fs::remove_file(dir.join("endpoint"));
        }
        Ok(())
    }
}

/// 客户端断开即视为取消：释放该连接持有的会话写锁，并停止仍在跑的模型请求。
/// 否则被 kill 的客户端会留下孤儿回合继续烧算力，且 holder 会挡住后续连接。
fn cancel_connection(kernel: &Arc<Kernel>, conn_id: u64) {
    let owned: Vec<Arc<crate::engine::Session>> = kernel
        .sessions
        .read()
        .values()
        .filter(|s| *s.holder.read() == Some(conn_id))
        .cloned()
        .collect();
    for s in owned {
        let running = matches!(
            *s.state.read(),
            crate::engine::SessionState::Assembling
                | crate::engine::SessionState::Generating
                | crate::engine::SessionState::ToolExecuting
        );
        if running {
            // N42：先让当前 run 失效，再取消 provider；旧 run 在下一个检查点直接退出，
            // 不能在新客户端接管后继续发 interrupted / chat.finished，也不能再次写会话状态。
            s.run_id.fetch_add(1, Ordering::SeqCst);
            s.cancel.store(true, Ordering::SeqCst);
            *s.state.write() = SessionState::Cancelled;
            let active = s.active_req.lock().clone();
            if let Some((plugin, req)) = active {
                if let Ok(p) = kernel.plugins.get(&plugin) {
                    p.cancel(req);
                }
            }
            kernel.emit(
                &s.id,
                EventKind::ToolCancelled,
                json!({"name": "client.disconnect", "reason": "client_disconnect"}),
            );
        }
        *s.holder.write() = None;
    }
}

fn handle_conn(
    kernel: Arc<Kernel>,
    stream: crate::ipc::Stream,
    codec: Codec,
) -> std::io::Result<()> {
    let conn_id = kernel.next_conn_id();
    let (tx, rx): (Sender<Value>, Receiver<Value>) = mpsc::channel();
    kernel.broadcasts.write().push((conn_id, tx.clone()));

    // writer thread
    let mut wstream = stream.try_clone()?;
    let writer = thread::spawn(move || {
        while let Ok(v) = rx.recv() {
            if write_frame(&mut wstream, &v, codec).is_err() {
                break;
            }
        }
    });

    // bus poller
    let sub = kernel.bus.subscribe(None);
    let sub = Arc::new(Mutex::new(sub));
    let kinds = Arc::new(Mutex::new(Vec::<EventKind>::new()));
    let stop_poll = Arc::new(AtomicBool::new(false));
    let poller = {
        let tx = tx.clone();
        let bus = kernel.bus.clone();
        let sub = sub.clone();
        let kinds = kinds.clone();
        let stop = stop_poll.clone();
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let cursor = sub.lock().cursor;
                bus.wait(cursor, Duration::from_millis(100));
                let out = bus.poll(&mut sub.lock());
                let filter = kinds.lock().clone();
                for ev in out.events {
                    if !filter.is_empty() && !filter.contains(&ev.kind) {
                        continue;
                    }
                    let v = rpc::notification(
                        "event",
                        json!({
                            "seq": ev.seq,
                            "ts": ev.ts_wall_ns,
                            "kind": ev.kind.as_str(),
                            "payload": ev.payload,
                        }),
                    );
                    if tx.send(v).is_err() {
                        return;
                    }
                }
                if out.lagged > 0 {
                    let _ = tx.send(rpc::notification(
                        "event.lagged",
                        json!({"dropped": out.lagged}),
                    ));
                }
            }
        })
    };

    // reader loop（同步处理请求）
    let reader = {
        let tx = tx.clone();
        let kernel = kernel.clone();
        thread::spawn(move || -> std::io::Result<()> {
            let mut r = BufReader::new(stream);
            loop {
                match read_frame(&mut r, codec) {
                    Ok(Some(v)) => {
                        let Some(req) = Request::parse(&v) else {
                            continue;
                        };
                        if req.is_notification() {
                            continue;
                        }
                        let id = req.id.unwrap();
                        let resp = match dispatch(
                            &kernel,
                            conn_id,
                            &kinds,
                            codec,
                            &req.method,
                            &req.params,
                        ) {
                            Ok(result) => rpc::success(id, result),
                            Err((code, msg)) => rpc::error(Some(id), code, msg),
                        };
                        if tx.send(resp).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(_) => break,
                }
            }
            Ok(())
        })
    };

    let _ = reader.join();
    cancel_connection(&kernel, conn_id);
    stop_poll.store(true, Ordering::Relaxed);
    let _ = poller.join();
    kernel.broadcasts.write().retain(|(id, _)| *id != conn_id);
    let _ = tx.send(json!({"jsonrpc":"2.0","method":"bye"}));
    let _ = writer.join();
    Ok(())
}

type RpcResult = Result<Value, (i64, String)>;

fn invalid(msg: impl Into<String>) -> (i64, String) {
    (rpc::ERR_INVALID_PARAMS, msg.into())
}

fn dispatch(
    kernel: &Arc<Kernel>,
    conn_id: u64,
    kinds: &Arc<Mutex<Vec<EventKind>>>,
    codec: Codec,
    method: &str,
    params: &Value,
) -> RpcResult {
    match method {
        "initialize" => Ok(json!({
            "version": crate::VERSION,
            "contract": crate::proto::CONTRACT_API,
            "transport": if cfg!(windows) { "pipe" } else { "uds" },
            "codec": match codec { Codec::MsgPack => "msgpack", Codec::Json => "json" },
            "paths": {
                "install_root": kernel.paths.install_root,
                "data": kernel.paths.data,
                "workspace": kernel.paths.workspace,
                "runtime": kernel.paths.runtime,
            },
        })),
        "system.info" => Ok(json!({
            "version": crate::VERSION,
            "uptime_ms": kernel.started.elapsed().as_millis(),
            "sessions": kernel.sessions.read().len(),
            "warnings": kernel.warnings.read().clone(),
            "gate": "collaborative",
            "plugins": kernel.plugins.list().len(),
        })),
        "session.create" => {
            let id = params
                .get("id")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("s-{}", crate::util::random_token(4)));
            let workspace = params
                .get("workspace")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| kernel.workspace_from_log(&id))
                .unwrap_or_else(|| crate::engine::DEFAULT_WORKSPACE.to_string());
            let s = kernel
                .session_in_workspace(&id, &workspace)
                .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
            // 同一会话复用：若旧连接仍占着写锁（例如客户端被强杀、清理尚未完成），
            // 先取消旧 run 并让 holder 释放，避免新连接抢到 holder 后旧 turn 继续发事件。
            let previous = *s.holder.read();
            if let Some(prev) = previous {
                if prev != conn_id {
                    cancel_connection(kernel, prev);
                }
            }
            *s.holder.write() = Some(conn_id);
            kernel.emit(
                &id,
                EventKind::SessionCreated,
                json!({"conn": conn_id, "workspace": workspace}),
            );
            let mut info = s.info();
            info["workspace"] = json!(workspace);
            Ok(info)
        }
        "workspace.list" => Ok(json!({
            "root": kernel.paths.workspace,
            "workspaces": kernel.workspace_list(),
            "default": crate::engine::DEFAULT_WORKSPACE,
        })),
        "workspace.create" => {
            let name = params
                .get("name")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("name required"))?;
            let path = kernel
                .ensure_workspace(name)
                .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
            Ok(
                json!({"ok": true, "name": name.trim(), "path": path, "workspaces": kernel.workspace_list()}),
            )
        }
        // 文件附件：WebUI 传 name+data_base64；TUI 传本地 path。两种入口都先核实存在，
        // 安装目录外的本地文件由内核复制到默认工作区，返回值里的 path 才是模型路径。
        "file.attach" | "file.prepare" => {
            if let Some(path) = params.get("path").and_then(|x| x.as_str()) {
                kernel
                    .attach_file_path(std::path::Path::new(path))
                    .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))
            } else {
                let name = params
                    .get("name")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| invalid("name required for upload"))?;
                let data = params
                    .get("data_base64")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| invalid("data_base64 required for upload"))?;
                let bytes = crate::util::base64_decode(data).map_err(|e| {
                    (
                        rpc::ERR_INVALID_PARAMS,
                        format!("attachment_invalid_base64: {e}"),
                    )
                })?;
                // 可选 session：WebUI 的知识库上传需要落到当前项目工作区；
                // 未传时保持旧行为（默认工作区），不影响聊天附件。
                let workspace = params
                    .get("session")
                    .and_then(|x| x.as_str())
                    .map(|id| kernel.session(id).workspace.read().clone())
                    .unwrap_or_else(|| crate::engine::DEFAULT_WORKSPACE.to_string());
                kernel
                    .attach_file_bytes_to(name, &bytes, &workspace)
                    .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))
            }
        }
        "session.list" => {
            let log_sessions = kernel.store.list_sessions().unwrap_or_default();
            let live: HashMap<String, Value> = kernel
                .sessions
                .read()
                .iter()
                .map(|(k, v)| (k.clone(), v.info()))
                .collect();
            let mut list: Vec<Value> = log_sessions
                .iter()
                .map(|(id, n, ts)| {
                    let ws = live
                        .get(id)
                        .and_then(|v| v.get("workspace"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| kernel.workspace_from_log(id))
                        .unwrap_or_else(|| crate::engine::DEFAULT_WORKSPACE.to_string());
                    json!({"id": id, "records": n, "last_ts": ts, "live": live.get(id), "workspace": ws})
                })
                .collect();
            for (id, info) in live {
                if !list.iter().any(|x| x["id"] == json!(id)) {
                    list.push(json!({"id": id, "records": 0, "last_ts": 0, "live": info}));
                }
            }
            Ok(json!({"sessions": list}))
        }
        "session.resume" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let s = kernel.session(id);
            let role = {
                let mut h = s.holder.write();
                match *h {
                    None => {
                        *h = Some(conn_id);
                        Role::Holder
                    }
                    Some(owner) if owner == conn_id => Role::Holder,
                    Some(_) => Role::Observer,
                }
            };
            kernel.emit(
                id,
                EventKind::SessionResumed,
                json!({"conn": conn_id, "role": role}),
            );
            let events = kernel.store.read_session(id).unwrap_or_default();
            let tail: Vec<Value> = events
                .iter()
                .rev()
                .take(200)
                .rev()
                .map(|e| json!({"seq": e.seq, "kind": e.kind.as_str(), "ts": e.ts_wall_ns, "payload": e.payload}))
                .collect();
            Ok(json!({
                "session": id,
                "role": role,
                "workspace": s.workspace.read().clone(),
                "state": s.state.read().as_str(),
                "snapshot": s.snapshot.read().clone(),
                "events": tail,
                "total": events.len(),
            }))
        }
        "session.fork" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let as_id = params.get("as").and_then(|x| x.as_str()).unwrap_or("fork");
            let n = kernel
                .store
                .fork(id, as_id)
                .map_err(|e| (rpc::ERR_INTERNAL, e.to_string()))?;
            let src_ws = kernel.session(id).workspace.read().clone();
            kernel
                .session_in_workspace(as_id, &src_ws)
                .map_err(|e| (rpc::ERR_INTERNAL, e))?;
            Ok(json!({"session": as_id, "copied": n, "workspace": src_ws}))
        }
        "chat.send" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let text = params
                .get("text")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("text required"))?;
            let s = kernel.session(id);
            let holder = *s.holder.read();
            match holder {
                Some(h) if h != conn_id => {
                    return Err((
                        rpc::ERR_OBSERVER_READONLY,
                        "当前连接是观察视图（单写者模型）".into(),
                    ))
                }
                None => {
                    *s.holder.write() = Some(conn_id);
                }
                _ => {}
            }
            if matches!(
                *s.state.read(),
                SessionState::Assembling | SessionState::Generating | SessionState::ToolExecuting
            ) {
                return Err((rpc::ERR_OCCUPIED, "会话正忙".into()));
            }
            *s.state.write() = SessionState::Assembling;
            s.interrupt.store(0, Ordering::SeqCst);
            s.cancel.store(false, Ordering::SeqCst);
            let run_id = s.begin_run();
            let k = kernel.clone();
            let ss = s.clone();
            let t = text.to_string();
            thread::spawn(move || {
                if let Err(e) = k.run_turn(&ss, t, run_id) {
                    if ss.run_is_current(run_id) {
                        *ss.state.write() = SessionState::Failed;
                        *ss.error.write() = Some(e.clone());
                        k.emit(
                            &ss.id,
                            EventKind::ChatFinished,
                            json!({"status": "failed", "error": e, "run": run_id}),
                        );
                    }
                }
            });
            Ok(
                json!({"session": id, "accepted": true, "run": run_id, "turn": s.turn.load(Ordering::Relaxed)}),
            )
        }
        "chat.stop" | "chat.cancel" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let s = kernel.session(id);
            // 1 = 紧急停止；3 = 兼容旧 chat.cancel（状态仍回报 cancelled）。
            s.interrupt.store(
                if method == "chat.cancel" { 3 } else { 1 },
                Ordering::SeqCst,
            );
            s.cancel.store(true, Ordering::SeqCst);
            let active = s.active_req.lock().clone();
            if let Some((plugin, req)) = active {
                if let Ok(p) = kernel.plugins.get(&plugin) {
                    p.cancel(req);
                }
            }
            kernel.emit(
                id,
                EventKind::ToolCancelled,
                json!({"reason": "chat.stop", "preserve_context": true}),
            );
            Ok(json!({"ok": true, "stopping": true, "preserve_context": true}))
        }
        "chat.inject" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let text = params
                .get("text")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("text required"))?;
            if text.trim().is_empty() {
                return Err(invalid("text 不能为空"));
            }
            let s = kernel.session(id);
            if matches!(
                *s.state.read(),
                SessionState::Idle | SessionState::Cancelled | SessionState::Failed
            ) {
                return Err((
                    rpc::ERR_OCCUPIED,
                    "当前没有正在运行的回合；请用 chat.send".into(),
                ));
            }
            // 先写入上下文，再中断当前生成；run_turn 会在本轮边界消费 interrupt=2 并继续。
            kernel.emit(
                id,
                EventKind::UserMessage,
                json!({"text": text, "source": "steer", "during_turn": true, "ts": crate::proto::types::now_wall_ns()}),
            );
            s.interrupt.store(2, Ordering::SeqCst);
            let active = s.active_req.lock().clone();
            if let Some((plugin, req)) = active {
                if let Ok(p) = kernel.plugins.get(&plugin) {
                    p.cancel(req);
                }
            }
            Ok(json!({"ok": true, "injected": true, "mode": "steer"}))
        }
        "context.compact" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let v = kernel
                .compact_session(id)
                .map_err(|e| (rpc::ERR_OCCUPIED, e))?;
            Ok(v)
        }
        "event.subscribe" => {
            let ks = params
                .get("kinds")
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default();
            let mut out = Vec::new();
            for k in ks {
                if let Some(s) = k.as_str() {
                    if let Some(kind) = EventKind::parse(s) {
                        out.push(kind);
                    }
                }
            }
            *kinds.lock() = out;
            Ok(json!({"ok": true}))
        }
        "tool.confirm" | "tool.deny" => {
            let token = params
                .get("token")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("token required"))?;
            let allow = method == "tool.confirm"
                && params
                    .get("allow")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(true);
            Ok(json!({"ok": kernel.resolve_confirm(token, allow)}))
        }
        "ctx.inspect" => {
            let id = params
                .get("session")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("session required"))?;
            let s = kernel.session(id);
            // 诊断接口绝不阻塞：若会话锁被长回合短暂占用，返回 busy 而不是挂住前端。
            let state = s
                .state
                .try_read()
                .map(|g| g.as_str().to_string())
                .unwrap_or_else(|| "busy".into());
            let snapshot = s
                .snapshot
                .try_read()
                .map(|g| g.clone())
                .unwrap_or(Value::Null);
            Ok(json!({
                "session": id,
                "state": state,
                "snapshot": snapshot,
                "turn": s.turn.load(Ordering::Relaxed),
            }))
        }
        "config.get" => {
            let cfg = kernel.config_json();
            match params.get("path").and_then(|x| x.as_str()) {
                Some(p) => {
                    let pointer = if p.starts_with('/') {
                        p.to_string()
                    } else {
                        format!("/{}", p.split('.').collect::<Vec<_>>().join("/"))
                    };
                    Ok(json!({
                        "value": cfg.pointer(&pointer).cloned().unwrap_or(Value::Null),
                        "config": cfg
                    }))
                }
                None => Ok(cfg),
            }
        }
        "config.set" => {
            if let Some(path) = params.get("path").and_then(|x| x.as_str()) {
                let value = params
                    .get("value")
                    .cloned()
                    .ok_or_else(|| invalid("config.set 的 path 与 value 必须同时提供"))?;
                let cfg = kernel
                    .set_config_path(path, value)
                    .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
                return Ok(json!({"config": cfg}));
            }
            let patch = params
                .get("patch")
                .cloned()
                .or_else(|| params.get("value").cloned())
                .ok_or_else(|| invalid("config.set 需要 patch，或 path + value"))?;
            if !patch.is_object() {
                return Err(invalid(
                    "config.set 的 patch 必须是对象；单字段请用 path + value",
                ));
            }
            let cfg = kernel
                .set_config(&patch)
                .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
            Ok(json!({"config": cfg}))
        }
        "config.replace" => {
            let full = params
                .get("config")
                .cloned()
                .or_else(|| params.get("value").cloned())
                .ok_or_else(|| invalid("config.replace 需要完整 config 对象"))?;
            let cfg = kernel
                .replace_config(&full)
                .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
            Ok(json!({"config": cfg}))
        }
        "storage.stats" => Ok(kernel.storage_stats()),
        "storage.gc" => {
            let dry = params
                .get("dry_run")
                .and_then(|x| x.as_bool())
                .unwrap_or(true);
            Ok(kernel.storage_gc(dry))
        }
        "search.status" => {
            let cfg = kernel.cfg.read().clone();
            let provider = cfg.search_provider.trim().to_string();
            let configured = match provider.as_str() {
                "local" => kernel.plugins.get("search").is_ok(),
                "deepseek" => std::env::var(&cfg.search_api_key_env)
                    .ok()
                    .map(|v| !v.trim().is_empty())
                    .unwrap_or(false),
                _ => false,
            };
            let (billing, engines) = if provider == "local" {
                (
                    "本地搜索免费：直接抓取公开网页，无 API Key；目标站点限速与 robots/ToS 由使用者遵守",
                    json!(["bing", "duckduckgo", "wikipedia", "hackernews", "github"]),
                )
            } else {
                (
                    "DeepSeek Search/Fetch 每 1,000 次成功请求 5 元；服务端工具搜索不单独计费但消耗模型 token",
                    json!([]),
                )
            };
            Ok(json!({
                "provider": provider,
                "base_url": cfg.search_base_url,
                "key_env": cfg.search_api_key_env,
                "count": cfg.search_count,
                "configured": configured,
                "billing": billing,
                "engines": engines,
                "methods": ["search", "news", "fetch", "suggest", "status"],
                "api_key_required": provider == "deepseek",
            }))
        }
        "provider.models" => {
            let cfg = kernel.config_json();
            let provider = params
                .get("provider")
                .and_then(|x| x.as_str())
                .or_else(|| cfg.get("provider_plugin").and_then(|x| x.as_str()))
                .unwrap_or("provider-mock")
                .to_string();
            let base_url = params
                .get("base_url")
                .and_then(|x| x.as_str())
                .or_else(|| cfg.get("base_url").and_then(|x| x.as_str()))
                .unwrap_or("http://127.0.0.1:11434")
                .to_string();
            let model = params
                .get("model")
                .and_then(|x| x.as_str())
                .or_else(|| cfg.get("model").and_then(|x| x.as_str()))
                .unwrap_or("qwen2.5:7b")
                .to_string();
            let Ok(p) = kernel.plugins.get(&provider) else {
                return Ok(
                    json!({"provider": provider, "models": [], "error": "provider 插件未安装"}),
                );
            };
            let api_key = params
                .get("api_key")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    cfg.get("provider_api_key")
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_default();
            match p.call(
                "probe",
                json!({"base_url": base_url, "model": model, "api_key": api_key}),
            ) {
                Ok(v) => {
                    let mut models: Vec<String> = Vec::new();
                    for m in v
                        .get("models")
                        .and_then(|x| x.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|x| x.as_str())
                    {
                        if !models.iter().any(|x| x == m) {
                            models.push(m.to_string());
                        }
                    }
                    Ok(json!({"provider": provider, "models": models, "probe": v}))
                }
                Err(e) => Ok(json!({"provider": provider, "models": [], "error": e.to_string()})),
            }
        }
        "plugin.list" => {
            let reg = kernel.registry.list();
            let live = kernel.plugins.list();
            Ok(json!({
                "registry": reg,
                // rc.5.11：不与 live 绑定，保留已停用/已移除插件的最近启动失败。
                "start_failures": kernel.plugins.start_failures(),
                "live": live.iter().map(|(n, st, m)| json!({
                    "name": n,
                    "state": st,
                    "manifest": m,
                    "last_exit": kernel.plugins.last_exit(n),
                    "start_error": kernel.plugins.start_failure(n).map(|f| f.error),
                    "start_failure": kernel.plugins.start_failure(n),
                })).collect::<Vec<_>>(),
            }))
        }
        "plugin.selftest" => Ok(kernel.plugins.selftest()),
        // N81（rc.5.14）：回收全部插件进程并重建 spawn 通道，尝试免重启恢复。
        "plugin.recover" => Ok(kernel.plugins.recover_spawn_channel()),
        "plugin.settings" => {
            // 内核只转述：插件在 plugin.json 里声明什么，前端就渲染什么。
            let name = params
                .get("name")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("name required"))?;
            let schema = kernel
                .registry
                .find(name)
                .and_then(|e| e.settings.clone())
                .or_else(|| {
                    kernel
                        .plugins
                        .list()
                        .into_iter()
                        .find(|(n, _, _)| n == name)
                        .and_then(|(_, _, m)| m.and_then(|m| m.settings))
                })
                .ok_or_else(|| (rpc::ERR_NO_SESSION, format!("插件 {name} 未声明设置项")))?;
            let root = schema.root_for(name);
            let cfg = kernel.config_json();
            let mut values = serde_json::Map::new();
            let mut defaults = serde_json::Map::new();
            for f in &schema.fields {
                let pointer = format!(
                    "/{}",
                    f.path(&root).split('.').collect::<Vec<_>>().join("/")
                );
                // 未配置或显式 null 时回传声明默认值：前端直接保存即可，
                // 不会再出现“页面空白、保存后提示需配置”的断链。
                let value = match cfg.pointer(&pointer).cloned() {
                    Some(Value::Null) | None => f.default.clone(),
                    Some(v) => v,
                };
                values.insert(f.key.clone(), value);
                defaults.insert(f.key.clone(), f.default.clone());
            }
            Ok(json!({
                "name": name,
                "root": root,
                "title": schema.title,
                "description": schema.description,
                "fields": schema.fields,
                "values": Value::Object(values),
                "defaults": Value::Object(defaults),
            }))
        }
        "plugin.enable" | "plugin.disable" => {
            let name = params
                .get("name")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("name required"))?;
            // N66：`plugin.enable` 允许用 enabled:false 明确关闭；未传时按方法名。
            let on = params
                .get("enabled")
                .and_then(|x| x.as_bool())
                .unwrap_or(method == "plugin.enable");
            let entry = kernel
                .registry
                .enable(name, on)
                .ok_or_else(|| (rpc::ERR_NO_SESSION, "插件未登记".to_string()))?;
            if on {
                if let Some(spec) = kernel.registry.specs().into_iter().find(|s| s.name == name) {
                    kernel.plugins.register_spec(spec);
                } else {
                    return Err((
                        rpc::ERR_INTERNAL,
                        format!("插件 {name} 没有可启动的运行规格"),
                    ));
                }
                // N68：注册表 enabled=true 不等于进程可用。先完成 spawn + initialize
                // 握手；失败就回滚启用状态，不能返回 enabled:true 后让下一条命令撞上 crashed。
                if let Err(e) = kernel.plugins.ensure_started(name) {
                    let _ = kernel.registry.enable(name, false);
                    kernel.plugins.unregister(name);
                    return Err((rpc::ERR_INTERNAL, format!("插件 {name} 启动失败: {e}")));
                }
            } else {
                kernel.plugins.unregister(name);
            }
            Ok(json!({"ok": true, "enabled": on, "plugin": entry}))
        }
        "plugin.commands" => {
            // 只列已启用插件的命令；TUI 不认识任何具体命令，按声明展示。
            let commands: Vec<Value> = kernel
                .registry
                .tui_commands()
                .into_iter()
                .map(|(plugin, name, c)| {
                    json!({
                        "plugin": plugin,
                        "name": name,
                        "usage": c.usage,
                        "description": c.description,
                    })
                })
                .collect();
            Ok(json!({"commands": commands}))
        }
        "plugin.command" => {
            let command = params
                .get("command")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().trim_start_matches('/'))
                .filter(|s| !s.is_empty())
                .ok_or_else(|| invalid("command required"))?;
            // N64：args 必须是字符串。数组/对象过去会被静默当成空串，最终报
            // “缺少文件路径”，把协议错误伪装成业务错误。
            let args = match params.get("args") {
                None => "",
                Some(Value::String(s)) => s.as_str(),
                Some(_) => {
                    return Err(invalid(
                        "args 必须是字符串（例如 \"notes.md\"），不接受数组或对象",
                    ))
                }
            };
            let wanted_plugin = params.get("plugin").and_then(|x| x.as_str());
            let declared = kernel.registry.tui_commands();
            let matches: Vec<_> = declared
                .iter()
                .filter(|(plugin, name, _)| {
                    name == command && wanted_plugin.map(|p| p == plugin).unwrap_or(true)
                })
                .cloned()
                .collect();
            if matches.is_empty() {
                return Err((
                    rpc::ERR_METHOD_NOT_FOUND,
                    format!("没有启用的插件声明命令 /{command}"),
                ));
            }
            if matches.len() > 1 {
                let owners: Vec<String> = matches.iter().map(|(p, _, _)| p.clone()).collect();
                return Err((
                    rpc::ERR_INVALID_PARAMS,
                    format!(
                        "命令 /{command} 被多个插件声明（{}），请指定 plugin",
                        owners.join(", ")
                    ),
                ));
            }
            let (plugin, _, command_decl) = &matches[0];
            // 会话工作区：命令里的相对路径按当前项目解析；无会话时退回安装根 workspace。
            let workspace = if let Some(ws) = params.get("workspace").and_then(|x| x.as_str()) {
                ws.to_string()
            } else if let Some(id) = params.get("session").and_then(|x| x.as_str()) {
                let s = kernel.session(id);
                let ws = s.workspace.read().clone();
                kernel
                    .workspace_path(&ws)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| kernel.paths.workspace.to_string_lossy().into_owned())
            } else {
                kernel.paths.workspace.to_string_lossy().into_owned()
            };
            let settings = if plugin == "kb" {
                let s = kernel.kb_settings();
                // 只有写入向量或检索时才依赖 embedding。清空、列表、统计、
                // 删除、导出、导入都应能在模型为空或向量服务不可用时执行；
                // 清空自身会先备份旧索引。
                let needs_embedding = matches!(command_decl.name.as_str(), "kb-add" | "kb-search");
                if needs_embedding {
                    kernel
                        .kb_preflight(&s)
                        .map_err(|e| (rpc::ERR_INVALID_PARAMS, e))?;
                }
                s
            } else {
                kernel.plugin_settings(plugin)
            };
            let proc = kernel
                .plugins
                .get(plugin)
                .map_err(|e| (rpc::ERR_INTERNAL, format!("插件 {plugin} 未就绪: {e}")))?;
            let wait = if plugin == "kb" {
                Some(std::time::Duration::from_secs(
                    kernel.kb_wait_secs(&settings).saturating_add(30),
                ))
            } else {
                None
            };
            let result = if let Some(wait) = wait {
                proc.call_with_timeout(
                    "tui.command",
                    json!({
                        "command": command_decl.name,
                        "args": args,
                        "workspace": workspace,
                        "data": kernel.paths.data,
                        "install_root": kernel.paths.install_root,
                        "settings": settings,
                    }),
                    wait,
                )
                .map_err(|e| {
                    let msg = if matches!(&e, crate::runtime::PluginError::Timeout) {
                        "等待向量模型超时；首次加载大模型可能较慢，可在 kb 插件设置中增大“等待向量模型最大时间”".to_string()
                    } else {
                        e.to_string()
                    };
                    (rpc::ERR_INTERNAL, format!("插件 {plugin} 执行失败: {msg}"))
                })?
            } else {
                proc.call(
                    "tui.command",
                    json!({
                        "command": command_decl.name,
                        "args": args,
                        "workspace": workspace,
                        "data": kernel.paths.data,
                        "install_root": kernel.paths.install_root,
                        "settings": settings,
                    }),
                )
                .map_err(|e| (rpc::ERR_INTERNAL, format!("插件 {plugin} 执行失败: {e}")))?
            };
            Ok(json!({
                "ok": true,
                "plugin": plugin,
                "command": command_decl.name,
                "result": result,
            }))
        }
        "plugin.install" => {
            let path = params
                .get("path")
                .and_then(|x| x.as_str())
                .ok_or_else(|| invalid("path required"))?;
            let e = kernel
                .registry
                .install(Path::new(path))
                .map_err(|e| (rpc::ERR_INTERNAL, e.to_string()))?;
            if e.enabled {
                if let Some(spec) = kernel
                    .registry
                    .specs()
                    .into_iter()
                    .find(|s| s.name == e.name)
                {
                    kernel.plugins.register_spec(spec);
                }
            }
            Ok(json!({"installed": e}))
        }
        _ => Err((rpc::ERR_METHOD_NOT_FOUND, format!("未知方法 {method}"))),
    }
}

/// 供 bench / doctor 直接嵌入使用时构造一条内存内 UDS 服务器。
pub fn spawn_server(
    kernel: Arc<Kernel>,
    socket: PathBuf,
    codec: Codec,
) -> std::io::Result<(Arc<Server>, thread::JoinHandle<()>)> {
    let srv = Server::new(kernel, socket, codec);
    let s2 = srv.clone();
    let h = thread::spawn(move || {
        let _ = s2.run();
    });
    Ok((srv, h))
}

/// 等待 socket 可连接（冷启动测量用）。
/// 必须用单次探测：带 deadline 的 `connect` 会把 Windows 的重试等待算进冷启动。
pub fn wait_ready(socket: &Path, timeout: Duration) -> std::io::Result<()> {
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if crate::ipc::try_connect(socket).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(1));
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "socket not ready",
    ))
}
