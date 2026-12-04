//! Color palette and font loading.

use egui::{Color32, FontData, FontDefinitions, FontFamily};

// Base palette — a deep, calm "aurora" dark theme.
pub const BG: Color32 = Color32::from_rgb(0x09, 0x0c, 0x13);
pub const PANEL: Color32 = Color32::from_rgb(0x11, 0x16, 0x20);
pub const CARD: Color32 = Color32::from_rgb(0x16, 0x1c, 0x28);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x1c, 0x24, 0x32);
pub const BORDER: Color32 = Color32::from_rgb(0x27, 0x31, 0x43);
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xee, 0xf5);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x98, 0xab);

// Accents.
pub const TEAL: Color32 = Color32::from_rgb(0x4e, 0xc9, 0xb0);
pub const VIOLET: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xf6);
pub const CYAN: Color32 = Color32::from_rgb(0x22, 0xd3, 0xee);

/// Slightly lighten a color (for hover states).
pub fn lighten(c: Color32, amount: f32) -> Color32 {
    let [r, g, b, a] = c.to_array();
    Color32::from_rgba_unmultiplied(
        (r as f32 + (255.0 - r as f32) * amount) as u8,
        (g as f32 + (255.0 - g as f32) * amount) as u8,
        (b as f32 + (255.0 - b as f32) * amount) as u8,
        a,
    )
}

/// Slightly darken a color (for pressed states).
pub fn darken(c: Color32, amount: f32) -> Color32 {
    let [r, g, b, a] = c.to_array();
    Color32::from_rgba_unmultiplied(
        (r as f32 * (1.0 - amount)) as u8,
        (g as f32 * (1.0 - amount)) as u8,
        (b as f32 * (1.0 - amount)) as u8,
        a,
    )
}

/// A color with alpha applied (keeps RGB, changes alpha).
pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// Install the bundled modern font (Onest, SIL OFL — Cyrillic + Latin) as the
/// main proportional font. egui's built-in fonts stay as a glyph fallback.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let bytes: &[u8] = include_bytes!("../assets/fonts/Onest.ttf");
    fonts
        .font_data
        .insert("onest".to_owned(), FontData::from_owned(bytes.to_vec()));
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "onest".to_owned());
    }
    ctx.set_fonts(fonts);
}
