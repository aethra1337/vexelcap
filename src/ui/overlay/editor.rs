//! The annotation editor of a selected region: drafts, text and the shapes drawn.

use eframe::egui::{
    self, pos2, Align2, Color32, FontId, Key, PointerButton, Rect, Shape as Paint, Stroke,
};

use super::geometry::{arrow_step, grow, handle_at, nudge, region_rect, resize, Handle, Mapping};
use super::paint::label;
use super::{over_interface, Canvas, MIN_SHAPE};
use crate::annotate::{self, Bounds, Color, Document, Font, Point, Shape, Tool};
use crate::capture::Region;
use crate::i18n;
use crate::ui::toolbar::{self, Command, ToolState};

pub(super) enum Draft {
    Drag { start: Point, end: Point },
    Pen(Vec<Point>),
}

pub(super) struct TextDraft {
    pub(super) origin: Point,
    pub(super) text: String,
}

pub(super) struct EditContext<'a> {
    pub(super) ctx: &'a egui::Context,
    pub(super) mapping: &'a Mapping,
    pub(super) view: Rect,
    pub(super) size: [u32; 2],
    pub(super) font: Option<&'a Font>,
}

/// A shape being dragged with the select tool; it is committed on release.
pub(super) struct Moving {
    pub(super) index: usize,
    start: Point,
    pub(super) offset: Point,
}

/// Annotation state of the selected region.
pub(super) struct Editor {
    pub(super) region: Region,
    pub(super) document: Document,
    pub(super) draft: Option<Draft>,
    pub(super) text: Option<TextDraft>,
    pub(super) resizing: Option<Handle>,
    /// Where the toolbar was drawn in the last frame.
    pub(super) toolbar: Option<Rect>,
    /// The shape picked with the select tool.
    pub(super) selected: Option<usize>,
    pub(super) moving: Option<Moving>,
    /// The moved shape must be drawn again before the next frame.
    preview_dirty: bool,
}

impl Editor {
    pub(super) fn new(region: Region) -> Self {
        Self {
            region,
            document: Document::default(),
            draft: None,
            text: None,
            resizing: None,
            toolbar: None,
            selected: None,
            moving: None,
            preview_dirty: false,
        }
    }

    /// Drops the selection, for example after undo, when indexes may have changed.
    pub(super) fn deselect(&mut self) {
        self.selected = None;
        self.moving = None;
        self.preview_dirty = false;
    }

    /// Draws the picture with the dragged shape at its new place, at most once per frame.
    pub(super) fn refresh_preview(&mut self, canvas: &mut Canvas, font: Option<&Font>) {
        if !std::mem::take(&mut self.preview_dirty) {
            return;
        }
        let Some(moving) = &self.moving else {
            return;
        };
        let mut shapes = self.document.shapes().to_vec();
        if let Some(shape) = shapes.get_mut(moving.index) {
            *shape = shape.translated(moving.offset);
        }
        canvas.refresh(&shapes, font);
    }

    /// Replaces the shape at `index` with a moved copy as one undoable step.
    fn move_shape(
        &mut self,
        index: usize,
        offset: Point,
        canvas: &mut Canvas,
        font: Option<&Font>,
    ) {
        let moved = self
            .document
            .shapes()
            .get(index)
            .map(|s| s.translated(offset));
        if let Some(moved) = moved {
            self.document.replace(index, moved);
        }
        canvas.refresh(self.document.shapes(), font);
    }

    pub(super) fn push(&mut self, canvas: &mut Canvas, shape: Shape, font: Option<&Font>) {
        self.document.push(shape);
        canvas.refresh(self.document.shapes(), font);
    }

    pub(super) fn commit_text(
        &mut self,
        canvas: &mut Canvas,
        tools: &ToolState,
        font: Option<&Font>,
    ) {
        let Some(draft) = self.text.take() else {
            return;
        };
        if !draft.text.trim().is_empty() {
            let shape = Shape::Text {
                origin: draft.origin,
                text: draft.text,
                color: color_of(tools),
                size: text_size(tools),
            };
            self.push(canvas, shape, font);
        }
    }

    pub(super) fn inside(&self, point: Point) -> bool {
        let region = self.region;
        let x = point.x - region.x as f32;
        let y = point.y - region.y as f32;
        (0.0..region.width as f32).contains(&x) && (0.0..region.height as f32).contains(&y)
    }

    /// Handles one input event; returns a command triggered from the keyboard.
    pub(super) fn handle(
        &mut self,
        context: &EditContext<'_>,
        event: &egui::Event,
        canvas: &mut Canvas,
        tools: &mut ToolState,
    ) -> Option<Command> {
        let font = context.font;
        match event {
            egui::Event::PointerMoved(pos) => {
                let point = context.mapping.to_image(*pos);
                if let Some(handle) = self.resizing {
                    if let Some(region) = resize(self.region, handle, point, context.size) {
                        self.region = region;
                    }
                    return None;
                }
                if let Some(moving) = &mut self.moving {
                    moving.offset = point - moving.start;
                    self.preview_dirty = true;
                    return None;
                }
                match &mut self.draft {
                    Some(Draft::Drag { end, .. }) => *end = point,
                    Some(Draft::Pen(points)) => {
                        let far = points.last().is_none_or(|last| {
                            (last.x - point.x).abs() + (last.y - point.y).abs() >= 1.0
                        });
                        if far {
                            points.push(point);
                        }
                    }
                    None => {}
                }
            }
            egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => {
                if over_interface(context.ctx, *pos) {
                    return None;
                }
                self.commit_text(canvas, tools, font);
                let rect = region_rect(self.region, context.view, context.size);
                if let Some(handle) = handle_at(rect, *pos) {
                    self.resizing = Some(handle);
                    return None;
                }
                let point = context.mapping.to_image(*pos);
                if !self.inside(point) {
                    return None;
                }
                if tools.tool == Tool::Select {
                    self.selected = annotate::shape_at(self.document.shapes(), point, font);
                    self.moving = self.selected.map(|index| Moving {
                        index,
                        start: point,
                        offset: Point::default(),
                    });
                    return None;
                }
                self.selected = None;
                match tools.tool {
                    Tool::Text => {
                        self.text = Some(TextDraft {
                            origin: point,
                            text: String::new(),
                        });
                    }
                    Tool::Step => {
                        let shape = Shape::Step {
                            center: point,
                            number: self.document.next_step_number(),
                            color: color_of(tools),
                            radius: step_radius(tools),
                        };
                        self.push(canvas, shape, font);
                    }
                    Tool::Pen => self.draft = Some(Draft::Pen(vec![point])),
                    _ => {
                        self.draft = Some(Draft::Drag {
                            start: point,
                            end: point,
                        });
                    }
                }
            }
            egui::Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => {
                self.resizing = None;
                if let Some(moving) = self.moving.take() {
                    self.preview_dirty = false;
                    self.move_shape(moving.index, moving.offset, canvas, font);
                    return None;
                }
                let shape = self.draft.take().and_then(|draft| shape_of(draft, tools));
                if let Some(shape) = shape {
                    self.push(canvas, shape, font);
                }
            }
            egui::Event::Text(typed) => {
                if let Some(draft) = &mut self.text {
                    draft.text.extend(typed.chars().filter(|c| !c.is_control()));
                }
            }
            egui::Event::Copy => return Some(Command::Copy),
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => return self.handle_key(*key, *modifiers, context.size, canvas, tools, font),
            _ => {}
        }
        None
    }

    pub(super) fn handle_key(
        &mut self,
        key: Key,
        modifiers: egui::Modifiers,
        size: [u32; 2],
        canvas: &mut Canvas,
        tools: &mut ToolState,
        font: Option<&Font>,
    ) -> Option<Command> {
        if modifiers.command {
            return match key {
                Key::Z if modifiers.shift => Some(Command::Redo),
                Key::Z => Some(Command::Undo),
                Key::Y => Some(Command::Redo),
                Key::S => Some(Command::Save),
                Key::T => Some(Command::CopyText),
                Key::U => Some(Command::Upload),
                // Ctrl+arrows change the size of the selection by its right and bottom edges.
                _ => {
                    if let Some((dx, dy)) = arrow_step(key, modifiers.shift) {
                        if let Some(region) = grow(self.region, dx, dy, size) {
                            self.region = region;
                        }
                    }
                    None
                }
            };
        }
        if let Some(draft) = &mut self.text {
            match key {
                Key::Backspace => {
                    draft.text.pop();
                }
                Key::Enter if modifiers.shift => draft.text.push('\n'),
                Key::Enter => self.commit_text(canvas, tools, font),
                _ => {}
            }
            return None;
        }
        let picked = self.selected.filter(|_| tools.tool == Tool::Select);
        if matches!(key, Key::Delete | Key::Backspace) {
            if let Some(index) = picked {
                self.deselect();
                if self.document.remove(index) {
                    canvas.refresh(self.document.shapes(), font);
                }
            }
            return None;
        }
        if let Some((dx, dy)) = arrow_step(key, modifiers.shift) {
            match picked {
                // Arrows move the selected shape, otherwise the whole selection.
                Some(index) => {
                    let offset = Point::new(dx as f32, dy as f32);
                    self.move_shape(index, offset, canvas, font);
                }
                None => self.region = nudge(self.region, dx, dy, size),
            }
            return None;
        }
        if key == Key::Enter {
            return Some(Command::Copy);
        }
        if let Some(tool) = Tool::ALL
            .into_iter()
            .find(|tool| toolbar::tool_key(*tool) == key)
        {
            tools.tool = tool;
            if tool != Tool::Select {
                self.deselect();
            }
        }
        None
    }

    /// Outlines the shape picked with the select tool, where it is being dragged to.
    pub(super) fn paint_selection(
        &self,
        painter: &egui::Painter,
        mapping: &Mapping,
        tools: &ToolState,
        font: Option<&Font>,
    ) {
        if tools.tool != Tool::Select {
            return;
        }
        let Some(index) = self.selected else {
            return;
        };
        let Some(shape) = self.document.shapes().get(index) else {
            return;
        };
        let offset = self
            .moving
            .as_ref()
            .filter(|moving| moving.index == index)
            .map_or(Point::default(), |moving| moving.offset);
        let area = shape.translated(offset).area(font);
        let rect = Rect::from_two_pos(mapping.to_screen(area.min), mapping.to_screen(area.max))
            .expand(3.0);
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ];
        for stroke in [
            Stroke::new(3.0_f32, Color32::from_black_alpha(120)),
            Stroke::new(1.5_f32, super::ACCENT),
        ] {
            painter.extend(Paint::dashed_line(&corners, stroke, 6.0, 4.0));
        }
    }

    /// Shows the shape being drawn; it is rasterised into the picture when released.
    pub(super) fn paint_draft(
        &self,
        painter: &egui::Painter,
        mapping: &Mapping,
        tools: &ToolState,
    ) {
        let color = tools.color32();
        let stroke = Stroke::new(tools.stroke_width() * mapping.scale_x, color);
        let screen = |p: Point| mapping.to_screen(p);
        match &self.draft {
            Some(Draft::Pen(points)) => {
                painter.add(Paint::line(
                    points.iter().map(|p| screen(*p)).collect(),
                    stroke,
                ));
            }
            Some(Draft::Drag { start, end }) => {
                let rect = Rect::from_two_pos(screen(*start), screen(*end));
                match tools.tool {
                    Tool::Arrow => {
                        let (corners, base) =
                            annotate::arrow_head(*start, *end, tools.stroke_width());
                        painter.line_segment([screen(*start), screen(base)], stroke);
                        painter.add(Paint::convex_polygon(
                            corners.iter().map(|p| screen(*p)).collect(),
                            color,
                            Stroke::NONE,
                        ));
                    }
                    Tool::Rect => {
                        painter.rect_stroke(rect, 0.0, stroke);
                    }
                    Tool::Ellipse => {
                        let outline = annotate::ellipse_outline(Bounds::from_corners(*start, *end));
                        painter.add(Paint::line(
                            outline.iter().map(|p| screen(*p)).collect(),
                            stroke,
                        ));
                    }
                    Tool::Highlight => {
                        let [r, g, b, _] = color.to_array();
                        let tint =
                            Color32::from_rgba_unmultiplied(r, g, b, annotate::HIGHLIGHT_ALPHA);
                        let band = annotate::highlight_band(*start, *end, tools.stroke_width());
                        let band = Rect::from_two_pos(screen(band.min), screen(band.max));
                        painter.rect_filled(band, 0.0, tint);
                    }
                    _ => {
                        painter.rect_filled(rect, 0.0, Color32::from_white_alpha(40));
                        painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::WHITE));
                    }
                }
            }
            None => {}
        }
        if let Some(draft) = &self.text {
            let size = text_size(tools) * mapping.scale_y;
            let origin = screen(draft.origin);
            let drawn = painter.text(
                origin,
                Align2::LEFT_TOP,
                &draft.text,
                FontId::proportional(size),
                color,
            );
            let caret_x = if draft.text.is_empty() {
                origin.x
            } else {
                drawn.right() + 1.0
            };
            let bottom = drawn.bottom().max(origin.y + size);
            painter.line_segment(
                [pos2(caret_x, bottom - size), pos2(caret_x, bottom)],
                Stroke::new(1.5_f32, color),
            );
            let hint_at = pos2(origin.x, bottom + 6.0);
            label(
                painter,
                painter.clip_rect(),
                hint_at,
                i18n::text().text_hint,
            );
        }
    }
}

pub(super) fn color_of(tools: &ToolState) -> Color {
    Color(tools.color32().to_array())
}

pub(super) fn text_size(tools: &ToolState) -> f32 {
    14.0 + tools.stroke_width() * 3.0
}

pub(super) fn step_radius(tools: &ToolState) -> f32 {
    10.0 + tools.stroke_width() * 2.0
}

/// Turns a finished drag into a shape; tiny drags are ignored.
pub(super) fn shape_of(draft: Draft, tools: &ToolState) -> Option<Shape> {
    let color = color_of(tools);
    let width = tools.stroke_width();
    match draft {
        Draft::Pen(points) => Some(Shape::Pen {
            points,
            color,
            width,
        }),
        Draft::Drag { start, end } => {
            let bounds = Bounds::from_corners(start, end);
            let long_enough = (end.x - start.x).hypot(end.y - start.y) >= MIN_SHAPE;
            let wide_enough = bounds.width() >= MIN_SHAPE && bounds.height() >= MIN_SHAPE;
            match tools.tool {
                Tool::Arrow => long_enough.then_some(Shape::Arrow {
                    from: start,
                    to: end,
                    color,
                    width,
                }),
                Tool::Rect => wide_enough.then_some(Shape::Rect {
                    bounds,
                    color,
                    width,
                }),
                Tool::Ellipse => wide_enough.then_some(Shape::Ellipse {
                    bounds,
                    color,
                    width,
                }),
                Tool::Highlight => long_enough.then(|| Shape::Highlight {
                    bounds: annotate::highlight_band(start, end, width),
                    color,
                }),
                Tool::Blur => wide_enough.then_some(Shape::Blur { bounds }),
                Tool::Pixelate => wide_enough.then_some(Shape::Pixelate { bounds }),
                Tool::Select | Tool::Pen | Tool::Text | Tool::Step => None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_drags_make_no_shape_and_tools_pick_the_shape() {
        let mut tools = ToolState::from(crate::config::EditorConfig::default());
        let drag = |a: f32, b: f32| Draft::Drag {
            start: Point::new(a, a),
            end: Point::new(b, b),
        };
        assert!(shape_of(drag(5.0, 6.0), &tools).is_none());
        assert!(matches!(
            shape_of(drag(5.0, 30.0), &tools),
            Some(Shape::Arrow { .. })
        ));
        tools.tool = Tool::Pixelate;
        assert!(matches!(
            shape_of(drag(5.0, 30.0), &tools),
            Some(Shape::Pixelate { .. })
        ));
        tools.tool = Tool::Text;
        assert!(shape_of(drag(5.0, 30.0), &tools).is_none());
    }
}
