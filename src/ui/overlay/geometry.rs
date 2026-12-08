//! Mapping between screen points and desktop pixels, the selection and its handles.

use eframe::egui::{pos2, CursorIcon, Key, Pos2, Rect};

use super::{HANDLE_REACH, MIN_SELECTION};
use crate::annotate::Point;
use crate::capture::Region;

/// Converts between screen points and pixels of the captured desktop.
pub(super) struct Mapping {
    pub(super) origin: Pos2,
    pub(super) scale_x: f32,
    pub(super) scale_y: f32,
}

impl Mapping {
    pub(super) fn new(view: Rect, size: [u32; 2]) -> Self {
        Self {
            origin: view.min,
            scale_x: view.width() / size[0] as f32,
            scale_y: view.height() / size[1] as f32,
        }
    }

    pub(super) fn to_image(&self, pos: Pos2) -> Point {
        Point::new(
            (pos.x - self.origin.x) / self.scale_x,
            (pos.y - self.origin.y) / self.scale_y,
        )
    }

    pub(super) fn to_screen(&self, point: Point) -> Pos2 {
        pos2(
            self.origin.x + point.x * self.scale_x,
            self.origin.y + point.y * self.scale_y,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle {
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
    pub(super) const ALL: [Handle; 8] = [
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
    pub(super) fn edges(self) -> [bool; 4] {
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

    pub(super) fn point(self, rect: Rect) -> Pos2 {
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

    pub(super) fn cursor(self) -> CursorIcon {
        match self {
            Handle::TopLeft | Handle::BottomRight => CursorIcon::ResizeNwSe,
            Handle::TopRight | Handle::BottomLeft => CursorIcon::ResizeNeSw,
            Handle::Top | Handle::Bottom => CursorIcon::ResizeVertical,
            Handle::Left | Handle::Right => CursorIcon::ResizeHorizontal,
        }
    }
}

pub(super) fn handle_at(rect: Rect, pos: Pos2) -> Option<Handle> {
    Handle::ALL
        .into_iter()
        .find(|handle| (handle.point(rect) - pos).length() <= HANDLE_REACH)
}

/// Moves the edges of `region` that `handle` controls to `point`, within the desktop.
pub(super) fn resize(
    region: Region,
    handle: Handle,
    point: Point,
    size: [u32; 2],
) -> Option<Region> {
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

/// The pixel step an arrow key stands for: one pixel, or ten with Shift.
pub(super) fn arrow_step(key: Key, fast: bool) -> Option<(i32, i32)> {
    let step = if fast { 10 } else { 1 };
    match key {
        Key::ArrowLeft => Some((-step, 0)),
        Key::ArrowRight => Some((step, 0)),
        Key::ArrowUp => Some((0, -step)),
        Key::ArrowDown => Some((0, step)),
        _ => None,
    }
}

/// Moves the whole region, keeping it inside the desktop.
pub(super) fn nudge(region: Region, dx: i32, dy: i32, size: [u32; 2]) -> Region {
    let shift = |start: u32, length: u32, by: i32, limit: u32| {
        let room = i64::from(limit.saturating_sub(length));
        u32::try_from((i64::from(start) + i64::from(by)).clamp(0, room)).unwrap_or(start)
    };
    Region {
        x: shift(region.x, region.width, dx, size[0]),
        y: shift(region.y, region.height, dy, size[1]),
        ..region
    }
}

/// Changes the width and height of the region by moving its right and bottom edges.
pub(super) fn grow(region: Region, dx: i32, dy: i32, size: [u32; 2]) -> Option<Region> {
    let change = |length: u32, by: i32, room: u32| {
        let changed = (i64::from(length) + i64::from(by)).clamp(0, i64::from(room));
        u32::try_from(changed).unwrap_or(length)
    };
    let resized = Region {
        width: change(region.width, dx, size[0].saturating_sub(region.x)),
        height: change(region.height, dy, size[1].saturating_sub(region.y)),
        ..region
    };
    (resized.width >= MIN_SELECTION && resized.height >= MIN_SELECTION).then_some(resized)
}

/// The front-most window under `point`.
pub(super) fn window_at(windows: &[Region], point: Point) -> Option<Region> {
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

/// Converts a drag between two points of `view` into image pixels.
///
/// `view` is in egui points and `size` in pixels, so any display scaling cancels out.
pub(super) fn selected_region(
    start: Pos2,
    end: Pos2,
    view: Rect,
    size: [u32; 2],
) -> Option<Region> {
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
pub(super) fn region_rect(region: Region, view: Rect, size: [u32; 2]) -> Rect {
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
    fn arrows_move_and_resize_the_selection_within_the_desktop() {
        assert_eq!(arrow_step(Key::ArrowLeft, false), Some((-1, 0)));
        assert_eq!(arrow_step(Key::ArrowDown, true), Some((0, 10)));
        assert_eq!(arrow_step(Key::A, false), None);
        let start = region(10, 10, 100, 50);
        assert_eq!(nudge(start, -1, 5, SIZE), region(9, 15, 100, 50));
        // The region stops at the desktop edges instead of leaving it.
        assert_eq!(nudge(start, -50, -50, SIZE), region(0, 0, 100, 50));
        assert_eq!(nudge(start, 5000, 0, SIZE), region(1820, 10, 100, 50));
        assert_eq!(grow(start, 10, -10, SIZE), Some(region(10, 10, 110, 40)));
        assert_eq!(grow(start, -99, 0, SIZE), None);
        assert_eq!(grow(start, 9000, 0, SIZE), Some(region(10, 10, 1910, 50)));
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
}
