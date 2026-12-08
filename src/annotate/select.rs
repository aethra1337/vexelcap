//! Picking drawn shapes with the pointer and moving them.

use super::{distance_to_segment, text, Bounds, Font, Point, Shape};

/// Extra reach around thin strokes, in image pixels, so they are easy to grab.
const REACH: f32 = 6.0;

impl Shape {
    /// The area the shape covers, used to outline the selected shape.
    pub fn area(&self, font: Option<&Font>) -> Bounds {
        match self {
            Shape::Arrow {
                from, to, width, ..
            } => Bounds::from_corners(*from, *to).expand(*width * 2.0),
            Shape::Rect { bounds, width, .. } | Shape::Ellipse { bounds, width, .. } => {
                bounds.expand(*width / 2.0)
            }
            Shape::Pen { points, width, .. } => Bounds::around(points)
                .unwrap_or(Bounds::from_corners(Point::default(), Point::default()))
                .expand(*width / 2.0),
            Shape::Highlight { bounds, .. }
            | Shape::Blur { bounds }
            | Shape::Pixelate { bounds } => *bounds,
            Shape::Text {
                origin, text, size, ..
            } => {
                let (width, height) = font.map_or((*size * 0.6 * text.len() as f32, *size), |f| {
                    text::measure(f, text, *size)
                });
                Bounds::from_corners(*origin, *origin + Point::new(width, height))
            }
            Shape::Step { center, radius, .. } => {
                Bounds::from_corners(*center, *center).expand(*radius)
            }
        }
    }

    /// Whether `point` grabs the shape. With `strict`, boxes and ellipses are only grabbed
    /// near their outline, so that shapes drawn inside them stay reachable.
    pub fn hit(&self, point: Point, font: Option<&Font>, strict: bool) -> bool {
        let inside = |area: Bounds| {
            (area.min.x..=area.max.x).contains(&point.x)
                && (area.min.y..=area.max.y).contains(&point.y)
        };
        match self {
            Shape::Arrow {
                from, to, width, ..
            } => distance_to_segment(point, *from, *to) <= *width * 1.5 + REACH,
            Shape::Pen { points, width, .. } => {
                let reach = *width / 2.0 + REACH;
                match points.as_slice() {
                    [single] => (point - *single).length() <= reach,
                    _ => points
                        .windows(2)
                        .any(|pair| distance_to_segment(point, pair[0], pair[1]) <= reach),
                }
            }
            Shape::Rect { bounds, width, .. } | Shape::Ellipse { bounds, width, .. } => {
                let outer = bounds.expand(*width / 2.0 + REACH);
                if !strict {
                    return inside(outer);
                }
                let inner = bounds.expand(-(*width / 2.0 + REACH));
                let hollow = inner.width() > 0.0 && inner.height() > 0.0 && inside(inner);
                inside(outer) && !hollow
            }
            Shape::Step { center, radius, .. } => (point - *center).length() <= *radius + REACH,
            Shape::Highlight { .. }
            | Shape::Blur { .. }
            | Shape::Pixelate { .. }
            | Shape::Text { .. } => inside(self.area(font).expand(REACH / 2.0)),
        }
    }

    /// The same shape moved by `offset`.
    pub fn translated(&self, offset: Point) -> Shape {
        let shift = |bounds: Bounds| Bounds {
            min: bounds.min + offset,
            max: bounds.max + offset,
        };
        let mut moved = self.clone();
        match &mut moved {
            Shape::Arrow { from, to, .. } => {
                *from = *from + offset;
                *to = *to + offset;
            }
            Shape::Rect { bounds, .. }
            | Shape::Ellipse { bounds, .. }
            | Shape::Highlight { bounds, .. }
            | Shape::Blur { bounds }
            | Shape::Pixelate { bounds } => *bounds = shift(*bounds),
            Shape::Pen { points, .. } => {
                for point in points.iter_mut() {
                    *point = *point + offset;
                }
            }
            Shape::Text { origin, .. } => *origin = *origin + offset,
            Shape::Step { center, .. } => *center = *center + offset,
        }
        moved
    }
}

/// The index of the shape `point` grabs: the topmost one near its outline, otherwise the
/// topmost one whose area contains the point.
pub fn shape_at(shapes: &[Shape], point: Point, font: Option<&Font>) -> Option<usize> {
    let topmost = |strict: bool| {
        shapes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, shape)| shape.hit(point, font, strict))
            .map(|(index, _)| index)
    };
    topmost(true).or_else(|| topmost(false))
}

#[cfg(test)]
mod tests {
    use super::super::Color;
    use super::*;

    const RED: Color = Color([255, 0, 0, 255]);

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Shape {
        Shape::Rect {
            bounds: Bounds::from_corners(Point::new(x0, y0), Point::new(x1, y1)),
            color: RED,
            width: 4.0,
        }
    }

    #[test]
    fn arrows_and_pens_are_grabbed_near_their_line_only() {
        let arrow = Shape::Arrow {
            from: Point::new(10.0, 10.0),
            to: Point::new(110.0, 10.0),
            color: RED,
            width: 4.0,
        };
        assert!(arrow.hit(Point::new(60.0, 14.0), None, true));
        assert!(!arrow.hit(Point::new(60.0, 40.0), None, true));
        let pen = Shape::Pen {
            points: vec![Point::new(0.0, 0.0), Point::new(0.0, 50.0)],
            color: RED,
            width: 2.0,
        };
        assert!(pen.hit(Point::new(3.0, 25.0), None, true));
        assert!(!pen.hit(Point::new(30.0, 25.0), None, true));
    }

    #[test]
    fn a_shape_inside_a_box_wins_over_the_box() {
        let shapes = [
            Shape::Step {
                center: Point::new(50.0, 50.0),
                number: 1,
                color: RED,
                radius: 10.0,
            },
            rect(0.0, 0.0, 100.0, 100.0),
        ];
        // The box was drawn last, but the click is on the marker, far from the box outline.
        assert_eq!(shape_at(&shapes, Point::new(52.0, 50.0), None), Some(0));
        // Near the outline the box is picked; inside but away from anything, the box too.
        assert_eq!(shape_at(&shapes, Point::new(1.0, 50.0), None), Some(1));
        assert_eq!(shape_at(&shapes, Point::new(80.0, 80.0), None), Some(1));
        assert_eq!(shape_at(&shapes, Point::new(300.0, 300.0), None), None);
    }

    #[test]
    fn moving_shifts_every_point() {
        let moved = rect(0.0, 0.0, 10.0, 10.0).translated(Point::new(5.0, -2.0));
        assert_eq!(moved, rect(5.0, -2.0, 15.0, 8.0));
        let pen = Shape::Pen {
            points: vec![Point::new(1.0, 1.0), Point::new(2.0, 3.0)],
            color: RED,
            width: 2.0,
        };
        let Shape::Pen { points, .. } = pen.translated(Point::new(1.0, 1.0)) else {
            panic!("a pen stays a pen");
        };
        assert_eq!(points, [Point::new(2.0, 2.0), Point::new(3.0, 4.0)]);
    }
}
