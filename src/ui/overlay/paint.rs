//! Drawing helpers for the shade around the selection and the small text labels.

use eframe::egui::{self, pos2, Align2, Color32, FontId, Pos2, Rect};
use image::RgbaImage;

use super::{LABEL_BACKGROUND, LABEL_FONT_SIZE, SHADE};
use crate::capture::Region;

/// Darkens everything outside `rect` with four rectangles.
pub(super) fn shade_around(painter: &egui::Painter, view: Rect, rect: Rect) {
    for shade in [
        Rect::from_min_max(view.min, pos2(view.max.x, rect.min.y)),
        Rect::from_min_max(pos2(view.min.x, rect.max.y), view.max),
        Rect::from_min_max(pos2(view.min.x, rect.min.y), pos2(rect.min.x, rect.max.y)),
        Rect::from_min_max(pos2(rect.max.x, rect.min.y), pos2(view.max.x, rect.max.y)),
    ] {
        painter.rect_filled(shade, 0.0, SHADE);
    }
}

pub(super) fn size_label(painter: &egui::Painter, view: Rect, rect: Rect, region: Region) {
    let above = rect.min - egui::vec2(0.0, LABEL_FONT_SIZE + 12.0);
    let position = if above.y >= view.min.y {
        above
    } else {
        rect.min + egui::vec2(6.0, 6.0)
    };
    let text = format!("{} × {}", region.width, region.height);
    label(painter, view, position, &text);
}

/// Draws text on a dark box, moved as needed to stay inside `view`.
pub(super) fn label(painter: &egui::Painter, view: Rect, position: Pos2, text: &str) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(LABEL_FONT_SIZE),
        Color32::WHITE,
    );
    let padding = egui::vec2(6.0, 3.0);
    let size = galley.size() + padding * 2.0;
    let max = (view.max - size).max(view.min);
    let corner = position.clamp(view.min, max);
    let background = Align2::LEFT_TOP.anchor_size(corner, size);
    painter.rect_filled(background, 4.0, LABEL_BACKGROUND);
    painter.galley(corner + padding, galley, Color32::WHITE);
}

/// Source pixels shown on each side of the centre pixel in the magnifier.
const LOUPE_REACH: i64 = 7;
/// Screen points per source pixel in the magnifier.
const LOUPE_ZOOM: f32 = 8.0;
/// Distance between the pointer and the magnifier.
const LOUPE_GAP: f32 = 24.0;

/// What the magnifier shows: the picture around one desktop pixel.
pub(super) struct Loupe<'a> {
    pub(super) texture: egui::TextureId,
    pub(super) image: &'a RgbaImage,
    /// The pixel under the pointer, in the captured picture.
    pub(super) pixel: (i64, i64),
    /// Where the captured picture starts on the virtual desktop.
    pub(super) origin: (i32, i32),
    pub(super) hint: Option<&'a str>,
}

/// Draws an enlarged view of the pixels around the pointer, with the screen position and
/// colour of the pixel under it, next to the pointer and inside `view`.
pub(super) fn magnifier(painter: &egui::Painter, view: Rect, cursor: Pos2, loupe: &Loupe<'_>) {
    let span = (2 * LOUPE_REACH + 1) as f32;
    let side = span * LOUPE_ZOOM;
    // Room for the magnifier and the two text lines below it.
    let below = LABEL_FONT_SIZE * 2.0 + 24.0;
    let mut min = cursor + egui::vec2(LOUPE_GAP, LOUPE_GAP);
    if min.x + side > view.max.x {
        min.x = cursor.x - LOUPE_GAP - side;
    }
    if min.y + side + below > view.max.y {
        min.y = cursor.y - LOUPE_GAP - side - below;
    }
    let rect = Rect::from_min_size(min, egui::vec2(side, side));
    let (width, height) = loupe.image.dimensions();
    let (px, py) = loupe.pixel;
    let uv = |x: i64, y: i64| pos2(x as f32 / width as f32, y as f32 / height as f32);
    let source = Rect::from_min_max(
        uv(px - LOUPE_REACH, py - LOUPE_REACH),
        uv(px + LOUPE_REACH + 1, py + LOUPE_REACH + 1),
    );
    painter.rect_filled(rect.expand(3.0), 5.0, LABEL_BACKGROUND);
    painter
        .with_clip_rect(rect)
        .image(loupe.texture, rect, source, Color32::WHITE);
    // A faint cross through the middle row and column, and a frame around the centre pixel.
    let middle = rect.min + egui::vec2(LOUPE_REACH as f32, LOUPE_REACH as f32) * LOUPE_ZOOM;
    let cell = Rect::from_min_size(middle, egui::vec2(LOUPE_ZOOM, LOUPE_ZOOM));
    let faint = Color32::from_white_alpha(50);
    painter.rect_filled(
        Rect::from_x_y_ranges(rect.x_range(), cell.y_range()),
        0.0,
        faint,
    );
    painter.rect_filled(
        Rect::from_x_y_ranges(cell.x_range(), rect.y_range()),
        0.0,
        faint,
    );
    painter.rect_stroke(
        cell.expand(1.0),
        0.0,
        egui::Stroke::new(1.0_f32, Color32::BLACK),
    );
    painter.rect_stroke(cell, 0.0, egui::Stroke::new(1.0_f32, Color32::WHITE));
    painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, super::ACCENT));

    let inside = u32::try_from(px)
        .ok()
        .filter(|x| *x < width)
        .zip(u32::try_from(py).ok().filter(|y| *y < height));
    let colour = inside.map_or_else(String::new, |(x, y)| {
        let [r, g, b, _] = loupe.image.get_pixel(x, y).0;
        format!("   #{r:02X}{g:02X}{b:02X}")
    });
    let screen_x = px + i64::from(loupe.origin.0);
    let screen_y = py + i64::from(loupe.origin.1);
    let info = format!("{screen_x}, {screen_y}{colour}");
    let line = LABEL_FONT_SIZE + 10.0;
    label(painter, view, pos2(rect.min.x, rect.max.y + 6.0), &info);
    if let Some(hint) = loupe.hint {
        label(
            painter,
            view,
            pos2(rect.min.x, rect.max.y + 6.0 + line),
            hint,
        );
    }
}
