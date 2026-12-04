//! Application runtime state + persistence.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::apps::AppEntry;
use crate::config::{config_dir, state_path, DEFAULT_BREAK_MINUTES};
use crate::i18n::Lang;
use crate::stats::Stats;
use crate::usage::{AppUsage, SortMode};

fn yes() -> bool {
    true
}

/// What we persist to disk.
#[derive(Serialize, Deserialize)]
struct SavedState {
    checked: Vec<String>,
    focus_enabled: bool,
    autostart: bool,
    break_minutes: u64,
    #[serde(default = "yes")]
    close_to_tray: bool,
    #[serde(default)]
    lang: Lang,
    #[serde(default)]
    stats: Stats,
    #[serde(default)]
    usage: HashMap<String, AppUsage>,
    #[serde(default)]
    sort: SortMode,
    #[serde(default)]
    only_used: bool,
}

impl Default for SavedState {
    fn default() -> Self {
        Self {
            checked: Vec::new(),
            focus_enabled: true,
            autostart: false,
            break_minutes: DEFAULT_BREAK_MINUTES,
            close_to_tray: true,
            lang: Lang::default(),
            stats: Stats::default(),
            usage: HashMap::new(),
            sort: SortMode::Name,
            only_used: false,
        }
    }
}

/// In-memory application state.
pub struct AppState {
    pub apps: Vec<AppEntry>,
    pub checked: HashSet<String>,
    pub focus_enabled: bool,
    pub autostart: bool,
    pub break_minutes: u64,
    pub close_to_tray: bool,
    pub lang: Lang,
    pub stats: Stats,
    pub sort: SortMode,
    pub only_used: bool,
    /// Shared with the monitor: per-app usage (exec -> usage).
    pub usage: Arc<Mutex<HashMap<String, AppUsage>>>,
    /// Active breaks: exec path -> deadline (Instant).
    pub breaks: HashMap<String, Instant>,
}

impl AppState {
    pub fn load() -> Self {
        let saved = load_saved();
        let checked: HashSet<String> = saved
            .checked
            .into_iter()
            .map(|p| crate::apps::normalize_exec(&p))
            .collect();
        // Keep previously selected apps that are not discoverable right now
        // (portable apps, or apps that were picked while running).
        let apps = crate::apps::discover_with_checked(&checked);

        // Normalize usage keys too (older builds stored Windows paths in a
        // different form, e.g. with a `\\?\` prefix or mixed case).
        let mut usage: HashMap<String, AppUsage> = HashMap::new();
        for (exec, record) in saved.usage {
            let entry = usage.entry(crate::apps::normalize_exec(&exec)).or_default();
            entry.launches = entry.launches.saturating_add(record.launches);
            entry.total_ms = entry.total_ms.saturating_add(record.total_ms);
            entry.last_used = entry.last_used.max(record.last_used);
        }

        Self {
            apps,
            checked,
            focus_enabled: saved.focus_enabled,
            autostart: saved.autostart,
            break_minutes: saved.break_minutes,
            close_to_tray: saved.close_to_tray,
            lang: saved.lang,
            stats: saved.stats,
            sort: saved.sort,
            only_used: saved.only_used,
            usage: Arc::new(Mutex::new(usage)),
            breaks: HashMap::new(),
        }
    }

    pub fn save(&self) {
        let usage = self
            .usage
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let saved = SavedState {
            checked: self.checked.iter().cloned().collect(),
            focus_enabled: self.focus_enabled,
            autostart: self.autostart,
            break_minutes: self.break_minutes,
            close_to_tray: self.close_to_tray,
            lang: self.lang,
            stats: self.stats.clone(),
            usage,
            sort: self.sort,
            only_used: self.only_used,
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
