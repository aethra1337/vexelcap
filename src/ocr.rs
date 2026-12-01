//! Text recognition through Google Lens, as ScreenForge does.
//!
//! This is the unofficial endpoint that Chrome's Lens overlay uses, so Google may change or
//! close it at any time. The request and response layout follows the Chromium Lens protos.

use image::RgbaImage;

use crate::error::AppError;
use crate::export::{self, FileFormat};
use crate::net;

const HOST: &str = "lensfrontend-pa.googleapis.com";
const PATH: &str = "/v1/crupload";
/// Not a secret of this project: the public key that ScreenForge publishes in its open-source
/// code for the same Lens endpoint. It is tied to no account of ours, so there is nothing to
/// rotate; if Google disables it, users can enter their own key in the settings, which is
/// stored only in their local config file.
pub const DEFAULT_API_KEY: &str = "AIzaSyDr2UxVnv_U85AbhhY8XSHSIavUW0DC-sY";

const PLATFORM_WEB: u64 = 3;
const SURFACE_CHROMIUM: u64 = 4;

/// Minimal protobuf encoder.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.0.push((value as u8) | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }

    fn tag(&mut self, field: u32, wire: u8) {
        self.varint(u64::from(field) << 3 | u64::from(wire));
    }

    fn number(&mut self, field: u32, value: u64) {
        self.tag(field, 0);
        self.varint(value);
    }

    fn bytes(&mut self, field: u32, data: &[u8]) {
        self.tag(field, 2);
        self.varint(data.len() as u64);
        self.0.extend_from_slice(data);
    }

    fn message(&mut self, field: u32, build: impl FnOnce(&mut Writer)) {
        let mut inner = Writer::default();
        build(&mut inner);
        self.bytes(field, &inner.0);
    }
}

/// Builds a Lens OCR request for one PNG image.
fn request(png: &[u8], width: u32, height: u32, request_id: u64) -> Vec<u8> {
    let mut root = Writer::default();
    root.message(1, |objects| {
        objects.message(1, |context| {
            context.message(3, |id| {
                id.number(1, request_id);
                id.number(2, 1);
                id.number(3, 1);
            });
            context.message(4, |client| {
                client.number(1, PLATFORM_WEB);
                client.number(2, SURFACE_CHROMIUM);
                client.message(4, |locale| {
                    locale.bytes(2, b"US");
                    locale.bytes(3, b"America/New_York");
                });
            });
        });
        objects.message(3, |image| {
            image.message(1, |payload| payload.bytes(1, png));
            image.message(3, |meta| {
                meta.number(1, u64::from(width));
                meta.number(2, u64::from(height));
            });
        });
    });
    root.0
}

/// Length-delimited fields of a protobuf message; other wire types are skipped.
fn fields(data: &[u8]) -> Vec<(u32, &[u8])> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(tag) = read_varint(data, &mut at) {
        let field = u32::try_from(tag >> 3).unwrap_or(0);
        let skip = match tag & 7 {
            0 => read_varint(data, &mut at).map(|_| 0),
            1 => Some(8),
            5 => Some(4),
            2 => read_varint(data, &mut at).and_then(|len| usize::try_from(len).ok()),
            _ => None,
        };
        let Some(length) = skip else {
            break;
        };
        let Some(end) = at.checked_add(length).filter(|end| *end <= data.len()) else {
            break;
        };
        if tag & 7 == 2 {
            found.push((field, &data[at..end]));
        }
        at = end;
    }
    found
}

fn read_varint(data: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0_u64;
    for shift in (0..64).step_by(7) {
        let byte = *data.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

fn children(data: &[u8], wanted: u32) -> impl Iterator<Item = &[u8]> {
    fields(data)
        .into_iter()
        .filter(move |(field, _)| *field == wanted)
        .map(|(_, payload)| payload)
}

/// Extracts the recognised text: one line per line of the image, a blank line between paragraphs.
fn parse(response: &[u8]) -> String {
    let mut paragraphs = Vec::new();
    // Response > objects_response(2) > text(3) > text_layout(1) > paragraphs(1)
    for objects in children(response, 2) {
        for text in children(objects, 3) {
            for layout in children(text, 1) {
                for paragraph in children(layout, 1) {
                    let lines: Vec<String> = children(paragraph, 2)
                        .map(line_text)
                        .filter(|line| !line.is_empty())
                        .collect();
                    if !lines.is_empty() {
                        paragraphs.push(lines.join("\n"));
                    }
                }
            }
        }
    }
    paragraphs.join("\n\n")
}

/// Line > words(1) > plain_text(2) and separator(3).
fn line_text(line: &[u8]) -> String {
    let mut text = String::new();
    for word in children(line, 1) {
        let mut separator = " ".to_owned();
        for (field, payload) in fields(word) {
            let Ok(value) = std::str::from_utf8(payload) else {
                continue;
            };
            match field {
                2 => text.push_str(value),
                3 => separator = value.to_owned(),
                _ => {}
            }
        }
        text.push_str(&separator);
    }
    text.trim().to_owned()
}

/// Sends the image to Google Lens and returns the text found in it.
pub fn recognize(image: &RgbaImage, api_key: &str) -> Result<String, AppError> {
    let png = export::encode(image, FileFormat::Png, 100)?;
    let request_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| time.as_nanos() as u64 | 1);
    let body = request(&png, image.width(), image.height(), request_id);
    let headers =
        format!("Content-Type: application/x-protobuf\r\nAccept: */*\r\nX-Goog-Api-Key: {api_key}");
    let response = net::post(HOST, PATH, &headers, &body)?;
    if response.status != 200 {
        let detail = String::from_utf8_lossy(&response.body[..response.body.len().min(200)]);
        return Err(AppError::Network(format!(
            "Google Lens HTTP {}: {detail}",
            response.status
        )));
    }
    let text = parse(&response.body);
    if text.is_empty() {
        return Err(AppError::NoText);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_and_fields_are_encoded_like_protobuf() {
        let mut writer = Writer::default();
        writer.number(1, 300);
        writer.bytes(2, b"hi");
        assert_eq!(writer.0, [0x08, 0xAC, 0x02, 0x12, 0x02, b'h', b'i']);
        assert_eq!(fields(&writer.0), [(2, &b"hi"[..])]);
    }

    #[test]
    fn request_carries_the_image_and_its_size() {
        let built = request(b"PNGDATA", 640, 480, 7);
        let objects = children(&built, 1).next().unwrap_or_default();
        let image = children(objects, 3).next().unwrap_or_default();
        let payload = children(image, 1).next().unwrap_or_default();
        assert_eq!(children(payload, 1).next(), Some(&b"PNGDATA"[..]));
        let context = children(objects, 1).next().unwrap_or_default();
        let client = children(context, 4).next().unwrap_or_default();
        let locale = children(client, 4).next().unwrap_or_default();
        assert_eq!(children(locale, 3).next(), Some(&b"America/New_York"[..]));
    }

    /// Builds a response with the given paragraphs of lines of words.
    fn response(paragraphs: &[&[&[&str]]]) -> Vec<u8> {
        let mut root = Writer::default();
        root.message(2, |objects| {
            objects.message(3, |text| {
                text.message(1, |layout| {
                    for paragraph in paragraphs {
                        layout.message(1, |p| {
                            for line in *paragraph {
                                p.message(2, |l| {
                                    for word in *line {
                                        l.message(1, |w| {
                                            w.bytes(2, word.as_bytes());
                                            w.bytes(3, b" ");
                                        });
                                    }
                                    // Line geometry must be skipped.
                                    l.message(2, |g| g.number(1, 5));
                                });
                            }
                        });
                    }
                });
                text.bytes(2, b"tr");
            });
        });
        root.0
    }

    #[test]
    fn parses_lines_and_paragraphs_in_order() {
        let data = response(&[&[&["Merhaba", "Dünya"], &["ikinci", "satır"]], &[&["Son"]]]);
        assert_eq!(parse(&data), "Merhaba Dünya\nikinci satır\n\nSon");
    }

    #[test]
    fn broken_or_empty_responses_give_no_text() {
        assert_eq!(parse(&[]), "");
        assert_eq!(parse(&[0x12, 0xFF]), "");
        assert_eq!(parse(&response(&[])), "");
    }

    /// Sends a generated image to Google: `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "uses the network"]
    fn recognizes_generated_text_through_google_lens() {
        let Some(font) = crate::annotate::Font::from_bytes(
            std::fs::read(r"C:\Windows\Fonts\segoeui.ttf").unwrap_or_default(),
        ) else {
            panic!("font missing");
        };
        let base = RgbaImage::from_pixel(520, 120, image::Rgba([255, 255, 255, 255]));
        let shapes = [crate::annotate::Shape::Text {
            origin: crate::annotate::Point::new(20.0, 30.0),
            text: "Vexelcap ağaç şeker".to_owned(),
            color: crate::annotate::Color([0, 0, 0, 255]),
            size: 40.0,
        }];
        let image = crate::annotate::render(&base, &shapes, Some(&font));
        let text = recognize(&image, DEFAULT_API_KEY);
        println!("{text:?}");
        assert!(text.is_ok_and(|t| t.contains("Vexelcap") && t.contains("şeker")));
    }
}
