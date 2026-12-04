//! Focus Mode — cross-platform focus / distraction blocker.
//!
//! Block distracting apps on Linux, macOS and Windows. Built with Rust +
//! egui/eframe for a fast, GPU-rendered, modern UI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod autostart;
mod config;
mod instance;
mod monitor;
mod state;
mod theme;
mod ui;

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use monitor::Detected;
use sysinfo::{Pid, ProcessesToUpdate, System};

use apps::normalize_exec;
use state::AppState;

#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::sync::Mutex;

/// PIDs we have frozen, shared with the shutdown watchdog.
#[cfg(unix)]
static SUSPENDED_PIDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
#[cfg(unix)]
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

pub(crate) struct FocusApp {
    pub state: AppState,
    pub monitor: monitor::ProcessMonitor,
    pub queue: VecDeque<Detected>,
    pub active_popup: Option<Detected>,
    pub popup_needs_focus: bool,
    /// PIDs we have frozen (Unix) and must resume on exit.
    pub suspended: HashSet<Pid>,
    pub sys: System,
    pub search: String,
    pub toast: Option<String>,
    pub toast_at: Option<Instant>,
}

impl FocusApp {
    fn new() -> Self {
        let state = AppState::load();
        let monitor = monitor::ProcessMonitor::start();
        let mut app = Self {
            state,
            monitor,
            queue: VecDeque::new(),
            active_popup: None,
            popup_needs_focus: false,
            suspended: HashSet::new(),
            sys: System::new(),
            search: String::new(),
            toast: None,
            toast_at: None,
        };
        // Reflect the *actual* system autostart state.
        app.state.autostart = autostart::is_enabled();
        app.sync_monitor();
        app.scan_existing();
        app
    }

    // -- state mutations (called from UI) -----------------------------------

    fn sync_monitor(&mut self) {
        let mut map: HashMap<String, String> = HashMap::new();
        if self.state.focus_enabled {
            for a in &self.state.apps {
                if self.state.checked.contains(&a.exec) {
                    map.insert(a.exec.clone(), a.name.clone());
                }
            }
        }
        self.monitor.set_blocked(map);
    }

    fn toggle_focus(&mut self, enabled: bool) {
        self.state.focus_enabled = enabled;
        if !enabled {
            self.resume_all_suspended();
            self.queue.clear();
            self.active_popup = None;
            self.state.breaks.clear();
        } else {
            self.scan_existing();
        }
        self.sync_monitor();
        self.state.save();
    }

    fn toggle_checked(&mut self, exec: &str) {
        let adding = !self.state.checked.contains(exec);
        if adding {
            self.state.checked.insert(exec.to_string());
            self.sync_monitor();
            self.state.save();
            // Immediately catch instances that are already running.
            self.scan_existing();
        } else {
            self.state.checked.remove(exec);
            // Unblocking: release anything we froze for this app.
            let active = self
                .active_popup
                .as_ref()
                .filter(|p| p.exec == exec)
                .map(|p| p.pid);
            if let Some(pid) = active {
                self.release(pid);
                self.active_popup = None;
            }
            let mut removed = Vec::new();
            self.queue.retain(|d| {
                if d.exec == exec {
                    removed.push(d.pid);
                    false
                } else {
                    true
                }
            });
            for pid in removed {
                self.release(pid);
            }
            self.state.breaks.remove(exec);
            self.sync_monitor();
            self.state.save();
        }
    }

    fn set_break_minutes(&mut self, m: u64) {
        self.state.break_minutes = m;
        self.state.save();
    }

    fn toggle_autostart(&mut self) {
        self.state.autostart = !self.state.autostart;
        autostart::set_enabled(self.state.autostart);
        self.state.save();
    }

    fn rescan_apps(&mut self) {
        self.state.apps = apps::discover_apps();
        self.sync_monitor();
        self.state.save();
        self.show_toast("App list refreshed");
    }

    // -- monitor event handling --------------------------------------------

    fn enqueue(&mut self, d: Detected) {
        if !self.state.focus_enabled {
            return;
        }
        if self.state.breaks.contains_key(&d.exec) {
            return;
        }
        let already = self
            .active_popup
            .as_ref()
            .map(|p| p.exec == d.exec)
            .unwrap_or(false)
            || self.queue.iter().any(|q| q.exec == d.exec);
        if already {
            return;
        }
        // Freeze the process immediately so it cannot be used while the user
        // decides between closing it and taking a break.
        self.contain(d.pid);
        self.queue.push_back(d);
    }

    fn scan_existing(&mut self) {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        let blocked: Vec<(String, String)> = if self.state.focus_enabled {
            self.state
                .apps
                .iter()
                .filter(|a| self.state.checked.contains(&a.exec))
                .map(|a| (a.exec.clone(), a.name.clone()))
                .collect()
        } else {
            Vec::new()
        };

        let mut found: Vec<Detected> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (_, p) in self.sys.processes() {
            if let Some(exe) = p.exe() {
                let canon = normalize_exec(&exe.to_string_lossy());
                if let Some((_e, name)) = blocked.iter().find(|(e, _)| *e == canon) {
                    if seen.insert(canon.clone()) {
                        found.push(Detected {
                            name: name.clone(),
                            exec: canon,
                            pid: p.pid(),
                        });
                    }
                }
            }
        }
        for d in found {
            self.enqueue(d);
        }
    }

    fn process_breaks(&mut self) {
        let now = Instant::now();
        let mut expired: Vec<String> = Vec::new();
        for (exec, dl) in &self.state.breaks {
            if *dl <= now {
                expired.push(exec.clone());
            }
        }
        for exec in expired {
            self.state.breaks.remove(&exec);
            self.kill_all(&exec);
            self.show_toast("Break is over");
        }
    }

    // -- process control ----------------------------------------------------

    /// Freeze a process so it cannot be interacted with (Unix: SIGSTOP).
    /// On Windows we cannot cheaply freeze, so we stop it outright — the app
    /// must not be usable; a "break" then whitelists future launches.
    fn contain(&mut self, pid: Pid) {
        #[cfg(unix)]
        {
            os_suspend(pid);
            self.suspended.insert(pid);
            if let Ok(mut v) = SUSPENDED_PIDS.lock() {
                v.push(pid.as_u32() as i32);
            }
        }
        #[cfg(not(unix))]
        {
            self.kill_pid(pid);
        }
    }

    /// Unfreeze a process (used when the user takes a break).
    fn release(&mut self, pid: Pid) {
        #[cfg(unix)]
        {
            os_resume(pid);
            self.suspended.remove(&pid);
            if let Ok(mut v) = SUSPENDED_PIDS.lock() {
                v.retain(|&p| p != pid.as_u32() as i32);
            }
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
        }
    }

    /// Kill a single process.
    fn terminate(&mut self, pid: Pid) {
        #[cfg(unix)]
        {
            os_kill(pid);
            self.suspended.remove(&pid);
        }
        #[cfg(not(unix))]
        {
            self.kill_pid(pid);
        }
    }

    /// Unfreeze every process we froze (on disable / shutdown).
    fn resume_all_suspended(&mut self) {
        #[cfg(unix)]
        {
            for pid in self.suspended.drain() {
                os_resume(pid);
            }
            if let Ok(mut v) = SUSPENDED_PIDS.lock() {
                v.clear();
            }
        }
        #[cfg(not(unix))]
        {
            self.suspended.clear();
        }
    }

    #[cfg(not(unix))]
    fn kill_pid(&mut self, pid: Pid) {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        if let Some(p) = self.sys.process(pid) {
            let _ = p.kill();
        }
    }

    fn kill_all(&mut self, exec: &str) {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        let pids: Vec<Pid> = self
            .sys
            .processes()
            .iter()
            .filter(|(_, p)| {
                p.exe()
                    .map(|e| normalize_exec(&e.to_string_lossy()) == exec)
                    .unwrap_or(false)
            })
            .map(|(pid, _)| *pid)
            .collect();
        for pid in pids {
            #[cfg(unix)]
            os_kill(pid);
            #[cfg(not(unix))]
            {
                if let Some(p) = self.sys.process(pid) {
                    let _ = p.kill();
                }
            }
            self.suspended.remove(&pid);
        }
    }

    fn show_toast(&mut self, msg: &str) {
        self.toast = Some(msg.to_string());
        self.toast_at = Some(Instant::now());
    }
}

impl Drop for FocusApp {
    fn drop(&mut self) {
        // Never leave a user's app frozen if we shut down mid-popup.
        self.resume_all_suspended();
    }
}

impl eframe::App for FocusApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drain monitor events.
        while let Some(d) = self.monitor.try_recv() {
            self.enqueue(d);
        }

        // Pop the next queued detection into the active popup slot.
        if self.active_popup.is_none() {
            self.active_popup = self.queue.pop_front();
            if self.active_popup.is_some() {
                self.popup_needs_focus = true;
            }
        }

        self.process_breaks();

        if let Some(at) = self.toast_at {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
                self.toast_at = None;
            }
        }

        ctx.request_repaint_after(Duration::from_millis(33));

        ui::main_ui::show(self, ctx);

        if self.active_popup.is_some() {
            ui::popup_ui::show(self, ctx);
        }
    }
}

fn main() -> eframe::Result<()> {
    setup_backend();
    #[cfg(unix)]
    install_shutdown_handler();

    // Single instance: hold this listener for the whole process lifetime.
    let _instance = match instance::acquire() {
        Ok(listener) => listener,
        Err(_) => {
            eprintln!("[focus-mode] Focus Mode is already running — exiting.");
            return Ok(());
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([780.0, 620.0])
            .with_min_inner_size([520.0, 460.0])
            .with_title("Focus Mode")
            .with_app_id("focus-mode"),
        ..Default::default()
    };

    eframe::run_native(
        "Focus Mode",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(FocusApp::new()))
        }),
    )
}

/// On Linux/Wayland, prefer the X11 (XWayland) backend so the always-on-top
/// popup behaves correctly. Override with the `FOCUS_BACKEND` env var.
#[cfg(target_os = "linux")]
fn setup_backend() {
    if std::env::var("FOCUS_BACKEND").is_ok() {
        return;
    }
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok();
    let x11 = std::env::var("DISPLAY").is_ok();
    if wayland && x11 {
        std::env::set_var("WINIT_UNIX_BACKEND", "x11");
        eprintln!("[focus-mode] Wayland detected — using X11 (XWayland) backend for reliable always-on-top popups.");
    }
}

#[cfg(not(target_os = "linux"))]
fn setup_backend() {}

// --- Unix process signals (freeze / resume / kill) -------------------------

#[cfg(unix)]
fn os_suspend(pid: Pid) {
    unsafe {
        libc::kill(pid.as_u32() as libc::pid_t, libc::SIGSTOP);
    }
}

#[cfg(unix)]
fn os_resume(pid: Pid) {
    unsafe {
        libc::kill(pid.as_u32() as libc::pid_t, libc::SIGCONT);
    }
}

#[cfg(unix)]
fn os_kill(pid: Pid) {
    unsafe {
        // SIGKILL works even on a stopped (SIGSTOP'd) process.
        libc::kill(pid.as_u32() as libc::pid_t, libc::SIGKILL);
    }
}

/// Make sure frozen apps are resumed even if Focus Mode is terminated with
/// SIGTERM/SIGINT (e.g. `kill` or a session shutdown).
#[cfg(unix)]
fn install_shutdown_handler() {
    extern "C" fn on_signal(_sig: libc::c_int) {
        SHUTDOWN.store(true, Ordering::Relaxed);
    }
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_signal as *const () as libc::sighandler_t);
    }
    std::thread::spawn(|| {
        while !SHUTDOWN.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(150));
        }
        if let Ok(pids) = SUSPENDED_PIDS.lock() {
            for &p in pids.iter() {
                unsafe {
                    libc::kill(p, libc::SIGCONT);
                }
            }
        }
        std::process::exit(0);
    });
}
