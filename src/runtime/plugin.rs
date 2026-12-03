//! 进程外插件监管：握手、调用、流式通知、崩溃重试、取消传播。
//!
//! 传输：stdio + 长度前缀 msgpack 帧（`Codec::MsgPack`）；`--json` 时退回 JSON-RPC 兼容模式。

use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::governance::sandbox::{self, SandboxCfg};
use crate::proto::types::{PluginManifest, CONTRACT_API};
use crate::proto::{read_frame, write_frame, Codec};

#[derive(Debug, Clone)]
pub struct PluginSpec {
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub codec: Codec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginState {
    Starting,
    Ready,
    Degraded,
    Stopped,
    Crashed,
}

#[derive(Debug, Clone)]
pub enum PluginError {
    Io(String),
    Crashed,
    Timeout,
    Rpc { code: i64, message: String },
    ApiIncompatible(String),
    NotReady,
    NotInstalled(String),
}

/// 子进程退出记录：用于 N70 的“进程消失无日志”诊断。
#[derive(Debug, Clone, Serialize)]
pub struct PluginExit {
    pub at_ms: u64,
    pub code: Option<i32>,
    pub success: bool,
}

/// 最近一次启动失败：进程没有活下来，`plugin.list` 仍要能看到原因。
/// N72 的 provider-ollama 在脏内核下连续启动失败，过去只剩一个 `stopped`。
#[derive(Debug, Clone, Serialize)]
pub struct PluginStartFailure {
    pub at_ms: u64,
    pub attempts: u32,
    pub error: String,
    /// 子进程退出码（若在握手失败时已经拿到）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit: Option<PluginExit>,
    /// 握手失败时的 stderr 尾部（最多 8 KiB）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
    /// 最后一次失败尝试的 `Child` 是否已显式关闭（N73）。
    /// `false` 表示失败发生在 CreateProcess 之前，或旧版本没有该诊断。
    pub child_closed: bool,
    /// 最后一次 spawn 通道探测（rc.5.10H）。把日志里的诊断同步进 RPC，
    /// 真机报告不必再靠 serve 日志猜 `cmd /C exit 0` 的结果。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn_probe: Option<String>,
    /// 发生失败时内核自身所在的 Windows Job 快照（rc.5.10H）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<crate::runtime::job::JobStatus>,
}

/// rc.5.10H：Windows 上插件进程实际使用的创建标志。
/// 默认仍是 CREATE_NO_WINDOW；如果探测发现 DETACHED_PROCESS 能绕过
/// 控制台/桌面堆问题，会在本次内核生命周期内切换。
#[cfg(windows)]
static SPAWN_FLAGS: AtomicU32 = AtomicU32::new(0x0800_0000);

#[cfg(windows)]
fn spawn_flags() -> u32 {
    SPAWN_FLAGS.load(Ordering::Relaxed)
}

/// rc.5.11：判断 `spawn_probe` 是否证明三条 Windows 创建路径全部失败。
/// 只要有一条 `ok`（含 breakaway 成功），就不能熔断。
fn probe_all_variants_failed(probe: &str) -> bool {
    if probe.contains("n/a") || probe.contains("breakaway(/D)=ok") {
        return false;
    }
    ["no_window(/D)=", "no_window(/C)=", "detached(/D)="]
        .iter()
        .all(|label| {
            probe
                .split('；')
                .find_map(|part| part.trim().strip_prefix(label))
                .map(|v| v.trim() != "ok")
                .unwrap_or(false)
        })
}

/// rc.5.12：首次登记内置插件后的首次进程创建最多 6 次，
/// 覆盖 Windows 首次扫描 12 个 exe 的窗口；稳态仍是 4 次。
fn spawn_attempt_limit(first_spawn: bool) -> usize {
    if first_spawn {
        6
    } else {
        4
    }
}

/// 首次窗口的退避更长：1/2/3/5/8 秒，合计约 19 秒。
/// 稳态 exit5 仍是 1/2/3 秒；普通崩溃仍是 200/400/600 ms。
fn spawn_retry_delay_ms(first_spawn: bool, exit5: bool, attempt_no: u32) -> u64 {
    if first_spawn && exit5 {
        match attempt_no {
            1 => 1_000,
            2 => 2_000,
            3 => 3_000,
            4 => 5_000,
            _ => 8_000,
        }
    } else if exit5 {
        1_000 * attempt_no as u64
    } else {
        200 * attempt_no as u64
    }
}

/// N72：在插件启动失败后探测“当前进程还能不能创建任何子进程”。
/// rc.5.9 真机已经证明 `cmd /C exit 0` 本身会以 5 退出；因此探测不能只报
/// ok/失败，而要分别测试：
/// - `/D`（跳过 AutoRun）与不带 `/D`；
/// - CREATE_NO_WINDOW、DETACHED_PROCESS、允许时的 CREATE_BREAKAWAY_FROM_JOB；
/// - 使用绝对路径 `%SystemRoot%\System32\cmd.exe`，避免 COMSPEC 被污染。
/// 若 DETACHED_PROCESS 可用而 CREATE_NO_WINDOW 不可用，会自动切换创建标志。
#[cfg(windows)]
fn spawn_probe() -> String {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};

    const NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED: u32 = 0x0000_0008;
    const BREAKAWAY: u32 = 0x0100_0000;

    fn run(shell: &Path, args: &[&str], flags: u32) -> String {
        let mut cmd = Command::new(shell);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd.creation_flags(flags);
        match cmd.output() {
            Ok(out) if out.status.success() => "ok".into(),
            Ok(out) => match out.status.code() {
                Some(code) => format!("exit{code}"),
                None => "exit?".into(),
            },
            Err(e) => format!("create:{e}"),
        }
    }

    let shell = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .map(|p| p.join("System32").join("cmd.exe"))
        .filter(|p| p.exists())
        .or_else(|| std::env::var_os("COMSPEC").map(PathBuf::from))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("cmd.exe"));
    let job = crate::runtime::job::status();

    let no_window = run(&shell, &["/D", "/C", "exit", "0"], NO_WINDOW);
    let autorun = run(&shell, &["/C", "exit", "0"], NO_WINDOW);
    let detached = run(&shell, &["/D", "/C", "exit", "0"], DETACHED);
    let mut parts = vec![
        format!("cmd={}", shell.display()),
        format!("no_window(/D)={no_window}"),
        format!("no_window(/C)={autorun}"),
        format!("detached(/D)={detached}"),
    ];

    let mut chosen = if no_window == "ok" {
        NO_WINDOW
    } else if detached == "ok" {
        DETACHED
    } else if job.breakaway_ok || job.silent_breakaway_ok {
        let breakaway = run(&shell, &["/D", "/C", "exit", "0"], NO_WINDOW | BREAKAWAY);
        parts.push(format!("breakaway(/D)={breakaway}"));
        if breakaway == "ok" {
            NO_WINDOW | BREAKAWAY
        } else {
            spawn_flags()
        }
    } else {
        spawn_flags()
    };
    if no_window != "ok" && detached == "ok" && chosen != DETACHED {
        chosen = DETACHED;
    }
    if chosen != spawn_flags() {
        SPAWN_FLAGS.store(chosen, Ordering::Relaxed);
        eprintln!(
            "[plugin] spawn 创建标志切换: 0x{chosen:08x}（no_window={no_window}, detached={detached}）"
        );
    }
    let mode = if chosen == DETACHED {
        "detached"
    } else if chosen & BREAKAWAY != 0 {
        "no_window+breakaway"
    } else {
        "no_window"
    };
    format!("{}；选用 {mode}(0x{chosen:08x})", parts.join("；"))
}

#[cfg(not(windows))]
fn spawn_probe() -> String {
    "n/a（非 Windows）".into()
}

/// 一次 spawn 尝试的完整失败信息。`spawn_spec` 用它区分“CreateProcess 失败”
/// 与“进程创建成功、握手前退出”，并把退出码/stderr 带进 `start_error`。
#[derive(Debug)]
pub struct PluginSpawnError {
    pub error: PluginError,
    pub exit: Option<PluginExit>,
    pub stderr: String,
    /// 失败尝试的 `Child` 是否已经被显式取走并关闭（N73）。
    pub child_closed: bool,
}

impl PluginSpawnError {
    fn new(error: PluginError) -> Self {
        Self {
            error,
            exit: None,
            stderr: String::new(),
            child_closed: false,
        }
    }

    pub fn detail(&self) -> String {
        let mut out = self.error.to_string();
        if let Some(exit) = &self.exit {
            match exit.code {
                Some(5) => out.push_str("（退出码 5 / ERROR_ACCESS_DENIED）"),
                Some(code) => out.push_str(&format!("（退出码 {code}）")),
                None => out.push_str("（退出码未知）"),
            }
        }
        if self.child_closed {
            out.push_str("；Child 句柄已关闭");
        }
        let stderr = self.stderr.trim();
        if !stderr.is_empty() {
            let tail: String = stderr
                .chars()
                .rev()
                .take(1024)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            out.push_str("；stderr: ");
            out.push_str(&tail);
        }
        out
    }
}

impl std::fmt::Display for PluginSpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail())
    }
}

impl From<PluginError> for PluginSpawnError {
    fn from(error: PluginError) -> Self {
        Self::new(error)
    }
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginError::Io(s) => write!(f, "io: {s}"),
            PluginError::Crashed => write!(f, "plugin crashed"),
            PluginError::Timeout => write!(f, "plugin call timeout"),
            PluginError::Rpc { code, message } => write!(f, "rpc {code}: {message}"),
            PluginError::ApiIncompatible(s) => write!(f, "api incompatible: {s}"),
            PluginError::NotReady => write!(f, "plugin not ready"),
            PluginError::NotInstalled(s) => write!(f, "plugin not installed: {s}"),
        }
    }
}

pub struct PluginProc {
    pub name: String,
    pub spec: PluginSpec,
    manifest: RwLock<Option<PluginManifest>>,
    state: RwLock<PluginState>,
    /// `None` 表示句柄已经被显式取走并关闭；用于 N73 的确定性回收。
    child: Mutex<Option<Child>>,
    child_closed: AtomicBool,
    stdin: Mutex<Option<ChildStdin>>,
    pending: Mutex<HashMap<u64, Sender<Value>>>,
    streams: Mutex<HashMap<u64, Sender<Value>>>,
    next_id: AtomicU64,
    failures: AtomicU32,
    stderr_tail: Mutex<String>,
    /// stderr 已读到 EOF（读线程结束后置位）；握手失败时据此等待尾部内容。
    stderr_done: AtomicBool,
    stop_requested: AtomicBool,
    exit: Mutex<Option<PluginExit>>,
    call_timeout: Duration,
}

const MAX_FAILURES_BEFORE_DEGRADE: u32 = 3;

fn proc_stopped(weak: &Weak<PluginProc>) -> bool {
    weak.upgrade()
        .map(|p| p.stop_requested.load(Ordering::Acquire))
        .unwrap_or(true)
}

impl PluginProc {
    /// 拉起进程并完成 `initialize` 握手。
    pub fn spawn(
        spec: PluginSpec,
        sandbox_cfg: &SandboxCfg,
        call_timeout: Duration,
        env: &[(String, String)],
    ) -> Result<Arc<Self>, PluginSpawnError> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // 子插件是纯 stdio 进程；不要让它继承控制台窗口/控制事件。
            // rc.5.10H：优先使用探测后选定的标志。若 CREATE_NO_WINDOW 在
            // 当前 Job/桌面堆下会让子进程以 5 退出，spawn_probe 会切换为
            // DETACHED_PROCESS 或（允许时）CREATE_BREAKAWAY_FROM_JOB。
            cmd.creation_flags(spawn_flags());
        }
        sandbox::apply(&mut cmd, sandbox_cfg);
        for (k, v) in env {
            cmd.env(k, v);
        }
        // N74：让插件在 main 入口打一行 stderr；若失败时仍为空，说明进程
        // 在 Rust main 之前就被 Job/加载器终止，而不是卡在某次 RPC 调用。
        cmd.env("FEATHER_TRACE_SPAWN", "1");
        // 本地 provider 不应被宿主机的 HTTP(S)_PROXY 截走；保留已有 NO_PROXY 并补齐回环地址。
        let existing = std::env::var("NO_PROXY")
            .or_else(|_| std::env::var("no_proxy"))
            .unwrap_or_default();
        let mut no_proxy = existing.clone();
        for host in ["127.0.0.1", "localhost", "::1"] {
            if !no_proxy.split(',').any(|x| x.trim() == host) {
                if !no_proxy.is_empty() {
                    no_proxy.push(',');
                }
                no_proxy.push_str(host);
            }
        }
        if no_proxy != existing {
            cmd.env("NO_PROXY", &no_proxy).env("no_proxy", &no_proxy);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| PluginSpawnError::new(PluginError::Io(e.to_string())))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| PluginSpawnError::new(PluginError::Io("no stdin".into())))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PluginSpawnError::new(PluginError::Io("no stdout".into())))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| PluginSpawnError::new(PluginError::Io("no stderr".into())))?;

        let proc = Arc::new(Self {
            name: spec.name.clone(),
            spec,
            manifest: RwLock::new(None),
            state: RwLock::new(PluginState::Starting),
            child: Mutex::new(Some(child)),
            child_closed: AtomicBool::new(false),
            stdin: Mutex::new(Some(stdin)),
            pending: Mutex::new(HashMap::new()),
            streams: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            failures: AtomicU32::new(0),
            stderr_tail: Mutex::new(String::new()),
            stderr_done: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            exit: Mutex::new(None),
            call_timeout,
        });

        // stdout reader
        let weak: Weak<PluginProc> = Arc::downgrade(&proc);
        thread::spawn(move || {
            let mut r = BufReader::new(stdout);
            loop {
                match read_frame(&mut r, Codec::MsgPack) {
                    Ok(Some(v)) => {
                        if let Some(p) = weak.upgrade() {
                            p.dispatch(v);
                        } else {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(_) => break,
                }
            }
            if let Some(p) = weak.upgrade() {
                p.mark_crashed();
            }
        });

        // stderr drain（只保留尾部，避免占内存）
        let weak2: Weak<PluginProc> = Arc::downgrade(&proc);
        thread::spawn(move || {
            let mut r = BufReader::new(stderr);
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
            if let Some(p) = weak2.upgrade() {
                let s = String::from_utf8_lossy(&buf);
                let mut tail = p.stderr_tail.lock();
                let mut start = s.len().saturating_sub(8192);
                while start < s.len() && !s.is_char_boundary(start) {
                    start += 1;
                }
                *tail = s[start..].to_string();
                p.stderr_done.store(true, Ordering::Release);
            }
        });

        // 子进程存活监控：记录退出码，避免 N70 那种“进程消失但内核无日志”。
        let weak3: Weak<PluginProc> = Arc::downgrade(&proc);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(100));
            if proc_stopped(&weak3) {
                break;
            }
            let Some(p) = weak3.upgrade() else { break };
            let (status, has_child) = {
                let mut c = p.child.lock();
                match c.as_mut() {
                    Some(child) => (
                        match child.try_wait() {
                            Ok(Some(s)) => Some(s),
                            _ => None,
                        },
                        true,
                    ),
                    None => (None, false),
                }
            };
            if !has_child {
                break;
            }
            if let Some(status) = status {
                p.record_exit(status);
                break;
            }
        });

        // 握手
        let init = proc
            .call(
                "initialize",
                json!({
                    "contract": "plugin",
                    "api": CONTRACT_API,
                    "client": "featheragent",
                    "codec": "msgpack",
                }),
            )
            .map_err(|e| {
                // 真机上的 `初始化失败: plugin crashed` 过去常缺退出码/stderr；
                // 这里在放弃本次尝试前给 stderr 读线程和 waiter 一个很短的落地窗口。
                let exit = proc.wait_for_exit(Duration::from_millis(250));
                let stderr = proc.wait_for_stderr(Duration::from_millis(250));
                // N73：不依赖 Arc drop 才释放 Child；失败尝试在这里显式取走
                // 进程句柄，kill/wait 后由局部变量 drop 关闭。
                let child_closed = proc.close_child();
                // `close_child` 可能才拿到退出码（例如握手超时后 kill）；
                // 以关闭后的 `last_exit` 为准，避免失败记录缺退出码。
                let exit = proc.last_exit().or(exit);
                let detail = PluginSpawnError {
                    error: e,
                    exit,
                    stderr,
                    child_closed,
                };
                eprintln!("[plugin] {} 初始化失败: {}", proc.name, detail.detail());
                detail
            })?;
        let manifest: PluginManifest = match serde_json::from_value(init) {
            Ok(m) => m,
            Err(e) => {
                let error = PluginError::ApiIncompatible(format!("bad manifest: {e}"));
                proc.close_child();
                return Err(PluginSpawnError {
                    error,
                    exit: proc.last_exit(),
                    stderr: proc.stderr_tail(),
                    child_closed: true,
                });
            }
        };
        if let Err(error) = check_api(&manifest.api) {
            proc.close_child();
            return Err(PluginSpawnError {
                error,
                exit: proc.last_exit(),
                stderr: proc.stderr_tail(),
                child_closed: true,
            });
        }
        *proc.manifest.write() = Some(manifest);
        *proc.state.write() = PluginState::Ready;
        Ok(proc)
    }

    pub fn manifest(&self) -> Option<PluginManifest> {
        self.manifest.read().clone()
    }

    pub fn state(&self) -> PluginState {
        *self.state.read()
    }

    pub fn failures(&self) -> u32 {
        self.failures.load(Ordering::Relaxed)
    }

    pub fn stderr_tail(&self) -> String {
        self.stderr_tail.lock().clone()
    }

    /// 握手失败时同步拿一次退出码；waiter 线程可能还没来得及记录。
    fn wait_for_exit(&self, timeout: Duration) -> Option<PluginExit> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(exit) = self.last_exit() {
                return Some(exit);
            }
            let spent = {
                let mut c = self.child.lock();
                match c.as_mut() {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => {
                            drop(c);
                            self.record_exit(status);
                            return self.last_exit();
                        }
                        Ok(None) => false,
                        Err(_) => true,
                    },
                    None => true,
                }
            };
            if spent || Instant::now() >= deadline {
                return self.last_exit();
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// 等 stderr 读到 EOF 或超时，返回尾部。避免“初始化失败但 stderr 为空”的竞态。
    fn wait_for_stderr(&self, timeout: Duration) -> String {
        let deadline = Instant::now() + timeout;
        while !self.stderr_done.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        self.stderr_tail()
    }

    pub fn last_exit(&self) -> Option<PluginExit> {
        self.exit.lock().clone()
    }

    /// 非阻塞检查一次退出码；用于 sweep 时发现“状态还没被 waiter 更新”的
    /// 已退出进程。返回 `true` 表示进程已退出或句柄已关闭。
    pub fn poll_exit(&self) -> bool {
        let status = {
            let mut c = self.child.lock();
            match c.as_mut() {
                Some(child) => match child.try_wait() {
                    Ok(Some(s)) => Some(s),
                    _ => None,
                },
                None => return true,
            }
        };
        if let Some(status) = status {
            self.record_exit(status);
            true
        } else {
            false
        }
    }

    fn dispatch(self: &Arc<Self>, v: Value) {
        if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
            // 响应
            if let Some(tx) = self.pending.lock().remove(&id) {
                let _ = tx.send(v);
                return;
            }
            // 流式响应也可能带 id
            if let Some(tx) = self.streams.lock().get(&id) {
                let _ = tx.send(v);
                return;
            }
        }
        // 通知
        let req = v
            .get("params")
            .and_then(|p| p.get("req"))
            .and_then(|x| x.as_u64());
        if let Some(req) = req {
            if let Some(tx) = self.streams.lock().get(&req) {
                let _ = tx.send(v);
            }
        }
    }

    fn mark_crashed(self: &Arc<Self>) {
        if self.stop_requested.load(Ordering::Acquire) {
            return;
        }
        *self.state.write() = PluginState::Crashed;
        // 丢弃所有等待者 → 调用方收到 Crashed
        self.pending.lock().clear();
        self.streams.lock().clear();
    }

    fn record_exit(&self, status: std::process::ExitStatus) {
        let intentional = self.stop_requested.load(Ordering::Relaxed);
        *self.exit.lock() = Some(PluginExit {
            at_ms: crate::util::now_ms() as u64,
            code: status.code(),
            success: status.success(),
        });
        if intentional {
            *self.state.write() = PluginState::Stopped;
            return;
        }
        *self.state.write() = PluginState::Crashed;
        self.pending.lock().clear();
        self.streams.lock().clear();
        let stderr = self.stderr_tail();
        if stderr.is_empty() {
            eprintln!("[plugin] {} 意外退出: {:?}", self.name, status);
        } else {
            eprintln!(
                "[plugin] {} 意外退出: {:?}; stderr 尾部: {}",
                self.name, status, stderr
            );
        }
    }

    fn write_msg(&self, v: &Value) -> Result<(), PluginError> {
        let mut guard = self.stdin.lock();
        let Some(w) = guard.as_mut() else {
            return Err(PluginError::NotReady);
        };
        write_frame(w, v, self.spec.codec).map_err(|e| PluginError::Io(e.to_string()))
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, PluginError> {
        self.call_with_timeout(method, params, self.call_timeout)
    }

    pub fn call_with_timeout(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, PluginError> {
        if matches!(self.state(), PluginState::Crashed | PluginState::Stopped) {
            return Err(PluginError::Crashed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().insert(id, tx);
        let req = crate::proto::rpc::request(id, method, params);
        if let Err(e) = self.write_msg(&req) {
            self.pending.lock().remove(&id);
            return Err(e);
        }
        match rx.recv_timeout(timeout) {
            Ok(v) => {
                if let Some(err) = v.get("error") {
                    let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or(-32000);
                    let message = err
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    Err(PluginError::Rpc { code, message })
                } else {
                    Ok(v.get("result").cloned().unwrap_or(Value::Null))
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                self.pending.lock().remove(&id);
                self.failures.fetch_add(1, Ordering::Relaxed);
                Err(PluginError::Timeout)
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.pending.lock().remove(&id);
                Err(PluginError::Crashed)
            }
        }
    }

    /// 发起流式请求：返回 `(req_id, 事件接收器)`。
    /// 插件以 `plugin.event` 通知回传 `{req, kind: delta|done|error, data}`。
    pub fn start_stream(
        &self,
        method: &str,
        mut params: Value,
    ) -> Result<(u64, Receiver<Value>), PluginError> {
        if matches!(self.state(), PluginState::Crashed | PluginState::Stopped) {
            return Err(PluginError::Crashed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.streams.lock().insert(id, tx);
        if let Some(obj) = params.as_object_mut() {
            obj.insert("req".into(), json!(id));
        }
        let req = crate::proto::rpc::request(id, method, params);
        if let Err(e) = self.write_msg(&req) {
            self.streams.lock().remove(&id);
            return Err(e);
        }
        Ok((id, rx))
    }

    pub fn finish_stream(&self, req: u64) {
        self.streams.lock().remove(&req);
    }

    /// 取消传播：先发 `$/cancel`，3 秒后仍在跑则由调用方 `hard_kill`（§13）。
    pub fn cancel(&self, req: u64) {
        let _ = self.write_msg(&json!({
            "jsonrpc": "2.0",
            "method": "$/cancel",
            "params": {"req": req},
        }));
    }

    /// 显式取走并关闭 `Child`。失败尝试/清扫不依赖 `Arc` 的析构时机，
    /// 因为 waiter 线程可能短暂持有强引用（N73）。
    pub fn close_child(&self) -> bool {
        self.stop_requested.store(true, Ordering::Release);
        if let Some(stdin) = self.stdin.lock().take() {
            drop(stdin);
        }
        let child = self.child.lock().take();
        if let Some(mut child) = child {
            let _ = child.kill();
            if let Ok(status) = child.wait() {
                self.record_exit(status);
            }
        }
        self.child_closed.store(true, Ordering::Release);
        true
    }

    /// 关闭 stdin → 宽限等待 → SIGKILL/SIGTERM；Windows 也走同一套优雅退出流程。
    pub fn terminate(&self, grace: Duration) {
        self.stop_requested.store(true, Ordering::Relaxed);
        // 先关写端：feather-plugin 的主循环读到 EOF 会自行退出，避免 Windows
        // 上强杀后立刻重拉时旧进程/管道状态干扰新进程。
        if let Some(stdin) = self.stdin.lock().take() {
            drop(stdin);
        }
        #[cfg(unix)]
        {
            let pid = self.child.lock().as_ref().map(|c| c.id() as i32);
            if let Some(pid) = pid {
                unsafe { libc::kill(pid, libc::SIGTERM) };
            }
        }
        let deadline = Instant::now() + grace;
        let mut status = None;
        while Instant::now() < deadline {
            let mut c = self.child.lock();
            let Some(child) = c.as_mut() else { break };
            match child.try_wait() {
                Ok(Some(s)) => {
                    status = Some(s);
                    break;
                }
                Ok(None) => {}
                Err(_) => break,
            }
            drop(c);
            thread::sleep(Duration::from_millis(20));
        }
        let child = self.child.lock().take();
        if let Some(mut child) = child {
            if status.is_none() {
                let _ = child.kill();
            }
            if let Ok(s) = child.wait() {
                status = Some(s);
            }
        }
        self.child_closed.store(true, Ordering::Release);
        // 同步落一次 exit：调用方紧接着 restart 时，get/list 立刻能读到旧进程退出码，
        // 不用等 100ms 的 waiter 线程（N72 诊断依赖这个时序）。
        if let Some(status) = status {
            self.record_exit(status);
        } else {
            *self.state.write() = PluginState::Stopped;
        }
    }

    /// 记录一次失败；返回是否应熔断（连续 3 次）。
    pub fn record_failure(&self) -> bool {
        let n = self.failures.fetch_add(1, Ordering::Relaxed) + 1;
        if n >= MAX_FAILURES_BEFORE_DEGRADE {
            *self.state.write() = PluginState::Degraded;
            true
        } else {
            false
        }
    }

    pub fn reset_failures(&self) {
        self.failures.store(0, Ordering::Relaxed);
        if self.state() == PluginState::Degraded {
            *self.state.write() = PluginState::Ready;
        }
    }
}

impl Drop for PluginProc {
    fn drop(&mut self) {
        self.stop_requested.store(true, Ordering::Relaxed);
        let _ = self.stdin.lock().take();
        let child = self.child.lock().take();
        if let Some(mut child) = child {
            let _ = child.kill();
            if let Ok(status) = child.wait() {
                self.record_exit(status);
            }
        }
        self.child_closed.store(true, Ordering::Release);
    }
}

/// 解析 `>=1.0 <2.0` 形式的区间，校验 `CONTRACT_API`。
pub fn check_api(range: &str) -> Result<(), PluginError> {
    let mut lower: Option<f64> = None;
    let mut upper: Option<f64> = None;
    for part in range.split_whitespace() {
        let (op, ver) = if let Some(v) = part.strip_prefix(">=") {
            (">=", v)
        } else if let Some(v) = part.strip_prefix('<') {
            ("<", v)
        } else if let Some(v) = part.strip_prefix('>') {
            (">", v)
        } else if let Some(v) = part.strip_prefix("<=") {
            ("<=", v)
        } else {
            ("=", part)
        };
        let n: f64 = ver
            .parse()
            .map_err(|_| PluginError::ApiIncompatible(format!("bad version {ver}")))?;
        match op {
            ">=" => lower = Some(lower.map_or(n, |x: f64| x.max(n))),
            "<" => upper = Some(upper.map_or(n, |x: f64| x.min(n))),
            ">" => lower = Some(lower.map_or(n, |x: f64| x.max(n))),
            "<=" => upper = Some(upper.map_or(n, |x: f64| x.min(n))),
            _ => {
                lower = Some(n);
                upper = Some(n + 0.0001);
            }
        }
    }
    let me: f64 = CONTRACT_API.parse().unwrap_or(1.0);
    if let Some(l) = lower {
        if me < l {
            return Err(PluginError::ApiIncompatible(format!(
                "需要 {range}，内核 {CONTRACT_API}"
            )));
        }
    }
    if let Some(u) = upper {
        if me >= u {
            return Err(PluginError::ApiIncompatible(format!(
                "需要 {range}，内核 {CONTRACT_API}"
            )));
        }
    }
    Ok(())
}

/// 插件集合：命名 → 进程。负责拉起、重启、熔断。
pub struct PluginHost {
    procs: RwLock<HashMap<String, Arc<PluginProc>>>,
    specs: RwLock<HashMap<String, PluginSpec>>,
    sandbox: SandboxCfg,
    call_timeout: Duration,
    restarts: AtomicU32,
    env: Vec<(String, String)>,
    /// 每个插件一条生命周期锁：ensure_started/restart/unregister 必须串行，
    /// 否则并发请求会各自 spawn 一个进程，最后互相覆盖并留下孤儿（N72）。
    lifecycle: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    start_failures: RwLock<HashMap<String, PluginStartFailure>>,
    last_exits: RwLock<HashMap<String, PluginExit>>,
    /// 进程被回收前最后一次状态；`list` 在 proc 不在缓存时用它区分
    /// “正常停用/停止”与“崩溃后被回收”。
    last_states: RwLock<HashMap<String, PluginState>>,
    /// 失败 spawn 尝试中显式关闭的 `Child` 数（N73 诊断）。
    closed_attempts: AtomicU64,
    /// 全局进程创建闸门：不同插件也不并发 spawn。rc.5.7 真机数据表明
    /// 旧 `data/` 会放大启用插件数量，短时间内并发 CreateProcess 容易
    /// 撞上 Job/安全软件的瞬时限制；这里把创建串行化，代价只是一次
    /// 几十毫秒的握手排队。
    spawn_gate: Mutex<()>,
    /// rc.5.12：首次登记内置插件后的第一条插件进程使用更长重试窗口。
    /// Windows 首次启动会对 12 个新 exe 做杀毒扫描，紧接着的第一次
    /// `CreateProcess` 可能连续返回 exit5；这不是通道永久损坏。预热核心插件
    /// 时把这段窗口吸收在 `serve` 启动阶段，避免新装用户第一句话就失败。
    first_spawn_grace: AtomicBool,
    /// rc.5.11：Win32 spawn 探测三变体全部失败后的快速熔断。
    /// N72 真机在 KB 建库后会让 `cmd.exe /C exit 0` 也返回 5；此时再做
    /// 4 次退避只会让每个问题白等约 68 秒。熔断期内直接返回重启提示，
    /// 60 秒后允许一次重新探测（`plugin.selftest` 成功会立即清除）。
    spawn_channel_dead: Mutex<Option<(Instant, String)>>,
}

impl PluginHost {
    pub fn new(sandbox: SandboxCfg, call_timeout: Duration, env: Vec<(String, String)>) -> Self {
        Self {
            procs: RwLock::new(HashMap::new()),
            specs: RwLock::new(HashMap::new()),
            sandbox,
            call_timeout,
            restarts: AtomicU32::new(0),
            env,
            lifecycle: Mutex::new(HashMap::new()),
            start_failures: RwLock::new(HashMap::new()),
            last_exits: RwLock::new(HashMap::new()),
            last_states: RwLock::new(HashMap::new()),
            closed_attempts: AtomicU64::new(0),
            spawn_gate: Mutex::new(()),
            first_spawn_grace: AtomicBool::new(false),
            spawn_channel_dead: Mutex::new(None),
        }
    }

    fn spawn_channel_failure(&self) -> Option<String> {
        const COOLDOWN: Duration = Duration::from_secs(60);
        let mut guard = self.spawn_channel_dead.lock();
        if let Some((at, probe)) = guard.as_ref() {
            if at.elapsed() < COOLDOWN {
                return Some(probe.clone());
            }
            *guard = None;
        }
        None
    }

    fn record_spawn_channel_failure(&self, probe: &str) {
        if probe_all_variants_failed(probe) {
            *self.spawn_channel_dead.lock() = Some((Instant::now(), probe.to_string()));
        }
    }

    fn clear_spawn_channel_failure(&self) {
        *self.spawn_channel_dead.lock() = None;
    }

    /// 首次登记内置插件后，只让下一次 `spawn_spec` 使用扩展重试窗口。
    pub fn set_first_spawn_grace(&self, on: bool) {
        self.first_spawn_grace.store(on, Ordering::SeqCst);
    }

    fn take_first_spawn_grace(&self) -> bool {
        self.first_spawn_grace.swap(false, Ordering::SeqCst)
    }

    #[allow(clippy::too_many_arguments)]
    fn remember_start_failure(
        &self,
        name: &str,
        attempts: u32,
        error: String,
        exit: Option<PluginExit>,
        stderr: String,
        child_closed: bool,
        probe: Option<String>,
    ) {
        self.start_failures.write().insert(
            name.to_string(),
            PluginStartFailure {
                at_ms: crate::util::now_ms() as u64,
                attempts,
                error,
                exit,
                stderr: if stderr.is_empty() {
                    None
                } else {
                    Some(stderr)
                },
                child_closed,
                spawn_probe: probe.clone(),
                job: probe.as_ref().map(|_| crate::runtime::job::status()),
            },
        );
    }

    fn lifecycle_slot(&self, name: &str) -> Arc<Mutex<()>> {
        self.lifecycle
            .lock()
            .entry(name.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    fn spawn_spec(&self, mut spec: PluginSpec) -> Result<Arc<PluginProc>, PluginError> {
        // 去掉注册表里的 `..` 段；Windows 上短路径/旧注册表路径异常时，
        // 直接交给 CreateProcess 容易得到不可诊断的启动失败。
        if let Ok(p) = std::fs::canonicalize(&spec.program) {
            spec.program = p;
        }
        // N72：已退出进程的 `Child` 句柄会占用外部 Job 的活动进程/内存配额；
        // 先清扫所有已退出插件，再拉起目标。失败重试前也再清一次。
        self.sweep_exited();

        // rc.5.11：如果刚探测到 spawn 通道三变体全部失败，不再做 4 次退避。
        // 这不会修复 N72（根因在 Windows Job/进程创建通道），但能把“建库后
        // 每个问题都卡 68 秒”降成一次快速失败 + 明确重启提示。
        if let Some(probe) = self.spawn_channel_failure() {
            let error =
                format!("spawn 通道不可用（{probe}）；已跳过重复启动，请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试");
            self.remember_start_failure(
                &spec.name,
                0,
                error.clone(),
                None,
                String::new(),
                false,
                Some(probe),
            );
            return Err(PluginError::Io(error));
        }

        // 4 次、退避合计 1.2s：覆盖 Windows Defender 扫描新 exe / 刚 kill 后
        // 句柄尚未释放的瞬时窗口。不是业务层重试，失败仍会如实上报。
        // 首次登记内置插件后的第一次 spawn 例外：Windows 首次扫描 12 个
        // 新 exe 可能让通道短暂拒绝创建，使用更长的 6 次窗口。
        let first_spawn = self.take_first_spawn_grace();
        let max_attempts = spawn_attempt_limit(first_spawn);
        if first_spawn {
            eprintln!(
                "[plugin] {} 首次启动使用扩展 spawn 重试窗口（最多 {} 次）",
                spec.name, max_attempts
            );
        }
        let mut last_err: Option<PluginError> = None;
        let mut last_detail = String::new();
        let mut last_retryable = false;
        // rc.5.10H：退出码 5 时只探测一次；探测可能把创建标志切到
        // DETACHED_PROCESS，后续重试立即使用新模式。
        let mut last_probe: Option<String> = None;
        for attempt in 0..max_attempts {
            // 仅覆盖“创建+握手”，不覆盖退避 sleep；一次只允许一个插件进程
            // 进入 Windows 的 CreateProcess，避免旧 data 多启用项同时拉起。
            let spawn_guard = self.spawn_gate.lock();
            let spawned =
                PluginProc::spawn(spec.clone(), &self.sandbox, self.call_timeout, &self.env);
            drop(spawn_guard);
            match spawned {
                Ok(p) => {
                    self.clear_spawn_channel_failure();
                    self.start_failures.write().remove(&spec.name);
                    self.last_states.write().remove(&spec.name);
                    return Ok(p);
                }
                Err(failure) => {
                    let retryable = match &failure.error {
                        PluginError::Crashed | PluginError::Timeout | PluginError::NotReady => true,
                        PluginError::Io(s) => {
                            let lower = s.to_ascii_lowercase();
                            !lower.contains("not found")
                                && !lower.contains("no such file")
                                && !lower.contains("找不到")
                        }
                        _ => false,
                    };
                    if failure.child_closed {
                        self.closed_attempts.fetch_add(1, Ordering::Relaxed);
                    }
                    let detail = failure.detail();
                    let exit = failure.exit.clone();
                    let stderr = failure.stderr.clone();
                    last_err = Some(failure.error);
                    last_detail = detail.clone();
                    last_retryable = retryable;
                    let attempt_no = attempt + 1;

                    // 先探测再决定是否重试：如果 `cmd.exe /C exit 0` 三种启动
                    // 方式都失败，说明不是插件二进制问题，继续退避没有意义。
                    let exit5 = failure.exit.as_ref().and_then(|e| e.code) == Some(5);
                    if exit5 && last_probe.is_none() {
                        let probe = spawn_probe();
                        eprintln!("[plugin] {} spawn 通道探测（重试前）: {probe}", spec.name);
                        self.record_spawn_channel_failure(&probe);
                        if self.spawn_channel_failure().is_some() {
                            eprintln!("[plugin] {} spawn 通道快速熔断: {probe}", spec.name);
                        }
                        last_probe = Some(probe);
                    }
                    let channel_dead = self.spawn_channel_failure().is_some();
                    let final_attempt = attempt_no == max_attempts;
                    // 首次登记后的第一次 spawn 即使探测到通道暂时失败，也要
                    // 走完扩展窗口；真正永久损坏会在最后一次失败后熔断。
                    if !retryable || final_attempt || (channel_dead && !first_spawn) {
                        // 永久失败时把唯一已知恢复动作写进 start_error/start_failure：
                        // rc.5.5 真机报告只能看到 `plugin crashed`，不知道要重启内核。
                        let probe = if retryable && (final_attempt || channel_dead) {
                            Some(last_probe.clone().unwrap_or_else(spawn_probe))
                        } else {
                            None
                        };
                        let stored_error = if let Some(probe) = &probe {
                            eprintln!("[plugin] {} spawn 通道探测: {probe}", spec.name);
                            format!(
                                "{detail}；spawn 探测: {probe}；连续 {attempt_no} 次无法启动插件进程，请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试"
                            )
                        } else {
                            detail.clone()
                        };
                        last_detail = stored_error.clone();
                        self.remember_start_failure(
                            &spec.name,
                            attempt_no as u32,
                            stored_error,
                            exit,
                            stderr,
                            failure.child_closed,
                            probe,
                        );
                        eprintln!(
                            "[plugin] {} 启动放弃（{attempt_no} 次）: {detail}",
                            spec.name
                        );
                        break;
                    }
                    // `ERROR_ACCESS_DENIED` 常见于安全软件/加载器尚未释放上一次
                    // 扫描窗口；比普通 crash 多等一档，避免 200/400/600ms 内把
                    // 可恢复的瞬时拒绝打成“连续 4 次失败”。
                    let delay = spawn_retry_delay_ms(first_spawn, exit5, attempt_no as u32);
                    eprintln!(
                        "[plugin] {} 启动失败（第 {attempt_no} 次）: {detail}；{delay}ms 后重试",
                        spec.name
                    );
                    thread::sleep(Duration::from_millis(delay));
                    self.sweep_exited();
                }
            }
        }
        if last_retryable {
            if let Some(f) = self.start_failure(&spec.name) {
                return Err(PluginError::Io(f.error));
            }
            return Err(PluginError::Io(format!(
                "{last_detail}；连续 4 次无法启动插件进程，请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试"
            )));
        }
        match last_err {
            Some(e) => Err(e),
            None => Err(PluginError::Io("插件启动失败".into())),
        }
    }

    /// 回收所有已退出/已停止的 `PluginProc`：先把 `last_exit` 落到宿主历史，
    /// 再 `terminate` + 丢弃 `Child`。Windows Job 的活动进程/内存配额只有在
    /// 进程终止且所有句柄关闭后才回收（N72 报告的关键机制）。
    fn sweep_exited(&self) -> usize {
        // 状态可能还没被 100ms waiter 更新；先做一次非阻塞退出探测。
        for p in self.procs.read().values() {
            p.poll_exit();
        }
        let targets: Vec<(String, Arc<PluginProc>)> = self
            .procs
            .read()
            .iter()
            .filter(|(_, p)| matches!(p.state(), PluginState::Crashed | PluginState::Stopped))
            .map(|(n, p)| (n.clone(), p.clone()))
            .collect();
        let mut reaped = 0usize;
        for (name, old) in targets {
            // 避免和并发的 restart 抢：只删除“还是同一个 Arc 且仍然死着”的条目。
            let removed = {
                let mut procs = self.procs.write();
                let same = procs.get(&name).is_some_and(|cur| Arc::ptr_eq(cur, &old));
                if same && matches!(old.state(), PluginState::Crashed | PluginState::Stopped) {
                    procs.remove(&name)
                } else {
                    None
                }
            };
            let Some(p) = removed else { continue };
            let observed = p.state();
            self.last_states.write().insert(name.clone(), observed);
            if let Some(exit) = p.last_exit() {
                self.last_exits.write().insert(name.clone(), exit);
            }
            p.terminate(Duration::from_millis(100));
            if let Some(exit) = p.last_exit() {
                self.last_exits.write().insert(name.clone(), exit);
            }
            reaped += 1;
        }
        if reaped > 0 {
            eprintln!(
                "[plugin] 回收 {reaped} 个已退出插件进程句柄；{}",
                crate::runtime::job::status().summary()
            );
        }
        reaped
    }

    /// 当前仍被宿主缓存的进程数（含尚未被 `sweep_exited` 回收的已退出进程）。
    pub fn live_processes(&self) -> usize {
        self.procs.read().len()
    }

    pub fn register_spec(&self, mut spec: PluginSpec) {
        if let Ok(p) = std::fs::canonicalize(&spec.program) {
            spec.program = p;
        }
        self.specs.write().insert(spec.name.clone(), spec);
    }

    pub fn specs(&self) -> Vec<PluginSpec> {
        self.specs.read().values().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Result<Arc<PluginProc>, PluginError> {
        self.ensure_started(name)
    }

    /// 确保插件进程存在且可握手；`plugin.enable` 用它避免“注册表已启用、
    /// 进程仍是 Crashed/Stopped”的假成功（N68）。
    pub fn ensure_started(&self, name: &str) -> Result<Arc<PluginProc>, PluginError> {
        let slot = self.lifecycle_slot(name);
        let _guard = slot.lock();
        self.ensure_started_locked(name)
    }

    fn ensure_started_locked(&self, name: &str) -> Result<Arc<PluginProc>, PluginError> {
        // 缓存里的进程如果已经崩溃/停止，不能继续把它交给调用方：
        // 一次 kb.search 或 provider 的瞬时崩溃不应污染后续所有请求。
        let existing = self.procs.read().get(name).cloned();
        if let Some(p) = existing {
            // 先同步探测一次：waiter 可能还没把 Ready 改成 Crashed，直接把
            // 已退出的旧进程交回去会复现第二轮 soak 的“首调必失败”。
            p.poll_exit();
            if matches!(p.state(), PluginState::Crashed | PluginState::Stopped) {
                return self.restart_locked(name);
            }
            return Ok(p);
        }
        let spec = self
            .specs
            .read()
            .get(name)
            .cloned()
            .ok_or_else(|| PluginError::NotInstalled(name.to_string()))?;
        let p = self.spawn_spec(spec)?;
        self.procs.write().insert(name.to_string(), p.clone());
        Ok(p)
    }

    /// 崩溃后重启（重试 1 次用），并清空失败计数。
    pub fn restart(&self, name: &str) -> Result<Arc<PluginProc>, PluginError> {
        let slot = self.lifecycle_slot(name);
        let _guard = slot.lock();
        self.restart_locked(name)
    }

    fn restart_locked(&self, name: &str) -> Result<Arc<PluginProc>, PluginError> {
        let old = self.procs.write().remove(name);
        if let Some(old) = old {
            self.last_states
                .write()
                .insert(name.to_string(), old.state());
            old.terminate(Duration::from_millis(300));
            if let Some(exit) = old.last_exit() {
                self.last_exits.write().insert(name.to_string(), exit);
            }
            // Windows 上进程对象/文件句柄释放比 wait 返回稍晚；给 CreateProcess
            // 一个很短的落地窗口，避免紧接着 spawn 时撞上共享冲突。
            #[cfg(windows)]
            thread::sleep(Duration::from_millis(50));
        }
        self.restarts.fetch_add(1, Ordering::Relaxed);
        let spec = self
            .specs
            .read()
            .get(name)
            .cloned()
            .ok_or_else(|| PluginError::NotInstalled(name.to_string()))?;
        let p = self.spawn_spec(spec)?;
        p.reset_failures();
        self.procs.write().insert(name.to_string(), p.clone());
        Ok(p)
    }

    /// 停用一个已启用的插件：从注册表移除运行规格并终止进程。
    pub fn unregister(&self, name: &str) {
        let slot = self.lifecycle_slot(name);
        let _guard = slot.lock();
        self.specs.write().remove(name);
        let old = self.procs.write().remove(name);
        if let Some(p) = old {
            self.last_states.write().insert(name.to_string(), p.state());
            p.terminate(Duration::from_millis(300));
            if let Some(exit) = p.last_exit() {
                self.last_exits.write().insert(name.to_string(), exit);
            }
        }
        // N78：这里不能清 `start_failures`。`plugin.enable` 启动失败会回滚
        // enabled=false 并调用 unregister；旧实现随即删掉失败历史，导致
        // `plugin.list.start_failures` 永远为空。失败历史只由成功启动清除。
    }

    pub fn list(&self) -> Vec<(String, PluginState, Option<PluginManifest>)> {
        // N72：UI 轮询 `plugin.list` 时顺手回收已退出进程的句柄，避免外部 Job
        // 的活动进程配额被“死了但句柄还在”的插件长期占住。
        self.sweep_exited();
        self.specs
            .read()
            .keys()
            .map(|n| {
                let p = self.procs.read().get(n).cloned();
                match p {
                    Some(p) => (n.clone(), p.state(), p.manifest()),
                    None => {
                        let state = self.last_states.read().get(n).copied().unwrap_or_else(|| {
                            if self.start_failures.read().contains_key(n) {
                                PluginState::Crashed
                            } else {
                                PluginState::Stopped
                            }
                        });
                        (n.clone(), state, None)
                    }
                }
            })
            .collect()
    }

    /// 启动一个临时 `__selftest__` 进程并完成 initialize 握手，然后立即回收。
    /// 用于回答“内核现在还能不能起插件”，不写入注册表、不影响现有插件。
    pub fn selftest(&self) -> Value {
        let reaped = self.sweep_exited();
        let job = crate::runtime::job::status();
        // rc.5.10H：RPC 直接返回 spawn 通道探测，避免像 rc.5.9 报告那样
        // 只能从 serve 日志里抄 `cmd /C exit 0` 的结果。
        let probe = spawn_probe();
        if probe_all_variants_failed(&probe) {
            self.record_spawn_channel_failure(&probe);
        } else {
            self.clear_spawn_channel_failure();
        }
        let specs = self.specs();
        let Some(mut spec) = specs.into_iter().find(|s| s.program.exists()) else {
            return json!({
                "ok": false,
                "error": "没有可用的插件可执行文件，无法自检",
                "reaped": reaped,
                "closed_attempts": self.closed_attempts.load(Ordering::Relaxed),
                "spawn_probe": probe,
                "job": job,
                "live": self.live_processes(),
            });
        };
        spec.name = "__selftest__".into();
        let started = Instant::now();
        let spawn_guard = self.spawn_gate.lock();
        let spawned = PluginProc::spawn(spec, &self.sandbox, self.call_timeout, &self.env);
        drop(spawn_guard);
        match spawned {
            Ok(p) => {
                let manifest = p.manifest();
                p.terminate(Duration::from_millis(300));
                json!({
                    "ok": true,
                    "elapsed_ms": started.elapsed().as_millis() as u64,
                    "manifest": manifest,
                    "reaped": reaped,
                    "closed_attempts": self.closed_attempts.load(Ordering::Relaxed),
                    "spawn_probe": probe,
                    "job": job,
                    "live": self.live_processes(),
                })
            }
            Err(failure) => {
                if failure.child_closed {
                    self.closed_attempts.fetch_add(1, Ordering::Relaxed);
                }
                json!({
                    "ok": false,
                    "error": failure.detail(),
                    "exit": failure.exit,
                    "stderr": failure.stderr,
                    "elapsed_ms": started.elapsed().as_millis() as u64,
                    "reaped": reaped,
                    "closed_attempts": self.closed_attempts.load(Ordering::Relaxed),
                    "spawn_probe": probe,
                    "job": job,
                    "live": self.live_processes(),
                })
            }
        }
    }

    /// 最近一次子进程退出信息；供 `plugin.list` 诊断 N70 这类静默退出。
    /// 进程被 restart 移除后仍保留在 host 级历史里。
    pub fn last_exit(&self, name: &str) -> Option<PluginExit> {
        if let Some(exit) = self.procs.read().get(name).and_then(|p| p.last_exit()) {
            return Some(exit);
        }
        self.last_exits.read().get(name).cloned()
    }

    /// 最近一次启动失败（含尝试次数与最后错误）；成功启动后清空。
    pub fn start_failure(&self, name: &str) -> Option<PluginStartFailure> {
        self.start_failures.read().get(name).cloned()
    }

    /// rc.5.11：所有插件的启动失败历史。`plugin.list.live[]` 只覆盖仍登记在
    /// specs 里的插件；已停用/已移除的 kb 失败会在这里保留，便于直接定位
    /// “已经不在 live 列表、但 spawn 通道已经坏了”的情况。
    pub fn start_failures(&self) -> HashMap<String, PluginStartFailure> {
        self.start_failures.read().clone()
    }

    pub fn stop_all(&self) {
        let procs: Vec<_> = self.procs.write().drain().map(|(_, p)| p).collect();
        for p in procs {
            p.terminate(Duration::from_millis(300));
        }
    }

    /// N81（rc.5.14）：回收全部插件进程并重建 spawn 通道。
    ///
    /// N72 的失败形态是“旧 data + 反复 toggle 后，内核还能对话，但新插件进程
    /// 一律 exit 5，只有重启内核才恢复”。这里提供一个不重启内核的软恢复：
    /// 先终止并回收所有插件 `Child`（释放外部 Job 的活动进程/句柄配额），
    /// 清空 60 秒熔断状态和创建标志，再重新探测三种 Windows 创建方式。
    /// 探测仍失败时如实返回 `ok:false` 并保留重启建议；不宣称修复 N72 根因。
    pub fn recover_spawn_channel(&self) -> Value {
        let killed = self.procs.read().len();
        let drained: Vec<(String, Arc<PluginProc>)> = self.procs.write().drain().collect();
        for (name, p) in drained {
            self.last_states.write().insert(name.clone(), p.state());
            p.terminate(Duration::from_millis(300));
            if let Some(exit) = p.last_exit() {
                self.last_exits.write().insert(name, exit);
            }
        }
        #[cfg(windows)]
        {
            SPAWN_FLAGS.store(0x0800_0000, Ordering::Relaxed);
            // Windows 释放进程对象/文件句柄比 wait 返回稍晚，给 CreateProcess
            // 一个落地窗口，避免刚终止就探测时仍撞上旧 Job 配额。
            thread::sleep(Duration::from_millis(300));
        }
        self.clear_spawn_channel_failure();
        let probe = spawn_probe();
        let dead = probe_all_variants_failed(&probe);
        if dead {
            self.record_spawn_channel_failure(&probe);
            json!({
                "ok": false,
                "killed": killed,
                "probe": probe,
                "error": "spawn 通道仍未恢复；请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）",
            })
        } else {
            json!({
                "ok": true,
                "killed": killed,
                "probe": probe,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_range_checks() {
        assert!(check_api(">=1.0 <2.0").is_ok());
        assert!(check_api(">=2.0 <3.0").is_err());
        assert!(check_api(">=0.5 <1.0").is_err());
        assert!(check_api(">=1.0").is_ok());
    }

    #[test]
    fn probe_all_variants_failed_detects_dead_spawn_channel() {
        let dead = "cmd=C:\\Windows\\System32\\cmd.exe；no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；选用 no_window(0x08000000)";
        assert!(probe_all_variants_failed(dead));
        assert!(!probe_all_variants_failed(
            "no_window(/D)=ok；no_window(/C)=ok；detached(/D)=ok"
        ));
        assert!(!probe_all_variants_failed(
            "no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=ok"
        ));
        assert!(!probe_all_variants_failed(
            "no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；breakaway(/D)=ok"
        ));
        assert!(!probe_all_variants_failed("n/a（非 Windows）"));
    }

    #[test]
    fn spawn_channel_failure_fast_fails_without_spawn() {
        let host = PluginHost::new(SandboxCfg::default(), Duration::from_secs(1), vec![]);
        let dead = "cmd=C:\\Windows\\System32\\cmd.exe；no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；选用 no_window(0x08000000)";
        host.record_spawn_channel_failure(dead);
        let spec = PluginSpec {
            name: "kb".into(),
            program: "definitely-not-a-real-plugin.exe".into(),
            args: vec![],
            codec: Codec::MsgPack,
        };
        let err = match host.spawn_spec(spec) {
            Ok(_) => panic!("dead spawn channel must fail before creating a process"),
            Err(e) => e,
        };
        let msg = match err {
            PluginError::Io(msg) => msg,
            other => panic!("expected Io, got {other:?}"),
        };
        assert!(msg.contains("spawn 通道不可用"), "{msg}");
        assert!(msg.contains("请重启内核"), "{msg}");
        assert!(host.start_failures().contains_key("kb"));
    }

    #[test]
    fn first_spawn_grace_extends_attempts_and_is_one_shot() {
        let host = PluginHost::new(SandboxCfg::default(), Duration::from_secs(1), vec![]);
        host.set_first_spawn_grace(true);
        assert_eq!(spawn_attempt_limit(true), 6);
        assert_eq!(spawn_attempt_limit(false), 4);
        assert_eq!(spawn_retry_delay_ms(true, true, 1), 1_000);
        assert_eq!(spawn_retry_delay_ms(true, true, 4), 5_000);
        assert_eq!(spawn_retry_delay_ms(true, true, 5), 8_000);
        assert_eq!(spawn_retry_delay_ms(false, true, 3), 3_000);
        assert!(host.take_first_spawn_grace());
        assert!(!host.take_first_spawn_grace());
    }

    #[test]
    fn unregister_preserves_last_start_failure() {
        let host = PluginHost::new(SandboxCfg::default(), Duration::from_secs(1), vec![]);
        host.remember_start_failure(
            "kb",
            1,
            "spawn 通道不可用".into(),
            None,
            String::new(),
            false,
            None,
        );
        host.unregister("kb");
        assert_eq!(
            host.start_failure("kb").map(|f| f.error),
            Some("spawn 通道不可用".into()),
            "停用/回滚移除插件后仍应保留最近一次启动失败"
        );
    }

    #[test]
    fn spawn_probe_is_platform_safe() {
        let probe = spawn_probe();
        assert!(!probe.is_empty());
        #[cfg(not(windows))]
        assert!(
            probe.contains("n/a"),
            "non-Windows probe should be n/a: {probe}"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn recover_spawn_channel_clears_dead_state() {
        let host = PluginHost::new(SandboxCfg::default(), Duration::from_secs(1), vec![]);
        let dead = "cmd=C:\\Windows\\System32\\cmd.exe；no_window(/D)=exit5；no_window(/C)=exit5；detached(/D)=exit5；选用 no_window(0x08000000)";
        host.record_spawn_channel_failure(dead);
        assert!(host.spawn_channel_failure().is_some());
        let out = host.recover_spawn_channel();
        assert_eq!(out["ok"], json!(true));
        assert!(host.spawn_channel_failure().is_none());
        assert!(out["probe"].as_str().unwrap_or_default().contains("n/a"));
    }
}
