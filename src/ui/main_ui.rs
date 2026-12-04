//! The main settings window.

use egui::{
    Align2, Color32, FontId, Layout, Rect, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2,
};

use crate::apps::AppEntry;
use crate::i18n::Lang;
use crate::stats::DayStat;
use crate::theme::{self, BORDER, CARD, CARD_HOVER, PANEL, TEAL, TEXT, TEXT_DIM, VIOLET};
use crate::ui::widgets::{paint_aurora, pill_switch, pill_with_label};
use crate::usage::{AppUsage, SortMode};
use crate::{FocusApp, View};

const MARGIN: f32 = 24.0;
const HEADER_H: f32 = 150.0;
const FOOTER_H: f32 = 172.0;

pub fn show(app: &mut FocusApp, ctx: &egui::Context) {
    let time = ctx.input(|i| i.time);

    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let full = ui.max_rect();
            paint_aurora(ui.painter(), full, time);

            let inner = full.shrink(MARGIN);
            let header_rect =
                Rect::from_min_max(inner.min, pos2(inner.max.x, inner.min.y + HEADER_H));
            let footer_rect =
                Rect::from_min_max(pos2(inner.min.x, inner.max.y - FOOTER_H), inner.max);
            let content_rect = Rect::from_min_max(
                pos2(inner.min.x, header_rect.bottom() + 16.0),
                pos2(inner.max.x, footer_rect.top() - 16.0),
            );

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(header_rect), |ui| {
                draw_header(app, ui)
            });
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                draw_content(app, ui)
            });
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
                draw_footer(app, ui)
            });

            draw_toast(app, ui);
        });
}

// ---------------------------------------------------------------------------
// Header hero card.
// ---------------------------------------------------------------------------
fn draw_header(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    let s = app.state.lang.strings();

    painter.rect_filled(rect, 18.0, theme::CARD);
    painter.rect_stroke(
        rect,
        18.0,
        Stroke::new(
            1.0f32,
            if app.state.focus_enabled {
                theme::with_alpha(TEAL, 90)
            } else {
                BORDER
            },
        ),
    );

    let was = app.state.focus_enabled;
    let mut enabled = was;

    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(rect.shrink2(vec2(26.0, 20.0))),
        |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Focus Mode").size(27.0).strong().color(TEXT));
                    ui.add_space(4.0);
                    ui.label(RichText::new(s.tagline).size(13.5).color(TEXT_DIM));
                    ui.add_space(10.0);
                    status_pill(ui, enabled, s);
                });
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_switch(ui, &mut enabled, TEAL);
                });
            });
        },
    );

    if enabled != was {
        app.toggle_focus(enabled);
    }
}

fn status_pill(ui: &mut Ui, enabled: bool, s: &crate::i18n::Strings) {
    let (label, color) = if enabled {
        (s.active, TEAL)
    } else {
        (s.paused, TEXT_DIM)
    };
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), color);
    let dot_r = 4.0;
    let width = galley.size().x + 30.0 + dot_r * 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, theme::with_alpha(color, 22));
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0f32, theme::with_alpha(color, 90)));
    painter.circle_filled(pos2(rect.left() + 14.0, rect.center().y), dot_r, color);
    painter.text(
        pos2(rect.left() + 14.0 + dot_r + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
}

// ---------------------------------------------------------------------------
// Content (tabs + view)
// ---------------------------------------------------------------------------
fn draw_content(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let s = app.state.lang.strings();

    let head_rect = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(head_rect), |ui| {
        ui.horizontal(|ui| {
            let title = match app.view {
                View::Apps => s.blocked_apps,
                View::Stats => s.stats,
            };
            ui.label(RichText::new(title).size(15.0).strong().color(TEXT));
            if app.view == View::Apps {
                ui.label(
                    RichText::new(
                        s.selected_n.replace("{n}", &app.state.checked.len().to_string()),
                    )
                    .size(12.0)
                    .color(TEXT_DIM),
                );
            }
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| match app.view {
                View::Apps => {
                    if pill_button(ui, s.stats, TEAL, Color32::from_rgb(0x09, 0x0c, 0x13)) {
                        app.view = View::Stats;
                    }
                    let lbl = ui.add(
                        egui::Label::new(RichText::new(s.rescan).size(12.0).color(TEXT_DIM))
                            .sense(Sense::click()),
                    );
                    if lbl.clicked() {
                        app.rescan_apps();
                    }
                }
                View::Stats => {
                    if pill_button(ui, s.apps, TEAL, Color32::from_rgb(0x09, 0x0c, 0x13)) {
                        app.view = View::Apps;
                    }
                }
            });
        });
    });

    let body = Rect::from_min_max(pos2(rect.min.x, head_rect.bottom() + 10.0), rect.max);
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| match app.view {
        View::Apps => draw_apps(app, ui),
        View::Stats => draw_stats(app, ui),
    });
}

/// Auto-sized pill button — width follows the label, so text never overflows.
fn pill_button(ui: &mut Ui, label: &str, fill: Color32, text_color: Color32) -> bool {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_color);
    let w = galley.size().x + 26.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if resp.hovered() {
            theme::lighten(fill, 0.06)
        } else {
            fill
        };
        painter.rect_filled(rect, 14.0, fill);
        painter.text(rect.center(), Align2::CENTER_CENTER, label, font, text_color);
    }
    resp.clicked()
}

// ---------------------------------------------------------------------------
// Apps view
// ---------------------------------------------------------------------------
fn draw_apps(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let s = app.state.lang.strings();

    // Controls row: sort dropdown + "only used" filter.
    let controls_rect = Rect::from_min_size(rect.min, vec2(rect.width(), 30.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(controls_rect), |ui| {
        ui.horizontal(|ui| {
            let lang = app.state.lang;
            let label = format!("{}: {}", s.sort_label, app.state.sort.label(lang));
            let sort_resp = ui.menu_button(RichText::new(label).size(12.5), |ui| {
                for mode in SortMode::ALL {
                    if ui
                        .selectable_label(app.state.sort == mode, mode.label(lang))
                        .clicked()
                    {
                        app.state.sort = mode;
                        app.state.save();
                        ui.close_menu();
                    }
                }
            });
            sort_resp.response.on_hover_text(s.sort_hint);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let mut only = app.state.only_used;
                if toggle_chip(ui, s.only_used, only) {
                    only = !only;
                }
                if only != app.state.only_used {
                    app.state.only_used = only;
                    app.state.save();
                }
            });
        });
    });

    let search_rect = Rect::from_min_size(
        pos2(rect.min.x, controls_rect.bottom() + 8.0),
        vec2(rect.width(), 42.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(search_rect), |ui| {
        draw_search(app, ui)
    });

    let rows_rect = Rect::from_min_max(pos2(rect.min.x, search_rect.bottom() + 10.0), rect.max);
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
        let query = app.search.to_lowercase();
        let only_used = app.state.only_used;
        let sort = app.state.sort;
        let lang = app.state.lang;

        let usage_guard = app.state.usage.lock().ok();
        let mut rows: Vec<(AppEntry, bool, AppUsage)> = app
            .state
            .apps
            .iter()
            .filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query))
            .map(|a| {
                let u = usage_guard
                    .as_ref()
                    .and_then(|g| g.get(&a.exec))
                    .copied()
                    .unwrap_or_default();
                (a.clone(), app.state.checked.contains(&a.exec), u)
            })
            .filter(|(_, _, u)| !only_used || u.launches > 0 || u.total_ms > 0)
            .collect();
        drop(usage_guard);

        let by_name = |x: &(AppEntry, bool, AppUsage), y: &(AppEntry, bool, AppUsage)| {
            x.0.name.to_lowercase().cmp(&y.0.name.to_lowercase())
        };
        rows.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| match sort {
                SortMode::Name => by_name(a, b),
                SortMode::Recent => b.2.last_used.cmp(&a.2.last_used).then_with(|| by_name(a, b)),
                SortMode::Frequent => b
                    .2
                    .launches
                    .cmp(&a.2.launches)
                    .then_with(|| by_name(a, b)),
                SortMode::Time => b.2.total_ms.cmp(&a.2.total_ms).then_with(|| by_name(a, b)),
            })
        });

        if rows.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(s.no_match).size(14.0).color(TEXT_DIM));
            });
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (entry, checked, usage) in rows {
                    if draw_app_row(ui, &entry, checked, usage, lang) {
                        app.toggle_checked(&entry.exec);
                    }
                }
                ui.add_space(4.0);
            });
    });
}

fn draw_search(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let s = app.state.lang.strings();

    painter.rect_filled(rect, 21.0, PANEL);
    painter.rect_stroke(rect, 21.0, Stroke::new(1.0f32, BORDER));

    let icon_center = pos2(rect.left() + 24.0, rect.center().y);
    painter.circle_stroke(icon_center, 6.0, Stroke::new(1.5f32, TEXT_DIM));
    painter.line_segment(
        [icon_center + vec2(4.0, 4.0), icon_center + vec2(8.5, 8.5)],
        Stroke::new(1.5f32, TEXT_DIM),
    );

    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(rect.shrink2(vec2(42.0, 0.0))),
        |ui| {
            let te = egui::TextEdit::singleline(&mut app.search)
                .hint_text(s.search)
                .frame(false)
                .vertical_align(egui::Align::Center)
                .desired_width(f32::INFINITY);
            ui.add_sized(vec2(ui.available_width(), rect.height()), te);
        },
    );
}

fn draw_app_row(ui: &mut Ui, entry: &AppEntry, checked: bool, usage: AppUsage, lang: Lang) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter().clone();
        let hovered = resp.hovered();
        let bg = if hovered {
            CARD_HOVER
        } else if checked {
            CARD
        } else {
            PANEL
        };
        painter.rect_filled(rect, 11.0, bg);
        painter.rect_stroke(
            rect,
            11.0,
            Stroke::new(
                1.0f32,
                if checked {
                    theme::with_alpha(TEAL, 80)
                } else {
                    theme::with_alpha(BORDER, 120)
                },
            ),
        );

        draw_check_at(
            ui,
            &painter,
            pos2(rect.left() + 24.0, rect.center().y),
            checked,
            &entry.exec,
        );

        let name_font = FontId::proportional(15.0);
        let name_left = rect.left() + 52.0;
        let name_max = (rect.right() - 20.0 - name_left).max(48.0);
        let name_txt = elide_end(&painter, &entry.name, name_max, &name_font);
        painter.text(
            pos2(name_left, rect.center().y),
            Align2::LEFT_CENTER,
            &name_txt,
            name_font,
            if checked {
                TEXT
            } else {
                theme::lighten(TEXT_DIM, 0.15)
            },
        );
    }
    // Paths are hidden in the list; show name, path and usage on hover.
    resp.on_hover_text(format!(
        "{}\n{}\n{}",
        entry.name,
        entry.exec,
        format_usage(lang, usage)
    ))
    .clicked()
}

/// A small pill that toggles on/off (for the "only used" filter).
fn toggle_chip(ui: &mut Ui, label: &str, active: bool) -> bool {
    let font = FontId::proportional(12.0);
    let text_color = if active {
        Color32::from_rgb(0x09, 0x0c, 0x13)
    } else {
        TEXT_DIM
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_color);
    let w = galley.size().x + 24.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, 14.0, TEAL);
        } else {
            painter.rect_filled(rect, 14.0, PANEL);
            painter.rect_stroke(rect, 14.0, Stroke::new(1.0f32, BORDER));
        }
        painter.text(rect.center(), Align2::CENTER_CENTER, label, font, text_color);
    }
    resp.clicked()
}

fn format_usage(lang: Lang, u: AppUsage) -> String {
    let s = lang.strings();
    if u.launches == 0 && u.total_ms == 0 {
        return s.usage_none.to_string();
    }
    let launches = s.usage_launches.replace("{n}", &u.launches.to_string());
    let time = s
        .usage_time
        .replace("{t}", &format_duration(u.total_ms / 1000));
    let mut line = format!("{} · {}", launches, time);
    if u.last_used > 0 {
        if let Some(dt) = chrono::DateTime::from_timestamp(u.last_used as i64, 0) {
            let local = dt.with_timezone(&chrono::Local);
            let last = s
                .usage_last
                .replace("{t}", &local.format("%d.%m %H:%M").to_string());
            line = format!("{} · {}", line, last);
        }
    }
    line
}

fn measure_text(painter: &egui::Painter, text: &str, font: &FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// Keep the beginning, append "…" if it doesn't fit.
fn elide_end(painter: &egui::Painter, text: &str, max_w: f32, font: &FontId) -> String {
    if measure_text(painter, text, font) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if measure_text(painter, &cand, font) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

fn draw_check_at(ui: &mut Ui, painter: &egui::Painter, center: egui::Pos2, checked: bool, salt: &str) {
    let rect = Rect::from_center_size(center, vec2(22.0, 22.0));
    let t = ui.ctx().animate_bool(egui::Id::new(salt), checked);
    let r = rect.width() / 2.0;
    if checked {
        painter.circle_filled(center, r, TEAL);
    } else {
        painter.circle_filled(center, r, theme::CARD);
        painter.circle_stroke(center, r, Stroke::new(1.5f32, BORDER));
    }
    if t > 0.01 {
        let s = r * 0.42 * t;
        let pts = [
            pos2(center.x - s, center.y),
            pos2(center.x - s * 0.25, center.y + s * 0.6),
            pos2(center.x + s * 1.05, center.y - s * 0.55),
        ];
        let stroke = Stroke::new(2.2f32, Color32::from_rgb(0x09, 0x0c, 0x13));
        for w in pts.windows(2) {
            painter.line_segment([w[0], w[1]], stroke);
        }
    }
}

// ---------------------------------------------------------------------------
// Stats view
// ---------------------------------------------------------------------------
fn draw_stats(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let s = app.state.lang.strings();
    let today = app.state.stats.today();
    let streak = app.state.stats.streak();

    let gap = 12.0;
    let card_w = (rect.width() - 2.0 * gap) / 3.0;
    let card_h = 92.0;
    let metrics = [
        (today.blocks.to_string(), s.blocks),
        (today.breaks.to_string(), s.breaks),
        (format_duration(today.focus_secs), s.focus_time),
    ];
    for (i, (val, label)) in metrics.iter().enumerate() {
        let x = rect.left() + (card_w + gap) * i as f32;
        let r = Rect::from_min_size(pos2(x, rect.top()), vec2(card_w, card_h));
        painter.rect_filled(r, 14.0, CARD);
        painter.rect_stroke(r, 14.0, Stroke::new(1.0f32, BORDER));
        painter.text(
            pos2(r.left() + 16.0, r.top() + 16.0),
            Align2::LEFT_TOP,
            val,
            FontId::proportional(26.0),
            TEXT,
        );
        painter.text(
            pos2(r.left() + 16.0, r.bottom() - 14.0),
            Align2::LEFT_BOTTOM,
            *label,
            FontId::proportional(12.0),
            TEXT_DIM,
        );
    }

    let y = rect.top() + card_h + 16.0;
    painter.text(
        pos2(rect.left(), y),
        Align2::LEFT_TOP,
        format!("{} {}", streak, s.streak_label),
        FontId::proportional(14.0),
        VIOLET,
    );

    let chart_top = y + 30.0;
    let chart = Rect::from_min_max(
        pos2(rect.left(), chart_top),
        pos2(rect.right(), rect.bottom()),
    );
    draw_bars(painter, chart, &app.state.stats.last_days(7), s.last_7_days);
}

fn draw_bars(painter: &egui::Painter, rect: Rect, data: &[(chrono::NaiveDate, DayStat)], title: &str) {
    painter.text(
        pos2(rect.left(), rect.top()),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(13.0),
        TEXT_DIM,
    );

    let area = Rect::from_min_max(pos2(rect.left(), rect.top() + 26.0), rect.max);
    if area.height() < 40.0 {
        return;
    }
    let n = data.len().max(1) as f32;
    let gap = 10.0;
    let bar_w = ((area.width() - gap * (n + 1.0)) / n).max(6.0);
    let max = data.iter().map(|(_, d)| d.blocks).max().unwrap_or(0).max(1) as f32;
    let label_h = 18.0;

    for (i, (date, d)) in data.iter().enumerate() {
        let x = area.left() + gap + i as f32 * (bar_w + gap);
        let h = (d.blocks as f32 / max) * (area.height() - label_h - 16.0);
        let bottom = area.bottom() - label_h;
        let bar = Rect::from_min_max(
            pos2(x, bottom - h.max(2.0)),
            pos2(x + bar_w, bottom),
        );
        let col = if d.blocks > 0 {
            theme::with_alpha(TEAL, 220)
        } else {
            theme::with_alpha(BORDER, 120)
        };
        painter.rect_filled(bar, 5.0, col);
        if d.blocks > 0 {
            painter.text(
                pos2(bar.center().x, bar.top() - 4.0),
                Align2::CENTER_BOTTOM,
                d.blocks.to_string(),
                FontId::proportional(11.0),
                TEXT_DIM,
            );
        }
        painter.text(
            pos2(bar.center().x, bottom + 4.0),
            Align2::CENTER_TOP,
            date.format("%d").to_string(),
            FontId::proportional(11.0),
            TEXT_DIM,
        );
    }
}

fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{}h {}m", h, m)
    } else if m > 0 {
        format!("{}m", m)
    } else {
        format!("{}s", secs)
    }
}

// ---------------------------------------------------------------------------
// Footer
// ---------------------------------------------------------------------------
fn draw_footer(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 16.0, theme::CARD);
    painter.rect_stroke(rect, 16.0, Stroke::new(1.0f32, BORDER));

    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(rect.shrink2(vec2(20.0, 14.0))),
        |ui| {
            let s = app.state.lang.strings();

            // Row 1: break length + language
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(s.break_length).size(11.0).color(TEXT_DIM));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for m in [3u64, 5, 10, 15] {
                            if duration_pill(ui, m, app.state.break_minutes == m) {
                                app.set_break_minutes(m);
                            }
                        }
                    });
                });
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(s.language).size(12.0).color(TEXT_DIM));
                    if let Some(lang) = lang_toggle(ui, app.state.lang) {
                        app.set_lang(lang);
                    }
                });
            });

            ui.add_space(10.0);

            // Row 2: autostart + close to tray
            ui.horizontal(|ui| {
                let mut auto = app.state.autostart;
                pill_with_label(ui, s.start_at_login, &mut auto, VIOLET, true);
                if auto != app.state.autostart {
                    app.toggle_autostart();
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut tray = app.state.close_to_tray;
                    pill_with_label(ui, s.close_to_tray, &mut tray, VIOLET, true);
                    if tray != app.state.close_to_tray {
                        app.set_close_to_tray(tray);
                    }
                });
            });

            if !app.state.breaks.is_empty() {
                let mut text = String::from(s.on_break);
                for (_, deadline) in &app.state.breaks {
                    let left = deadline.saturating_duration_since(std::time::Instant::now());
                    let secs = left.as_secs();
                    text.push_str(&format!("{}:{:02}  ", secs / 60, secs % 60));
                }
                ui.add_space(6.0);
                ui.label(RichText::new(text).size(12.0).color(theme::CYAN));
            }
        },
    );
}

fn duration_pill(ui: &mut Ui, minutes: u64, selected: bool) -> bool {
    let label = format!("{minutes}m");
    let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 14.0, TEAL);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &label,
                FontId::proportional(13.0),
                Color32::from_rgb(0x09, 0x0c, 0x13),
            );
        } else {
            painter.rect_filled(rect, 14.0, PANEL);
            painter.rect_stroke(rect, 14.0, Stroke::new(1.0f32, BORDER));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &label,
                FontId::proportional(13.0),
                TEXT_DIM,
            );
        }
    }
    resp.clicked()
}

fn lang_toggle(ui: &mut Ui, current: Lang) -> Option<Lang> {
    let mut picked = None;
    for lang in [Lang::En, Lang::Ru] {
        let selected = current == lang;
        let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 26.0), Sense::click());
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 13.0, TEAL);
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    lang.short(),
                    FontId::proportional(12.0),
                    Color32::from_rgb(0x09, 0x0c, 0x13),
                );
            } else {
                painter.rect_filled(rect, 13.0, PANEL);
                painter.rect_stroke(rect, 13.0, Stroke::new(1.0f32, BORDER));
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    lang.short(),
                    FontId::proportional(12.0),
                    TEXT_DIM,
                );
            }
        }
        if resp.clicked() && !selected {
            picked = Some(lang);
        }
    }
    picked
}

// ---------------------------------------------------------------------------
// Toast
// ---------------------------------------------------------------------------
fn draw_toast(app: &mut FocusApp, ui: &mut Ui) {
    if let Some(msg) = &app.toast {
        let rect = ui.max_rect();
        let w = 240.0;
        let h = 40.0;
        let toast_rect = Rect::from_min_max(
            pos2(rect.right() - w - 16.0, rect.top() + 16.0),
            pos2(rect.right() - 16.0, rect.top() + 16.0 + h),
        );
        let painter = ui.painter();
        painter.rect_filled(
            toast_rect,
            12.0,
            Color32::from_rgba_unmultiplied(22, 29, 40, 235),
        );
        painter.rect_stroke(
            toast_rect,
            12.0,
            Stroke::new(1.0f32, theme::with_alpha(TEAL, 120)),
        );
        painter.text(
            toast_rect.center(),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(13.0),
            TEXT,
        );
    }
}
