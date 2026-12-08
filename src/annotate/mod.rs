//! Annotation shapes, their undo history and how they are drawn into an image.
//!
//! Coordinates are image pixels. Every shape is rasterised through a coverage mask, which
//! gives smooth edges and lets semi-transparent shapes blend exactly once.

mod arrow;
mod blur;
mod ellipse;
mod highlight;
mod pen;
mod rect;
mod select;
mod step;
mod text;

use std::ops::{Add, Mul, Sub};

use image::RgbaImage;

pub use self::arrow::head as arrow_head;
pub use self::ellipse::outline as ellipse_outline;
pub use self::highlight::{band as highlight_band, ALPHA as HIGHLIGHT_ALPHA};
pub use self::select::shape_at;
pub use self::text::Font;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Point {
    type Output = Self;
    fn mul(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

/// Straight (not premultiplied) RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 4]);

impl Color {
    pub fn with_alpha(self, alpha: u8) -> Self {
        let [r, g, b, _] = self.0;
        Self([r, g, b, alpha])
    }
}

/// An axis-aligned rectangle with `min` at the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn from_corners(a: Point, b: Point) -> Self {
        Self {
            min: Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: Point::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    /// The smallest rectangle containing all `points`.
    fn around(points: &[Point]) -> Option<Self> {
        let first = *points.first()?;
        Some(
            points
                .iter()
                .fold(Self::from_corners(first, first), |area, p| Self {
                    min: Point::new(area.min.x.min(p.x), area.min.y.min(p.y)),
                    max: Point::new(area.max.x.max(p.x), area.max.y.max(p.y)),
                }),
        )
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    fn expand(self, by: f32) -> Self {
        let offset = Point::new(by, by);
        Self {
            min: self.min - offset,
            max: self.max + offset,
        }
    }

    /// Whole pixels covered by the rectangle, clipped to an image of `size`.
    fn pixels(&self, (width, height): (u32, u32)) -> Option<(u32, u32, u32, u32)> {
        let clip = |value: f32, limit: u32| value.clamp(0.0, limit as f32) as u32;
        let (x0, x1) = (
            clip(self.min.x.floor(), width),
            clip(self.max.x.ceil(), width),
        );
        let (y0, y1) = (
            clip(self.min.y.floor(), height),
            clip(self.max.y.ceil(), height),
        );
        (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Arrow {
        from: Point,
        to: Point,
        color: Color,
        width: f32,
    },
    Rect {
        bounds: Bounds,
        color: Color,
        width: f32,
    },
    Ellipse {
        bounds: Bounds,
        color: Color,
        width: f32,
    },
    Pen {
        points: Vec<Point>,
        color: Color,
        width: f32,
    },
    Highlight {
        bounds: Bounds,
        color: Color,
    },
    /// `origin` is the top left corner of the first line.
    Text {
        origin: Point,
        text: String,
        color: Color,
        size: f32,
    },
    Step {
        center: Point,
        number: u32,
        color: Color,
        radius: f32,
    },
    Blur {
        bounds: Bounds,
    },
    Pixelate {
        bounds: Bounds,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    /// Picks a drawn shape to move or delete it.
    Select,
    Arrow,
    Rect,
    Ellipse,
    Pen,
    Highlight,
    Text,
    Step,
    Blur,
    Pixelate,
}

impl Tool {
    pub const ALL: [Tool; 10] = [
        Tool::Select,
        Tool::Arrow,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Pen,
        Tool::Highlight,
        Tool::Text,
        Tool::Step,
        Tool::Blur,
        Tool::Pixelate,
    ];
}

/// One undoable change to the list of shapes.
#[derive(Debug, Clone)]
enum Edit {
    Add(Shape),
    Remove(usize, Shape),
    Replace {
        index: usize,
        before: Shape,
        after: Shape,
    },
}

/// The shapes drawn so far, with undo and redo.
#[derive(Debug, Default)]
pub struct Document {
    shapes: Vec<Shape>,
    done: Vec<Edit>,
    undone: Vec<Edit>,
}

impl Document {
    pub fn push(&mut self, shape: Shape) {
        self.record(Edit::Add(shape));
    }

    /// Removes the shape at `index`; returns false when there is none.
    pub fn remove(&mut self, index: usize) -> bool {
        match self.shapes.get(index).cloned() {
            Some(shape) => {
                self.record(Edit::Remove(index, shape));
                true
            }
            None => false,
        }
    }

    /// Puts `after` in place of the shape at `index` as one undoable step.
    pub fn replace(&mut self, index: usize, after: Shape) -> bool {
        match self.shapes.get(index).cloned() {
            Some(before) if before != after => {
                self.record(Edit::Replace {
                    index,
                    before,
                    after,
                });
                true
            }
            _ => false,
        }
    }

    fn record(&mut self, edit: Edit) {
        self.apply(&edit);
        self.done.push(edit);
        self.undone.clear();
    }

    // The history replays edits in stack order, so every index is valid when it is used; the
    // checks only keep a broken history from panicking.
    fn apply(&mut self, edit: &Edit) {
        match edit {
            Edit::Add(shape) => self.shapes.push(shape.clone()),
            Edit::Remove(index, _) => {
                if *index < self.shapes.len() {
                    self.shapes.remove(*index);
                }
            }
            Edit::Replace { index, after, .. } => {
                if let Some(slot) = self.shapes.get_mut(*index) {
                    *slot = after.clone();
                }
            }
        }
    }

    fn revert(&mut self, edit: &Edit) {
        match edit {
            Edit::Add(_) => {
                self.shapes.pop();
            }
            Edit::Remove(index, shape) => {
                let index = (*index).min(self.shapes.len());
                self.shapes.insert(index, shape.clone());
            }
            Edit::Replace { index, before, .. } => {
                if let Some(slot) = self.shapes.get_mut(*index) {
                    *slot = before.clone();
                }
            }
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.done.pop() else {
            return false;
        };
        self.revert(&edit);
        self.undone.push(edit);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.undone.pop() else {
            return false;
        };
        self.apply(&edit);
        self.done.push(edit);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// The number the next step marker shows; undone markers are reused.
    pub fn next_step_number(&self) -> u32 {
        let steps = self
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Step { .. }))
            .count();
        u32::try_from(steps).unwrap_or(u32::MAX - 1) + 1
    }
}

/// Draws `shapes` in order on a copy of `base`.
pub fn render(base: &RgbaImage, shapes: &[Shape], font: Option<&Font>) -> RgbaImage {
    let mut image = base.clone();
    for shape in shapes {
        draw(&mut image, shape, font);
    }
    image
}

fn draw(image: &mut RgbaImage, shape: &Shape, font: Option<&Font>) {
    match shape {
        Shape::Arrow {
            from,
            to,
            color,
            width,
        } => arrow::draw(image, *from, *to, *color, *width),
        Shape::Rect {
            bounds,
            color,
            width,
        } => rect::draw(image, *bounds, *color, *width),
        Shape::Ellipse {
            bounds,
            color,
            width,
        } => ellipse::draw(image, *bounds, *color, *width),
        Shape::Pen {
            points,
            color,
            width,
        } => pen::draw(image, points, *color, *width),
        Shape::Highlight { bounds, color } => highlight::draw(image, *bounds, *color),
        Shape::Text {
            origin,
            text,
            color,
            size,
        } => {
            if let Some(font) = font {
                text::draw(image, font, *origin, text, *color, *size);
            }
        }
        Shape::Step {
            center,
            number,
            color,
            radius,
        } => step::draw(image, font, *center, *number, *color, *radius),
        Shape::Blur { bounds } => blur::blur(image, *bounds),
        Shape::Pixelate { bounds } => blur::pixelate(image, *bounds),
    }
}

/// Per-pixel coverage of one shape over part of an image.
struct Mask {
    x0: u32,
    y0: u32,
    width: u32,
    height: u32,
    coverage: Vec<f32>,
}

impl Mask {
    /// A mask over the pixels of `area` that lie inside the image.
    fn new(image: &RgbaImage, area: Bounds) -> Option<Self> {
        let (x0, y0, width, height) = area.expand(1.0).pixels(image.dimensions())?;
        Some(Self {
            x0,
            y0,
            width,
            height,
            coverage: vec![0.0; width as usize * height as usize],
        })
    }

    fn add(&mut self, x: i64, y: i64, coverage: f32) {
        let (Ok(dx), Ok(dy)) = (
            u32::try_from(x - i64::from(self.x0)),
            u32::try_from(y - i64::from(self.y0)),
        ) else {
            return;
        };
        if dx < self.width && dy < self.height {
            let cell = &mut self.coverage[dy as usize * self.width as usize + dx as usize];
            *cell = cell.max(coverage.clamp(0.0, 1.0));
        }
    }

    /// Samples `coverage` at the centre of every pixel of `area`.
    fn stamp(&mut self, area: Bounds, coverage: impl Fn(Point) -> f32) {
        let left = (area.min.x.floor() as i64).max(i64::from(self.x0));
        let top = (area.min.y.floor() as i64).max(i64::from(self.y0));
        let right = (area.max.x.ceil() as i64).min(i64::from(self.x0 + self.width));
        let bottom = (area.max.y.ceil() as i64).min(i64::from(self.y0 + self.height));
        for y in top..bottom {
            for x in left..right {
                let value = coverage(Point::new(x as f32 + 0.5, y as f32 + 0.5));
                if value > 0.0 {
                    self.add(x, y, value);
                }
            }
        }
    }

    /// A line with round ends.
    fn segment(&mut self, a: Point, b: Point, width: f32) {
        let half = width / 2.0;
        let area = Bounds::from_corners(a, b).expand(half + 1.0);
        self.stamp(area, |p| half + 0.5 - distance_to_segment(p, a, b));
    }

    fn disc(&mut self, center: Point, radius: f32) {
        let area = Bounds::from_corners(center, center).expand(radius + 1.0);
        self.stamp(area, |p| radius + 0.5 - (p - center).length());
    }

    fn triangle(&mut self, corners: [Point; 3]) {
        let [a, b, c] = corners;
        let Some(area) = Bounds::around(&corners) else {
            return;
        };
        let orientation = cross(b - a, c - a).signum();
        let edge = |p: Point, from: Point, to: Point| {
            let along = to - from;
            let length = along.length().max(f32::EPSILON);
            cross(along, p - from) * orientation / length
        };
        self.stamp(area.expand(1.0), |p| {
            edge(p, a, b).min(edge(p, b, c)).min(edge(p, c, a)) + 0.5
        });
    }

    fn fill(&mut self, area: Bounds) {
        self.stamp(area, |p| {
            let inside_x = p.x >= area.min.x && p.x <= area.max.x;
            if inside_x && p.y >= area.min.y && p.y <= area.max.y {
                1.0
            } else {
                0.0
            }
        });
    }

    fn blend(&self, image: &mut RgbaImage, color: Color) {
        let [r, g, b, a] = color.0;
        let alpha = f32::from(a) / 255.0;
        for (index, coverage) in self.coverage.iter().enumerate() {
            if *coverage <= 0.0 {
                continue;
            }
            let x = self.x0 + (index % self.width as usize) as u32;
            let y = self.y0 + (index / self.width as usize) as u32;
            let weight = coverage * alpha;
            let pixel = image.get_pixel_mut(x, y);
            for (channel, source) in pixel.0.iter_mut().zip([r, g, b]) {
                let mixed = f32::from(*channel) * (1.0 - weight) + f32::from(source) * weight;
                *channel = mixed.round() as u8;
            }
        }
    }
}

fn cross(a: Point, b: Point) -> f32 {
    a.x * b.y - a.y * b.x
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let along = b - a;
    let length_squared = along.dot(along);
    let t = if length_squared > 0.0 {
        ((p - a).dot(along) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p - (a + along * t)).length()
}

/// Draws a line through `points` in one pass, so overlapping parts do not darken.
fn stroke(image: &mut RgbaImage, points: &[Point], color: Color, width: f32) {
    let Some(area) = Bounds::around(points) else {
        return;
    };
    let Some(mut mask) = Mask::new(image, area.expand(width / 2.0 + 1.0)) else {
        return;
    };
    if let [only] = points {
        mask.disc(*only, width / 2.0);
    }
    for pair in points.windows(2) {
        mask.segment(pair[0], pair[1], width);
    }
    mask.blend(image, color);
}

#[cfg(test)]
pub(crate) mod tests {
    use image::Rgba;

    use super::*;

    pub const RED: Color = Color([255, 0, 0, 255]);
    pub const WHITE: [u8; 4] = [255, 255, 255, 255];

    pub fn white(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba(WHITE))
    }

    pub fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
        image.get_pixel(x, y).0
    }

    #[test]
    fn undo_and_redo_restore_shapes_and_new_shapes_clear_redo() {
        let mut document = Document::default();
        let blur = |x: f32| Shape::Blur {
            bounds: Bounds::from_corners(Point::new(x, x), Point::new(9.0, 9.0)),
        };
        document.push(blur(1.0));
        document.push(blur(2.0));
        assert!(document.undo());
        assert_eq!(document.shapes(), [blur(1.0)]);
        assert!(document.can_redo());
        assert!(document.redo());
        assert_eq!(document.shapes().len(), 2);
        assert!(document.undo() && document.undo() && !document.undo());
        document.push(blur(3.0));
        assert!(!document.can_redo());
        assert_eq!(document.shapes(), [blur(3.0)]);
    }

    #[test]
    fn removing_and_replacing_are_undone_in_order() {
        let mut document = Document::default();
        let blur = |x: f32| Shape::Blur {
            bounds: Bounds::from_corners(Point::new(x, x), Point::new(9.0, 9.0)),
        };
        document.push(blur(1.0));
        document.push(blur(2.0));
        document.push(blur(3.0));
        assert!(document.replace(0, blur(5.0)));
        assert!(
            !document.replace(0, blur(5.0)),
            "an identical shape is no change"
        );
        assert!(document.remove(1));
        assert!(!document.remove(7));
        assert_eq!(document.shapes(), [blur(5.0), blur(3.0)]);
        assert!(document.undo());
        assert_eq!(document.shapes(), [blur(5.0), blur(2.0), blur(3.0)]);
        assert!(document.undo());
        assert_eq!(document.shapes(), [blur(1.0), blur(2.0), blur(3.0)]);
        assert!(document.redo() && document.redo());
        assert_eq!(document.shapes(), [blur(5.0), blur(3.0)]);
    }

    #[test]
    fn step_numbers_follow_the_remaining_markers() {
        let mut document = Document::default();
        let step = |number| Shape::Step {
            center: Point::new(5.0, 5.0),
            number,
            color: RED,
            radius: 4.0,
        };
        assert_eq!(document.next_step_number(), 1);
        document.push(step(1));
        document.push(step(2));
        assert_eq!(document.next_step_number(), 3);
        document.undo();
        assert_eq!(document.next_step_number(), 2);
    }

    #[test]
    fn segments_are_solid_inside_and_absent_far_away() {
        let mut image = white(20, 20);
        stroke(
            &mut image,
            &[Point::new(2.0, 10.25), Point::new(18.0, 10.25)],
            RED,
            4.0,
        );
        assert_eq!(pixel(&image, 10, 10), [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 10, 3), WHITE);
        // The edge pixel is partly covered, which gives a smooth border.
        let edge = pixel(&image, 10, 12)[1];
        assert!(edge > 0 && edge < 255, "{edge}");
    }

    #[test]
    fn shapes_outside_the_image_are_ignored() {
        let mut image = white(10, 10);
        let original = image.clone();
        stroke(
            &mut image,
            &[Point::new(-50.0, -50.0), Point::new(-40.0, -40.0)],
            RED,
            3.0,
        );
        assert_eq!(image, original);
    }

    #[test]
    fn render_keeps_the_base_unchanged() {
        let base = white(10, 10);
        let shapes = [Shape::Highlight {
            bounds: Bounds::from_corners(Point::new(0.0, 0.0), Point::new(10.0, 10.0)),
            color: RED,
        }];
        let rendered = render(&base, &shapes, None);
        assert_eq!(pixel(&base, 5, 5), WHITE);
        assert_ne!(pixel(&rendered, 5, 5), WHITE);
    }
}
