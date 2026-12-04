//! Minimal RU/EN localization.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Lang {
    En,
    Ru,
}

impl Default for Lang {
    fn default() -> Self {
        detect()
    }
}

impl Lang {
    pub fn short(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
        }
    }
    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::Ru => &RU,
        }
    }
}

fn detect() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.to_ascii_lowercase();
            if v.starts_with("ru") {
                return Lang::Ru;
            }
            if v.starts_with("en") {
                return Lang::En;
            }
        }
    }
    // Windows does not normally set LANG — ask the OS for the UI language.
    if crate::sys::ui_lang_is_russian() {
        return Lang::Ru;
    }
    Lang::En
}

pub struct Strings {
    pub tagline: &'static str,
    pub active: &'static str,
    pub paused: &'static str,
    pub apps: &'static str,
    pub blocked_apps: &'static str,
    pub stats: &'static str,
    pub selected_n: &'static str, // "{n} selected"
    pub search: &'static str,
    pub no_match: &'static str,
    pub rescan: &'static str,
    pub break_length: &'static str,
    pub start_at_login: &'static str,
    pub close_to_tray: &'static str,
    pub language: &'static str,
    pub on_break: &'static str,
    // statistics
    pub blocks: &'static str,
    pub breaks: &'static str,
    pub focus_time: &'static str,
    pub streak_label: &'static str,
    pub last_7_days: &'static str,
    // popup
    pub detected: &'static str,
    pub popup_body: &'static str,
    pub close_app: &'static str,
    pub take_break_n: &'static str, // "Take a break ({n} min)"
    // toasts / notifications
    pub break_over: &'static str,
    pub refreshed: &'static str,
    // tray
    pub tray_open: &'static str,
    pub tray_toggle: &'static str,
    pub tray_quit: &'static str,
    // usage / sorting
    pub sort_label: &'static str,
    pub sort_name: &'static str,
    pub sort_recent: &'static str,
    pub sort_frequent: &'static str,
    pub sort_time: &'static str,
    pub only_used: &'static str,
    pub sort_hint: &'static str,
    pub usage_none: &'static str,
    pub usage_launches: &'static str,
    pub usage_time: &'static str,
    pub usage_last: &'static str,
}

pub static EN: Strings = Strings {
    tagline: "Block distracting apps, stay mindful",
    active: "Active",
    paused: "Paused",
    apps: "Apps",
    blocked_apps: "Blocked apps",
    stats: "Stats",
    selected_n: "{n} selected",
    search: "Search apps…",
    no_match: "No matching apps",
    rescan: "Rescan",
    break_length: "Break length",
    start_at_login: "Start at login",
    close_to_tray: "Close to tray",
    language: "Language",
    on_break: "On break — remaining: ",
    blocks: "Blocked",
    breaks: "Breaks",
    focus_time: "Focus time",
    streak_label: "day streak",
    last_7_days: "Last 7 days",
    detected: "Distracting app detected",
    popup_body: "You're trying to stay focused.\nClose it, or take a short break?",
    close_app: "Close app",
    take_break_n: "Take a break ({n} min)",
    break_over: "Break is over",
    refreshed: "App list refreshed",
    tray_open: "Open Focus Mode",
    tray_toggle: "Focus Mode",
    tray_quit: "Quit",
    sort_label: "Sort",
    sort_name: "Name",
    sort_recent: "Recent",
    sort_frequent: "Frequent",
    sort_time: "Time used",
    only_used: "Only used",
    sort_hint: "Usage stats are being collected now — sorting by Recent / Frequent / Time becomes accurate as you use apps.",
    usage_none: "Not used yet",
    usage_launches: "Launches: {n}",
    usage_time: "Time: {t}",
    usage_last: "Last: {t}",
};

pub static RU: Strings = Strings {
    tagline: "Блокируй отвлекающие приложения,\nсохраняй концентрацию",
    active: "Активно",
    paused: "Пауза",
    apps: "Приложения",
    blocked_apps: "Заблокированные",
    stats: "Статистика",
    selected_n: "выбрано: {n}",
    search: "Поиск приложений…",
    no_match: "Ничего не найдено",
    rescan: "Обновить",
    break_length: "Длительность перерыва",
    start_at_login: "Автозапуск",
    close_to_tray: "Сворачивать в фон",
    language: "Язык",
    on_break: "Перерыв — осталось: ",
    blocks: "Блокировок",
    breaks: "Перерывов",
    focus_time: "Время фокуса",
    streak_label: "дней подряд",
    last_7_days: "Последние 7 дней",
    detected: "Обнаружено отвлекающее приложение",
    popup_body: "Ты стараешься сохранять концентрацию.\nЗакрыть или взять короткий перерыв?",
    close_app: "Закрыть",
    take_break_n: "Перерыв ({n} мин)",
    break_over: "Перерыв окончен",
    refreshed: "Список приложений обновлён",
    tray_open: "Открыть Focus Mode",
    tray_toggle: "Режим сосредоточения",
    tray_quit: "Выход",
    sort_label: "Сортировка",
    sort_name: "Имя",
    sort_recent: "Недавние",
    sort_frequent: "Частые",
    sort_time: "По времени",
    only_used: "Только используемые",
    sort_hint: "Статистика использования собирается сейчас — сортировка «Недавние / Частые / По времени» станет точной по мере работы с приложениями.",
    usage_none: "Ещё не использовалось",
    usage_launches: "Запусков: {n}",
    usage_time: "Время: {t}",
    usage_last: "Последний раз: {t}",
};
