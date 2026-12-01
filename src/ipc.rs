//! Hand-over between the background process and the short-lived window processes.
//!
//! The background process writes the captured desktop to the child's stdin; the child
//! writes one result line to stdout before it exits.

use std::io::{self, Read, Write};

use image::RgbaImage;

use crate::capture::Frame;

pub const OVERLAY_ARG: &str = "--overlay";
pub const SETTINGS_ARG: &str = "--settings";
/// Given by the autostart entry, so that no welcome message is shown at sign-in.
pub const AUTOSTART_ARG: &str = "--autostart";

/// Largest accepted frame: 16384 × 16384 pixels.
const MAX_PIXELS: u64 = 16_384 * 16_384;

pub fn write_frame(out: &mut impl Write, frame: &Frame) -> io::Result<()> {
    out.write_all(&frame.origin_x.to_le_bytes())?;
    out.write_all(&frame.origin_y.to_le_bytes())?;
    out.write_all(&frame.image.width().to_le_bytes())?;
    out.write_all(&frame.image.height().to_le_bytes())?;
    out.write_all(frame.image.as_raw())?;
    out.flush()
}

pub fn read_frame(input: &mut impl Read) -> io::Result<Frame> {
    let mut header = [0_u8; 16];
    input.read_exact(&mut header)?;
    let word = |index: usize| {
        let mut bytes = [0_u8; 4];
        bytes.copy_from_slice(&header[index * 4..index * 4 + 4]);
        bytes
    };
    let origin_x = i32::from_le_bytes(word(0));
    let origin_y = i32::from_le_bytes(word(1));
    let width = u32::from_le_bytes(word(2));
    let height = u32::from_le_bytes(word(3));
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid frame size");
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_PIXELS {
        return Err(invalid());
    }
    let mut raw = vec![0_u8; usize::try_from(pixels * 4).map_err(|_| invalid())?];
    input.read_exact(&mut raw)?;
    let image = RgbaImage::from_raw(width, height, raw).ok_or_else(invalid)?;
    Ok(Frame {
        origin_x,
        origin_y,
        image,
    })
}

/// What a window process reports back; shown to the user as a short notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(String),
    Failed(String),
}

impl Outcome {
    pub fn message(&self) -> &str {
        match self {
            Outcome::Done(text) | Outcome::Failed(text) => text,
        }
    }
}

pub fn write_outcome(out: &mut impl Write, outcome: &Outcome) -> io::Result<()> {
    let (kind, text) = match outcome {
        Outcome::Done(text) => ("OK", text),
        Outcome::Failed(text) => ("ERR", text),
    };
    let single_line = text.replace(['\r', '\n'], " ");
    writeln!(out, "{kind}\t{single_line}")?;
    out.flush()
}

/// The outcome in a child's output; `None` when the user cancelled.
pub fn parse_outcome(output: &str) -> Option<Outcome> {
    let line = output.lines().next()?;
    let (kind, text) = line.split_once('\t')?;
    match kind {
        "OK" => Some(Outcome::Done(text.to_owned())),
        "ERR" => Some(Outcome::Failed(text.to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn frames_survive_the_round_trip() {
        let frame = Frame {
            origin_x: -1920,
            origin_y: 40,
            image: RgbaImage::from_fn(5, 3, |x, y| Rgba([x as u8, y as u8, 7, 255])),
        };
        let mut bytes = Vec::new();
        assert!(write_frame(&mut bytes, &frame).is_ok());
        assert_eq!(bytes.len(), 16 + 5 * 3 * 4);
        let read = read_frame(&mut bytes.as_slice());
        assert!(
            read.is_ok_and(|r| r.origin_x == -1920 && r.origin_y == 40 && r.image == frame.image)
        );
    }

    #[test]
    fn truncated_or_absurd_frames_are_rejected() {
        let mut header = Vec::new();
        for value in [0_u32, 0, 100_000, 100_000] {
            header.extend_from_slice(&value.to_le_bytes());
        }
        assert!(read_frame(&mut header.as_slice()).is_err());
        let mut short = Vec::new();
        for value in [0_u32, 0, 2, 2] {
            short.extend_from_slice(&value.to_le_bytes());
        }
        short.extend_from_slice(&[1, 2, 3]);
        assert!(read_frame(&mut short.as_slice()).is_err());
    }

    #[test]
    fn outcomes_survive_the_round_trip_on_one_line() {
        let mut out = Vec::new();
        let outcome = Outcome::Failed("ağ hatası:\nzaman aşımı".to_owned());
        assert!(write_outcome(&mut out, &outcome).is_ok());
        let text = String::from_utf8_lossy(&out);
        assert_eq!(text.lines().count(), 1);
        assert_eq!(
            parse_outcome(&text),
            Some(Outcome::Failed("ağ hatası: zaman aşımı".to_owned()))
        );
        assert_eq!(parse_outcome(""), None);
        assert_eq!(parse_outcome("garbage"), None);
    }
}
