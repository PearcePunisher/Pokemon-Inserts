//! Platform-specific adapters for file picking, opening/revealing outputs, and
//! encoding embedded/rendered assets for the UI.

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder, RgbaImage};
use std::path::{Path, PathBuf};

/// Encodes raw bytes as standard Base64 without adding an external dependency.
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3f) as usize] as char } else { '=' });
    }
    out
}

/// Encodes an RGBA insert preview image as a PNG `data:` URI for `<img src=...>`.
pub fn rgba_to_png_data_uri(img: &RgbaImage) -> String {
    let mut buf = Vec::new();
    let encoder = PngEncoder::new(&mut buf);
    if encoder
        .write_image(img.as_raw(), img.width(), img.height(), ColorType::Rgba8.into())
        .is_ok()
    {
        format!("data:image/png;base64,{}", base64_encode(&buf))
    } else {
        String::new()
    }
}

/// Default output folder for exported PDFs and PNGs.
pub fn default_out_root() -> PathBuf {
    #[cfg(feature = "desktop")]
    {
        dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Pokemon Inserts")
    }
    #[cfg(not(feature = "desktop"))]
    {
        PathBuf::from("Downloads")
    }
}

/// OS file manager label ("Finder", "File Explorer", or "file manager").
pub fn file_manager_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "Finder"
    } else if cfg!(target_os = "windows") {
        "File Explorer"
    } else {
        "file manager"
    }
}

/// Opens a native folder picker dialog on desktop.
pub fn pick_folder(current: &Path) -> Option<PathBuf> {
    #[cfg(feature = "desktop")]
    {
        rfd::FileDialog::new().set_directory(current).pick_folder()
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = current;
        None
    }
}

/// Opens a file with the system default viewer on desktop.
pub fn open_path(path: &Path) {
    #[cfg(feature = "desktop")]
    {
        let _ = open::that(path);
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = path;
    }
}

/// Reveals a file in Finder / File Explorer (selecting it when supported).
pub fn reveal_path(path: &Path) {
    #[cfg(feature = "desktop")]
    {
        let ok = if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg("-R").arg(path).spawn().is_ok()
        } else if cfg!(target_os = "windows") {
            let mut arg = std::ffi::OsString::from("/select,");
            arg.push(path);
            std::process::Command::new("explorer").arg(arg).spawn().is_ok()
        } else {
            false
        };
        if !ok {
            if let Some(dir) = path.parent() {
                let _ = open::that(dir);
            }
        }
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = path;
    }
}
