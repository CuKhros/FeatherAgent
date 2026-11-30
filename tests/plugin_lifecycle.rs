//! 插件宿主生命周期回归：同一插件的并发 ensure_started 不能拉起多个进程。

use std::sync::{Arc, Barrier};
use std::time::Duration;

use featheragent::governance::sandbox::SandboxCfg;
use featheragent::proto::Codec;
use featheragent::runtime::{PluginHost, PluginSpec, PluginState};

#[test]
fn concurrent_ensure_started_spawns_one_process() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-lifecycle-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let start_log = root.join("plugin-starts.log");
    let host = Arc::new(PluginHost::new(
        SandboxCfg {
            strict_temp: false,
            runtime_dir: root.join("runtime"),
        },
        Duration::from_secs(10),
        vec![
            (
                "FEATHER_PLUGIN_START_LOG".into(),
                start_log.to_string_lossy().into_owned(),
            ),
            ("FEATHER_PLUGIN_START_DELAY_MS".into(), "120".into()),
        ],
    ));
    host.register_spec(PluginSpec {
        name: "provider-mock".into(),
        program: env!("CARGO_BIN_EXE_feather-plugin").into(),
        args: vec!["mock".into()],
        codec: Codec::MsgPack,
    });

    // 8 个线程同时进入 ensure_started；未串行化时每个线程都会 spawn 一个新进程。
    let barrier = Arc::new(Barrier::new(8));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let host = host.clone();
        let barrier = barrier.clone();
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            let proc = host.ensure_started("provider-mock").unwrap();
            Arc::as_ptr(&proc) as usize
        }));
    }
    let ptrs: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(
        ptrs.iter().all(|p| *p == ptrs[0]),
        "并发 ensure_started 必须返回同一 PluginProc: {ptrs:?}"
    );
    let starts = std::fs::read_to_string(&start_log)
        .unwrap_or_default()
        .lines()
        .count();
    assert_eq!(starts, 1, "同一插件只能启动一个进程");
    assert_eq!(
        host.get("provider-mock").unwrap().state(),
        PluginState::Ready
    );

    // 已存在但已停止的插件，并发 ensure_started 也只能由第一个线程完成一次 restart。
    host.get("provider-mock")
        .unwrap()
        .terminate(Duration::from_millis(300));
    assert!(
        host.last_exit("provider-mock").is_some(),
        "terminate 后应立即记录 last_exit"
    );
    let barrier = Arc::new(Barrier::new(8));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let host = host.clone();
        let barrier = barrier.clone();
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            let proc = host.ensure_started("provider-mock").unwrap();
            Arc::as_ptr(&proc) as usize
        }));
    }
    let ptrs: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(
        ptrs.iter().all(|p| *p == ptrs[0]),
        "并发 restart 必须返回同一 PluginProc: {ptrs:?}"
    );
    let starts = std::fs::read_to_string(&start_log)
        .unwrap_or_default()
        .lines()
        .count();
    assert_eq!(starts, 2, "restart 只能再启动一个进程");
    assert!(
        host.last_exit("provider-mock").is_some(),
        "restart 后仍应保留旧进程的 last_exit"
    );

    host.stop_all();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn failed_start_records_attempts_and_error() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-fail-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let host = PluginHost::new(
        SandboxCfg {
            strict_temp: false,
            runtime_dir: root.join("runtime"),
        },
        Duration::from_secs(5),
        vec![],
    );
    host.register_spec(PluginSpec {
        name: "missing".into(),
        program: root.join("does-not-exist.exe"),
        args: vec![],
        codec: Codec::MsgPack,
    });
    assert!(host.ensure_started("missing").is_err());
    let failure = host.start_failure("missing").expect("必须记录启动失败");
    assert_eq!(failure.attempts, 1, "文件不存在不应重试: {failure:?}");
    assert!(!failure.error.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
