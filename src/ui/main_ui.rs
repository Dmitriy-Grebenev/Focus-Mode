//! The main settings window.

use egui::{
    Align2, Color32, FontId, Layout, Rect, RichText, ScrollArea, Stroke, Ui, pos2,
    vec2,
};

use crate::apps::AppEntry;
use crate::theme::{self, BORDER, CARD, CARD_HOVER, PANEL, TEAL, TEXT, TEXT_DIM, VIOLET};
use crate::ui::widgets::{paint_aurora, pill_switch};
use crate::FocusApp;

const MARGIN: f32 = 24.0;
const HEADER_H: f32 = 132.0;
const FOOTER_H: f32 = 116.0;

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
            let footer_rect = Rect::from_min_max(
                pos2(inner.min.x, inner.max.y - FOOTER_H),
                inner.max,
            );
            let list_top = header_rect.bottom() + 18.0;
            let list_rect = Rect::from_min_max(
                pos2(inner.min.x, list_top),
                pos2(inner.max.x, footer_rect.top() - 18.0),
            );

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(header_rect), |ui| draw_header(app, ui));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| draw_list(app, ui));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(footer_rect), |ui| draw_footer(app, ui));

            draw_toast(app, ui);
        });
}

// ---------------------------------------------------------------------------
// Header hero card.
// ---------------------------------------------------------------------------
fn draw_header(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();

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

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(26.0, 20.0))), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Focus Mode").size(27.0).strong().color(TEXT));
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Block distracting apps, stay mindful")
                        .size(13.5)
                        .color(TEXT_DIM),
                );
                ui.add_space(10.0);
                status_pill(ui, enabled);
            });

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                pill_switch(ui, &mut enabled, TEAL);
            });
        });
    });

    if enabled != was {
        app.toggle_focus(enabled);
    }
}

fn status_pill(ui: &mut Ui, enabled: bool) {
    let (label, color) = if enabled {
        ("Active", TEAL)
    } else {
        ("Paused", TEXT_DIM)
    };
    let font = FontId::proportional(12.0);
    // Measure the label so the pill always fits, whatever the system font is.
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), color);
    let dot_r = 4.0;
    let width = galley.size().x + 30.0 + dot_r * 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, theme::with_alpha(color, 22));
    painter.rect_stroke(
        rect,
        12.0,
        Stroke::new(1.0f32, theme::with_alpha(color, 90)),
    );
    let dot_center = pos2(rect.left() + 14.0, rect.center().y);
    painter.circle_filled(dot_center, dot_r, color);
    painter.text(
        pos2(rect.left() + 14.0 + dot_r + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
}

// ---------------------------------------------------------------------------
// App list.
// ---------------------------------------------------------------------------
fn draw_list(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();

    let title_rect = Rect::from_min_size(rect.min, vec2(rect.width(), 28.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(title_rect), |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Blocked apps").size(16.0).strong().color(TEXT));
            ui.label(
                RichText::new(format!("{} selected", app.state.checked.len()))
                    .size(12.0)
                    .color(TEXT_DIM),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let lbl = ui.add(
                    egui::Label::new(RichText::new("Rescan").size(12.0).color(TEAL))
                        .sense(egui::Sense::click()),
                );
                if lbl.clicked() {
                    app.rescan_apps();
                }
            });
        });
    });

    let search_rect = Rect::from_min_size(
        pos2(rect.min.x, title_rect.bottom() + 8.0),
        vec2(rect.width(), 42.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(search_rect), |ui| draw_search(app, ui));

    let rows_rect = Rect::from_min_max(pos2(rect.min.x, search_rect.bottom() + 10.0), rect.max);
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rows_rect), |ui| {
        let query = app.search.to_lowercase();
        let mut rows: Vec<(AppEntry, bool)> = app
            .state
            .apps
            .iter()
            .filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query))
            .map(|a| (a.clone(), app.state.checked.contains(&a.exec)))
            .collect();
        rows.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()))
        });

        if rows.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No matching apps").size(14.0).color(TEXT_DIM));
            });
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (entry, checked) in rows {
                    if draw_app_row(ui, &entry, checked) {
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

    painter.rect_filled(rect, 21.0, PANEL);
    painter.rect_stroke(rect, 21.0, Stroke::new(1.0f32, BORDER));

    let icon_center = pos2(rect.left() + 24.0, rect.center().y);
    painter.circle_stroke(icon_center, 6.0, Stroke::new(1.5f32, TEXT_DIM));
    painter.line_segment(
        [icon_center + vec2(4.0, 4.0), icon_center + vec2(8.5, 8.5)],
        Stroke::new(1.5f32, TEXT_DIM),
    );

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(42.0, 0.0))), |ui| {
        let te = egui::TextEdit::singleline(&mut app.search)
            .hint_text("Search apps…")
            .frame(false)
            .desired_width(f32::INFINITY);
        ui.add_sized(vec2(ui.available_width(), 40.0), te);
    });
}

fn draw_app_row(ui: &mut Ui, entry: &AppEntry, checked: bool) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter().clone();
        let bg = if resp.hovered() {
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

        draw_check_at(ui, &painter, pos2(rect.left() + 24.0, rect.center().y), checked, &entry.exec);

        painter.text(
            pos2(rect.left() + 52.0, rect.center().y),
            Align2::LEFT_CENTER,
            &entry.name,
            FontId::proportional(15.0),
            if checked {
                TEXT
            } else {
                theme::lighten(TEXT_DIM, 0.15)
            },
        );

        let dim = if resp.hovered() {
            TEXT_DIM
        } else {
            theme::with_alpha(TEXT_DIM, 140)
        };
        painter.text(
            pos2(rect.right() - 16.0, rect.center().y),
            Align2::RIGHT_CENTER,
            &entry.exec,
            FontId::monospace(11.0),
            dim,
        );
    }
    resp.clicked()
}

fn draw_check_at(
    ui: &mut Ui,
    painter: &egui::Painter,
    center: egui::Pos2,
    checked: bool,
    salt: &str,
) {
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
// Footer.
// ---------------------------------------------------------------------------
fn draw_footer(app: &mut FocusApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 16.0, theme::CARD);
    painter.rect_stroke(rect, 16.0, Stroke::new(1.0f32, BORDER));

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(20.0, 14.0))), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Break length").size(11.0).color(TEXT_DIM));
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
                let mut auto = app.state.autostart;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Start at login").size(13.0).color(TEXT_DIM));
                    pill_switch(ui, &mut auto, VIOLET);
                });
                if auto != app.state.autostart {
                    app.toggle_autostart();
                }
            });
        });

        if !app.state.breaks.is_empty() {
            let mut text = String::from("On break — remaining: ");
            for (_, deadline) in &app.state.breaks {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                let secs = left.as_secs();
                text.push_str(&format!("{}:{:02}  ", secs / 60, secs % 60));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(text).size(12.0).color(theme::CYAN));
        }
    });
}

fn duration_pill(ui: &mut Ui, minutes: u64, selected: bool) -> bool {
    let label = format!("{minutes}m");
    let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 28.0), egui::Sense::click());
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

// ---------------------------------------------------------------------------
// Toast notification.
// ---------------------------------------------------------------------------
fn draw_toast(app: &mut FocusApp, ui: &mut Ui) {
    if let Some(msg) = &app.toast {
        let rect = ui.max_rect();
        let w = 220.0;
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
