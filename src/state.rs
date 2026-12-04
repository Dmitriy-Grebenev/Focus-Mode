//! Application runtime state + persistence.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::apps::AppEntry;
use crate::config::{config_dir, state_path, DEFAULT_BREAK_MINUTES};

/// What we persist to disk.
#[derive(Serialize, Deserialize)]
struct SavedState {
    checked: Vec<String>,
    focus_enabled: bool,
    autostart: bool,
    break_minutes: u64,
}

impl Default for SavedState {
    fn default() -> Self {
        Self {
            checked: Vec::new(),
            focus_enabled: true,
            autostart: false,
            break_minutes: DEFAULT_BREAK_MINUTES,
        }
    }
}

/// In-memory application state.
pub struct AppState {
    /// All discovered apps.
    pub apps: Vec<AppEntry>,
    /// Exec paths the user has selected to block.
    pub checked: HashSet<String>,
    /// Global focus-mode switch.
    pub focus_enabled: bool,
    /// Whether autostart is currently enabled.
    pub autostart: bool,
    /// Break duration in minutes.
    pub break_minutes: u64,
    /// Active breaks: exec path -> deadline (Instant).
    pub breaks: HashMap<String, Instant>,
}

impl AppState {
    pub fn load() -> Self {
        let apps = crate::apps::discover_apps();
        let saved = load_saved();
        let checked: HashSet<String> = saved.checked.into_iter().collect();
        Self {
            apps,
            checked,
            focus_enabled: saved.focus_enabled,
            autostart: saved.autostart,
            break_minutes: saved.break_minutes,
            breaks: HashMap::new(),
        }
    }

    pub fn save(&self) {
        let saved = SavedState {
            checked: self.checked.iter().cloned().collect(),
            focus_enabled: self.focus_enabled,
            autostart: self.autostart,
            break_minutes: self.break_minutes,
        };
        if let Ok(s) = serde_json::to_string_pretty(&saved) {
            let _ = std::fs::create_dir_all(config_dir());
            let _ = std::fs::write(state_path(), s);
        }
    }
}

fn load_saved() -> SavedState {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
