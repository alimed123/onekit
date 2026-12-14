use std::path::PathBuf;
use std::sync::MutexGuard;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{self, HomeSnapshot, Note, NoteDraft, NoteSummary, Project, Task, TaskDraft};
use crate::schedule;
use crate::error::{fail, shield, AppResult};
use crate::tools::{self, background, color, convert, dev, pdf, qr, units};
use crate::AppState;

fn db<'a>(state: &'a State<AppState>) -> AppResult<MutexGuard<'a, rusqlite::Connection>> {
    state
        .db
        .lock()
        .map_err(|_| fail("OneKit couldn't lock its database. Try that again."))
}

fn remember(state: &State<AppState>, path: &str, kind: &str, label: &str) {
    if let Ok(conn) = state.db.lock() {
        let _ = db::touch_recent(&conn, path, kind, label);
    }
}

fn label_from_path(path: &str) -> String {
    PathBuf::from(path)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("File")
        .to_string()
}

#[tauri::command]
pub fn home_snapshot(state: State<AppState>) -> AppResult<HomeSnapshot> {
    let conn = db(&state)?;
    db::home_snapshot(&conn, &db::today_string())
}

#[tauri::command]
pub fn notes_list(
    state: State<AppState>,
    folder_id: Option<String>,
    query: Option<String>,
    tag: Option<String>,
) -> AppResult<Vec<NoteSummary>> {
    let conn = db(&state)?;
    db::list_notes(
        &conn,
        folder_id.as_deref().filter(|value| !value.is_empty()),
        query.as_deref().unwrap_or(""),
        tag.as_deref().unwrap_or(""),
    )
}

#[tauri::command]
pub fn notes_get(state: State<AppState>, id: String) -> AppResult<Note> {
    let conn = db(&state)?;
    db::get_note(&conn, &id)
}

#[tauri::command]
pub fn notes_save(state: State<AppState>, draft: NoteDraft) -> AppResult<Note> {
    let conn = db(&state)?;
    db::save_note(&conn, draft)
}

#[tauri::command]
pub fn notes_delete(state: State<AppState>, id: String) -> AppResult<()> {
    let conn = db(&state)?;
    db::delete_note(&conn, &id)
}

#[tauri::command]
pub fn notes_set_pinned(state: State<AppState>, id: String, pinned: bool) -> AppResult<()> {
    let conn = db(&state)?;
    db::set_pinned(&conn, &id, pinned)
}

#[tauri::command]
pub fn folders_list(state: State<AppState>) -> AppResult<Vec<db::Folder>> {
    let conn = db(&state)?;
    db::list_folders(&conn)
}

#[tauri::command]
pub fn folders_create(state: State<AppState>, name: String) -> AppResult<db::Folder> {
    let conn = db(&state)?;
    db::create_folder(&conn, &name)
}

#[tauri::command]
pub fn folders_rename(state: State<AppState>, id: String, name: String) -> AppResult<()> {
    let conn = db(&state)?;
    db::rename_folder(&conn, &id, &name)
}

#[tauri::command]
pub fn folders_delete(state: State<AppState>, id: String) -> AppResult<()> {
    let conn = db(&state)?;
    db::delete_folder(&conn, &id)
}

#[tauri::command]
pub fn tasks_list(
    state: State<AppState>,
    project_id: Option<String>,
    status: Option<String>,
    today_only: bool,
) -> AppResult<Vec<Task>> {
    let conn = db(&state)?;
    db::list_tasks(
        &conn,
        project_id.as_deref().filter(|value| !value.is_empty()),
        status.as_deref(),
        today_only,
        &db::today_string(),
    )
}

#[tauri::command]
pub fn tasks_save(state: State<AppState>, draft: TaskDraft) -> AppResult<Task> {
    let conn = db(&state)?;
    let task = db::save_task(&conn, draft)?;
    schedule::sync_task_reminder(
        &conn,
        &task.id,
        &task.title,
        &task.status,
        task.due_date.as_deref(),
    )?;
    Ok(task)
}

#[tauri::command]
pub fn tasks_delete(state: State<AppState>, id: String) -> AppResult<()> {
    let conn = db(&state)?;
    schedule::delete_task_reminder(&conn, &id)?;
    db::delete_task(&conn, &id)
}

#[tauri::command]
pub fn tasks_set_status(state: State<AppState>, id: String, status: String) -> AppResult<Task> {
    let conn = db(&state)?;
    let task = db::set_task_status(&conn, &id, &status)?;
    schedule::sync_task_reminder(
        &conn,
        &task.id,
        &task.title,
        &task.status,
        task.due_date.as_deref(),
    )?;
    Ok(task)
}

#[tauri::command]
pub fn projects_list(state: State<AppState>) -> AppResult<Vec<Project>> {
    let conn = db(&state)?;
    db::list_projects(&conn)
}

#[tauri::command]
pub fn projects_create(state: State<AppState>, name: String, color: String) -> AppResult<Project> {
    let conn = db(&state)?;
    db::create_project(&conn, &name, &color)
}

#[tauri::command]
pub fn projects_delete(state: State<AppState>, id: String) -> AppResult<()> {
    let conn = db(&state)?;
    db::delete_project(&conn, &id)
}

#[tauri::command]
pub fn recent_touch(state: State<AppState>, path: String, kind: String, label: String) -> AppResult<()> {
    let conn = db(&state)?;
    db::touch_recent(&conn, &path, &kind, &label)
}

#[tauri::command]
pub fn convert_images(state: State<AppState>, request: convert::ConvertRequest) -> AppResult<Vec<convert::ConvertedFile>> {
    let results = shield("Image conversion", || convert::convert_all(&request))?;
    for file in &results {
        if file.error.is_none() {
            remember(&state, &file.output, "image", &label_from_path(&file.output));
        }
    }
    Ok(results)
}

#[tauri::command]
pub fn image_preview(path: String, max_edge: u32) -> AppResult<convert::Preview> {
    shield("Image preview", || convert::preview(PathBuf::from(path).as_path(), max_edge))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyResult {
    pub bytes: u64,
}

#[tauri::command]
pub fn save_copy(from: String, to: String) -> AppResult<CopyResult> {
    let bytes = tools::copy_file(PathBuf::from(&from).as_path(), PathBuf::from(&to).as_path())?;
    Ok(CopyResult { bytes })
}

#[tauri::command]
pub fn pdf_info(path: String) -> AppResult<u32> {
    shield("Opening the PDF", || pdf::page_count(PathBuf::from(path).as_path()))
}

#[tauri::command]
pub fn pdf_merge(state: State<AppState>, inputs: Vec<String>, output: String) -> AppResult<pdf::PdfReport> {
    let paths: Vec<PathBuf> = inputs.iter().map(PathBuf::from).collect();
    let report = shield("Merging PDFs", || pdf::merge_files(&paths, PathBuf::from(&output).as_path()))?;
    remember(&state, &report.output, "pdf", &label_from_path(&report.output));
    Ok(report)
}

#[tauri::command]
pub fn pdf_split(state: State<AppState>, input: String, output_dir: String, spec: String) -> AppResult<Vec<pdf::PdfReport>> {
    let reports = shield("Splitting the PDF", || {
        pdf::split_file(
            PathBuf::from(&input).as_path(),
            PathBuf::from(&output_dir).as_path(),
            &spec,
        )
    })?;
    for report in &reports {
        remember(&state, &report.output, "pdf", &label_from_path(&report.output));
    }
    Ok(reports)
}

#[tauri::command]
pub fn pdf_from_images(
    state: State<AppState>,
    inputs: Vec<String>,
    output: String,
    page: String,
) -> AppResult<pdf::PdfReport> {
    let paths: Vec<PathBuf> = inputs.iter().map(PathBuf::from).collect();
    let report = shield("Building the PDF", || {
        pdf::images_to_pdf(&paths, PathBuf::from(&output).as_path(), &page)
    })?;
    remember(&state, &report.output, "pdf", &label_from_path(&report.output));
    Ok(report)
}

#[tauri::command]
pub fn qr_generate(text: String, size: u32, foreground: String, background: String) -> AppResult<qr::QrImage> {
    qr::generate(&text, size, &foreground, &background)
}

#[tauri::command]
pub fn qr_read(path: String) -> AppResult<Vec<String>> {
    shield("Reading the QR code", || qr::read_qr(PathBuf::from(path).as_path()))
}

#[tauri::command]
pub fn qr_save(
    state: State<AppState>,
    text: String,
    path: String,
    size: u32,
    foreground: String,
    background: String,
) -> AppResult<String> {
    let saved = qr::write_png(&text, PathBuf::from(&path).as_path(), size, &foreground, &background)?;
    remember(&state, &saved, "image", &label_from_path(&saved));
    Ok(saved)
}

#[tauri::command]
pub fn dev_json(text: String, pretty: bool) -> AppResult<String> {
    dev::json_convert(&text, pretty)
}

#[tauri::command]
pub fn dev_base64(text: String, decode: bool, url_safe: bool) -> AppResult<String> {
    dev::base64_convert(&text, decode, url_safe)
}

#[tauri::command]
pub fn dev_url(text: String, decode: bool) -> AppResult<String> {
    dev::url_convert(&text, decode)
}

#[tauri::command]
pub fn dev_hash(text: String, algo: String) -> AppResult<String> {
    dev::hash_text(&text, &algo)
}

#[tauri::command]
pub fn dev_hash_file(path: String, algo: String) -> AppResult<dev::FileHash> {
    dev::hash_file(PathBuf::from(path).as_path(), &algo)
}

#[tauri::command]
pub fn dev_uuid(version: String, count: u32) -> AppResult<Vec<String>> {
    dev::uuids(&version, count)
}

#[tauri::command]
pub fn dev_time(input: Option<i64>) -> AppResult<dev::TimeParts> {
    dev::describe_time(input)
}

#[tauri::command]
pub fn color_parse(input: String) -> AppResult<color::ColorValue> {
    color::parse_color(&input)
}

#[tauri::command]
pub fn color_palette(path: String, count: u32) -> AppResult<Vec<String>> {
    color::palette(PathBuf::from(path).as_path(), count)
}

#[tauri::command]
pub fn units_catalog() -> Vec<units::UnitCategory> {
    units::catalog()
}

#[tauri::command]
pub fn units_convert(category: String, value: f64, from: String, to: String) -> AppResult<f64> {
    units::convert(&category, value, &from, &to)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub ready: bool,
    pub bytes: u64,
    pub path: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadEvent {
    received: u64,
    total: Option<u64>,
}

fn model_path(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| fail(format!("Could not find the app data folder: {err}")))?;
    Ok(dir.join("models").join("u2netp.onnx"))
}

fn status_for(path: &std::path::Path) -> ModelStatus {
    let ready = background::model_ready(path);
    let bytes = if ready {
        std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
    } else {
        0
    };
    ModelStatus {
        ready,
        bytes,
        path: path.display().to_string(),
    }
}

#[tauri::command]
pub fn bg_status(app: AppHandle) -> AppResult<ModelStatus> {
    Ok(status_for(&model_path(&app)?))
}

#[tauri::command]
pub async fn bg_ensure_model(app: AppHandle) -> AppResult<ModelStatus> {
    let path = model_path(&app)?;
    let emitter = app.clone();
    background::download_model(&path, move |received, total| {
        let _ = emitter.emit(
            "bg-download",
            DownloadEvent { received, total },
        );
    })
    .await?;
    Ok(status_for(&path))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cutout {
    pub output: String,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
    pub preview: String,
}

#[tauri::command]
pub async fn bg_remove(app: AppHandle, input: String, output: Option<String>) -> AppResult<Cutout> {
    let model = model_path(&app)?;
    let emitter = app.clone();
    background::download_model(&model, move |received, total| {
        let _ = emitter.emit("bg-download", DownloadEvent { received, total });
    })
    .await?;
    let output = match output {
        Some(path) if !path.trim().is_empty() => PathBuf::from(path),
        _ => {
            let cache = app
                .path()
                .app_cache_dir()
                .or_else(|_| app.path().app_data_dir())
                .map_err(|err| fail(err.to_string()))?
                .join("cutouts");
            std::fs::create_dir_all(&cache)?;
            cache.join(format!("cutout-{}.png", chrono::Utc::now().timestamp_millis()))
        }
    };
    let state = app.state::<AppState>();
    let engine = state.bg.clone();
    let input_path = PathBuf::from(&input);
    let output_path = output.clone();
    let model_path = model.clone();
    let meta = tokio::task::spawn_blocking(move || {
        shield("Background removal", || {
            let mut engine = engine
                .lock()
                .map_err(|_| fail("Background removal is busy. Try again."))?;
            background::remove_background(&mut engine, &model_path, &input_path, &output_path)
        })
    })
    .await
    .map_err(|_| fail("Background removal was interrupted."))??;
    let preview = convert::preview(&output, 1400)?;
    if let Ok(conn) = state.db.lock() {
        let _ = db::touch_recent(
            &conn,
            &output.display().to_string(),
            "image",
            &label_from_path(&output.display().to_string()),
        );
    }
    Ok(Cutout {
        output: output.display().to_string(),
        width: meta.width,
        height: meta.height,
        elapsed_ms: meta.elapsed_ms,
        preview: preview.data_url,
    })
}
