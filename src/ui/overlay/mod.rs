//! Region selection and annotation on top of a frozen picture of the desktop.
//!
//! Shapes are stored in pixels of the whole captured desktop, so the selection can be resized
//! at any time without moving what was drawn.

mod editor;
mod geometry;
mod paint;

use eframe::egui::{
    self, pos2, Align2, Color32, CursorIcon, Key, Order, PointerButton, Pos2, Rect, Stroke,
};
use image::RgbaImage;

use self::editor::{EditContext, Editor};
pub use self::geometry::windows_in_frame;
use self::geometry::{
    arrow_step, handle_at, region_rect, selected_region, window_at, Handle, Mapping,
};
use self::paint::{magnifier, shade_around, size_label, Loupe};
use super::load_texture;
use super::toolbar::{self, Command, ToolState};
use super::window;
use crate::annotate::{self, Font, Shape, Tool};
use crate::capture::{self, Frame, Region, ScreenArea};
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
    Editing(Box<Editor>),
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

    /// Where the selected region is on the virtual desktop, once a region is selected.
    pub fn selected_area(&self) -> Option<ScreenArea> {
        let Stage::Editing(editor) = &self.stage else {
            return None;
        };
        let start =
            |offset: u32, origin: i32| i32::try_from(i64::from(offset) + i64::from(origin)).ok();
        Some(ScreenArea {
            x: start(editor.region.x, self.origin.0)?,
            y: start(editor.region.y, self.origin.1)?,
            width: editor.region.width,
            height: editor.region.height,
        })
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
            Stage::Editing(editor)
                if editor.text.is_some() || editor.draft.is_some() || editor.selected.is_some() =>
            {
                editor.text = None;
                editor.draft = None;
                editor.deselect();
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
                if let Stage::Editing(editor) = &mut self.stage {
                    editor.refresh_preview(&mut self.canvas, self.font.as_ref());
                }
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
                    None if self.tools.tool == Tool::Select => {
                        let point = Mapping::new(view, self.size()).to_image(cursor);
                        let shapes = editor.document.shapes();
                        if editor.moving.is_some() {
                            CursorIcon::Grabbing
                        } else if annotate::shape_at(shapes, point, self.font.as_ref()).is_some() {
                            CursorIcon::Move
                        } else {
                            CursorIcon::Default
                        }
                    }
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
                editor.deselect();
                if editor.document.undo() {
                    self.canvas.refresh(editor.document.shapes(), font);
                }
                return Selection::Pending;
            }
            Command::Redo => {
                editor.deselect();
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
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = event
                    {
                        if let Some((dx, dy)) = arrow_step(key, modifiers.shift) {
                            window::move_cursor(dx, dy);
                        }
                        continue;
                    }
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
                        self.stage = Stage::Editing(Box::new(Editor::new(region)));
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
                if let Some(cursor) = self.cursor {
                    let hint = anchor.is_none().then(|| i18n::text().select_hint);
                    self.paint_loupe(painter, view, &mapping, cursor, hint);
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
                let clipped = painter.with_clip_rect(rect);
                editor.paint_draft(&clipped, &mapping, &self.tools);
                editor.paint_selection(&clipped, &mapping, &self.tools, self.font.as_ref());
                if editor.resizing.is_some() {
                    size_label(painter, view, rect, editor.region);
                    if let Some(cursor) = self.cursor {
                        self.paint_loupe(painter, view, &mapping, cursor, None);
                    }
                }
            }
        }
    }
}

impl Overlay {
    fn paint_loupe(
        &self,
        painter: &egui::Painter,
        view: Rect,
        mapping: &Mapping,
        cursor: Pos2,
        hint: Option<&str>,
    ) {
        let point = mapping.to_image(cursor);
        let loupe = Loupe {
            texture: self.canvas.texture.id(),
            image: &self.canvas.current,
            pixel: (point.x.floor() as i64, point.y.floor() as i64),
            origin: self.origin,
            hint,
        };
        magnifier(painter, view, cursor, &loupe);
    }
}

/// Whether `pos` is over the toolbar, the colour list or the upload warning.
fn over_interface(ctx: &egui::Context, pos: Pos2) -> bool {
    ctx.layer_id_at(pos)
        .is_some_and(|layer| layer.order != Order::Background)
}
