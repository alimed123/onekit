use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::annotate;
use crate::error::{fail, AppResult};
use crate::license;
use crate::platform;
use crate::settings;
use crate::shot::{self, RegionRequest};
use crate::AppState;

const LANGUAGE: &str = "ocr.language";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrLanguage {
    pub tag: String,
    pub name: String,
}

#[tauri::command]
pub fn ocr_languages(app: AppHandle) -> AppResult<Vec<OcrLanguage>> {
    let _ = with_saved(&app);
    languages().map_err(fail)
}

#[tauri::command]
pub fn ocr_set_language(app: AppHandle, tag: String) -> AppResult<()> {
    let tag = tag.trim().to_string();
    with_db(&app, |conn| settings::set(conn, LANGUAGE, &tag))
}

#[tauri::command]
pub fn begin_ocr(app: AppHandle) -> AppResult<()> {
    require_pro(&app)?;
    shot::begin_overlay(&app, "ocr")
}

#[tauri::command]
pub fn ocr_region(app: AppHandle, request: RegionRequest) -> AppResult<String> {
    require_pro(&app)?;
    let image = shot::crop_region(&app, &request)?;
    let bytes = annotate::encode_png(&image)?;
    let text = finish(&app, &bytes)?;
    shot::close_captures(&app);
    shot::restore_main(&app);
    Ok(text)
}

#[tauri::command]
pub fn ocr_file(app: AppHandle, path: String) -> AppResult<String> {
    require_pro(&app)?;
    let source = std::path::PathBuf::from(&path);
    if !source.is_file() {
        return Err(fail("Choose an image file."));
    }
    let bytes =
        std::fs::read(&source).map_err(|err| fail(format!("Could not read that image: {err}")))?;
    finish(&app, &bytes)
}

#[tauri::command]
pub fn ocr_clipboard(app: AppHandle) -> AppResult<String> {
    require_pro(&app)?;
    let image = platform::clipboard_image().map_err(fail)?;
    let bytes = annotate::encode_png(&image)?;
    finish(&app, &bytes)
}

fn finish(app: &AppHandle, bytes: &[u8]) -> AppResult<String> {
    let tag = with_saved(app);
    let text = recognize_png(bytes, &tag).map_err(fail)?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(fail("No text was recognized."));
    }
    platform::write_text(&text).map_err(fail)?;
    let _ = app.emit(
        "onekit-note",
        format!("Copied {} characters", text.chars().count()),
    );
    let _ = app.emit("onekit-ocr-text", text.clone());
    Ok(text)
}

fn with_saved(app: &AppHandle) -> String {
    with_db(app, |conn| {
        settings::get(conn, LANGUAGE).map(|value| value.unwrap_or_default())
    })
    .unwrap_or_default()
}

fn require_pro(app: &AppHandle) -> AppResult<()> {
    let unlocked = with_db(app, license::unlocked)?;
    if unlocked {
        Ok(())
    } else {
        Err(fail(
            "OCR is a OneKit Pro tool. Open License to see the trial or paste a key. The rest of OneKit stays available.",
        ))
    }
}

fn with_db<T>(
    app: &AppHandle,
    f: impl FnOnce(&rusqlite::Connection) -> AppResult<T>,
) -> AppResult<T> {
    let state = app.state::<AppState>();
    let conn = state
        .db
        .lock()
        .map_err(|_| fail("OneKit couldn't lock its database."))?;
    f(&conn)
}

#[cfg(windows)]
fn languages() -> Result<Vec<OcrLanguage>, String> {
    use windows::Globalization::Language;
    use windows::Media::Ocr::OcrEngine;
    let list = OcrEngine::AvailableRecognizerLanguages().map_err(|err| err.to_string())?;
    let count = list.Size().map_err(|err| err.to_string())?;
    let mut out = Vec::new();
    for index in 0..count {
        let language: Language = list.GetAt(index).map_err(|err| err.to_string())?;
        out.push(OcrLanguage {
            tag: language
                .LanguageTag()
                .map_err(|err| err.to_string())?
                .to_string_lossy(),
            name: language
                .DisplayName()
                .map_err(|err| err.to_string())?
                .to_string_lossy(),
        });
    }
    Ok(out)
}

#[cfg(windows)]
fn recognize_png(bytes: &[u8], tag: &str) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    let stream = InMemoryRandomAccessStream::new().map_err(|err| err.to_string())?;
    let output = stream.GetOutputStreamAt(0).map_err(|err| err.to_string())?;
    let writer = DataWriter::CreateDataWriter(&output).map_err(|err| err.to_string())?;
    writer.WriteBytes(bytes).map_err(|err| err.to_string())?;
    writer
        .StoreAsync()
        .map_err(|err| err.to_string())?
        .join()
        .map_err(|err| err.to_string())?;
    writer.DetachStream().map_err(|err| err.to_string())?;
    let _ = output;
    stream.Seek(0).map_err(|err| err.to_string())?;
    let decoder = BitmapDecoder::CreateAsync(&stream)
        .map_err(|err| err.to_string())?
        .join()
        .map_err(|err| err.to_string())?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|err| err.to_string())?
        .join()
        .map_err(|err| err.to_string())?;
    let engine = if tag.is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages()
    } else {
        let language =
            Language::CreateLanguage(&HSTRING::from(tag)).map_err(|err| err.to_string())?;
        OcrEngine::TryCreateFromLanguage(&language)
    }
    .map_err(|err| err.to_string())?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|err| err.to_string())?
        .join()
        .map_err(|err| err.to_string())?;
    let lines = result.Lines().map_err(|err| err.to_string())?;
    let count = lines.Size().map_err(|err| err.to_string())?;
    let mut text = Vec::new();
    for index in 0..count {
        let line = lines.GetAt(index).map_err(|err| err.to_string())?;
        text.push(
            line.Text()
                .map_err(|err| err.to_string())?
                .to_string_lossy(),
        );
    }
    Ok(text.join("\n"))
}

#[cfg(target_os = "macos")]
fn languages() -> Result<Vec<OcrLanguage>, String> {
    crate::macos::ocr_languages().map(|items| {
        items
            .into_iter()
            .map(|(tag, name)| OcrLanguage { tag, name })
            .collect()
    })
}

#[cfg(target_os = "macos")]
fn recognize_png(bytes: &[u8], tag: &str) -> Result<String, String> {
    crate::macos::ocr_png(bytes, tag)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn languages() -> Result<Vec<OcrLanguage>, String> {
    match std::process::Command::new("tesseract")
        .arg("--list-langs")
        .output()
    {
        Ok(output) => {
            let listing = String::from_utf8_lossy(&output.stdout);
            let mut out = Vec::new();
            for line in listing.lines().skip(1) {
                let tag = line.trim();
                if !tag.is_empty() {
                    out.push(OcrLanguage {
                        tag: tag.to_string(),
                        name: format!("{tag} (Tesseract)"),
                    });
                }
            }
            if out.is_empty() {
                Ok(vec![OcrLanguage {
                    tag: "eng".into(),
                    name: "English (Tesseract)".into(),
                }])
            } else {
                Ok(out)
            }
        }
        Err(_) => Ok(Vec::new()),
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn recognize_png(bytes: &[u8], tag: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("onekit-ocr-{}.png", uuid::Uuid::new_v4()));
    std::fs::write(&path, bytes).map_err(|err| err.to_string())?;
    let language = if tag.is_empty() { "eng" } else { tag };
    let output = std::process::Command::new("tesseract")
        .arg(&path)
        .arg("stdout")
        .arg("-l")
        .arg(language)
        .output();
    let _ = std::fs::remove_file(&path);
    match output {
        Ok(output) if output.status.success() => Ok(String::from_utf8_lossy(&output.stdout).to_string()),
        Ok(output) => Err(format!(
            "Tesseract could not read this image. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(_) => Err(
            "Text recognition on this computer uses Windows OCR. The tesseract command is not installed here."
                .into(),
        ),
    }
}
