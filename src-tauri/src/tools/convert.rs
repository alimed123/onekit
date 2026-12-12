use std::path::{Path, PathBuf};

use image::codecs::bmp::BmpEncoder;
use image::codecs::gif::GifEncoder;
use image::codecs::ico::IcoEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageReader, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::error::{fail, AppResult};
use crate::tools::unique_path;

const MAX_BYTES: u64 = 80 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormatKind {
    Png,
    Jpeg,
    Webp,
    Bmp,
    Ico,
    Gif,
}

impl ImageFormatKind {
    pub fn parse(value: &str) -> AppResult<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::Webp),
            "bmp" => Ok(Self::Bmp),
            "ico" => Ok(Self::Ico),
            "gif" => Ok(Self::Gif),
            "avif" => Err(fail(
                "AVIF is not in this build. Use PNG, JPEG, WebP, BMP, ICO, or GIF.",
            )),
            other => Err(fail(format!("\"{other}\" is not a supported image format."))),
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Gif => "gif",
        }
    }

}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub inputs: Vec<String>,
    pub output_dir: String,
    pub format: String,
    pub quality: u8,
    #[serde(default)]
    pub max_width: Option<u32>,
    #[serde(default)]
    pub max_height: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertedFile {
    pub input: String,
    pub output: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    pub preview_width: u32,
    pub preview_height: u32,
}

pub fn open_image(path: &Path) -> AppResult<DynamicImage> {
    let meta = std::fs::metadata(path).map_err(|err| {
        fail(format!("Could not open {}: {err}", path.display()))
    })?;
    if meta.len() > MAX_BYTES {
        return Err(fail("That image is larger than 80 MB."));
    }
    let file = std::fs::File::open(path)?;
    let reader = ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .map_err(|err| fail(format!("Could not read {}: {err}", path.display())))?;
    let image = reader
        .decode()
        .map_err(|err| fail(format!("Could not decode {}: {err}", path.display())))?;
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels > MAX_PIXELS {
        return Err(fail(
            "That image is larger than 40 megapixels. Resize it first.",
        ));
    }
    Ok(image)
}

pub fn fit(image: DynamicImage, max_width: Option<u32>, max_height: Option<u32>) -> DynamicImage {
    let width = image.width();
    let height = image.height();
    let mut scale = 1.0_f32;
    if let Some(limit) = max_width.filter(|value| *value > 0 && *value < width) {
        scale = scale.min(limit as f32 / width as f32);
    }
    if let Some(limit) = max_height.filter(|value| *value > 0 && *value < height) {
        scale = scale.min(limit as f32 / height as f32);
    }
    if scale >= 1.0 {
        return image;
    }
    let next_width = ((width as f32 * scale).round() as u32).max(1);
    let next_height = ((height as f32 * scale).round() as u32).max(1);
    image.resize(next_width, next_height, image::imageops::FilterType::Lanczos3)
}

pub fn encode(kind: ImageFormatKind, image: &DynamicImage, quality: u8) -> AppResult<Vec<u8>> {
    let quality = quality.clamp(1, 100);
    let mut bytes = Vec::new();
    match kind {
        ImageFormatKind::Jpeg => {
            let rgb = image.to_rgb8();
            let encoder = JpegEncoder::new_with_quality(&mut bytes, quality);
            encoder.write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        ImageFormatKind::Png => {
            let rgba = image.to_rgba8();
            let encoder =
                PngEncoder::new_with_quality(&mut bytes, CompressionType::Default, FilterType::Adaptive);
            encoder.write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
        ImageFormatKind::Webp => {
            let rgba = image.to_rgba8();
            if quality >= 100 {
                let encoder = WebPEncoder::new_lossless(&mut bytes);
                encoder.write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    ExtendedColorType::Rgba8,
                )?;
            } else {
                encode_webp_lossy(&mut bytes, &rgba, quality)?;
            }
        }
        ImageFormatKind::Bmp => {
            let rgb = image.to_rgb8();
            let encoder = BmpEncoder::new(&mut bytes);
            encoder.write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        ImageFormatKind::Gif => {
            let rgba = image.to_rgba8();
            let encoder = GifEncoder::new(&mut bytes);
            encoder.write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
        ImageFormatKind::Ico => {
            let icon = square_icon(image);
            let encoder = IcoEncoder::new(&mut bytes);
            encoder.write_image(icon.as_raw(), icon.width(), icon.height(), ExtendedColorType::Rgba8)?;
        }
    }
    Ok(bytes)
}

fn encode_webp_lossy(bytes: &mut Vec<u8>, image: &RgbaImage, quality: u8) -> AppResult<()> {
    let mut encoder = image_webp::WebPEncoder::new(&mut *bytes);
    let mut params = image_webp::EncoderParams::default();
    params.use_lossy = true;
    params.lossy_quality = quality;
    encoder.set_params(params);
    encoder
        .encode(
            image.as_raw(),
            image.width(),
            image.height(),
            image_webp::ColorType::Rgba8,
        )
        .map_err(|err| fail(format!("Could not encode WebP: {err}")))?;
    Ok(())
}

fn square_icon(image: &DynamicImage) -> RgbaImage {
    let rgba = image.to_rgba8();
    let edge = 256_u32;
    let scale = (edge as f32 / u32::max(rgba.width(), rgba.height()) as f32).min(1.0);
    let next_width = ((rgba.width() as f32 * scale).round() as u32).max(1);
    let next_height = ((rgba.height() as f32 * scale).round() as u32).max(1);
    let resized = image::imageops::resize(
        &rgba,
        next_width,
        next_height,
        image::imageops::FilterType::Lanczos3,
    );
    let mut canvas = RgbaImage::from_pixel(edge, edge, Rgba([0, 0, 0, 0]));
    let x = (edge - resized.width()) / 2;
    let y = (edge - resized.height()) / 2;
    image::imageops::overlay(&mut canvas, &resized, i64::from(x), i64::from(y));
    canvas
}

pub fn convert_all(request: &ConvertRequest) -> AppResult<Vec<ConvertedFile>> {
    if request.inputs.is_empty() {
        return Err(fail("Drop at least one image."));
    }
    let kind = ImageFormatKind::parse(&request.format)?;
    let output_dir = PathBuf::from(&request.output_dir);
    std::fs::create_dir_all(&output_dir)
        .map_err(|err| fail(format!("Could not create the output folder: {err}")))?;
    let mut results = Vec::new();
    for input in &request.inputs {
        let path = PathBuf::from(input);
        let converted = convert_one(&path, &output_dir, kind, request);
        results.push(converted);
    }
    Ok(results)
}

fn convert_one(
    input: &Path,
    output_dir: &Path,
    kind: ImageFormatKind,
    request: &ConvertRequest,
) -> ConvertedFile {
    let fail_file = |message: String| ConvertedFile {
        input: input.display().to_string(),
        output: String::new(),
        bytes: 0,
        width: 0,
        height: 0,
        error: Some(message),
    };
    let image = match open_image(input) {
        Ok(image) => image,
        Err(err) => return fail_file(err.0),
    };
    let image = fit(image, request.max_width, request.max_height);
    let stem = input
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("image");
    let file_name = format!("{stem}.{}", kind.extension());
    let mut output = unique_path(output_dir, &file_name);
    if output == input {
        output = unique_path(output_dir, &format!("{stem}-converted.{}", kind.extension()));
    }
    let bytes = match encode(kind, &image, request.quality) {
        Ok(bytes) => bytes,
        Err(err) => return fail_file(err.0),
    };
    if let Err(err) = std::fs::write(&output, &bytes) {
        return fail_file(format!("Could not write {}: {err}", output.display()));
    }
    ConvertedFile {
        input: input.display().to_string(),
        output: output.display().to_string(),
        bytes: bytes.len() as u64,
        width: image.width(),
        height: image.height(),
        error: None,
    }
}

pub fn preview(path: &Path, max_edge: u32) -> AppResult<Preview> {
    let image = open_image(path)?;
    let width = image.width();
    let height = image.height();
    let max_edge = max_edge.clamp(64, 2000);
    let fitted = fit(image, Some(max_edge), Some(max_edge));
    let rgba = fitted.to_rgba8();
    let transparent = rgba.pixels().any(|pixel| pixel[3] < 255);
    let (mime, bytes) = if transparent {
        ("image/png", encode(ImageFormatKind::Png, &fitted, 100)?)
    } else {
        ("image/jpeg", encode(ImageFormatKind::Jpeg, &fitted, 82)?)
    };
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Preview {
        data_url: format!("data:{mime};base64,{encoded}"),
        width,
        height,
        preview_width: fitted.width(),
        preview_height: fitted.height(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn sample() -> DynamicImage {
        let mut image = RgbImage::new(16, 10);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([x as u8 * 12, y as u8 * 20, 40]);
        }
        DynamicImage::ImageRgb8(image)
    }

    #[test]
    fn encodes_everyday_formats_and_strips_exif() {
        let image = sample();
        for kind in [
            ImageFormatKind::Png,
            ImageFormatKind::Jpeg,
            ImageFormatKind::Webp,
            ImageFormatKind::Bmp,
            ImageFormatKind::Gif,
            ImageFormatKind::Ico,
        ] {
            let bytes = encode(kind, &image, 80).unwrap();
            assert!(!bytes.is_empty(), "{kind:?}");
            let decoded = image::load_from_memory(&bytes).unwrap();
            if kind == ImageFormatKind::Ico {
                assert_eq!(decoded.width(), 256);
            } else if kind != ImageFormatKind::Gif {
                assert!(decoded.width() >= 1);
            }
        }

        let jpeg = encode(ImageFormatKind::Jpeg, &image, 85).unwrap();
        let mut marked = vec![0xFF, 0xD8, 0xFF, 0xE1];
        let payload = b"Exif\0\0FAKE_EXIF_ONEKIT";
        let len = (payload.len() + 2) as u16;
        marked.extend_from_slice(&len.to_be_bytes());
        marked.extend_from_slice(payload);
        marked.extend_from_slice(&jpeg[2..]);
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("marked.jpg");
        std::fs::write(&source, marked).unwrap();
        let request = ConvertRequest {
            inputs: vec![source.display().to_string()],
            output_dir: dir.path().display().to_string(),
            format: "jpg".into(),
            quality: 80,
            max_width: Some(8),
            max_height: None,
        };
        let converted = convert_all(&request).unwrap();
        assert!(converted[0].error.is_none());
        assert_eq!(converted[0].width, 8);
        let output = std::fs::read(&converted[0].output).unwrap();
        assert!(!output.windows(b"FAKE_EXIF_ONEKIT".len()).any(|window| window == b"FAKE_EXIF_ONEKIT"));
    }
}
