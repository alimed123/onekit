use std::path::Path;

use image::RgbImage;
use serde::Serialize;

use crate::error::{fail, AppResult};
use crate::tools::convert::open_image;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorValue {
    pub hex: String,
    pub rgb: [u8; 3],
    pub hsl: [f64; 3],
    pub oklch: [f64; 3],
}

pub fn parse_color(input: &str) -> AppResult<ColorValue> {
    let text = input.trim();
    if text.is_empty() {
        return Err(fail("Enter a color."));
    }
    let lower = text.to_ascii_lowercase();
    let rgb = if hex_like(text) {
        parse_hex(text)?
    } else if let Some(inner) = function_body(&lower, "rgb") {
        parse_rgb(&inner)?
    } else if let Some(inner) = function_body(&lower, "hsl") {
        hsl_to_rgb(parse_hsl(&inner)?)?
    } else if let Some(inner) = function_body(&lower, "oklch") {
        let (l, c, h) = parse_oklch(&inner)?;
        oklch_to_rgb(l, c, h)
    } else {
        return Err(fail("Use hex, rgb(), hsl(), or oklch()."));
    };
    Ok(from_rgb(rgb))
}

pub fn palette(path: &Path, count: u32) -> AppResult<Vec<String>> {
    let count = count.clamp(3, 8) as usize;
    let image = open_image(path)?.resize(160, 160, image::imageops::FilterType::Triangle);
    let rgb = image.to_rgb8();
    Ok(quantize(&rgb, count))
}

fn from_rgb(rgb: [u8; 3]) -> ColorValue {
    ColorValue {
        hex: format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]),
        hsl: rgb_to_hsl(rgb),
        oklch: rgb_to_oklch(rgb),
        rgb,
    }
}

fn hex_like(text: &str) -> bool {
    let bare = text.trim_start_matches('#');
    matches!(bare.len(), 3 | 4 | 6 | 8) && bare.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn parse_hex(text: &str) -> AppResult<[u8; 3]> {
    let bare = text.trim().trim_start_matches('#');
    let expanded = if bare.len() == 3 || bare.len() == 4 {
        let chars: Vec<char> = bare.chars().collect();
        format!(
            "{}{}{}{}{}{}",
            chars[0], chars[0], chars[1], chars[1], chars[2], chars[2]
        )
    } else {
        bare.chars().take(6).collect()
    };
    let value = u32::from_str_radix(&expanded, 16).map_err(|_| fail("Use a color like #E07A3D."))?;
    Ok([
        ((value >> 16) & 255) as u8,
        ((value >> 8) & 255) as u8,
        (value & 255) as u8,
    ])
}

fn function_body(text: &str, name: &str) -> Option<String> {
    let rest = text.trim().strip_prefix(name)?.trim().strip_prefix('(')?;
    let inner = rest.strip_suffix(')')?.trim();
    Some(inner.to_string())
}

fn numbers(input: &str) -> AppResult<Vec<f64>> {
    let cleaned = input.replace('%', "");
    let parts: Vec<&str> = cleaned
        .split(|ch: char| ch == ',' || ch.is_whitespace() || ch == '/')
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Err(fail("That color is missing its numbers."));
    }
    parts
        .into_iter()
        .map(|part| {
            part.parse::<f64>()
                .map_err(|_| fail(format!("\"{part}\" is not a number.")))
        })
        .collect()
}

fn parse_rgb(input: &str) -> AppResult<[u8; 3]> {
    let values = numbers(input)?;
    if values.len() < 3 {
        return Err(fail("rgb() needs three numbers."));
    }
    Ok([
        channel(values[0])?,
        channel(values[1])?,
        channel(values[2])?,
    ])
}

fn channel(value: f64) -> AppResult<u8> {
    if !(0.0..=255.0).contains(&value) {
        return Err(fail("RGB channels must be between 0 and 255."));
    }
    Ok(value.round() as u8)
}

fn parse_hsl(input: &str) -> AppResult<(f64, f64, f64)> {
    let values = numbers(input)?;
    if values.len() < 3 {
        return Err(fail("hsl() needs hue, saturation, and lightness."));
    }
    Ok((values[0], values[1] / 100.0, values[2] / 100.0))
}

fn parse_oklch(input: &str) -> AppResult<(f64, f64, f64)> {
    let values = numbers(input)?;
    if values.len() < 3 {
        return Err(fail("oklch() needs lightness, chroma, and hue."));
    }
    let lightness = if values[0] > 1.0 { values[0] / 100.0 } else { values[0] };
    Ok((lightness, values[1], values[2]))
}

fn hsl_to_rgb((h, s, l): (f64, f64, f64)) -> AppResult<[u8; 3]> {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h {
        value if value < 60.0 => (c, x, 0.0),
        value if value < 120.0 => (x, c, 0.0),
        value if value < 180.0 => (0.0, c, x),
        value if value < 240.0 => (0.0, x, c),
        value if value < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Ok([
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    ])
}

fn rgb_to_hsl(rgb: [u8; 3]) -> [f64; 3] {
    let r = f64::from(rgb[0]) / 255.0;
    let g = f64::from(rgb[1]) / 255.0;
    let b = f64::from(rgb[2]) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    if (max - min) < 1e-9 {
        return [0.0, 0.0, lightness * 100.0];
    }
    let delta = max - min;
    let saturation = if lightness > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let hue = if (max - r).abs() < 1e-9 {
        (g - b) / delta + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-9 {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    [hue * 60.0, saturation * 100.0, lightness * 100.0]
}

fn srgb_to_linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(channel: f64) -> u8 {
    let channel = channel.clamp(0.0, 1.0);
    let encoded = if channel <= 0.0031308 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

fn rgb_to_oklch(rgb: [u8; 3]) -> [f64; 3] {
    let r = srgb_to_linear(f64::from(rgb[0]) / 255.0);
    let g = srgb_to_linear(f64::from(rgb[1]) / 255.0);
    let b = srgb_to_linear(f64::from(rgb[2]) / 255.0);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let lightness = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    let chroma = (a * a + b * b).sqrt();
    let mut hue = b.atan2(a).to_degrees();
    if hue < 0.0 {
        hue += 360.0;
    }
    [lightness, chroma, hue]
}

fn oklch_to_rgb(lightness: f64, chroma: f64, hue: f64) -> [u8; 3] {
    let hue = hue.to_radians();
    let a = chroma * hue.cos();
    let b = chroma * hue.sin();
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        linear_to_srgb(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        linear_to_srgb(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        linear_to_srgb(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s),
    ]
}

fn quantize(image: &RgbImage, count: usize) -> Vec<String> {
    let pixels: Vec<[u8; 3]> = image.pixels().map(|pixel| pixel.0).collect();
    if pixels.is_empty() {
        return Vec::new();
    }
    let count = count.min(pixels.len());
    let mut centers: Vec<[f32; 3]> = (0..count)
        .map(|index| {
            let pixel = pixels[(index * pixels.len()) / count];
            [f32::from(pixel[0]), f32::from(pixel[1]), f32::from(pixel[2])]
        })
        .collect();
    let mut assignment = vec![0_usize; pixels.len()];
    for _ in 0..8 {
        for (pixel, slot) in pixels.iter().zip(assignment.iter_mut()) {
            let mut best = 0;
            let mut best_distance = f32::MAX;
            for (index, center) in centers.iter().enumerate() {
                let distance = (center[0] - f32::from(pixel[0])).powi(2)
                    + (center[1] - f32::from(pixel[1])).powi(2)
                    + (center[2] - f32::from(pixel[2])).powi(2);
                if distance < best_distance {
                    best_distance = distance;
                    best = index;
                }
            }
            *slot = best;
        }
        let mut sums = vec![[0.0_f32; 3]; count];
        let mut totals = vec![0.0_f32; count];
        for (pixel, slot) in pixels.iter().zip(assignment.iter()) {
            sums[*slot][0] += f32::from(pixel[0]);
            sums[*slot][1] += f32::from(pixel[1]);
            sums[*slot][2] += f32::from(pixel[2]);
            totals[*slot] += 1.0;
        }
        for index in 0..count {
            if totals[index] > 0.0 {
                centers[index] = [
                    sums[index][0] / totals[index],
                    sums[index][1] / totals[index],
                    sums[index][2] / totals[index],
                ];
            }
        }
    }
    let mut populations = vec![0_usize; count];
    for slot in &assignment {
        populations[*slot] += 1;
    }
    let mut order: Vec<usize> = (0..count).filter(|index| populations[*index] > 0).collect();
    order.sort_by_key(|index| std::cmp::Reverse(populations[*index]));
    order
        .into_iter()
        .map(|index| {
            format!(
                "#{:02x}{:02x}{:02x}",
                centers[index][0].round() as u8,
                centers[index][1].round() as u8,
                centers[index][2].round() as u8
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn red_converts_across_spaces() {
        let color = parse_color("#ff0000").unwrap();
        assert_eq!(color.rgb, [255, 0, 0]);
        assert!((color.hsl[0] - 0.0).abs() < 0.1);
        assert!((color.hsl[1] - 100.0).abs() < 0.1);
        assert!((color.hsl[2] - 50.0).abs() < 0.1);
        assert!((color.oklch[0] - 0.628).abs() < 0.03);
        assert!((color.oklch[2] - 29.0).abs() < 2.0);
        let parsed = parse_color("rgb(224, 122, 61)").unwrap();
        assert_eq!(parsed.hex, "#e07a3d");
        let from_hsl = parse_color("hsl(0, 100%, 50%)").unwrap();
        assert_eq!(from_hsl.rgb, [255, 0, 0]);
    }

    #[test]
    fn palette_finds_the_dominant_colors() {
        let mut image = RgbImage::new(20, 20);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = if x < 15 { Rgb([200, 40, 40]) } else { Rgb([20, 40, 180]) };
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("swatch.png");
        image.save(&path).unwrap();
        let colors = palette(&path, 3).unwrap();
        assert!(colors[0].starts_with("#c"));
        assert!(colors.iter().any(|color| color.starts_with("#1") || color.starts_with("#2")));
    }
}
