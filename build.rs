//! Embeds the program icon, the PE version resource and the application manifest into
//! vexelcap.exe.

use std::path::PathBuf;
use std::{env, fs, io};

// Only `mark` is needed here; the colours are used by the program itself.
#[allow(dead_code)]
#[path = "src/brand.rs"]
mod brand;

const MANIFEST_PATH: &str = "vexelcap.exe.manifest";
const LANG_EN_US: u16 = 0x0409;
/// Sizes Windows picks from for the taskbar, Explorer views and Alt+Tab at any scaling.
const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/brand.rs");
    println!("cargo:rerun-if-changed={MANIFEST_PATH}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    let out_dir = env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "OUT_DIR is not set by Cargo"))?;
    let icon_path = out_dir.join("vexelcap.ico");
    fs::write(&icon_path, icon_file(&ICON_SIZES))?;
    let icon_path = icon_path
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "OUT_DIR is not UTF-8"))?;

    // FileVersion and ProductVersion are filled in from CARGO_PKG_VERSION.
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(icon_path)
        .set("CompanyName", "aethra1337")
        .set("ProductName", "Vexelcap")
        .set(
            "FileDescription",
            "Vexelcap - Screenshot and annotation tool",
        )
        .set("LegalCopyright", "Copyright © 2026 aethra1337")
        .set("InternalName", "vexelcap")
        .set("OriginalFilename", "vexelcap.exe")
        .set_language(LANG_EN_US)
        .set_manifest_file(MANIFEST_PATH);
    resource.compile()
}

/// An .ico file with one 32-bit bitmap per size.
fn icon_file(sizes: &[u32]) -> Vec<u8> {
    const HEADER: usize = 6;
    const ENTRY: usize = 16;
    let images: Vec<Vec<u8>> = sizes.iter().map(|&side| icon_bitmap(side)).collect();
    let mut file = Vec::new();
    file.extend_from_slice(&0_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = HEADER + ENTRY * sizes.len();
    for (&side, image) in sizes.iter().zip(&images) {
        // A stored size of 0 means 256.
        let stored = if side >= 256 { 0 } else { side as u8 };
        file.extend_from_slice(&[stored, stored, 0, 0]);
        file.extend_from_slice(&1_u16.to_le_bytes());
        file.extend_from_slice(&32_u16.to_le_bytes());
        file.extend_from_slice(&(image.len() as u32).to_le_bytes());
        file.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += image.len();
    }
    for image in images {
        file.extend_from_slice(&image);
    }
    file
}

/// A BITMAPINFOHEADER, bottom-up BGRA rows and an empty AND mask (the alpha channel is used).
fn icon_bitmap(side: u32) -> Vec<u8> {
    let rgba = brand::mark(side);
    let row = side as usize * 4;
    let mask_row = side.div_ceil(32) as usize * 4;
    let mut bitmap = Vec::with_capacity(40 + rgba.len() + mask_row * side as usize);
    bitmap.extend_from_slice(&40_u32.to_le_bytes());
    bitmap.extend_from_slice(&(side as i32).to_le_bytes());
    // The height counts the colour bitmap and the mask.
    bitmap.extend_from_slice(&(side as i32 * 2).to_le_bytes());
    bitmap.extend_from_slice(&1_u16.to_le_bytes());
    bitmap.extend_from_slice(&32_u16.to_le_bytes());
    bitmap.extend_from_slice(&[0; 24]);
    for line in rgba.chunks_exact(row).rev() {
        for pixel in line.as_chunks::<4>().0 {
            bitmap.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    bitmap.resize(bitmap.len() + mask_row * side as usize, 0);
    bitmap
}
