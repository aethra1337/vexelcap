//! Region selection and annotation on top of a frozen picture of the desktop.
//!
//! Shapes are stored in pixels of the whole captured desktop, so the selection can be resized
//! at any time without moving what was drawn.

use eframe::egui::{
    self, pos2, Align2, Color32, CursorIcon, FontId, Key, Order, PointerButton, Pos2, Rect,
    Shape as Paint, Stroke,
};
use image::RgbaImage;

use super::load_texture;
use super::toolbar::{self, Command, ToolState};
use crate::annotate::{self, Bounds, Color, Document, Font, Point, Shape, Tool};
use crate::capture::{self, Frame, Region};
use crate::error::AppError;
use crate::i18n;

/// Smallest selection, in pixels per side; anything smaller counts as a stray click.
const MIN_SELECTION: u32 = 2;
/// Smallest drag, in image pixels, that creates a shape.
const MIN_SHAPE: f32 = 3.0;
/// A press and release closer than this, in points, is a click.
const CLICK_TOLERANCE: f32 = 4.0;
/// Distance in points within which a resize handle can be grabbed.
const HANDLE_REACH: f32 = 9.0;
const HANDLE_SIZE: f32 = 7.0;
const SHADE: Color32 = Color32::from_black_alpha(110);
const ACCENT: Color32 = super::theme::ORANGE;
const LABEL_BACKGROUND: Color32 = Color32::from_black_alpha(200);
const LABEL_FONT_SIZE: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    Copy,
    Save,
    CopyText,
    Upload,
}

pub enum Selection {
    Pending,
    Cancelled,
    Done(Finish, RgbaImage),
}

/// The desktop picture with the drawn shapes, and its texture.
struct Canvas {
    base: RgbaImage,
    current: RgbaImage,
    texture: egui::TextureHandle,
}

impl Canvas {
    fn refresh(&mut self, shapes: &[Shape], font: Option<&Font>) {
        self.current = annotate::render(&self.base, shapes, font);
        let size = [
            self.current.width() as usize,
            self.current.height() as usize,
        ];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, self.current.as_raw());
        self.texture.set(pixels, egui::TextureOptions::NEAREST);
    }
}

enum Stage {
    Selecting { anchor: Option<Pos2> },
    Editing(Editor),
}

pub struct Overlay {
    origin: (i32, i32),
    canvas: Canvas,
    font: Option<Font>,
    cursor: Option<Pos2>,
    tools: ToolState,
    /// Other windows in desktop pixels, front to back, for one-click selection.
    windows: Vec<Region>,
    stage: Stage,
    /// The user already accepted that uploads are public.
    upload_confirmed: bool,
    /// The upload warning is open.
    confirming: bool,
}

impl Overlay {
    pub fn new(
        ctx: &egui::Context,
        frame: Frame,
        windows: Vec<Region>,
        font: Option<Font>,
        tools: ToolState,
        upload_confirmed: bool,
    ) -> Result<Self, AppError> {
        let max_side = ctx.input(|i| i.max_texture_side);
        let longest = frame.image.width().max(frame.image.height());
        // egui panics on textures larger than the graphics driver supports.
        if longest as usize > max_side {
            return Err(AppError::Ui(i18n::fill(
                i18n::pick(
                    "ekran görüntüsü ({0} px) ekran kartının sınırını ({1} px) aşıyor",
                    "the screenshot ({0} px) exceeds the graphics card limit ({1} px)",
                ),
                &[&longest, &max_side],
            )));
        }
        let texture = load_texture(ctx, "overlay", &frame.image, egui::TextureOptions::NEAREST);
        Ok(Self {
            origin: (frame.origin_x, frame.origin_y),
            canvas: Canvas {
                current: frame.image.clone(),
                base: frame.image,
                texture,
            },
            font,
            cursor: None,
            tools,
            windows,
            stage: Stage::Selecting { anchor: None },
            upload_confirmed,
            confirming: false,
        })
    }

    /// Position and size of the captured desktop, in physical pixels.
    pub fn bounds(&self) -> (i32, i32, u32, u32) {
        let (width, height) = self.canvas.base.dimensions();
        (self.origin.0, self.origin.1, width, height)
    }

    pub fn tools(&self) -> ToolState {
        self.tools
    }

    pub fn upload_confirmed(&self) -> bool {
        self.upload_confirmed
    }

    fn size(&self) -> [u32; 2] {
        [self.canvas.base.width(), self.canvas.base.height()]
    }

    /// Esc: closes the warning or drops what is being typed or drawn first; returns true to
    /// close the overlay.
    pub fn escape(&mut self) -> bool {
        if self.confirming {
            self.confirming = false;
            return false;
        }
        match &mut self.stage {
            Stage::Editing(editor) if editor.text.is_some() || editor.draft.is_some() => {
                editor.text = None;
                editor.draft = None;
                false
            }
            _ => true,
        }
    }

    /// Draws the overlay and reports what the user did.
    pub fn show(&mut self, ctx: &egui::Context) -> Selection {
        let view = ctx.screen_rect();
        let size = self.size();
        let mut command = None;
        if let Stage::Editing(editor) = &mut self.stage {
            let selection = region_rect(editor.region, view, size);
            let shown = toolbar::show(
                ctx,
                selection,
                view,
                editor.toolbar,
                &mut self.tools,
                editor.document.can_undo(),
                editor.document.can_redo(),
            );
            editor.toolbar = Some(shown.rect);
            command = shown.command;
        }
        if self.confirming {
            command = self.show_upload_warning(ctx).or(command);
        }

        let mut outcome = Selection::Pending;
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                outcome = match command {
                    Some(command) => self.run(command),
                    // The warning takes all input while it is open.
                    None if self.confirming => Selection::Pending,
                    None => self.handle_input(ctx, view),
                };
                self.paint(ui.painter(), view);
            });
        self.set_cursor(ctx, view);
        outcome
    }

    fn set_cursor(&self, ctx: &egui::Context, view: Rect) {
        let Some(cursor) = self.cursor else {
            return;
        };
        if over_interface(ctx, cursor) {
            return;
        }
        let icon = match &self.stage {
            Stage::Editing(editor) => {
                let rect = region_rect(editor.region, view, self.size());
                let handle = editor.resizing.or_else(|| handle_at(rect, cursor));
                match handle {
                    Some(handle) => handle.cursor(),
                    None if self.tools.tool == Tool::Text => CursorIcon::Text,
                    None => CursorIcon::Crosshair,
                }
            }
            Stage::Selecting { .. } => CursorIcon::Crosshair,
        };
        ctx.set_cursor_icon(icon);
    }

    fn run(&mut self, command: Command) -> Selection {
        let Stage::Editing(editor) = &mut self.stage else {
            return Selection::Pending;
        };
        let font = self.font.as_ref();
        let finish = match command {
            Command::Undo => {
                editor.text = None;
                if editor.document.undo() {
                    self.canvas.refresh(editor.document.shapes(), font);
                }
                return Selection::Pending;
            }
            Command::Redo => {
                if editor.document.redo() {
                    self.canvas.refresh(editor.document.shapes(), font);
                }
                return Selection::Pending;
            }
            Command::Close => return Selection::Cancelled,
            Command::Upload if !self.upload_confirmed => {
                self.confirming = true;
                return Selection::Pending;
            }
            Command::Copy => Finish::Copy,
            Command::Save => Finish::Save,
            Command::CopyText => Finish::CopyText,
            Command::Upload => Finish::Upload,
        };
        editor.commit_text(&mut self.canvas, &self.tools, font);
        match capture::crop(&self.canvas.current, editor.region) {
            Some(image) => Selection::Done(finish, image),
            None => Selection::Cancelled,
        }
    }

    /// Asks once whether a public upload is fine; returns `Upload` when accepted.
    fn show_upload_warning(&mut self, ctx: &egui::Context) -> Option<Command> {
        let text = i18n::text();
        let mut command = None;
        egui::Window::new(text.upload_title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(text.upload_warning);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(text.upload).clicked() {
                        self.upload_confirmed = true;
                        self.confirming = false;
                        command = Some(Command::Upload);
                    }
                    if ui.button(text.cancel).clicked() {
                        self.confirming = false;
                    }
                });
            });
        command
    }

    fn handle_input(&mut self, ctx: &egui::Context, view: Rect) -> Selection {
        let size = self.size();
        for event in ctx.input(|i| i.events.clone()) {
            if let egui::Event::PointerMoved(pos) = event {
                self.cursor = Some(pos);
            }
            // Cancels on release, so that the release cannot reach the window below.
            let cancel = matches!(
                event,
                egui::Event::PointerButton {
                    button: PointerButton::Secondary,
                    pressed: false,
                    ..
                } | egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            );
            if cancel {
                return Selection::Cancelled;
            }
            let command = match &mut self.stage {
                Stage::Selecting { anchor } => {
                    let egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        ..
                    } = event
                    else {
                        continue;
                    };
                    self.cursor = Some(pos);
                    if pressed {
                        *anchor = Some(pos);
                        continue;
                    }
                    let Some(start) = anchor.take() else {
                        continue;
                    };
                    let region = if (pos - start).length() >= CLICK_TOLERANCE {
                        selected_region(start, pos, view, size)
                    } else {
                        let mapping = Mapping::new(view, size);
                        window_at(&self.windows, mapping.to_image(pos))
                    };
                    if let Some(region) = region {
                        self.stage = Stage::Editing(Editor::new(region));
                    }
                    None
                }
                Stage::Editing(editor) => {
                    let mapping = Mapping::new(view, size);
                    let context = EditContext {
                        ctx,
                        mapping: &mapping,
                        view,
                        size,
                        font: self.font.as_ref(),
                    };
                    editor.handle(&context, &event, &mut self.canvas, &mut self.tools)
                }
            };
            if let Some(command) = command {
                let outcome = self.run(command);
                if !matches!(outcome, Selection::Pending) {
                    return outcome;
                }
            }
        }
        Selection::Pending
    }

    fn paint(&self, painter: &egui::Painter, view: Rect) {
        let full_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(self.canvas.texture.id(), view, full_uv, Color32::WHITE);
        let size = self.size();
        let mapping = Mapping::new(view, size);
        match &self.stage {
            Stage::Selecting { anchor } => {
                let dragged = anchor
                    .zip(self.cursor)
                    .filter(|(start, end)| (*end - *start).length() >= CLICK_TOLERANCE)
                    .and_then(|(start, end)| selected_region(start, end, view, size));
                let hovered = || {
                    let cursor = self.cursor?;
                    window_at(&self.windows, mapping.to_image(cursor))
                };
                match dragged.or_else(hovered) {
                    Some(region) => {
                        let rect = region_rect(region, view, size);
                        shade_around(painter, view, rect);
                        painter.rect_stroke(rect.expand(1.0), 0.0, Stroke::new(1.5_f32, ACCENT));
                        size_label(painter, view, rect, region);
                    }
                    None => {
                        painter.rect_filled(view, 0.0, SHADE);
                    }
                }
                if anchor.is_none() {
                    if let Some(cursor) = self.cursor {
                        let position = cursor + egui::vec2(16.0, 16.0);
                        label(painter, view, position, i18n::text().select_hint);
                    }
                }
            }
            Stage::Editing(editor) => {
                let rect = region_rect(editor.region, view, size);
                shade_around(painter, view, rect);
                painter.rect_stroke(rect.expand(1.0), 0.0, Stroke::new(1.5_f32, ACCENT));
                for handle in Handle::ALL {
                    let square = Rect::from_center_size(
                        handle.point(rect),
                        egui::vec2(HANDLE_SIZE, HANDLE_SIZE),
                    );
                    painter.rect_filled(square, 1.0, Color32::WHITE);
                    painter.rect_stroke(square, 1.0, Stroke::new(1.0_f32, ACCENT));
                }
                if editor.resizing.is_some() {
                    size_label(painter, view, rect, editor.region);
                }
                editor.paint_draft(&painter.with_clip_rect(rect), &mapping, &self.tools);
            }
        }
    }
}

/// Whether `pos` is over the toolbar, the colour list or the upload warning.
fn over_interface(ctx: &egui::Context, pos: Pos2) -> bool {
    ctx.layer_id_at(pos)
        .is_some_and(|layer| layer.order != Order::Background)
}

/// Converts between screen points and pixels of the captured desktop.
struct Mapping {
    origin: Pos2,
    scale_x: f32,
    scale_y: f32,
}

impl Mapping {
    fn new(view: Rect, size: [u32; 2]) -> Self {
        Self {
            origin: view.min,
            scale_x: view.width() / size[0] as f32,
            scale_y: view.height() / size[1] as f32,
        }
    }

    fn to_image(&self, pos: Pos2) -> Point {
        Point::new(
            (pos.x - self.origin.x) / self.scale_x,
            (pos.y - self.origin.y) / self.scale_y,
        )
    }

    fn to_screen(&self, point: Point) -> Pos2 {
        pos2(
            self.origin.x + point.x * self.scale_x,
            self.origin.y + point.y * self.scale_y,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Which edges the handle moves: left, top, right, bottom.
    fn edges(self) -> [bool; 4] {
        match self {
            Handle::TopLeft => [true, true, false, false],
            Handle::Top => [false, true, false, false],
            Handle::TopRight => [false, true, true, false],
            Handle::Right => [false, false, true, false],
            Handle::BottomRight => [false, false, true, true],
            Handle::Bottom => [false, false, false, true],
            Handle::BottomLeft => [true, false, false, true],
            Handle::Left => [true, false, false, false],
        }
    }

    fn point(self, rect: Rect) -> Pos2 {
        let [left, top, right, bottom] = self.edges();
        let x = if left {
            rect.left()
        } else if right {
            rect.right()
        } else {
            rect.center().x
        };
        let y = if top {
            rect.top()
        } else if bottom {
            rect.bottom()
        } else {
            rect.center().y
        };
        pos2(x, y)
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Handle::TopLeft | Handle::BottomRight => CursorIcon::ResizeNwSe,
            Handle::TopRight | Handle::BottomLeft => CursorIcon::ResizeNeSw,
            Handle::Top | Handle::Bottom => CursorIcon::ResizeVertical,
            Handle::Left | Handle::Right => CursorIcon::ResizeHorizontal,
        }
    }
}

fn handle_at(rect: Rect, pos: Pos2) -> Option<Handle> {
    Handle::ALL
        .into_iter()
        .find(|handle| (handle.point(rect) - pos).length() <= HANDLE_REACH)
}

/// Moves the edges of `region` that `handle` controls to `point`, within the desktop.
fn resize(region: Region, handle: Handle, point: Point, size: [u32; 2]) -> Option<Region> {
    let [move_left, move_top, move_right, move_bottom] = handle.edges();
    let clamp = |value: f32, limit: u32| value.round().clamp(0.0, limit as f32) as u32;
    let x = clamp(point.x, size[0]);
    let y = clamp(point.y, size[1]);
    let mut left = if move_left { x } else { region.x };
    let mut right = if move_right {
        x
    } else {
        region.x + region.width
    };
    let mut top = if move_top { y } else { region.y };
    let mut bottom = if move_bottom {
        y
    } else {
        region.y + region.height
    };
    // Dragging past the opposite edge flips the selection.
    if left > right {
        std::mem::swap(&mut left, &mut right);
    }
    if top > bottom {
        std::mem::swap(&mut top, &mut bottom);
    }
    let resized = Region {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    };
    (resized.width >= MIN_SELECTION && resized.height >= MIN_SELECTION).then_some(resized)
}

/// The front-most window under `point`.
fn window_at(windows: &[Region], point: Point) -> Option<Region> {
    windows.iter().copied().find(|window| {
        let inside_x = point.x >= window.x as f32 && point.x < (window.x + window.width) as f32;
        inside_x && point.y >= window.y as f32 && point.y < (window.y + window.height) as f32
    })
}

/// Converts screen rectangles (left, top, right, bottom) into desktop pixels, clipped to it.
pub fn windows_in_frame(
    rects: &[(i32, i32, i32, i32)],
    origin: (i32, i32),
    size: (u32, u32),
) -> Vec<Region> {
    let (width, height) = (i64::from(size.0), i64::from(size.1));
    rects
        .iter()
        .filter_map(|&(left, top, right, bottom)| {
            let clip = |value: i32, offset: i32, limit: i64| {
                (i64::from(value) - i64::from(offset)).clamp(0, limit)
            };
            let (x0, x1) = (clip(left, origin.0, width), clip(right, origin.0, width));
            let (y0, y1) = (clip(top, origin.1, height), clip(bottom, origin.1, height));
            let region = Region {
                x: u32::try_from(x0).ok()?,
                y: u32::try_from(y0).ok()?,
                width: u32::try_from(x1 - x0).ok()?,
                height: u32::try_from(y1 - y0).ok()?,
            };
            (region.width >= MIN_SELECTION && region.height >= MIN_SELECTION).then_some(region)
        })
        .collect()
}

enum Draft {
    Drag { start: Point, end: Point },
    Pen(Vec<Point>),
}

struct TextDraft {
    origin: Point,
    text: String,
}

struct EditContext<'a> {
    ctx: &'a egui::Context,
    mapping: &'a Mapping,
    view: Rect,
    size: [u32; 2],
    font: Option<&'a Font>,
}

/// Annotation state of the selected region.
struct Editor {
    region: Region,
    document: Document,
    draft: Option<Draft>,
    text: Option<TextDraft>,
    resizing: Option<Handle>,
    /// Where the toolbar was drawn in the last frame.
    toolbar: Option<Rect>,
}

impl Editor {
    fn new(region: Region) -> Self {
        Self {
            region,
            document: Document::default(),
            draft: None,
            text: None,
            resizing: None,
            toolbar: None,
        }
    }

    fn push(&mut self, canvas: &mut Canvas, shape: Shape, font: Option<&Font>) {
        self.document.push(shape);
        canvas.refresh(self.document.shapes(), font);
    }

    fn commit_text(&mut self, canvas: &mut Canvas, tools: &ToolState, font: Option<&Font>) {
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

    fn inside(&self, point: Point) -> bool {
        let region = self.region;
        let x = point.x - region.x as f32;
        let y = point.y - region.y as f32;
        (0.0..region.width as f32).contains(&x) && (0.0..region.height as f32).contains(&y)
    }

    /// Handles one input event; returns a command triggered from the keyboard.
    fn handle(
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
            } => return self.handle_key(*key, *modifiers, canvas, tools, font),
            _ => {}
        }
        None
    }

    fn handle_key(
        &mut self,
        key: Key,
        modifiers: egui::Modifiers,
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
                _ => None,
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
        if key == Key::Enter {
            return Some(Command::Copy);
        }
        if let Some(tool) = Tool::ALL
            .into_iter()
            .find(|tool| toolbar::tool_key(*tool) == key)
        {
            tools.tool = tool;
        }
        None
    }

    /// Shows the shape being drawn; it is rasterised into the picture when released.
    fn paint_draft(&self, painter: &egui::Painter, mapping: &Mapping, tools: &ToolState) {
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

fn color_of(tools: &ToolState) -> Color {
    Color(tools.color32().to_array())
}

fn text_size(tools: &ToolState) -> f32 {
    14.0 + tools.stroke_width() * 3.0
}

fn step_radius(tools: &ToolState) -> f32 {
    10.0 + tools.stroke_width() * 2.0
}

/// Turns a finished drag into a shape; tiny drags are ignored.
fn shape_of(draft: Draft, tools: &ToolState) -> Option<Shape> {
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
                Tool::Pen | Tool::Text | Tool::Step => None,
            }
        }
    }
}

/// Darkens everything outside `rect` with four rectangles.
fn shade_around(painter: &egui::Painter, view: Rect, rect: Rect) {
    for shade in [
        Rect::from_min_max(view.min, pos2(view.max.x, rect.min.y)),
        Rect::from_min_max(pos2(view.min.x, rect.max.y), view.max),
        Rect::from_min_max(pos2(view.min.x, rect.min.y), pos2(rect.min.x, rect.max.y)),
        Rect::from_min_max(pos2(rect.max.x, rect.min.y), pos2(view.max.x, rect.max.y)),
    ] {
        painter.rect_filled(shade, 0.0, SHADE);
    }
}

fn size_label(painter: &egui::Painter, view: Rect, rect: Rect, region: Region) {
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
fn label(painter: &egui::Painter, view: Rect, position: Pos2, text: &str) {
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

/// Converts a drag between two points of `view` into image pixels.
///
/// `view` is in egui points and `size` in pixels, so any display scaling cancels out.
fn selected_region(start: Pos2, end: Pos2, view: Rect, size: [u32; 2]) -> Option<Region> {
    if view.width() <= 0.0 || view.height() <= 0.0 {
        return None;
    }
    let pixel = |point: f32, origin: f32, length: f32, pixels: u32| {
        let scaled = (point - origin) / length * pixels as f32;
        // The clamp keeps the value within u32 range before converting.
        scaled.round().clamp(0.0, pixels as f32) as u32
    };
    let x = |p: Pos2| pixel(p.x, view.min.x, view.width(), size[0]);
    let y = |p: Pos2| pixel(p.y, view.min.y, view.height(), size[1]);
    let (left, right) = (x(start).min(x(end)), x(start).max(x(end)));
    let (top, bottom) = (y(start).min(y(end)), y(start).max(y(end)));
    let region = Region {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    };
    (region.width >= MIN_SELECTION && region.height >= MIN_SELECTION).then_some(region)
}

/// The inverse of `selected_region`, used to draw the selection on whole pixels.
fn region_rect(region: Region, view: Rect, size: [u32; 2]) -> Rect {
    let point = |x: u32, y: u32| {
        pos2(
            view.min.x + x as f32 / size[0] as f32 * view.width(),
            view.min.y + y as f32 / size[1] as f32 * view.height(),
        )
    };
    Rect::from_min_max(
        point(region.x, region.y),
        point(region.x + region.width, region.y + region.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1920, 1080];

    fn view(width: f32, height: f32) -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(width, height))
    }

    fn region(x: u32, y: u32, width: u32, height: u32) -> Region {
        Region {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn maps_points_to_pixels_at_any_scale() {
        let unscaled = selected_region(
            pos2(10.0, 20.0),
            pos2(110.0, 70.0),
            view(1920.0, 1080.0),
            SIZE,
        );
        assert_eq!(unscaled, Some(region(10, 20, 100, 50)));
        // 150 % display scaling: the view is smaller in points than in pixels.
        let scaled = selected_region(
            pos2(10.0, 20.0),
            pos2(110.0, 70.0),
            view(1280.0, 720.0),
            SIZE,
        );
        assert_eq!(scaled, Some(region(15, 30, 150, 75)));
    }

    #[test]
    fn dragging_backwards_gives_the_same_region() {
        let full = view(1920.0, 1080.0);
        let forward = selected_region(pos2(5.0, 6.0), pos2(50.0, 60.0), full, SIZE);
        let backward = selected_region(pos2(50.0, 60.0), pos2(5.0, 6.0), full, SIZE);
        assert_eq!(forward, Some(region(5, 6, 45, 54)));
        assert_eq!(forward, backward);
    }

    #[test]
    fn clamps_to_the_image_and_ignores_clicks() {
        let full = view(1920.0, 1080.0);
        let outside = selected_region(pos2(-50.0, -50.0), pos2(5000.0, 5000.0), full, SIZE);
        assert_eq!(outside, Some(region(0, 0, 1920, 1080)));
        assert_eq!(
            selected_region(pos2(9.0, 9.0), pos2(9.0, 9.0), full, SIZE),
            None
        );
    }

    #[test]
    fn drawing_rectangle_matches_the_region() {
        let scaled = view(1280.0, 720.0);
        let rect = region_rect(region(15, 30, 150, 75), scaled, SIZE);
        assert_eq!(
            selected_region(rect.min, rect.max, scaled, SIZE),
            Some(region(15, 30, 150, 75))
        );
    }

    #[test]
    fn mapping_round_trips_between_screen_and_desktop_pixels() {
        let mapping = Mapping::new(view(1280.0, 720.0), SIZE);
        let point = mapping.to_image(pos2(210.0, 110.0));
        assert!((point.x - 315.0).abs() < 0.01 && (point.y - 165.0).abs() < 0.01);
        assert_eq!(mapping.to_screen(point), pos2(210.0, 110.0));
    }

    #[test]
    fn handles_move_only_their_edges_and_can_flip() {
        let start = region(100, 100, 200, 100);
        assert_eq!(
            resize(start, Handle::BottomRight, Point::new(350.0, 260.0), SIZE),
            Some(region(100, 100, 250, 160))
        );
        assert_eq!(
            resize(start, Handle::Top, Point::new(999.0, 150.0), SIZE),
            Some(region(100, 150, 200, 50))
        );
        // Past the opposite edge the selection flips instead of breaking.
        assert_eq!(
            resize(start, Handle::Left, Point::new(400.0, 0.0), SIZE),
            Some(region(300, 100, 100, 100))
        );
        assert_eq!(
            resize(start, Handle::Right, Point::new(100.0, 0.0), SIZE),
            None
        );
        assert_eq!(
            resize(start, Handle::BottomRight, Point::new(9000.0, 9000.0), SIZE),
            Some(region(100, 100, 1820, 980))
        );
    }

    #[test]
    fn handles_are_found_near_corners_and_edges_only() {
        let rect = Rect::from_min_max(pos2(100.0, 100.0), pos2(300.0, 200.0));
        assert_eq!(handle_at(rect, pos2(103.0, 98.0)), Some(Handle::TopLeft));
        assert_eq!(handle_at(rect, pos2(200.0, 205.0)), Some(Handle::Bottom));
        assert_eq!(handle_at(rect, pos2(200.0, 150.0)), None);
    }

    #[test]
    fn windows_are_clipped_and_picked_front_to_back() {
        let windows = windows_in_frame(
            &[
                (-10, -10, 500, 400),
                (1900, 0, 2500, 300),
                (100, 100, 101, 101),
            ],
            (0, 0),
            (1920, 1080),
        );
        assert_eq!(windows, [region(0, 0, 500, 400), region(1900, 0, 20, 300)]);
        let stacked = [region(50, 50, 100, 100), region(0, 0, 500, 500)];
        assert_eq!(
            window_at(&stacked, Point::new(60.0, 60.0)),
            Some(stacked[0])
        );
        assert_eq!(
            window_at(&stacked, Point::new(300.0, 60.0)),
            Some(stacked[1])
        );
        assert_eq!(window_at(&stacked, Point::new(600.0, 60.0)), None);
        // A second monitor on the left moves the desktop origin.
        let left = windows_in_frame(&[(-1920, 0, -920, 500)], (-1920, 0), (3840, 1080));
        assert_eq!(left, [region(0, 0, 1000, 500)]);
    }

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
