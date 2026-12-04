//! Platform-specific process control and small window helpers.
//!
//! Blocked apps are *frozen* instead of killed: `SIGSTOP` / `SIGCONT` on Unix
//! and `NtSuspendProcess` / `NtResumeProcess` on Windows.
//!
//! Every frozen PID is remembered in a small file. If Focus Mode crashes (or
//! is killed from Task Manager), the next launch resumes the apps that are
//! still frozen instead of leaving them deadlocked forever.

use std::sync::Mutex;

use sysinfo::{Pid, ProcessesToUpdate, System};

use crate::apps::normalize_exec;

/// Set by the Unix signal watchdog (SIGTERM / SIGINT).
#[cfg(unix)]
pub static SHUTDOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// (pid, canonical executable) of processes we have frozen.
static SUSPENDED: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// Native handle of the main window, shared with the tray thread so a click
/// can restore the window even if the UI event loop is momentarily stalled.
#[cfg(target_os = "windows")]
static MAIN_HWND: std::sync::atomic::AtomicIsize =
    std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
pub fn set_main_hwnd(hwnd: isize) {
    MAIN_HWND.store(hwnd, std::sync::atomic::Ordering::Relaxed);
}

/// Restore the main window from the tray thread (Windows only).
pub fn restore_main_window() {
    #[cfg(target_os = "windows")]
    {
        let hwnd = MAIN_HWND.load(std::sync::atomic::Ordering::Relaxed);
        if hwnd != 0 {
            win::restore(hwnd);
        }
    }
}

fn stale_path() -> std::path::PathBuf {
    crate::config::config_dir().join("suspended.txt")
}

fn persist() {
    let entries = match SUSPENDED.lock() {
        Ok(list) => list.clone(),
        Err(_) => return,
    };
    let path = stale_path();
    if entries.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let mut text = String::new();
    for (pid, exec) in entries {
        text.push_str(&format!("{}\t{}\n", pid, exec));
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Freeze `pid`, remembering it for cleanup. `exec` is the canonical path,
/// used to verify the PID when resuming stale entries after a crash.
pub fn suspend(pid: Pid, exec: &str) -> bool {
    let raw = pid.as_u32();
    if !os_suspend(raw) {
        return false;
    }
    if let Ok(mut list) = SUSPENDED.lock() {
        if !list.iter().any(|(p, _)| *p == raw) {
            list.push((raw, exec.to_string()));
        }
    }
    persist();
    true
}

/// Unfreeze `pid` and forget it.
pub fn resume(pid: Pid) {
    let raw = pid.as_u32();
    os_resume(raw);
    forget(pid);
}

/// Forget a PID without touching it (used after the process was killed).
pub fn forget(pid: Pid) {
    let raw = pid.as_u32();
    let changed = if let Ok(mut list) = SUSPENDED.lock() {
        let before = list.len();
        list.retain(|(p, _)| *p != raw);
        list.len() != before
    } else {
        false
    };
    if changed {
        persist();
    }
}

/// Unfreeze everything we know about (called by the Unix signal watchdog).
#[cfg(unix)]
pub fn resume_all() {
    let pids: Vec<u32> = match SUSPENDED.lock() {
        Ok(mut list) => {
            let pids = list.iter().map(|(p, _)| *p).collect();
            list.clear();
            pids
        }
        Err(_) => Vec::new(),
    };
    for pid in pids {
        os_resume(pid);
    }
    let _ = std::fs::remove_file(stale_path());
}

/// Resume processes left frozen by a previous crashed/killed run.
pub fn resume_stale() {
    let Ok(text) = std::fs::read_to_string(stale_path()) else {
        return;
    };

    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    for line in text.lines() {
        let Some((pid, exec)) = line.split_once('\t') else {
            continue;
        };
        let Ok(raw) = pid.trim().parse::<u32>() else {
            continue;
        };
        let Some(process) = system.process(Pid::from_u32(raw)) else {
            continue;
        };
        // Guard against PID reuse: only resume if it is still the same app.
        // If the executable path is unreadable, resume anyway — leaving a
        // frozen app behind is much worse than a harmless `SIGCONT`.
        let same_app = process
            .exe()
            .map(|exe| normalize_exec(&exe.to_string_lossy()) == exec.trim())
            .unwrap_or(true);
        if same_app {
            os_resume(raw);
        }
    }
    let _ = std::fs::remove_file(stale_path());
}

// ---------------------------------------------------------------------------
// Unix
// ---------------------------------------------------------------------------
#[cfg(unix)]
fn os_suspend(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGSTOP) == 0 }
}

#[cfg(unix)]
fn os_resume(pid: u32) {
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGCONT);
    }
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------
#[cfg(target_os = "windows")]
mod win {
    use std::ffi::c_void;

    type Handle = *mut c_void;

    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
    const GWL_EXSTYLE: i32 = -20;
    const GW_OWNER: u32 = 4;
    const WS_EX_TOOLWINDOW: i32 = 0x0000_0080;
    const WS_EX_APPWINDOW: i32 = 0x0004_0000;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const SW_HIDE: i32 = 0;
    const SW_SHOWMINNOACTIVE: i32 = 7;
    const SW_RESTORE: i32 = 9;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        pub fn GetUserDefaultUILanguage() -> u16;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(handle: Handle) -> i32;
        fn NtResumeProcess(handle: Handle) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn SetWindowPos(
            hwnd: isize,
            insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn EnumWindows(callback: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn GetWindow(hwnd: isize, command: u32) -> isize;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn ShowWindow(hwnd: isize, command: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    fn with_process_handle<T>(pid: u32, f: impl FnOnce(Handle) -> T) -> Option<T> {
        unsafe {
            let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if handle.is_null() {
                return None;
            }
            let result = f(handle);
            CloseHandle(handle);
            Some(result)
        }
    }

    pub fn suspend(pid: u32) -> bool {
        with_process_handle(pid, |handle| unsafe { NtSuspendProcess(handle) >= 0 })
            .unwrap_or(false)
    }

    pub fn resume(pid: u32) {
        let _ = with_process_handle(pid, |handle| unsafe {
            NtResumeProcess(handle);
        });
    }

    /// Add/remove `WS_EX_TOOLWINDOW` so the minimized window disappears from
    /// (or returns to) the taskbar and Alt-Tab.
    pub fn set_tool_window(hwnd: isize, on: bool) {
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let style = if on {
                (style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
            } else {
                style & !WS_EX_TOOLWINDOW
            };
            if on {
                // Force the taskbar to drop the button; just changing the
                // extended style of a visible window is often not enough.
                ShowWindow(hwnd, SW_HIDE);
            }
            SetWindowLongW(hwnd, GWL_EXSTYLE, style);
            SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            if on {
                // Show it again as minimized but inactive; eframe will also
                // send `Minimized(true)` this frame.
                ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            }
        }
    }

    extern "system" fn collect_window_pid(hwnd: isize, lparam: isize) -> i32 {
        let pids = unsafe { &mut *(lparam as *mut Vec<u32>) };
        unsafe {
            let is_app_window = IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER) == 0
                && (GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) == 0;
            if is_app_window {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    pids.push(pid);
                }
            }
        }
        1
    }

    /// PIDs that currently own a visible, top-level application window.
    pub fn visible_window_pids() -> Vec<u32> {
        let mut pids: Vec<u32> = Vec::new();
        unsafe {
            EnumWindows(
                collect_window_pid,
                &mut pids as *mut Vec<u32> as usize as isize,
            );
        }
        pids.sort_unstable();
        pids.dedup();
        pids
    }

    /// Restore and focus the main window (safe to call from another thread).
    pub fn restore(hwnd: isize) {
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }

    /// Required for Windows toast notifications and correct taskbar grouping
    /// for unpackaged desktop apps. Must be called before any window is shown.
    pub fn set_app_user_model_id(id: &str) {
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            SetCurrentProcessExplicitAppUserModelID(wide.as_ptr());
        }
    }
}

#[cfg(target_os = "windows")]
fn os_suspend(pid: u32) -> bool {
    win::suspend(pid)
}

#[cfg(target_os = "windows")]
fn os_resume(pid: u32) {
    win::resume(pid);
}

#[cfg(target_os = "windows")]
pub fn set_tool_window(hwnd: isize, on: bool) {
    win::set_tool_window(hwnd, on);
}

#[cfg(not(target_os = "windows"))]
pub fn set_tool_window(_hwnd: isize, _on: bool) {}

/// Set the Windows AppUserModelID (needed for toasts / taskbar grouping).
pub fn set_app_user_model_id(id: &str) {
    #[cfg(target_os = "windows")]
    {
        win::set_app_user_model_id(id);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = id;
    }
}

/// PIDs that currently own a visible application window (Windows only).
pub fn visible_window_pids() -> Vec<u32> {
    #[cfg(target_os = "windows")]
    {
        win::visible_window_pids()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// Whether the Windows UI language is Russian (used when no `LANG` is set).
pub fn ui_lang_is_russian() -> bool {
    #[cfg(target_os = "windows")]
    {
        // LANGID primary language id 0x19 = Russian.
        unsafe { win::GetUserDefaultUILanguage() & 0x03ff == 0x0019 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
