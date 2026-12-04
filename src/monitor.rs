//! Background process monitor + per-app usage tracking.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sysinfo::{Pid, ProcessesToUpdate, System};

use crate::apps::normalize_exec;
use crate::usage::AppUsage;

/// A blocked app was just launched.
#[derive(Clone, Debug)]
pub struct Detected {
    pub name: String,
    pub exec: String,
    pub pid: Pid,
}

/// A monitor thread that watches for newly launched blocked processes and
/// tracks per-app usage (launches, running time, last used).
pub struct ProcessMonitor {
    rx: mpsc::Receiver<Detected>,
    blocked: Arc<RwLock<HashMap<String, String>>>, // exec -> name (blocked)
    apps: Arc<RwLock<HashMap<String, String>>>,    // exec -> name (all discovered)
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl ProcessMonitor {
    pub fn start(
        apps: Arc<RwLock<HashMap<String, String>>>,
        usage: Arc<Mutex<HashMap<String, AppUsage>>>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let blocked: Arc<RwLock<HashMap<String, String>>> = Arc::new(RwLock::new(HashMap::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let b = Arc::clone(&blocked);
        let a = Arc::clone(&apps);
        let u = Arc::clone(&usage);
        let s = Arc::clone(&stop);
        let handle = thread::spawn(move || monitor_loop(b, a, u, s, tx));

        Self {
            rx,
            blocked,
            apps,
            stop,
            handle: Some(handle),
        }
    }

    /// Replace the set of blocked apps (exec -> name).
    pub fn set_blocked(&self, map: HashMap<String, String>) {
        *self.blocked.write().unwrap() = map;
    }

    /// Replace the set of all discovered apps (exec -> name) used for tracking.
    pub fn set_apps(&self, map: HashMap<String, String>) {
        *self.apps.write().unwrap() = map;
    }

    pub fn try_recv(&self) -> Option<Detected> {
        self.rx.try_recv().ok()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ProcessMonitor {
    fn drop(&mut self) {
        self.stop();
    }
}

fn canon_of(cache: &mut HashMap<String, String>, raw: &str) -> String {
    if let Some(c) = cache.get(raw) {
        return c.clone();
    }
    let c = normalize_exec(raw);
    cache.insert(raw.to_string(), c.clone());
    c
}

fn monitor_loop(
    blocked: Arc<RwLock<HashMap<String, String>>>,
    apps: Arc<RwLock<HashMap<String, String>>>,
    usage: Arc<Mutex<HashMap<String, AppUsage>>>,
    stop: Arc<AtomicBool>,
    tx: mpsc::Sender<Detected>,
) {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut known: HashSet<Pid> = sys.processes().keys().copied().collect();
    let mut canon_cache: HashMap<String, String> = HashMap::new();
    let mut last = Instant::now();

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }

        let now = Instant::now();
        let dt_ms = now.duration_since(last).as_millis() as u64;
        last = now;

        sys.refresh_processes(ProcessesToUpdate::All, true);
        let procs = sys.processes();
        let current: HashSet<Pid> = procs.keys().copied().collect();
        let new: Vec<Pid> = current.difference(&known).copied().collect();
        known = current;

        // Which discovered apps are running right now? Which were just launched?
        let apps_guard = apps.read().unwrap();
        let mut running: HashSet<String> = HashSet::new();
        let mut launches: Vec<String> = Vec::new();
        for (pid, p) in procs.iter() {
            if let Some(exe) = p.exe() {
                let raw = exe.to_string_lossy();
                let canon = canon_of(&mut canon_cache, &raw);
                if apps_guard.contains_key(&canon) {
                    running.insert(canon.clone());
                    if new.contains(pid) {
                        launches.push(canon);
                    }
                }
            }
        }
        drop(apps_guard);

        // Blocked-app detection (new pids only).
        if !new.is_empty() {
            let bl = blocked.read().unwrap();
            for pid in &new {
                if let Some(p) = procs.get(pid) {
                    if let Some(exe) = p.exe() {
                        let raw = exe.to_string_lossy();
                        let canon = canon_of(&mut canon_cache, &raw);
                        if let Some(name) = bl.get(&canon) {
                            let _ = tx.send(Detected {
                                name: name.clone(),
                                exec: canon,
                                pid: *pid,
                            });
                        }
                    }
                }
            }
        }

        // Usage accounting (cheap: only running/launched apps are touched).
        if !running.is_empty() || !launches.is_empty() {
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if let Ok(mut u) = usage.lock() {
                for exec in &running {
                    let e = u.entry(exec.clone()).or_default();
                    e.total_ms += dt_ms;
                    e.last_used = now_unix;
                }
                for exec in launches {
                    let e = u.entry(exec).or_default();
                    e.launches = e.launches.saturating_add(1);
                    e.last_used = now_unix;
                }
            }
        }

        thread::sleep(Duration::from_millis(250));
    }
}
