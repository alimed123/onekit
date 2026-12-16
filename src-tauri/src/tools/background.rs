use std::path::Path;
use std::time::Instant;

use image::{imageops::FilterType, DynamicImage, GrayImage, Luma, RgbaImage};
use sha2::{Digest, Sha256};

use crate::error::{fail, AppResult};

/// U²-Net-p (Qin et al.), the small general model converted by rembg.
/// The file is downloaded on first use and checked against this digest.
pub const MODEL_URL: &str =
    "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";
pub const MODEL_SHA256: &str = "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8";
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
pub struct BgEngine {
    env: Option<ort::environment::Environment>,
    session: Option<ort::session::Session>,
}

/// Intel macOS has no published ONNX Runtime binary, so Cutout is unavailable there.
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub struct BgEngine;

impl Default for BgEngine {
    fn default() -> Self {
        #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
        {
            Self {
                env: None,
                session: None,
            }
        }
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        {
            Self
        }
    }
}

impl BgEngine {
    #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
    pub fn session(&mut self, model: &Path) -> AppResult<&mut ort::session::Session> {
        if self.env.is_none() {
            // ONNX Runtime phones home unless telemetry is turned off.
            let env = ort::init()
                .with_telemetry(false)
                .build()
                .map_err(|err| fail(format!("ONNX Runtime failed to start: {err}")))?;
            env.set_log_level(ort::logging::LogLevel::Warning);
            self.env = Some(env);
        }
        if self.session.is_none() {
            let env = self
                .env
                .clone()
                .ok_or_else(|| fail("ONNX Runtime is not ready."))?;
            let session = ort::session::Session::builder(&env)
                .map_err(|err| fail(format!("Could not configure the model: {err}")))?
                .with_intra_threads(2)
                .map_err(|err| fail(format!("Could not configure the model: {err}")))?
                .commit_from_file(model)
                .map_err(|err| fail(format!("Could not load the background model: {err}")))?;
            self.session = Some(session);
        }
        self.session
            .as_mut()
            .ok_or_else(|| fail("The background model is not loaded."))
    }
}

pub fn sha256_file(path: &Path) -> AppResult<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 65_536];
    loop {
        let read = std::io::Read::read(&mut file, &mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn model_ready(path: &Path) -> bool {
    sha256_file(path).ok().as_deref() == Some(MODEL_SHA256)
}

pub async fn download_model(
    dest: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> AppResult<()> {
    if model_ready(dest) {
        let bytes = std::fs::metadata(dest)?.len();
        on_progress(bytes, Some(bytes));
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let client = reqwest::Client::builder()
        .user_agent("OneKit/0.1.0")
        .timeout(std::time::Duration::from_secs(180))
        .build()?;
    let response = client
        .get(MODEL_URL)
        .send()
        .await
        .map_err(|err| fail(format!("Could not download the model: {err}")))?;
    if !response.status().is_success() {
        return Err(fail(format!(
            "Could not download the model (HTTP {}).",
            response.status()
        )));
    }
    let total = response.content_length();
    let partial = dest.with_extension("onnx.partial");
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut received = 0_u64;
    let mut stream = response.bytes_stream();
    let mut last_emit = Instant::now();
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| fail(format!("The download stopped: {err}")))?;
        file.write_all(&chunk).await?;
        received += chunk.len() as u64;
        if last_emit.elapsed() > std::time::Duration::from_millis(80) {
            on_progress(received, total);
            last_emit = Instant::now();
        }
    }
    file.flush().await?;
    drop(file);
    on_progress(received, total.or(Some(received)));
    let digest = sha256_file(&partial)?;
    if digest != MODEL_SHA256 {
        let _ = std::fs::remove_file(&partial);
        return Err(fail(
            "The downloaded model did not match its checksum, so it was discarded.",
        ));
    }
    std::fs::rename(&partial, dest)?;
    Ok(())
}

struct Plane {
    width: u32,
    height: u32,
    pixels: Vec<f32>,
}

pub fn preprocess(image: &DynamicImage) -> Vec<f32> {
    let resized = image.resize_exact(320, 320, FilterType::Lanczos3).to_rgb8();
    let mut peak = 1_u8;
    for pixel in resized.pixels() {
        peak = peak.max(pixel[0]).max(pixel[1]).max(pixel[2]);
    }
    let peak = f32::from(peak).max(1.0);
    let mut data = vec![0.0_f32; 3 * 320 * 320];
    for (index, pixel) in resized.pixels().enumerate() {
        for channel in 0..3 {
            let value = f32::from(pixel[channel]) / peak;
            data[channel * 320 * 320 + index] = (value - MEAN[channel]) / STD[channel];
        }
    }
    data
}

fn extract_plane(shape: &[i64], values: &[f32]) -> AppResult<Plane> {
    let (height, width) = match shape {
        [_, _, height, width] | [_, height, width] | [height, width] => (*height, *width),
        other => {
            return Err(fail(format!("Unexpected mask shape {other:?}.")));
        }
    };
    if height <= 0 || width <= 0 {
        return Err(fail("The model returned an empty mask."));
    }
    let height = height as usize;
    let width = width as usize;
    let needed = height * width;
    if values.len() < needed {
        return Err(fail("The model returned a mask that is too small."));
    }
    Ok(Plane {
        width: width as u32,
        height: height as u32,
        pixels: values[..needed].to_vec(),
    })
}

fn plane_to_mask(plane: &Plane) -> GrayImage {
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    for value in &plane.pixels {
        min = min.min(*value);
        max = max.max(*value);
    }
    let span = max - min;
    let mut image = GrayImage::new(plane.width, plane.height);
    for (index, value) in plane.pixels.iter().enumerate() {
        let normalized = if span < 1e-6 {
            0.0
        } else {
            ((value - min) / span).clamp(0.0, 1.0)
        };
        image.put_pixel(
            (index as u32) % plane.width,
            (index as u32) / plane.width,
            Luma([(normalized * 255.0).round() as u8]),
        );
    }
    image
}

pub fn apply_mask(image: &DynamicImage, mask: &GrayImage) -> RgbaImage {
    let mut rgba = image.to_rgba8();
    let mask = image::imageops::resize(mask, rgba.width(), rgba.height(), FilterType::Triangle);
    for (pixel, sample) in rgba.pixels_mut().zip(mask.pixels()) {
        pixel[3] = ((u16::from(pixel[3]) * u16::from(sample[0])) / 255) as u8;
    }
    rgba
}

pub struct CutoutMeta {
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
}

pub fn remove_background(
    engine: &mut BgEngine,
    model: &Path,
    input: &Path,
    output: &Path,
) -> AppResult<CutoutMeta> {
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        let _ = (engine, model, input, output);
        return Err(fail(
            "Cutout on macOS needs Apple silicon. This Intel build does not include the model runtime.",
        ));
    }
    #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
    {
        let started = Instant::now();
        let image = crate::tools::convert::open_image(input)?;
        let data = preprocess(&image);
        let plane = {
            let session = engine.session(model)?;
            let tensor =
                ort::value::TensorRef::from_array_view(([1_usize, 3, 320, 320], data.as_slice()))
                    .map_err(|err| fail(format!("Could not prepare the image: {err}")))?;
            let outputs = session
                .run(ort::inputs![tensor])
                .map_err(|err| fail(format!("The model failed: {err}")))?;
            let (shape, values) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|err| fail(format!("Unexpected model output: {err}")))?;
            extract_plane(shape, values)?
        };
        let mask = plane_to_mask(&plane);
        let cutout = apply_mask(&image, &mask);
        if let Some(parent) = output.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        cutout
            .save(output)
            .map_err(|err| fail(format!("Could not save the cutout: {err}")))?;
        Ok(CutoutMeta {
            width: cutout.width(),
            height: cutout.height(),
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn preprocess_has_the_model_shape() {
        let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, Rgba([20, 80, 140, 255])));
        let data = preprocess(&image);
        assert_eq!(data.len(), 3 * 320 * 320);
        assert!(data.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn mask_replaces_alpha() {
        let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 2, Rgba([10, 20, 30, 255])));
        let mut mask = GrayImage::new(2, 1);
        mask.put_pixel(0, 0, Luma([0]));
        mask.put_pixel(1, 0, Luma([255]));
        let cutout = apply_mask(&image, &mask);
        assert_eq!(cutout.get_pixel(0, 0)[3], 0);
        assert_eq!(cutout.get_pixel(3, 0)[3], 255);
    }

    #[test]
    fn checksum_constant_is_well_formed() {
        assert_eq!(MODEL_SHA256.len(), 64);
        assert!(MODEL_SHA256.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
    #[test]
    fn removes_a_subject_when_the_model_is_cached() {
        let model = std::path::Path::new("/tmp/onekit-models/u2netp.onnx");
        if !model.is_file() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("subject.png");
        let output = dir.path().join("cutout.png");
        let mut image = RgbaImage::from_pixel(240, 320, Rgba([64, 132, 186, 255]));
        for y in 40..280 {
            for x in 70..180 {
                image.put_pixel(x, y, Rgba([214, 176, 142, 255]));
            }
        }
        image.save(&input).unwrap();
        let mut engine = BgEngine::default();
        let meta = remove_background(&mut engine, model, &input, &output).expect("inference");
        assert_eq!((meta.width, meta.height), (240, 320));
        let cutout = image::open(&output).unwrap().to_rgba8();
        let transparent = cutout.pixels().filter(|pixel| pixel[3] < 16).count();
        let kept = cutout.pixels().filter(|pixel| pixel[3] > 200).count();
        assert!(
            transparent > 500,
            "expected background to drop, transparent={transparent}"
        );
        assert!(kept > 500, "expected a subject to remain, kept={kept}");
    }
}
