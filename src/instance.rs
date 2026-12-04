//! Single-instance guard + "show window" IPC.
//!
//! We hold a loopback TCP port for the whole lifetime of the process. A second
//! launch fails to bind it, connects instead and sends "SHOW", so the running
//! instance brings its window back. This is also the fallback for reopening
//! from the background on desktops that have no system tray (e.g. plain GNOME).
//!
//! Override the port with `FOCUS_LOCK_PORT` if it ever clashes.

use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const DEFAULT_PORT: u16 = 47821;

fn port() -> u16 {
    std::env::var("FOCUS_LOCK_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// Try to acquire the single-instance lock. Keep the listener for the process
/// lifetime (pass it to [`spawn_listener`]).
pub fn acquire() -> io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port()))
}

/// Ask an already-running instance to show its window.
pub fn notify_running() -> bool {
    match TcpStream::connect(("127.0.0.1", port())) {
        Ok(mut s) => {
            let _ = s.write_all(b"SHOW\n");
            true
        }
        Err(_) => false,
    }
}

/// Spawn a thread that listens for "SHOW" requests and flips `show_flag`.
pub fn spawn_listener(listener: TcpListener, show_flag: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            drop(conn);
            // On Windows, restore the window directly as well: the UI loop may
            // be minimized and we do not want the request to get lost.
            crate::sys::restore_main_window();
            show_flag.store(true, Ordering::Relaxed);
        }
    });
}
