//! Vexelcap's colours and its mark (viewfinder corners around an orange V), drawn in code.
//!
//! Uses only the standard library, so that build.rs can include this file to make the
//! program icon from the same drawing as the tray and window icons.

pub const ORANGE: [u8; 3] = [0xFF, 0x6B, 0x35];
pub const NEAR_BLACK: [u8; 3] = [0x1A, 0x1A, 0x1A];
pub const OFF_WHITE: [u8; 3] = [0xEC, 0xEA, 0xE6];
/// The fold where the V's left arm passes under the right one.
const ORANGE_FOLD: [u8; 3] = [0xC8, 0x42, 0x16];

/// Sub-pixel samples per axis, for smooth edges.
const SAMPLES: u32 = 4;
/// Background corner radius, as a fraction of the side.
const ROUNDING: f32 = 0.22;
/// Distance of the viewfinder corners from the edge.
const CORNER_INSET: f32 = 0.15;
const CORNER_ARM: f32 = 0.21;
const CORNER_RADIUS: f32 = 0.08;
const V_TOP: f32 = 0.28;
const V_LEFT: (f32, f32) = (0.355, 0.31);
const V_RIGHT: (f32, f32) = (0.645, 0.31);
const V_BOTTOM: (f32, f32) = (0.5, 0.645);
const V_HALF_WIDTH: f32 = 0.075;

/// The mark as straight (not premultiplied) RGBA rows of `side` × `side` pixels.
pub fn mark(side: u32) -> Vec<u8> {
    let size = side as f32;
    // Keeps the corners at least about a pixel wide in the smallest icons.
    let corner_half_width = (0.065 / 2.0_f32).max(0.55 / size);
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0_f32; 3];
            let mut covered = 0_u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / size;
                    let py = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / size;
                    if let Some(color) = color_at(px, py, corner_half_width) {
                        for (total, channel) in sum.iter_mut().zip(color) {
                            *total += f32::from(channel);
                        }
                        covered += 1;
                    }
                }
            }
            if covered == 0 {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let count = covered as f32;
                pixels.extend(sum.map(|total| (total / count).round() as u8));
                pixels.push((255 * covered / (SAMPLES * SAMPLES)) as u8);
            }
        }
    }
    pixels
}

/// The colour of the topmost layer at a point of the unit square, if any.
fn color_at(x: f32, y: f32, corner_half_width: f32) -> Option<[u8; 3]> {
    // Every layer except the V is symmetric, so one quadrant describes all four.
    let (qx, qy) = (x.min(1.0 - x), y.min(1.0 - y));
    if qx < ROUNDING && qy < ROUNDING && length(qx - ROUNDING, qy - ROUNDING) > ROUNDING {
        return None;
    }
    if y >= V_TOP {
        if segment_distance((x, y), V_RIGHT, V_BOTTOM).0 <= V_HALF_WIDTH {
            return Some(ORANGE);
        }
        let (distance, along) = segment_distance((x, y), V_LEFT, V_BOTTOM);
        if distance <= V_HALF_WIDTH {
            // Darkens towards the bottom, where the arm folds under the right one.
            return Some(mix(ORANGE, ORANGE_FOLD, along.powi(2)));
        }
    }
    if corner_distance(qx - CORNER_INSET, qy - CORNER_INSET) <= corner_half_width {
        return Some(OFF_WHITE);
    }
    Some(NEAR_BLACK)
}

/// Distance to a rounded L whose corner is at the origin and whose arms run along +x and +y.
fn corner_distance(x: f32, y: f32) -> f32 {
    let r = CORNER_RADIUS;
    let arms = segment_distance((x, y), (0.0, r), (0.0, CORNER_ARM))
        .0
        .min(segment_distance((x, y), (r, 0.0), (CORNER_ARM, 0.0)).0);
    if x < r && y < r {
        arms.min((length(x - r, y - r) - r).abs())
    } else {
        arms
    }
}

/// Distance from `p` to the segment `a`–`b`, and how far along the segment the nearest point is.
fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (
        length(p.0 - (a.0 + dx * along), p.1 - (a.1 + dy * along)),
        along,
    )
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn mix(from: [u8; 3], to: [u8; 3], amount: f32) -> [u8; 3] {
    let mut out = from;
    for ((channel, a), b) in out.iter_mut().zip(from).zip(to) {
        *channel = (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(pixels: &[u8], side: u32, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * side + x) * 4) as usize;
        [
            pixels[start],
            pixels[start + 1],
            pixels[start + 2],
            pixels[start + 3],
        ]
    }

    #[test]
    fn draws_the_mark_at_any_size() {
        for side in [16, 32, 256] {
            let pixels = mark(side);
            assert_eq!(pixels.len(), (side * side * 4) as usize);
            // Rounded corners are transparent, the middle edge is the dark background.
            assert_eq!(pixel(&pixels, side, 0, 0)[3], 0);
            let [r, g, b, a] = pixel(&pixels, side, side / 2, 1);
            assert_eq!((r, g, b, a), (0x1A, 0x1A, 0x1A, 255));
        }
    }

    #[test]
    fn has_an_orange_v_and_light_corners() {
        let side = 256;
        let pixels = mark(side);
        let on_right_arm = pixel(&pixels, side, 156, 100);
        assert_eq!(on_right_arm, [0xFF, 0x6B, 0x35, 255]);
        let on_corner = pixel(&pixels, side, 45, 70);
        assert_eq!(on_corner, [0xEC, 0xEA, 0xE6, 255]);
    }
}
