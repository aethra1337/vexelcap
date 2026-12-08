//! Toolbar icons drawn with lines and shapes, so no icon font or image files are needed.

use std::f32::consts::PI;

use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

use crate::annotate::Tool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Tool(Tool),
    Undo,
    Redo,
    CopyText,
    Upload,
    Save,
    Copy,
    Close,
}

/// Draws `icon` inside `rect` in `color`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + rect.width() * x,
            rect.top() + rect.height() * y,
        )
    };
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
        painter.add(Shape::line(points, stroke));
    };
    match icon {
        Icon::Tool(Tool::Select) => {
            line(&[
                (0.25, 0.05),
                (0.25, 0.8),
                (0.43, 0.63),
                (0.56, 0.93),
                (0.68, 0.88),
                (0.55, 0.58),
                (0.8, 0.58),
                (0.25, 0.05),
            ]);
        }
        Icon::Tool(Tool::Arrow) => {
            line(&[(0.1, 0.9), (0.85, 0.15)]);
            line(&[(0.4, 0.15), (0.85, 0.15), (0.85, 0.6)]);
        }
        Icon::Tool(Tool::Rect) => {
            painter.rect_stroke(rect.shrink2(vec2(1.0, 3.0)), 2.0, stroke);
        }
        Icon::Tool(Tool::Ellipse) => {
            let points = (0..=32)
                .map(|i| {
                    let angle = i as f32 / 32.0 * 2.0 * PI;
                    at(0.5 + 0.47 * angle.cos(), 0.5 + 0.36 * angle.sin())
                })
                .collect();
            painter.add(Shape::line(points, stroke));
        }
        Icon::Tool(Tool::Pen) => {
            let points = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    at(
                        0.05 + 0.9 * t,
                        0.55 - 0.3 * (t * 2.0 * PI).sin() * (1.0 - t * 0.4),
                    )
                })
                .collect();
            painter.add(Shape::line(points, stroke));
        }
        Icon::Tool(Tool::Highlight) => {
            let bar = Rect::from_min_max(at(0.0, 0.3), at(1.0, 0.7));
            painter.rect_filled(bar, 2.0, color.gamma_multiply(0.45));
            line(&[(0.15, 0.5), (0.85, 0.5)]);
        }
        Icon::Tool(Tool::Text) => text(painter, rect, "T", rect.height() * 1.05, color),
        Icon::Tool(Tool::Step) => {
            let radius = rect.width().min(rect.height()) * 0.5;
            painter.circle_filled(rect.center(), radius, color);
            text(painter, rect, "1", radius * 1.4, Color32::from_gray(30));
        }
        Icon::Tool(Tool::Blur) => {
            for (radius, alpha) in [(0.5, 0.25), (0.34, 0.5), (0.18, 1.0)] {
                painter.circle_filled(
                    rect.center(),
                    rect.width() * radius,
                    color.gamma_multiply(alpha),
                );
            }
        }
        Icon::Tool(Tool::Pixelate) => {
            let cell = rect.width() / 3.0;
            for row in 0..3 {
                for column in 0..3 {
                    let min = rect.min + vec2(column as f32 * cell, row as f32 * cell);
                    let square = Rect::from_min_size(min, vec2(cell, cell)).shrink(0.6);
                    let alpha = if (row + column) % 2 == 0 { 1.0 } else { 0.35 };
                    painter.rect_filled(square, 0.0, color.gamma_multiply(alpha));
                }
            }
        }
        Icon::Undo | Icon::Redo => {
            let mirror = |x: f32| if icon == Icon::Redo { 1.0 - x } else { x };
            let arc: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let angle = PI + i as f32 / 16.0 * PI;
                    at(mirror(0.5 - 0.38 * angle.cos()), 0.62 + 0.34 * angle.sin())
                })
                .collect();
            painter.add(Shape::line(arc, stroke));
            line(&[
                (mirror(0.12), 0.3),
                (mirror(0.12), 0.62),
                (mirror(0.42), 0.62),
            ]);
        }
        Icon::CopyText => {
            for (x, y, dx, dy) in [
                (0.0, 0.0, 1.0, 1.0),
                (1.0, 0.0, -1.0, 1.0),
                (0.0, 1.0, 1.0, -1.0),
                (1.0, 1.0, -1.0, -1.0),
            ] {
                line(&[(x, y + 0.28 * dy), (x, y), (x + 0.28 * dx, y)]);
            }
            text(painter, rect, "T", rect.height() * 0.7, color);
        }
        Icon::Upload | Icon::Save => {
            let (from, to) = if icon == Icon::Upload {
                (0.62, 0.05)
            } else {
                (0.05, 0.62)
            };
            line(&[(0.5, from), (0.5, to)]);
            line(&[
                (0.25, to + (from - to) * 0.45),
                (0.5, to),
                (0.75, to + (from - to) * 0.45),
            ]);
            line(&[(0.08, 0.75), (0.08, 0.95), (0.92, 0.95), (0.92, 0.75)]);
        }
        Icon::Copy => {
            let back = Rect::from_min_max(at(0.3, 0.0), at(1.0, 0.7));
            let front = Rect::from_min_max(at(0.0, 0.3), at(0.7, 1.0));
            painter.rect_stroke(back, 2.0, stroke);
            painter.rect_filled(front, 2.0, Color32::from_black_alpha(0));
            painter.rect_stroke(front, 2.0, stroke);
        }
        Icon::Close => {
            line(&[(0.15, 0.15), (0.85, 0.85)]);
            line(&[(0.85, 0.15), (0.15, 0.85)]);
        }
    }
}

fn text(painter: &Painter, rect: Rect, label: &str, size: f32, color: Color32) {
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        color,
    );
}
