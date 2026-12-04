//! The always-on-top popup shown when a blocked app is launched.

use egui::{Color32, Rect, RichText, Stroke, vec2};

use crate::theme::{self, TEAL, TEXT, TEXT_DIM};
use crate::ui::widgets::{colored_button, draw_badge, ghost_button, paint_aurora, paint_radial_glow};
use crate::FocusApp;

pub fn show(app: &mut FocusApp, ctx: &egui::Context) {
    let Some(active) = app.active_popup.clone() else {
        return;
    };

    let popup_size = egui::vec2(520.0, 330.0);
    let mut builder = egui::ViewportBuilder::default()
        .with_inner_size([popup_size.x, popup_size.y])
        .with_title("Focus Mode")
        .with_always_on_top()
        .with_resizable(false)
        .with_decorations(false);

    // Center on the current monitor so a fullscreen blocked app can't hide it.
    if let Some(mon) = ctx.input(|i| i.viewport().monitor_size) {
        builder = builder.with_position(((mon - popup_size) * 0.5).to_pos2());
    }

    let id = egui::ViewportId::from_hash_of("focus_popup");

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        // Keep the popup above the (frozen) blocked app window.
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        // Grab focus once when the popup first appears.
        if app.popup_needs_focus {
            app.popup_needs_focus = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        draw_popup(app, ctx, &active);
    });
}

fn draw_popup(app: &mut FocusApp, ctx: &egui::Context, active: &crate::monitor::Detected) {
    let time = ctx.input(|i| i.time);

    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let full = ui.max_rect();
            paint_aurora(ui.painter(), full, time);

            // Entrance animation: scale the card up slightly.
            let t = ctx.animate_bool(egui::Id::new("popup_in"), true);
            let scale = 0.94 + 0.06 * t;
            let card = Rect::from_center_size(full.center(), full.size() * scale).shrink(9.0);

            let painter = ui.painter();
            painter.rect_filled(card, 20.0, theme::CARD);
            painter.rect_stroke(
                card,
                20.0,
                Stroke::new(1.0f32, theme::with_alpha(TEAL, 70)),
            );

            paint_radial_glow(
                &painter,
                egui::pos2(card.center().x, card.top() + 54.0),
                70.0,
                theme::with_alpha(TEAL, 40),
            );

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(card.shrink(24.0)), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    let (badge_rect, _) =
                        ui.allocate_exact_size(vec2(56.0, 56.0), egui::Sense::hover());
                    draw_badge(ui.painter(), badge_rect.center(), 24.0, "!");

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Distracting app detected")
                            .size(13.0)
                            .color(TEXT_DIM),
                    );
                    ui.add_space(2.0);
                    ui.label(RichText::new(&active.name).size(22.0).strong().color(TEXT));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "You're trying to stay focused.\nClose it, or take a short break?",
                        )
                        .size(12.5)
                        .color(TEXT_DIM),
                    );
                });

                ui.add_space(10.0);

                let mut close = false;
                let mut brk = false;
                let break_label = format!("Take a break ({} min)", app.state.break_minutes);

                ui.columns(2, |cols| {
                    cols[0].set_height(46.0);
                    cols[1].set_height(46.0);
                    if colored_button(
                        &mut cols[0],
                        "Close app",
                        TEAL,
                        Color32::from_rgb(0x09, 0x0c, 0x13),
                        46.0,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                    if ghost_button(&mut cols[1], &break_label, TEAL, 46.0).clicked() {
                        brk = true;
                    }
                });

                if close {
                    app.terminate(active.pid);
                    app.active_popup = None;
                } else if brk {
                    // Let the app continue and allow it for the break duration.
                    app.release(active.pid);
                    let d = std::time::Duration::from_secs(app.state.break_minutes * 60);
                    app.state
                        .breaks
                        .insert(active.exec.clone(), std::time::Instant::now() + d);
                    app.active_popup = None;
                }
            });
        });

    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}
