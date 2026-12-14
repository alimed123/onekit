use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, ImageFormat, Rgba, RgbaImage};
use serde::Deserialize;

use crate::error::{fail, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Map a selection made in the overlay's CSS pixels onto the captured bitmap.
///
/// A 200% display has a logical window of 1920×1080 and a bitmap of 3840×2160.
/// Each overlay window covers one monitor, so the selection is local to that
/// bitmap and is not shifted by another monitor's origin.
pub fn map_selection(view_w: f64, view_h: f64, image_w: u32, image_h: u32, sel: PxRect) -> PxRect {
    if view_w <= 1.0 || view_h <= 1.0 || image_w == 0 || image_h == 0 {
        return clamp_rect(sel, image_w, image_h);
    }
    let sx = image_w as f64 / view_w;
    let sy = image_h as f64 / view_h;
    let mapped = PxRect {
        x: (sel.x as f64 * sx).round() as i32,
        y: (sel.y as f64 * sy).round() as i32,
        width: (sel.width as f64 * sx).round().max(1.0) as u32,
        height: (sel.height as f64 * sy).round().max(1.0) as u32,
    };
    clamp_rect(mapped, image_w, image_h)
}

pub fn clamp_rect(rect: PxRect, image_w: u32, image_h: u32) -> PxRect {
    if image_w == 0 || image_h == 0 {
        return PxRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
    }
    let x = rect.x.clamp(0, image_w.saturating_sub(1) as i32);
    let y = rect.y.clamp(0, image_h.saturating_sub(1) as i32);
    let max_w = image_w - x as u32;
    let max_h = image_h - y as u32;
    PxRect {
        x,
        y,
        width: rect.width.clamp(1, max_w.max(1)),
        height: rect.height.clamp(1, max_h.max(1)),
    }
}

pub fn crop(image: &RgbaImage, rect: PxRect) -> AppResult<RgbaImage> {
    let rect = clamp_rect(rect, image.width(), image.height());
    Ok(image::imageops::crop_imm(image, rect.x as u32, rect.y as u32, rect.width, rect.height).to_image())
}

pub fn pixelate(image: &mut RgbaImage, rect: PxRect, block: u32) {
    let rect = clamp_rect(rect, image.width(), image.height());
    let block = block.clamp(2, 80);
    let x0 = rect.x as u32;
    let y0 = rect.y as u32;
    let x1 = x0 + rect.width;
    let y1 = y0 + rect.height;
    let mut y = y0;
    while y < y1 {
        let bh = block.min(y1 - y);
        let mut x = x0;
        while x < x1 {
            let bw = block.min(x1 - x);
            let mut totals = [0u64; 4];
            let mut count = 0u64;
            for py in y..y + bh {
                for px in x..x + bw {
                    let pixel = image.get_pixel(px, py).0;
                    for channel in 0..4 {
                        totals[channel] += pixel[channel] as u64;
                    }
                    count += 1;
                }
            }
            if count == 0 {
                x += bw;
                continue;
            }
            let color = Rgba([
                (totals[0] / count) as u8,
                (totals[1] / count) as u8,
                (totals[2] / count) as u8,
                (totals[3] / count) as u8,
            ]);
            for py in y..y + bh {
                for px in x..x + bw {
                    image.put_pixel(px, py, color);
                }
            }
            x += bw;
        }
        y += bh;
    }
}

/// A separable box blur limited to `rect`, so the rest of the shot stays sharp.
pub fn blur(image: &mut RgbaImage, rect: PxRect, radius: u32) {
    let rect = clamp_rect(rect, image.width(), image.height());
    let radius = radius.clamp(1, 24) as i32;
    let x0 = rect.x;
    let y0 = rect.y;
    let width = rect.width as i32;
    let height = rect.height as i32;
    let mut source = image.clone();
    box_pass(&source, image, x0, y0, width, height, radius, true);
    source = image.clone();
    box_pass(&source, image, x0, y0, width, height, radius, false);
}

fn box_pass(
    source: &RgbaImage,
    dest: &mut RgbaImage,
    x0: i32,
    y0: i32,
    width: i32,
    height: i32,
    radius: i32,
    horizontal: bool,
) {
    let window = (radius * 2 + 1) as u32;
    for y in 0..height {
        for x in 0..width {
            let mut totals = [0u32; 4];
            for offset in -radius..=radius {
                let (sx, sy) = if horizontal {
                    ((x0 + x + offset).clamp(x0, x0 + width - 1), y0 + y)
                } else {
                    (x0 + x, (y0 + y + offset).clamp(y0, y0 + height - 1))
                };
                let pixel = source.get_pixel(sx as u32, sy as u32).0;
                for channel in 0..4 {
                    totals[channel] += pixel[channel] as u32;
                }
            }
            dest.put_pixel(
                (x0 + x) as u32,
                (y0 + y) as u32,
                Rgba([
                    (totals[0] / window) as u8,
                    (totals[1] / window) as u8,
                    (totals[2] / window) as u8,
                    (totals[3] / window) as u8,
                ]),
            );
        }
    }
}

pub fn encode_png(image: &RgbaImage) -> AppResult<Vec<u8>> {
    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .map_err(|err| fail(format!("Could not encode PNG: {err}")))?;
    Ok(bytes)
}

pub fn encode_jpeg(image: &RgbaImage, quality: u8) -> AppResult<Vec<u8>> {
    let rgb = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, quality.clamp(40, 100));
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|err| fail(format!("Could not encode JPEG: {err}")))?;
    Ok(bytes)
}

pub fn decode_image(bytes: &[u8]) -> AppResult<RgbaImage> {
    image::load_from_memory(bytes)
        .map(|image| image.to_rgba8())
        .map_err(|err| fail(format!("Could not read that image: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_2x_display_maps_onto_physical_pixels() {
        let sel = PxRect {
            x: 10,
            y: 20,
            width: 100,
            height: 50,
        };
        let mapped = map_selection(1920.0, 1080.0, 3840, 2160, sel);
        assert_eq!(
            mapped,
            PxRect {
                x: 20,
                y: 40,
                width: 200,
                height: 100
            }
        );
    }

    #[test]
    fn selection_stays_inside_one_monitor_bitmap() {
        let sel = PxRect {
            x: -20,
            y: 10,
            width: 9_000,
            height: 40,
        };
        let mapped = map_selection(100.0, 50.0, 200, 100, sel);
        assert!(mapped.x >= 0);
        assert!(mapped.x as u32 + mapped.width <= 200);
        assert!(mapped.y as u32 + mapped.height <= 100);
    }

    #[test]
    fn crop_keeps_the_chosen_pixel() {
        let mut image = RgbaImage::new(4, 4);
        image.put_pixel(2, 1, Rgba([10, 20, 30, 255]));
        let cropped = crop(
            &image,
            PxRect {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            },
        )
        .unwrap();
        assert_eq!(cropped.dimensions(), (2, 2));
        assert_eq!(cropped.get_pixel(1, 0).0, [10, 20, 30, 255]);
    }

    #[test]
    fn pixelate_makes_a_block_uniform() {
        let mut image = RgbaImage::new(8, 4);
        for x in 0..8 {
            for y in 0..4 {
                let tone = if x < 4 { 10 + x * 20 } else { 200 };
                image.put_pixel(x, y, Rgba([tone as u8, 0, 0, 255]));
            }
        }
        pixelate(
            &mut image,
            PxRect {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
            4,
        );
        let first = image.get_pixel(0, 0).0;
        for x in 0..4 {
            for y in 0..4 {
                assert_eq!(image.get_pixel(x, y).0, first);
            }
        }
        assert_ne!(image.get_pixel(4, 0).0, first);
    }

    #[test]
    fn blur_softens_a_hard_edge() {
        let mut image = RgbaImage::new(12, 4);
        for x in 0..12 {
            for y in 0..4 {
                let tone = if x < 6 { 0 } else { 255 };
                image.put_pixel(x, y, Rgba([tone, tone, tone, 255]));
            }
        }
        blur(
            &mut image,
            PxRect {
                x: 0,
                y: 0,
                width: 12,
                height: 4,
            },
            2,
        );
        let edge = image.get_pixel(6, 1).0[0];
        assert!(edge > 0 && edge < 255);
        assert_eq!(image.get_pixel(0, 0).0[0], 0);
    }

    #[test]
    fn png_and_jpeg_round_trip_the_bitmap_size() {
        let mut image = RgbaImage::new(6, 3);
        image.put_pixel(1, 1, Rgba([1, 2, 3, 255]));
        let png = encode_png(&image).unwrap();
        let decoded = decode_image(&png).unwrap();
        assert_eq!(decoded.dimensions(), (6, 3));
        assert_eq!(decoded.get_pixel(1, 1).0, [1, 2, 3, 255]);
        let jpeg = encode_jpeg(&image, 90).unwrap();
        let decoded = decode_image(&jpeg).unwrap();
        assert_eq!(decoded.dimensions(), (6, 3));
        assert!(!jpeg.is_empty());
    }
}
