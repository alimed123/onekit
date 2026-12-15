use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use base64::Engine;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use crate::annotate::{self, PxRect};
use crate::error::{fail, shield, AppResult};
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowChoice {
    pub title: String,
    pub app: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionRequest {
    pub path: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub view_width: f64,
    pub view_height: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectRequest {
    pub path: String,
    pub op: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub amount: u32,
}

fn data_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| fail(format!("Could not find OneKit's data folder: {err}")))?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn inside_data(app: &AppHandle, path: &str) -> AppResult<PathBuf> {
    let root = data_dir(app)?;
    let root = root.canonicalize().unwrap_or(root);
    let candidate = PathBuf::from(path);
    if !candidate.is_absolute() {
        return Err(fail("That file path is not usable."));
    }
    let full = candidate
        .canonicalize()
        .map_err(|_| fail("That image is no longer on disk."))?;
    if !full.starts_with(&root) {
        return Err(fail("That file is outside OneKit's data."));
    }
    Ok(full)
}

fn save_png(dir: &Path, image: &RgbaImage) -> AppResult<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.png", Uuid::new_v4()));
    image
        .save(&path)
        .map_err(|err| fail(format!("Could not save the capture: {err}")))?;
    Ok(path)
}

pub fn close_captures(app: &AppHandle) {
    let labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|label| label.starts_with("capture-"))
        .cloned()
        .collect();
    for label in labels {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.close();
        }
    }
}

pub fn restore_main(app: &AppHandle) {
    let restore = app
        .state::<AppState>()
        .capture_restore_main
        .swap(false, Ordering::SeqCst);
    if restore {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

pub fn open_annotate(app: &AppHandle, path: &str) -> AppResult<()> {
    close_captures(app);
    restore_main(app);
    let script = format!(
        "window.__ONEKIT_SURFACE__='annotate';window.__ONEKIT_SHOT__={};",
        serde_json::to_string(path).unwrap_or_else(|_| "\"\"".into())
    );
    if let Some(window) = app.get_webview_window("annotate") {
        let _ = window.eval(&format!(
            "window.__ONEKIT_SHOT__={};window.dispatchEvent(new Event('onekit-shot'));",
            serde_json::to_string(path).unwrap_or_else(|_| "\"\"".into())
        ));
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(app, "annotate", WebviewUrl::App("index.html".into()))
        .title("Annotate")
        .inner_size(1100.0, 760.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .decorations(true)
        .resizable(true)
        .focused(true)
        .initialization_script(script)
        .build()
        .map_err(|err| fail(format!("Could not open the annotation window: {err}")))?;
    Ok(())
}

fn hide_for_capture(app: &AppHandle) {
    let mut restore = false;
    for label in ["main", "launcher", "clipboard"] {
        if let Some(window) = app.get_webview_window(label) {
            if window.is_visible().unwrap_or(false) {
                if label == "main" {
                    restore = true;
                }
                let _ = window.hide();
            }
        }
    }
    app.state::<AppState>()
        .capture_restore_main
        .store(restore, Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(120));
}

#[tauri::command]
pub fn begin_capture(app: AppHandle) -> AppResult<()> {
    begin_overlay(&app, "shot")
}

pub fn begin_overlay(app: &AppHandle, mode: &str) -> AppResult<()> {
    #[cfg(target_os = "macos")]
    if let Err(message) = crate::macos::ensure_screen_recording() {
        let _ = app.emit("onekit-toast", message.clone());
        return Err(fail(message));
    }
    hide_for_capture(app);
    let opened = shield("Screen capture", || open_capture_windows(app, mode));
    if let Err(err) = opened {
        restore_main(app);
        let _ = app.emit("onekit-toast", err.0.clone());
        return Err(err);
    }
    Ok(())
}

fn open_capture_windows(app: &AppHandle, mode: &str) -> AppResult<()> {
    close_captures(app);
    let monitors =
        xcap::Monitor::all().map_err(|err| fail(format!("Could not list monitors: {err}")))?;
    if monitors.is_empty() {
        return Err(fail("No monitors were found."));
    }
    let logical = app
        .get_webview_window("main")
        .and_then(|window| window.available_monitors().ok())
        .unwrap_or_default();
    let dir = data_dir(app)?.join("capture");
    std::fs::create_dir_all(&dir)?;
    let mut opened = 0u32;
    for (index, monitor) in monitors.iter().enumerate() {
        let image = monitor
            .capture_image()
            .map_err(|err| fail(format!("Could not capture a monitor: {err}")))?;
        let path = save_png(&dir, &image)?;
        let (x, y, width, height) = place_overlay(monitor, &image, &logical);
        let payload = serde_json::json!({
            "index": index,
            "path": path.display().to_string(),
            "imageWidth": image.width(),
            "imageHeight": image.height(),
            "mode": mode,
        });
        let script =
            format!("window.__ONEKIT_SURFACE__='capture';window.__ONEKIT_CAPTURE__={payload};");
        WebviewWindowBuilder::new(
            app,
            format!("capture-{index}"),
            WebviewUrl::App("index.html".into()),
        )
        .title("OneKit capture")
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(index == 0)
        .visible(true)
        .position(x, y)
        .inner_size(width, height)
        .initialization_script(script)
        .build()
        .map_err(|err| fail(format!("Could not open the capture overlay: {err}")))?;
        opened += 1;
    }
    if opened == 0 {
        return Err(fail("No monitors were captured."));
    }
    Ok(())
}

fn place_overlay(
    monitor: &xcap::Monitor,
    image: &RgbaImage,
    logical: &[tauri::Monitor],
) -> (f64, f64, f64, f64) {
    let px = monitor.x().unwrap_or(0);
    let py = monitor.y().unwrap_or(0);
    let nearest = logical.iter().min_by_key(|item| {
        let dx = item.position().x as i64 - px as i64;
        let dy = item.position().y as i64 - py as i64;
        dx * dx + dy * dy
    });
    if let Some(item) = nearest {
        let dx = item.position().x as i64 - px as i64;
        let dy = item.position().y as i64 - py as i64;
        if dx * dx + dy * dy < 800 * 800 {
            let scale = item.scale_factor().max(1.0);
            return (
                item.position().x as f64 / scale,
                item.position().y as f64 / scale,
                item.size().width as f64 / scale,
                item.size().height as f64 / scale,
            );
        }
    }
    let scale = monitor.scale_factor().unwrap_or(1.0).max(1.0) as f64;
    (
        px as f64 / scale,
        py as f64 / scale,
        image.width() as f64 / scale,
        image.height() as f64 / scale,
    )
}

#[tauri::command]
pub fn cancel_capture(app: AppHandle) -> AppResult<()> {
    close_captures(&app);
    restore_main(&app);
    Ok(())
}

pub fn crop_region(app: &AppHandle, request: &RegionRequest) -> AppResult<RgbaImage> {
    let source = inside_data(app, &request.path)?;
    let image = image::open(&source)
        .map_err(|err| fail(format!("Could not read the capture: {err}")))?
        .to_rgba8();
    let rect = annotate::map_selection(
        request.view_width,
        request.view_height,
        image.width(),
        image.height(),
        PxRect {
            x: request.x,
            y: request.y,
            width: request.width.max(1),
            height: request.height.max(1),
        },
    );
    annotate::crop(&image, rect)
}

#[tauri::command]
pub fn capture_region(app: AppHandle, request: RegionRequest) -> AppResult<String> {
    let cropped = crop_region(&app, &request)?;
    let path = save_png(&data_dir(&app)?.join("annotate"), &cropped)?;
    let text = path.display().to_string();
    open_annotate(&app, &text)?;
    Ok(text)
}

#[tauri::command]
pub fn capture_window_list() -> AppResult<Vec<WindowChoice>> {
    #[cfg(target_os = "macos")]
    crate::macos::ensure_screen_recording().map_err(fail)?;
    let windows = shield("Listing windows", || {
        xcap::Window::all().map_err(|err| fail(format!("Could not list windows: {err}")))
    })?;
    let mut choices = Vec::new();
    for window in windows {
        let title = window.title().unwrap_or_default();
        let app_name = window.app_name().unwrap_or_default();
        let width = window.width().unwrap_or(0);
        let height = window.height().unwrap_or(0);
        let minimized = window.is_minimized().unwrap_or(false);
        if title.trim().is_empty() || minimized || width < 80 || height < 80 {
            continue;
        }
        if title == "OneKit capture" {
            continue;
        }
        choices.push(WindowChoice {
            title,
            app: app_name,
            width,
            height,
        });
        if choices.len() == 40 {
            break;
        }
    }
    Ok(choices)
}

#[tauri::command]
pub fn capture_window(app: AppHandle, title: String, app_name: String) -> AppResult<String> {
    #[cfg(target_os = "macos")]
    if let Err(message) = crate::macos::ensure_screen_recording() {
        let _ = app.emit("onekit-toast", message.clone());
        return Err(fail(message));
    }
    let windows =
        xcap::Window::all().map_err(|err| fail(format!("Could not list windows: {err}")))?;
    let found = windows.into_iter().find(|window| {
        window.title().ok().as_deref() == Some(title.as_str())
            && (app_name.is_empty() || window.app_name().ok().as_deref() == Some(app_name.as_str()))
    });
    let Some(window) = found else {
        return Err(fail("That window is no longer open."));
    };
    let image = window
        .capture_image()
        .map_err(|err| fail(format!("Could not capture that window: {err}")))?;
    let path = save_png(&data_dir(&app)?.join("annotate"), &image)?;
    let text = path.display().to_string();
    open_annotate(&app, &text)?;
    Ok(text)
}

#[tauri::command]
pub fn read_image_url(app: AppHandle, path: String) -> AppResult<String> {
    let full = inside_data(&app, &path)?;
    let bytes = std::fs::read(&full)?;
    if bytes.len() > 40_000_000 {
        return Err(fail("That image is too large to preview."));
    }
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub fn annotate_effect(app: AppHandle, request: EffectRequest) -> AppResult<String> {
    let source = inside_data(&app, &request.path)?;
    let mut image = image::open(&source)
        .map_err(|err| fail(format!("Could not read the image: {err}")))?
        .to_rgba8();
    let rect = PxRect {
        x: request.x,
        y: request.y,
        width: request.width.max(1),
        height: request.height.max(1),
    };
    match request.op.as_str() {
        "crop" => {
            image = annotate::crop(&image, rect)?;
        }
        "blur" => annotate::blur(&mut image, rect, request.amount.max(1)),
        "pixelate" => annotate::pixelate(&mut image, rect, request.amount.max(2)),
        other => return Err(fail(format!("Unknown annotation \"{other}\"."))),
    }
    let path = save_png(&data_dir(&app)?.join("annotate"), &image)?;
    Ok(path.display().to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub png_base64: String,
    pub dest: String,
    pub format: String,
}

#[tauri::command]
pub fn annotate_export(request: ExportRequest) -> AppResult<String> {
    let bytes = decode_png_payload(&request.png_base64)?;
    let image = annotate::decode_image(&bytes)?;
    let dest = PathBuf::from(&request.dest);
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let encoded = if request.format.eq_ignore_ascii_case("jpg")
        || request.format.eq_ignore_ascii_case("jpeg")
    {
        annotate::encode_jpeg(&image, 92)?
    } else {
        annotate::encode_png(&image)?
    };
    std::fs::write(&dest, encoded)?;
    Ok(dest.display().to_string())
}

#[tauri::command]
pub fn annotate_stage(app: AppHandle, png_base64: String) -> AppResult<String> {
    let bytes = decode_png_payload(&png_base64)?;
    let image = annotate::decode_image(&bytes)?;
    let path = save_png(&data_dir(&app)?.join("annotate"), &image)?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn annotate_copy(state: tauri::State<AppState>, png_base64: String) -> AppResult<()> {
    let bytes = decode_png_payload(&png_base64)?;
    let image = annotate::decode_image(&bytes)?;
    if let Ok(mut ignore) = state.clipboard_ignore.lock() {
        *ignore = Some(crate::clipboard_store::content_hash(
            "image",
            image.as_raw(),
        ));
    }
    crate::platform::write_image(&image).map_err(fail)?;
    Ok(())
}

fn decode_png_payload(payload: &str) -> AppResult<Vec<u8>> {
    let data = payload
        .split_once(',')
        .map(|(_, rest)| rest)
        .unwrap_or(payload);
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|_| fail("The annotation could not be read."))
}
