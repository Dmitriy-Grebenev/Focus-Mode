//! Lightweight usage statistics (daily buckets).

use std::collections::BTreeMap;

use chrono::{Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct DayStat {
    pub blocks: u32,
    pub breaks: u32,
    pub kills: u32,
    pub focus_secs: u64,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Stats {
    pub days: BTreeMap<String, DayStat>,
}

fn key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

impl Stats {
    fn entry(&mut self, date: NaiveDate) -> &mut DayStat {
        self.days.entry(key(date)).or_default()
    }

    pub fn bump_blocks(&mut self) {
        self.entry(Local::now().date_naive()).blocks += 1;
    }
    pub fn bump_breaks(&mut self) {
        self.entry(Local::now().date_naive()).breaks += 1;
    }
    pub fn bump_kills(&mut self) {
        self.entry(Local::now().date_naive()).kills += 1;
    }
    pub fn add_focus_secs(&mut self, secs: u64) {
        self.entry(Local::now().date_naive()).focus_secs += secs;
    }

    pub fn today(&self) -> DayStat {
        self.days
            .get(&key(Local::now().date_naive()))
            .cloned()
            .unwrap_or_default()
    }

    /// The last `n` days, oldest first, including empty days.
    pub fn last_days(&self, n: i64) -> Vec<(NaiveDate, DayStat)> {
        let today = Local::now().date_naive();
        (0..n)
            .rev()
            .map(|i| {
                let d = today - Duration::days(i);
                let st = self.days.get(&key(d)).cloned().unwrap_or_default();
                (d, st)
            })
            .collect()
    }

    /// Consecutive days (ending today, or yesterday if today is empty) with any activity.
    pub fn streak(&self) -> u32 {
        let mut day = Local::now().date_naive();
        let active = |d: NaiveDate| {
            self.days
                .get(&key(d))
                .map(|s| s.focus_secs > 0 || s.blocks > 0 || s.breaks > 0)
                .unwrap_or(false)
        };
        if !active(day) {
            day = day - Duration::days(1);
        }
        let mut streak = 0;
        while active(day) {
            streak += 1;
            day = day - Duration::days(1);
        }
        streak
    }
}
