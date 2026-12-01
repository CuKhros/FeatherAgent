//! Windows Job Object 诊断（N72）。
//!
//! 真机报告怀疑“内核整体子进程创建能力耗尽”。在 Windows 上，如果内核被
//! 外部启动器放进带 `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` 的 Job，已退出但父进程
//! 仍持有 `Child` 句柄的子进程会继续占用活动进程配额；配额耗尽后新进程会被
//! Job 终止，表现正是“`CreateProcess` 看似成功，子进程初始化即断管”。
//!
//! 这里只做只读诊断，不创建/修改 Job；回收句柄的逻辑在 `PluginHost`。

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct JobStatus {
    /// 查询者自己的 PID；`doctor --job` 查的是 doctor 进程的 Job，不是 serve 的。
    pub pid: Option<u32>,
    /// 当前进程是否属于某个 Job。
    pub in_job: bool,
    /// Job 当前活动进程数（含已退出但句柄未关闭的进程）。
    pub active_processes: Option<u32>,
    /// `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` 的上限；未设置则为 None。
    pub active_process_limit: Option<u32>,
    pub total_processes: Option<u32>,
    pub total_terminated_processes: Option<u32>,
    /// Job 是否允许 `CREATE_BREAKAWAY_FROM_JOB`。
    pub breakaway_ok: bool,
    /// Job 是否允许静默 breakaway。
    pub silent_breakaway_ok: bool,
    pub job_memory_limit: Option<u64>,
    pub process_memory_limit: Option<u64>,
    /// 查询失败时的系统错误；成功时为 None。
    pub error: Option<String>,
}

impl JobStatus {
    /// 一行摘要，用于启动日志/自检。
    pub fn summary(&self) -> String {
        if !self.in_job {
            return "未在 Windows Job 中".to_string();
        }
        let active = self
            .active_processes
            .map(|n| n.to_string())
            .unwrap_or_else(|| "?".into());
        let limit = self
            .active_process_limit
            .map(|n| n.to_string())
            .unwrap_or_else(|| "无上限".into());
        let mut s = format!("Windows Job 活动进程 {active}/{limit}");
        if let (Some(total), Some(terminated)) =
            (self.total_processes, self.total_terminated_processes)
        {
            s.push_str(&format!("，累计 {total}，已终止 {terminated}"));
            if total > 0 && terminated == 0 {
                // Windows 在部分 Job/嵌套 Job 环境下 TotalTerminatedProcesses
                // 不更新（rc.5.8 真机：active=8、total=147、terminated=0，
                // 但进程实际已退出）。不要把它当成已证实的句柄泄漏。
                s.push_str("（终止计数未更新；以活动进程为准，不能据此判定句柄泄漏）");
            }
        }
        if let Some(m) = self.job_memory_limit {
            s.push_str(&format!("，Job 内存上限 {} MiB", m / 1024 / 1024));
        }
        if let Some(m) = self.process_memory_limit {
            s.push_str(&format!("，单进程内存上限 {} MiB", m / 1024 / 1024));
        }
        if self.breakaway_ok {
            s.push_str("，允许 breakaway");
        }
        if let Some(e) = &self.error {
            s.push_str(&format!("，查询错误: {e}"));
        }
        s
    }

    /// 是否处于“有活动进程上限”的 Job 中；用于启动时提醒。
    pub fn has_active_process_limit(&self) -> bool {
        self.in_job && self.active_process_limit.is_some()
    }
}

#[cfg(not(windows))]
pub fn status() -> JobStatus {
    JobStatus::default()
}

#[cfg(not(windows))]
pub fn startup_line() -> Option<String> {
    None
}

#[cfg(windows)]
pub fn status() -> JobStatus {
    use std::ffi::c_void;
    use std::mem::size_of;

    use windows_sys::Win32::Foundation::BOOL;
    use windows_sys::Win32::System::JobObjects::{
        IsProcessInJob, JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_JOB_MEMORY,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};

    let mut out = JobStatus {
        pid: Some(unsafe { GetCurrentProcessId() }),
        ..JobStatus::default()
    };
    let mut in_job: BOOL = 0;
    let ok = unsafe { IsProcessInJob(GetCurrentProcess(), 0, &mut in_job) };
    if ok == 0 {
        out.error = Some(std::io::Error::last_os_error().to_string());
        return out;
    }
    out.in_job = in_job != 0;
    if !out.in_job {
        return out;
    }

    let mut accounting: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
    let mut ret: u32 = 0;
    let ok = unsafe {
        QueryInformationJobObject(
            0,
            JobObjectBasicAccountingInformation,
            &mut accounting as *mut _ as *mut c_void,
            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
            &mut ret,
        )
    };
    if ok != 0 {
        out.active_processes = Some(accounting.ActiveProcesses);
        out.total_processes = Some(accounting.TotalProcesses);
        out.total_terminated_processes = Some(accounting.TotalTerminatedProcesses);
    } else if out.error.is_none() {
        out.error = Some(std::io::Error::last_os_error().to_string());
    }

    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    let mut ret: u32 = 0;
    let ok = unsafe {
        QueryInformationJobObject(
            0,
            JobObjectExtendedLimitInformation,
            &mut limits as *mut _ as *mut c_void,
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            &mut ret,
        )
    };
    if ok != 0 {
        let flags = limits.BasicLimitInformation.LimitFlags;
        if flags & JOB_OBJECT_LIMIT_ACTIVE_PROCESS != 0 {
            out.active_process_limit = Some(limits.BasicLimitInformation.ActiveProcessLimit);
        }
        out.breakaway_ok = flags & JOB_OBJECT_LIMIT_BREAKAWAY_OK != 0;
        out.silent_breakaway_ok = flags & JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK != 0;
        if flags & JOB_OBJECT_LIMIT_JOB_MEMORY != 0 && limits.JobMemoryLimit > 0 {
            out.job_memory_limit = Some(limits.JobMemoryLimit as u64);
        }
        if flags & JOB_OBJECT_LIMIT_PROCESS_MEMORY != 0 && limits.ProcessMemoryLimit > 0 {
            out.process_memory_limit = Some(limits.ProcessMemoryLimit as u64);
        }
    } else if out.error.is_none() {
        out.error = Some(std::io::Error::last_os_error().to_string());
    }

    out
}

#[cfg(windows)]
pub fn startup_line() -> Option<String> {
    let s = status();
    if !s.in_job {
        return None;
    }
    Some(format!("[plugin] {}", s.summary()))
}
