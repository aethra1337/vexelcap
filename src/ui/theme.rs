//! The brand colours applied to egui: a near-black surface, off-white text and orange accents.

use std::sync::Arc;

use eframe::egui::{self, Color32, Stroke};

use crate::brand;

const fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const ORANGE: Color32 = color(brand::ORANGE);
const SURFACE: Color32 = color(brand::NEAR_BLACK);
const TEXT: Color32 = color(brand::OFF_WHITE);
/// Text fields and other sunken areas.
const SUNKEN: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
const RAISED: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
const HOVERED: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
const PRESSED: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
const BORDER: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x2E);
const OUTLINE: Color32 = Color32::from_rgb(0x48, 0x48, 0x48);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = SURFACE;
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.extreme_bg_color = SUNKEN;
    visuals.faint_bg_color = RAISED;
    visuals.code_bg_color = RAISED;
    visuals.hyperlink_color = ORANGE;
    visuals.selection.bg_fill = ORANGE;
    // Dark text on orange is far easier to read than white.
    visuals.selection.stroke = Stroke::new(1.0_f32, SURFACE);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, ORANGE);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = SURFACE;
    widgets.noninteractive.weak_bg_fill = SURFACE;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    for (state, fill) in [
        (&mut widgets.inactive, RAISED),
        (&mut widgets.hovered, HOVERED),
        (&mut widgets.active, PRESSED),
        (&mut widgets.open, RAISED),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke.color = TEXT;
    }
    // A faint outline keeps empty checkboxes and buttons visible on the dark surface.
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ORANGE.gamma_multiply(0.6));
    widgets.active.bg_stroke = Stroke::new(1.0_f32, ORANGE);
    ctx.set_visuals(visuals);
}

/// The mark for the title bar and the taskbar button.
pub fn window_icon() -> Arc<egui::IconData> {
    const SIDE: u32 = 64;
    Arc::new(egui::IconData {
        rgba: brand::mark(SIDE),
        width: SIDE,
        height: SIDE,
    })
}
