//! Reusable custom widgets and painting helpers.

use egui::epaint::Mesh;
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,     TextureId, Ui, vec2,
};

use crate::theme::{self, BORDER, TEXT, TEXT_DIM, TEAL};

// ---------------------------------------------------------------------------
// Painting primitives.
// ---------------------------------------------------------------------------

/// Fill a rect with a smooth radial glow (opaque center -> transparent edge).
pub fn paint_radial_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let n = 48;
    let [r, g, b, a] = color.to_array();
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);

    let edge = Color32::from_rgba_unmultiplied(r, g, b, 0);
    for i in 0..=n {
        let ang = (i as f32 / n as f32) * std::f32::consts::TAU;
        let p = center + vec2(ang.cos(), ang.sin()) * radius;
        mesh.colored_vertex(p, edge);
    }
    for i in 0..n {
        mesh.add_triangle(0, (i + 1) as u32, (i + 2) as u32);
    }
    mesh.texture_id = TextureId::default();
    let _ = a;
    painter.add(Shape::mesh(mesh));
}

/// Fill a rect with a vertical linear gradient.
pub fn paint_v_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh.texture_id = TextureId::default();
    painter.add(Shape::mesh(mesh));
}

/// Animated aurora background with drifting glow orbs.
pub fn paint_aurora(painter: &Painter, rect: Rect, time: f64) {
    painter.rect_filled(rect, 0.0, theme::BG);

    let t = time as f32;
    let cx = rect.center().x;
    let cy = rect.center().y;

    // Slow, subtle drift.
    let o1 = Pos2::new(
        cx + (t * 0.05).sin() * rect.width() * 0.28,
        cy - rect.height() * 0.22 + (t * 0.04).cos() * 40.0,
    );
    let o2 = Pos2::new(
        cx - rect.width() * 0.32 + (t * 0.03).cos() * 50.0,
        cy + rect.height() * 0.32 + (t * 0.05).sin() * 50.0,
    );
    let o3 = Pos2::new(
        cx + rect.width() * 0.34 + (t * 0.06).sin() * 60.0,
        cy + rect.height() * 0.05 + (t * 0.035).cos() * 40.0,
    );

    paint_radial_glow(painter, o1, rect.width() * 0.45, theme::with_alpha(theme::TEAL, 26));
    paint_radial_glow(painter, o2, rect.width() * 0.42, theme::with_alpha(theme::VIOLET, 24));
    paint_radial_glow(painter, o3, rect.width() * 0.36, theme::with_alpha(theme::CYAN, 16));

    // Very subtle top vignette for depth.
    paint_v_gradient(
        painter,
        Rect::from_min_max(
            rect.left_top(),
            Pos2::new(rect.right(), rect.top() + rect.height() * 0.4),
        ),
        Color32::from_rgba_unmultiplied(255, 255, 255, 6),
        Color32::from_rgba_unmultiplied(255, 255, 255, 0),
    );
}

// ---------------------------------------------------------------------------
// Interactive widgets.
// ---------------------------------------------------------------------------

/// Draw the pill switch (track, glow, thumb) into a given rect.
fn paint_switch(painter: &Painter, rect: Rect, t: f32, on: bool, accent: Color32) {
    let track = if on { accent } else { BORDER };
    painter.rect_filled(rect, rect.height() / 2.0, track);

    // Centered glow, kept inside the pill so it never looks clipped.
    if on && t > 0.01 {
        let radius = rect.height() / 2.0;
        paint_radial_glow(
            painter,
            rect.center(),
            radius,
            theme::with_alpha(accent, (110.0 * t) as u8),
        );
    }

    let travel = rect.width() - rect.height();
    let thumb_x = rect.left() + rect.height() / 2.0 + travel * t;
    painter.circle_filled(
        Pos2::new(thumb_x, rect.center().y),
        rect.height() / 2.0 - 3.0,
        Color32::WHITE,
    );
}

/// Animated pill switch. Returns a response; click toggles `on`.
pub fn pill_switch(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(58.0, 32.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(ui.id().with("pill"), *on);
        paint_switch(ui.painter(), rect, t, *on, accent);
    }
    resp
}

/// A label + pill switch in one row, where the label is vertically centered
/// against the pill (drawn by its own box centre, so it never looks offset).
pub fn pill_with_label(
    ui: &mut Ui,
    label: &str,
    on: &mut bool,
    accent: Color32,
    label_left: bool,
) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), TEXT_DIM);
    let lw = galley.size().x;
    let gap = 10.0;
    let pill_w = 58.0;
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(lw + gap + pill_w, h), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(ui.id().with(("pill", label)), *on);
        let painter = ui.painter();
        if label_left {
            painter.text(
                Pos2::new(rect.left(), rect.center().y),
                Align2::LEFT_CENTER,
                label,
                font,
                TEXT_DIM,
            );
            let pill_rect =
                Rect::from_min_size(Pos2::new(rect.right() - pill_w, rect.top()), vec2(pill_w, h));
            paint_switch(painter, pill_rect, t, *on, accent);
        } else {
            painter.text(
                Pos2::new(rect.right(), rect.center().y),
                Align2::RIGHT_CENTER,
                label,
                font,
                TEXT_DIM,
            );
            let pill_rect = Rect::from_min_size(rect.min, vec2(pill_w, h));
            paint_switch(painter, pill_rect, t, *on, accent);
        }
    }
    resp
}

/// Pick the largest font size (≤ `base`, ≥ `min`) at which `text` fits in
/// `max_width`. Keeps button labels inside their button for any system font.
fn fitted_font(ui: &Ui, text: &str, max_width: f32, base: f32, min: f32) -> FontId {
    let mut size = base;
    while size > min {
        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            FontId::proportional(size),
            Color32::WHITE,
        );
        if galley.size().x <= max_width {
            break;
        }
        size -= 0.5;
    }
    FontId::proportional(size)
}

/// A filled, rounded button with hover/press feedback.
pub fn colored_button(
    ui: &mut Ui,
    label: &str,
    fill: Color32,
    text: Color32,
    height: f32,
) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if resp.is_pointer_button_down_on() {
            theme::darken(fill, 0.10)
        } else if resp.hovered() {
            theme::lighten(fill, 0.08)
        } else {
            fill
        };
        ui.painter().rect_filled(rect, height / 2.0, fill);
        let font = fitted_font(ui, label, rect.width() - 20.0, 14.0, 10.5);
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, label, font, text);
    }

    resp
}

/// A subtle outlined button (for secondary actions).
pub fn ghost_button(ui: &mut Ui, label: &str, color: Color32, height: f32) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let [r, g, b, _] = color.to_array();
        let fill = if resp.hovered() {
            Color32::from_rgba_unmultiplied(r, g, b, 26)
        } else {
            Color32::from_rgba_unmultiplied(r, g, b, 12)
        };
        ui.painter().rect_filled(rect, height / 2.0, fill);
        ui.painter().rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(1.0f32, theme::with_alpha(color, 130)),
        );
        let font = fitted_font(ui, label, rect.width() - 20.0, 14.0, 10.5);
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    }

    resp
}

/// A small label centered at a position (convenience wrapper).
#[allow(dead_code)]
pub fn text_centered(painter: &Painter, pos: Pos2, text: &str, size: f32, color: Color32) {
    painter.text(pos, Align2::CENTER_CENTER, text, FontId::proportional(size), color);
}

/// Draw a badge (a small circular icon) with a centered glyph.
pub fn draw_badge(painter: &Painter, center: Pos2, radius: f32, glyph: &str) {
    paint_radial_glow(painter, center, radius * 2.2, theme::with_alpha(TEAL, 50));
    let mut mesh = Mesh::default();
    let n = 40;
    let inner = Color32::from_rgb(0x10, 0x18, 0x24);
    let edge = Color32::from_rgb(0x1e, 0x2a, 0x3a);
    mesh.colored_vertex(center, inner);
    for i in 0..=n {
        let ang = (i as f32 / n as f32) * std::f32::consts::TAU;
        mesh.colored_vertex(center + vec2(ang.cos(), ang.sin()) * radius, edge);
    }
    for i in 0..n {
        mesh.add_triangle(0, (i + 1) as u32, (i + 2) as u32);
    }
    mesh.texture_id = TextureId::default();
    painter.add(Shape::mesh(mesh));
    painter.circle_stroke(center, radius, Stroke::new(1.5f32, theme::with_alpha(TEAL, 120)));

    painter.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(radius * 0.9),
        TEXT,
    );
}
