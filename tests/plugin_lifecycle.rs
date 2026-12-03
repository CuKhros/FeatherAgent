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
fn exited_plugins_are_reaped_before_relaunch() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-reap-{}-{}",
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
        Duration::from_secs(10),
        vec![],
    );
    host.register_spec(PluginSpec {
        name: "provider-mock".into(),
        program: env!("CARGO_BIN_EXE_feather-plugin").into(),
        args: vec!["mock".into()],
        codec: Codec::MsgPack,
    });

    let first = host.ensure_started("provider-mock").unwrap();
    first.terminate(Duration::from_millis(300));
    assert_eq!(host.live_processes(), 1, "terminate 后进程仍缓存在宿主里");
    assert!(host.last_exit("provider-mock").is_some());

    // N72：已退出进程的 Child 句柄必须被回收；list 会触发清扫。
    let listed = host.list();
    assert_eq!(
        listed
            .iter()
            .find(|(n, _, _)| n == "provider-mock")
            .map(|(_, st, _)| *st),
        Some(PluginState::Stopped)
    );
    assert_eq!(host.live_processes(), 0, "已退出进程的句柄应被丢弃");
    assert!(host.last_exit("provider-mock").is_some(), "退出历史不能丢");

    // 清扫后仍能正常重启。
    let second = host.ensure_started("provider-mock").unwrap();
    assert_eq!(second.state(), PluginState::Ready);
    assert_eq!(host.live_processes(), 1);

    host.stop_all();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn selftest_reports_spawn_and_reaps_probe() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-selftest-{}-{}",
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
        Duration::from_secs(10),
        vec![],
    );
    host.register_spec(PluginSpec {
        name: "provider-mock".into(),
        program: env!("CARGO_BIN_EXE_feather-plugin").into(),
        args: vec!["mock".into()],
        codec: Codec::MsgPack,
    });

    let report = host.selftest();
    assert_eq!(report["ok"], true, "selftest 应能拉起并握手: {report}");
    assert!(
        report["job"]["in_job"].is_boolean(),
        "selftest 必须带回 Job 诊断: {report}"
    );
    assert_eq!(host.live_processes(), 0, "探针进程不能留在宿主缓存里");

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

#[test]
fn close_child_releases_handle_and_is_idempotent() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-close-{}-{}",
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
        Duration::from_secs(10),
        vec![],
    );
    host.register_spec(PluginSpec {
        name: "provider-mock".into(),
        program: env!("CARGO_BIN_EXE_feather-plugin").into(),
        args: vec!["mock".into()],
        codec: Codec::MsgPack,
    });

    let proc = host.ensure_started("provider-mock").unwrap();
    assert_eq!(proc.state(), PluginState::Ready);
    // N73：显式取走 Child，不依赖 Arc 析构；状态收口为 Stopped，退出码落盘。
    assert!(proc.close_child());
    assert!(proc.close_child(), "重复 close 必须安全");
    assert_eq!(proc.state(), PluginState::Stopped);
    assert!(proc.last_exit().is_some(), "关闭时必须记录退出码");
    assert_eq!(host.live_processes(), 1, "句柄关闭不等于从缓存移除");

    // list 的清扫负责把缓存项移除；这里验证 close_child 后也能安全回收。
    let _ = host.list();
    assert_eq!(host.live_processes(), 0);
    host.stop_all();
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn handshake_failure_closes_child_and_reports_it() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-exit5-{}-{}",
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
        name: "exit5".into(),
        program: "/bin/sh".into(),
        args: vec!["-c".into(), "exit 5".into()],
        codec: Codec::MsgPack,
    });

    assert!(host.ensure_started("exit5").is_err());
    let failure = host.start_failure("exit5").expect("必须记录启动失败");
    assert_eq!(failure.attempts, 4, "握手前退出应重试到上限: {failure:?}");
    assert_eq!(
        failure.exit.as_ref().and_then(|e| e.code),
        Some(5),
        "必须保留 ERROR_ACCESS_DENIED 等退出码: {failure:?}"
    );
    assert!(
        failure.child_closed,
        "失败尝试必须显式关闭 Child: {failure:?}"
    );
    assert!(
        failure.error.contains("Child 句柄已关闭"),
        "错误文本必须说明句柄已关闭: {}",
        failure.error
    );

    // selftest 走的是另一条 spawn 直路；失败时也必须计数，供真机报告读取。
    let report = host.selftest();
    assert_eq!(
        report["ok"], false,
        "退出码 5 的探针不应被当成成功: {report}"
    );
    assert!(
        report["closed_attempts"].as_u64().unwrap_or(0) >= 1,
        "closed_attempts 必须反映失败尝试: {report}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn recover_spawn_channel_recycles_processes_and_allows_restart() {
    let root = std::env::temp_dir().join(format!(
        "fa-plugin-recover-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let start_log = root.join("plugin-starts.log");
    let host = PluginHost::new(
        SandboxCfg {
            strict_temp: false,
            runtime_dir: root.join("runtime"),
        },
        Duration::from_secs(10),
        vec![(
            "FEATHER_PLUGIN_START_LOG".into(),
            start_log.to_string_lossy().into_owned(),
        )],
    );
    host.register_spec(PluginSpec {
        name: "provider-mock".into(),
        program: env!("CARGO_BIN_EXE_feather-plugin").into(),
        args: vec!["mock".into()],
        codec: Codec::MsgPack,
    });

    host.ensure_started("provider-mock").unwrap();
    assert_eq!(host.live_processes(), 1);

    let out = host.recover_spawn_channel();
    assert_eq!(
        out["ok"], true,
        "soft recovery should succeed on Linux: {out}"
    );
    assert_eq!(
        out["killed"], 1,
        "one live plugin should be recycled: {out}"
    );
    assert_eq!(
        host.live_processes(),
        0,
        "recovery must drain the live cache"
    );
    assert!(
        host.last_exit("provider-mock").is_some(),
        "recovery should preserve the old process exit record"
    );

    // After the channel reset the same plugin must be startable again.
    host.ensure_started("provider-mock").unwrap();
    assert_eq!(host.live_processes(), 1);
    let starts = std::fs::read_to_string(&start_log)
        .unwrap_or_default()
        .lines()
        .count();
    assert_eq!(starts, 2, "recovery should allow exactly one fresh start");

    host.stop_all();
    let _ = std::fs::remove_dir_all(&root);
}
