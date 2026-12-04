//! Single-instance guard.
//!
//! We hold a loopback TCP port for the whole lifetime of the process. If the
//! port is already bound, another instance is running and we exit. Binding a
//! loopback port is a dependency-free, cross-platform way to do this: the OS
//! releases it automatically when the process dies, so there are never stale
//! locks. Override the port with `FOCUS_LOCK_PORT` if it ever clashes.

use std::io;
use std::net::TcpListener;

const DEFAULT_PORT: u16 = 47821;

/// Try to acquire the single-instance lock.
///
/// Returns the bound listener on success (keep it alive!), or an error if
/// another instance already holds the port.
pub fn acquire() -> io::Result<TcpListener> {
    let port = std::env::var("FOCUS_LOCK_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    TcpListener::bind(("127.0.0.1", port))
}
