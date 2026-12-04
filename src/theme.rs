//! Color palette and font loading.

use egui::{Color32, FontData, FontDefinitions, FontFamily};
use std::path::PathBuf;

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

/// Load a nicer proportional font from the system if one is available.
/// Falls back gracefully to egui's bundled fonts.
pub fn install_fonts(ctx: &egui::Context) {
    if let Some(bytes) = find_system_font() {
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("app".to_owned(), FontData::from_owned(bytes));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "app".to_owned());
        }
        ctx.set_fonts(fonts);
    }
}

fn find_system_font() -> Option<Vec<u8>> {
    // Preferred sans-serif fonts, in order of desirability.
    const PREFERRED: &[&str] = &[
        "Inter",
        "Inter-Regular",
        "Roboto-Regular",
        "Roboto",
        "NotoSans-Regular",
        "NotoSans",
        "SF-Pro-Text-Regular",
        "Ubuntu-R",
        "Ubuntu-Regular",
        "OpenSans-Regular",
        "LiberationSans-Regular",
        "DejaVuSans",
        "SegoeUI",
        "Arial",
        "Helvetica",
    ];

    let mut roots: Vec<PathBuf> = vec![];
    if let Some(h) = dirs::home_dir() {
        roots.push(h.join(".local/share/fonts"));
        roots.push(h.join(".fonts"));
        roots.push(h.join("Library/Fonts"));
    }
    roots.push(PathBuf::from("/usr/share/fonts"));
    roots.push(PathBuf::from("/usr/local/share/fonts"));
    roots.push(PathBuf::from("/System/Library/Fonts"));
    roots.push(PathBuf::from(r"C:\Windows\Fonts"));

    // Collect everything first, so a preferred font anywhere wins over an
    // arbitrary (possibly display/all-caps) font in the user's font folder.
    let mut all: Vec<(PathBuf, String)> = Vec::new();
    for root in roots {
        all.extend(walk_fonts(&root, 0));
    }

    for pref in PREFERRED {
        if let Some((path, _)) = all
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(pref))
        {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
    }
    // No known-good sans found → keep egui's bundled default font.
    None
}

fn walk_fonts(dir: &PathBuf, depth: usize) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    if depth > 4 {
        return out;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_fonts(&path, depth + 1));
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf") {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                out.push((path, stem));
            }
        }
    }
    out
}
