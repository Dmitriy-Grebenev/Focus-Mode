//! Focus Mode — cross-platform focus / distraction blocker.
//!
//! Block distracting apps on Linux, macOS and Windows. Built with Rust +
//! egui/eframe for a fast, GPU-rendered, modern UI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod autostart;
mod config;
mod i18n;
mod instance;
mod monitor;
mod notify;
mod state;
mod stats;
mod theme;
mod tray;
mod ui;
mod usage;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use i18n::Lang;
use monitor::Detected;
use sysinfo::{Pid, ProcessesToUpdate, System};

use apps::normalize_exec;
use state::AppState;

#[cfg(unix)]
use std::sync::Mutex;

/// PIDs we have frozen, shared with the shutdown watchdog.
#[cfg(unix)]
static SUSPENDED_PIDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
#[cfg(unix)]
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Apps,
    Stats,
}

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
    pub view: View,
    // Background / tray
    pub tray: Option<tray::TrayHandle>,
    pub hidden: bool,
    start_hidden: bool,
    really_quit: bool,
    show_flag: Arc<AtomicBool>,
    last_frame: Instant,
    focus_accum_ms: u64,
    last_save: Instant,
}

impl FocusApp {
    fn new(start_hidden: bool, show_flag: Arc<AtomicBool>) -> Self {
        let state = AppState::load();
        let apps_map: HashMap<String, String> = state
            .apps
            .iter()
            .map(|a| (a.exec.clone(), a.name.clone()))
            .collect();
        let monitor = monitor::ProcessMonitor::start(
            Arc::new(RwLock::new(apps_map)),
            Arc::clone(&state.usage),
        );
        let tray = tray::start(state.focus_enabled, state.lang);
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
            view: View::Apps,
            tray,
            hidden: false,
            start_hidden,
            really_quit: false,
            show_flag,
            last_frame: Instant::now(),
            focus_accum_ms: 0,
            last_save: Instant::now(),
        };
        // Reflect the *actual* system autostart state.
        app.state.autostart = autostart::is_enabled();
        app.sync_monitor();
        app.scan_existing();
        app
    }

    // -- state mutations (called from UI / tray) ----------------------------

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

    fn sync_tray(&self) {
        if let Some(t) = &self.tray {
            t.update(self.state.focus_enabled, self.state.lang);
        }
    }

    /// Is a usable system tray host present right now?
    fn tray_available(&self) -> bool {
        self.tray.as_ref().map(|t| t.available()).unwrap_or(false)
    }

    fn apps_map(&self) -> HashMap<String, String> {
        self.state
            .apps
            .iter()
            .map(|a| (a.exec.clone(), a.name.clone()))
            .collect()
    }

    fn sync_apps(&self) {
        self.monitor.set_apps(self.apps_map());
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
        self.sync_tray();
    }

    fn toggle_checked(&mut self, exec: &str) {
        let adding = !self.state.checked.contains(exec);
        if adding {
            self.state.checked.insert(exec.to_string());
            self.sync_monitor();
            self.state.save();
            self.scan_existing();
        } else {
            self.state.checked.remove(exec);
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

    fn set_close_to_tray(&mut self, on: bool) {
        self.state.close_to_tray = on;
        self.state.save();
    }

    fn set_lang(&mut self, lang: Lang) {
        self.state.lang = lang;
        self.state.save();
        self.sync_tray();
    }

    fn rescan_apps(&mut self) {
        self.state.apps = apps::discover_apps();
        self.sync_apps();
        self.sync_monitor();
        self.state.save();
        let s = self.state.lang.strings();
        self.show_toast(s.refreshed);
    }

    // -- window visibility --------------------------------------------------

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.hidden = false;
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.hidden = true;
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
        self.contain(d.pid);
        self.queue.push_back(d);
        self.state.stats.bump_blocks();
        self.state.save();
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
        if expired.is_empty() {
            return;
        }
        for exec in expired {
            self.state.breaks.remove(&exec);
            self.kill_all(&exec);
            self.state.stats.bump_kills();
            let s = self.state.lang.strings();
            notify::notify("Focus Mode", s.break_over);
            self.show_toast(s.break_over);
        }
        self.state.save();
    }

    // -- decisions from the popup ------------------------------------------

    fn close_detected(&mut self, pid: Pid) {
        self.terminate(pid);
        self.state.stats.bump_kills();
        self.state.save();
    }

    fn take_break(&mut self, pid: Pid, exec: String) {
        self.release(pid);
        let d = Duration::from_secs(self.state.break_minutes * 60);
        self.state.breaks.insert(exec, Instant::now() + d);
        self.state.stats.bump_breaks();
        self.state.save();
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
        self.resume_all_suspended();
        self.state.save();
    }
}

impl eframe::App for FocusApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Reopen request from a second launch (also the GNOME fallback).
        if self.show_flag.swap(false, Ordering::Relaxed) {
            self.show_window(ctx);
        }

        // Start hidden on autostart (only once). Without a tray, minimize
        // instead of hiding so the window stays recoverable from the panel.
        if self.start_hidden {
            self.start_hidden = false;
            if self.tray_available() {
                self.hide_window(ctx);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                self.hidden = false;
            }
        }

        // Tray commands.
        let mut cmds = Vec::new();
        if let Some(t) = &self.tray {
            while let Some(c) = t.try_recv() {
                cmds.push(c);
            }
        }
        for cmd in cmds {
            match cmd {
                tray::TrayCommand::Show => self.show_window(ctx),
                tray::TrayCommand::ToggleFocus => {
                    let e = !self.state.focus_enabled;
                    self.toggle_focus(e);
                }
                tray::TrayCommand::Quit => {
                    self.really_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Close button:
        //  • tray available + "close to tray" → hide to the tray;
        //  • no tray + "close to tray"        → minimize to the panel/taskbar;
        //  • "close to tray" off              → let the window close (real quit).
        if ctx.input(|i| i.viewport().close_requested()) && !self.really_quit {
            if self.state.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.tray_available() {
                    self.hide_window(ctx);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    self.hidden = false;
                }
            }
        }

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

        // Focus-time accounting.
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame);
        self.last_frame = now;
        if self.state.focus_enabled {
            self.focus_accum_ms += dt.as_millis() as u64;
            let secs = self.focus_accum_ms / 1000;
            if secs > 0 {
                self.focus_accum_ms -= secs * 1000;
                self.state.stats.add_focus_secs(secs);
            }
        }
        if now.duration_since(self.last_save) > Duration::from_secs(30) {
            self.state.save();
            self.last_save = now;
        }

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

    // Autostart launches us with --hidden → start in the background.
    let start_hidden = std::env::args().any(|a| a == "--hidden" || a == "--minimized");

    let show_flag = Arc::new(AtomicBool::new(false));
    match instance::acquire() {
        Ok(listener) => instance::spawn_listener(listener, Arc::clone(&show_flag)),
        Err(_) => {
            instance::notify_running();
            eprintln!("[focus-mode] Already running — asked the existing instance to show its window.");
            return Ok(());
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([780.0, 640.0])
        .with_min_inner_size([520.0, 480.0])
        .with_title("Focus Mode")
        .with_app_id("focus-mode");
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/focus-mode-256.png"))
    {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Focus Mode",
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(FocusApp::new(
                start_hidden,
                Arc::clone(&show_flag),
            )))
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
        // Immediate exit: don't run destructors while GL/dbus threads are live
        // (that races and segfaults). Frozen apps are already resumed above.
        unsafe { libc::_exit(0) };
    });
}
