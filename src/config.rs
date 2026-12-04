//! Paths and constants shared across the app.

use std::path::PathBuf;

/// Used by the Linux autostart entry (hidden on other platforms).
#[allow(dead_code)]
pub const APP_NAME: &str = "Focus Mode";
pub const STATE_FILENAME: &str = "state.json";
pub const DEFAULT_BREAK_MINUTES: u64 = 5;

/// Directory where Focus Mode stores its state (JSON).
pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("focus-mode")
}

/// Full path to the saved state file.
pub fn state_path() -> PathBuf {
    config_dir().join(STATE_FILENAME)
}
