use std::path::Path;

use base64::Engine;
use image::{ImageEncoder, Rgb, RgbImage};
use serde::Serialize;

use crate::error::{fail, AppResult};
use crate::tools::color::parse_color;
use crate::tools::convert::open_image;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrImage {
    pub png_base64: String,
    pub modules: u32,
}

pub fn generate(text: &str, size: u32, foreground: &str, background: &str) -> AppResult<QrImage> {
    if text.is_empty() {
        return Err(fail("Enter some text to encode."));
    }
    if text.len() > 2_000 {
        return Err(fail("QR codes in OneKit are limited to 2,000 characters."));
    }
    let code = qrcode::QrCode::new(text.as_bytes())
        .map_err(|err| fail(format!("Could not build a QR code: {err}")))?;
    let foreground = parse_color(foreground)?.rgb;
    let background = parse_color(background)?.rgb;
    if contrast(foreground, background) < 1.8 {
        return Err(fail(
            "Those colors are too close. Use a darker mark on a lighter ground.",
        ));
    }
    let modules = code.width() as u32;
    let quiet = 4_u32;
    let total = modules + quiet * 2;
    let scale = (size.clamp(128, 1024) / total).max(1);
    let dimension = total * scale;
    let mut image = RgbImage::from_pixel(dimension, dimension, Rgb(background));
    for y in 0..modules {
        for x in 0..modules {
            if code[(x as usize, y as usize)] != qrcode::Color::Dark {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    image.put_pixel(
                        (x + quiet) * scale + dx,
                        (y + quiet) * scale + dy,
                        Rgb(foreground),
                    );
                }
            }
        }
    }
    let mut bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.write_image(
        image.as_raw(),
        dimension,
        dimension,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(QrImage {
        png_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        modules,
    })
}

pub fn write_png(
    text: &str,
    path: &Path,
    size: u32,
    foreground: &str,
    background: &str,
) -> AppResult<String> {
    let image = generate(text, size, foreground, background)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(image.png_base64)
        .map_err(|_| fail("Could not encode the QR code."))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, bytes)?;
    Ok(path.display().to_string())
}

pub fn read_qr(path: &Path) -> AppResult<Vec<String>> {
    let image = open_image(path)?.to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(image);
    let grids = prepared.detect_grids();
    if grids.is_empty() {
        return Err(fail("No QR code was found in that image."));
    }
    let mut texts = Vec::new();
    for grid in grids {
        if let Ok((_meta, content)) = grid.decode() {
            texts.push(content);
        }
    }
    if texts.is_empty() {
        return Err(fail("A QR-like pattern was found, but it could not be read."));
    }
    Ok(texts)
}

fn contrast(foreground: [u8; 3], background: [u8; 3]) -> f64 {
    let lighter = luminance(foreground).max(luminance(background));
    let darker = luminance(foreground).min(luminance(background));
    (lighter + 0.05) / (darker + 0.05)
}

fn luminance(rgb: [u8; 3]) -> f64 {
    fn channel(value: u8) -> f64 {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_code_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.png");
        write_png("OneKit", &path, 512, "#1c1915", "#f4efe6").unwrap();
        let texts = read_qr(&path).unwrap();
        assert_eq!(texts, vec!["OneKit".to_string()]);
    }
}
