//! Per-app usage tracking (how often / how long / when last used).

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug)]
pub struct AppUsage {
    /// Number of times the app was launched.
    pub launches: u32,
    /// Total time the app was running, in milliseconds.
    pub total_ms: u64,
    /// Last time it was seen running / launched (unix seconds).
    pub last_used: u64,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SortMode {
    #[default]
    Name,
    Recent,
    Frequent,
    Time,
}

impl SortMode {
    pub const ALL: [SortMode; 4] = [
        SortMode::Name,
        SortMode::Recent,
        SortMode::Frequent,
        SortMode::Time,
    ];

    pub fn label(self, lang: Lang) -> &'static str {
        let s = lang.strings();
        match self {
            SortMode::Name => s.sort_name,
            SortMode::Recent => s.sort_recent,
            SortMode::Frequent => s.sort_frequent,
            SortMode::Time => s.sort_time,
        }
    }
}
