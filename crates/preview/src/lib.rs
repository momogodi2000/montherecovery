// SPDX-License-Identifier: GPL-3.0-or-later
//! The preview worker. It is a library so that the desktop package ships the same program.
use serde::Serialize;
use std::io::{Cursor, Read};
const PREVIEW_TEXT: u64 = 64 << 10;
const LIMIT: usize = 4 << 20;
fn thumbnail(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format()?,
        image::ImageFormat::Png | image::ImageFormat::Gif | image::ImageFormat::Jpeg
    ) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 << 20);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let mut out = Cursor::new(Vec::new());
    image
        .thumbnail(320, 320)
        .to_rgba8()
        .write_to(&mut out, image::ImageFormat::Png)
        .ok()?;
    Some(out.into_inner())
}
/// Restrict this process first, then read one sample on stdin and answer on stdout.
pub fn run() -> std::io::Result<()> {
    monthe_platform::sandbox::restrict()?;
    let mut input = std::io::stdin().lock();
    let mut total = [0; 8];
    input.read_exact(&mut total)?;
    let total = u64::from_le_bytes(total);
    let mut data = Vec::new();
    input.take((LIMIT + 1) as u64).read_to_end(&mut data)?;
    if data.len() > LIMIT || data.len() as u64 > total {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    serde_json::to_writer(std::io::stdout().lock(), &render(&data, total))?;
    Ok(())
}
/// A bounded sample of a candidate. `data` is base64 for images, plain text otherwise.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Preview {
    pub kind: &'static str,
    pub mime: &'static str,
    pub data: String,
    pub truncated: bool,
}
fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= c.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// Only passive raster images and text are rendered; nothing is ever executed (RG-17).
fn render(sample: &[u8], total: u64) -> Preview {
    if sample.len() as u64 == total {
        if let Some(bytes) = thumbnail(sample) {
            return Preview {
                kind: "image",
                mime: "image/png",
                data: base64(&bytes),
                truncated: false,
            };
        }
    }
    let sample = &sample[..sample.len().min(PREVIEW_TEXT as usize)];
    let truncated = (sample.len() as u64) < total;
    let text = match std::str::from_utf8(sample) {
        Ok(t) => Some(t),
        // A cut in the middle of a character is not a sign of binary content.
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&sample[..e.valid_up_to()]).ok()
        }
        Err(_) => None,
    };
    let printable = |t: &str| {
        !t.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    };
    match text.filter(|t| printable(t)) {
        Some(t) => Preview {
            kind: "text",
            mime: "text/plain",
            data: t.to_owned(),
            truncated,
        },
        None => Preview {
            kind: "hex",
            mime: "text/plain",
            data: sample
                .chunks(16)
                .take(32)
                .map(|row| row.iter().map(|b| format!("{b:02x} ")).collect::<String>() + "\n")
                .collect(),
            truncated: total > 512,
        },
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;

    #[test]
    fn previews_are_bounded_and_passive() {
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(render(b"bonjour\n", 8).kind, "text");
        assert_eq!(render(b"\x89PNG\r\n\x1a\n", 8).kind, "hex");
        assert_eq!(render(b"<svg onload=x>\x00", 15).kind, "hex");
        let big = vec![b'a'; 100_000];
        let preview = render(&big, 100_000);
        assert!(preview.truncated && preview.data.len() == PREVIEW_TEXT as usize);
    }
}
