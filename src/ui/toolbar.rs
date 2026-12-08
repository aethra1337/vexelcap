//! A single row of icon buttons shown next to the selected region.

use eframe::egui::{self, vec2, Color32, Id, Order, Pos2, Rect, Response, Sense, Stroke, Vec2};

use super::icons::{self, Icon};
use crate::annotate::Tool;
use crate::config::EditorConfig;
use crate::i18n;

pub const COLORS: [Color32; 7] = [
    Color32::from_rgb(239, 68, 68),
    super::theme::ORANGE,
    Color32::from_rgb(250, 204, 21),
    Color32::from_rgb(34, 197, 94),
    Color32::from_rgb(59, 130, 246),
    Color32::from_rgb(17, 17, 17),
    Color32::from_rgb(255, 255, 255),
];
/// Thin, medium and thick strokes; the button cycles through them.
pub const WIDTHS: [u8; 3] = [2, 4, 8];
const BUTTON: f32 = 30.0;
const ICON_INSET: f32 = 7.5;
const GAP: f32 = 8.0;
/// Used before the toolbar has been laid out once.
const ESTIMATED_SIZE: Vec2 = vec2(600.0, 42.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolState {
    pub tool: Tool,
    pub color: usize,
    pub width: u8,
}

impl From<EditorConfig> for ToolState {
    fn from(editor: EditorConfig) -> Self {
        Self {
            tool: editor.tool,
            color: editor.color.min(COLORS.len() - 1),
            width: editor.width.clamp(1, 20),
        }
    }
}

impl From<ToolState> for EditorConfig {
    fn from(state: ToolState) -> Self {
        Self {
            tool: state.tool,
            color: state.color,
            width: state.width,
        }
    }
}

impl ToolState {
    pub fn color32(&self) -> Color32 {
        COLORS.get(self.color).copied().unwrap_or(COLORS[0])
    }

    pub fn stroke_width(&self) -> f32 {
        f32::from(self.width)
    }

    fn next_width(&self) -> u8 {
        WIDTHS
            .into_iter()
            .find(|width| *width > self.width)
            .unwrap_or(WIDTHS[0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Undo,
    Redo,
    Copy,
    Save,
    CopyText,
    Upload,
    Close,
}

pub fn tool_label(tool: Tool) -> &'static str {
    let text = i18n::text();
    match tool {
        Tool::Select => text.tool_select,
        Tool::Arrow => text.tool_arrow,
        Tool::Rect => text.tool_rect,
        Tool::Ellipse => text.tool_ellipse,
        Tool::Pen => text.tool_pen,
        Tool::Highlight => text.tool_highlight,
        Tool::Text => text.tool_text,
        Tool::Step => text.tool_step,
        Tool::Blur => text.tool_blur,
        Tool::Pixelate => text.tool_pixelate,
    }
}

/// The key that selects a tool while editing.
pub fn tool_key(tool: Tool) -> egui::Key {
    match tool {
        Tool::Select => egui::Key::V,
        Tool::Arrow => egui::Key::A,
        Tool::Rect => egui::Key::R,
        Tool::Ellipse => egui::Key::E,
        Tool::Pen => egui::Key::P,
        Tool::Highlight => egui::Key::H,
        Tool::Text => egui::Key::T,
        Tool::Step => egui::Key::N,
        Tool::Blur => egui::Key::B,
        Tool::Pixelate => egui::Key::X,
    }
}

/// Places the toolbar below the selection, else above it, else inside its bottom edge.
pub fn position(selection: Rect, screen: Rect, size: Vec2) -> Pos2 {
    let below = selection.bottom() + GAP;
    let above = selection.top() - GAP - size.y;
    let y = if below + size.y <= screen.bottom() {
        below
    } else if above >= screen.top() {
        above
    } else {
        (selection.bottom() - GAP - size.y).max(screen.top())
    };
    let x = (selection.right() - size.x)
        .min(screen.right() - size.x)
        .max(screen.left());
    Pos2::new(x, y)
}

pub struct Toolbar {
    pub rect: Rect,
    pub command: Option<Command>,
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    selected: bool,
    enabled: bool,
    tip: &str,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), sense);
    let visuals = ui.visuals();
    let background = if selected {
        visuals.selection.bg_fill
    } else if enabled && response.hovered() {
        visuals.widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let foreground = if !enabled {
        visuals.weak_text_color()
    } else if selected {
        visuals.selection.stroke.color
    } else {
        visuals.text_color()
    };
    ui.painter().rect_filled(rect, 6.0, background);
    icons::paint(ui.painter(), rect.shrink(ICON_INSET), icon, foreground);
    response.on_hover_text(tip)
}

fn divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, BUTTON), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() + 7.0),
            egui::pos2(x, rect.bottom() - 7.0),
        ],
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
    );
}

pub fn show(
    ctx: &egui::Context,
    selection: Rect,
    screen: Rect,
    previous: Option<Rect>,
    state: &mut ToolState,
    can_undo: bool,
    can_redo: bool,
) -> Toolbar {
    let size = previous.map_or(ESTIMATED_SIZE, |rect| rect.size());
    let mut command = None;
    let text = i18n::text();
    let response = egui::Area::new(Id::new("vexelcap-toolbar"))
        .order(Order::Foreground)
        .fixed_pos(position(selection, screen, size))
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::same(5.0))
                .rounding(10.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                    ui.horizontal(|ui| {
                        for tool in Tool::ALL {
                            let tip = format!("{} ({:?})", tool_label(tool), tool_key(tool));
                            if icon_button(ui, Icon::Tool(tool), state.tool == tool, true, &tip)
                                .clicked()
                            {
                                state.tool = tool;
                            }
                        }
                        divider(ui);
                        color_button(ui, state);
                        width_button(ui, state);
                        divider(ui);
                        let buttons = [
                            (Icon::Undo, text.undo, "Ctrl+Z", can_undo, Command::Undo),
                            (Icon::Redo, text.redo, "Ctrl+Y", can_redo, Command::Redo),
                        ];
                        for (icon, label, keys, enabled, action) in buttons {
                            if icon_button(ui, icon, false, enabled, &format!("{label} ({keys})"))
                                .clicked()
                            {
                                command = Some(action);
                            }
                        }
                        divider(ui);
                        let buttons = [
                            (Icon::CopyText, text.copy_text, "Ctrl+T", Command::CopyText),
                            (Icon::Upload, text.upload, "Ctrl+U", Command::Upload),
                            (Icon::Save, text.save, "Ctrl+S", Command::Save),
                            (Icon::Copy, text.copy, "Ctrl+C", Command::Copy),
                            (Icon::Close, text.close, "Esc", Command::Close),
                        ];
                        for (icon, label, keys, action) in buttons {
                            if icon_button(ui, icon, false, true, &format!("{label} ({keys})"))
                                .clicked()
                            {
                                command = Some(action);
                            }
                        }
                    });
                });
        });
    Toolbar {
        rect: response.response.rect,
        command,
    }
}

fn color_button(ui: &mut egui::Ui, state: &mut ToolState) {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let swatch = rect.shrink(8.0);
    ui.painter()
        .circle_filled(swatch.center(), swatch.width() / 2.0, state.color32());
    ui.painter().circle_stroke(
        swatch.center(),
        swatch.width() / 2.0,
        Stroke::new(1.0_f32, Color32::from_gray(120)),
    );
    let popup = Id::new("vexelcap-colors");
    let response = response.on_hover_text(i18n::text().color);
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(popup));
    }
    egui::popup_below_widget(
        ui,
        popup,
        &response,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.horizontal(|ui| {
                for (index, color) in COLORS.iter().enumerate() {
                    let (cell, pick) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                    ui.painter().circle_filled(cell.center(), 8.0, *color);
                    if index == state.color {
                        ui.painter().circle_stroke(
                            cell.center(),
                            10.0,
                            Stroke::new(1.5_f32, ui.visuals().strong_text_color()),
                        );
                    }
                    if pick.clicked() {
                        state.color = index;
                    }
                }
            });
        },
    );
}

fn width_button(ui: &mut egui::Ui, state: &mut ToolState) {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let radius = 1.5 + f32::from(state.width.min(8)) * 0.6;
    ui.painter()
        .circle_filled(rect.center(), radius, ui.visuals().text_color());
    if response.on_hover_text(i18n::text().thickness).clicked() {
        state.width = state.next_width();
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    const SCREEN: Rect = Rect {
        min: pos2(0.0, 0.0),
        max: pos2(1000.0, 800.0),
    };
    const SIZE: Vec2 = vec2(300.0, 60.0);

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    #[test]
    fn prefers_below_then_above_then_inside_aligned_right() {
        assert_eq!(
            position(rect(100.0, 100.0, 500.0, 300.0), SCREEN, SIZE),
            pos2(200.0, 308.0)
        );
        assert_eq!(
            position(rect(100.0, 500.0, 500.0, 790.0), SCREEN, SIZE),
            pos2(200.0, 432.0)
        );
        assert_eq!(
            position(rect(0.0, 0.0, 1000.0, 800.0), SCREEN, SIZE),
            pos2(700.0, 732.0)
        );
    }

    #[test]
    fn stays_inside_the_screen_horizontally() {
        assert_eq!(
            position(rect(10.0, 100.0, 90.0, 200.0), SCREEN, SIZE).x,
            0.0
        );
    }

    #[test]
    fn width_button_cycles_through_the_sizes() {
        let mut state = ToolState::from(EditorConfig::default());
        assert_eq!(state.width, 4);
        state.width = state.next_width();
        assert_eq!(state.width, 8);
        state.width = state.next_width();
        assert_eq!(state.width, 2);
    }
}
