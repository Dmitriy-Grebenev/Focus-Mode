//! Background process monitor.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, RwLock};
use std::thread;
use std::time::Duration;

use sysinfo::{Pid, ProcessesToUpdate, System};

use crate::apps::normalize_exec;

/// A blocked app was just launched.
#[derive(Clone, Debug)]
pub struct Detected {
    pub name: String,
    pub exec: String,
    pub pid: Pid,
}

/// A monitor thread that watches for newly launched blocked processes.
pub struct ProcessMonitor {
    rx: mpsc::Receiver<Detected>,
    blocked: Arc<RwLock<HashMap<String, String>>>, // exec -> name
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl ProcessMonitor {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let blocked: Arc<RwLock<HashMap<String, String>>> = Arc::new(RwLock::new(HashMap::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let b = Arc::clone(&blocked);
        let s = Arc::clone(&stop);
        let handle = thread::spawn(move || monitor_loop(b, s, tx));

        Self {
            rx,
            blocked,
            stop,
            handle: Some(handle),
        }
    }

    /// Replace the set of blocked apps (exec -> name).
    pub fn set_blocked(&self, map: HashMap<String, String>) {
        *self.blocked.write().unwrap() = map;
    }

    /// Non-blocking receive of the next detection event.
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

fn monitor_loop(
    blocked: Arc<RwLock<HashMap<String, String>>>,
    stop: Arc<AtomicBool>,
    tx: mpsc::Sender<Detected>,
) {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut known: HashSet<Pid> = sys.processes().keys().copied().collect();

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }

        sys.refresh_processes(ProcessesToUpdate::All, true);
        let procs = sys.processes();
        let current: HashSet<Pid> = procs.keys().copied().collect();
        let new: Vec<Pid> = current.difference(&known).copied().collect();
        known = current;

        if !new.is_empty() {
            let bl = blocked.read().unwrap();
            for pid in new {
                if let Some(p) = procs.get(&pid) {
                    if let Some(exe) = p.exe() {
                        let canon = normalize_exec(&exe.to_string_lossy());
                        if let Some(name) = bl.get(&canon) {
                            let _ = tx.send(Detected {
                                name: name.clone(),
                                exec: canon,
                                pid,
                            });
                        }
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(250));
    }
}
