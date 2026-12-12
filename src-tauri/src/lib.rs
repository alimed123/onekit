mod cmd;
mod db;
mod error;
mod tools;

use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tauri::Manager;

use crate::tools::background::BgEngine;

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub bg: Arc<Mutex<BgEngine>>,
}

pub fn run() {
    if let Err(err) = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open_file(&dir.join("onekit.db"))?;
            app.manage(AppState {
                db: Arc::new(Mutex::new(conn)),
                bg: Arc::new(Mutex::new(BgEngine::default())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd::home_snapshot,
            cmd::notes_list,
            cmd::notes_get,
            cmd::notes_save,
            cmd::notes_delete,
            cmd::notes_set_pinned,
            cmd::folders_list,
            cmd::folders_create,
            cmd::folders_rename,
            cmd::folders_delete,
            cmd::tasks_list,
            cmd::tasks_save,
            cmd::tasks_delete,
            cmd::tasks_set_status,
            cmd::projects_list,
            cmd::projects_create,
            cmd::projects_delete,
            cmd::recent_touch,
            cmd::convert_images,
            cmd::image_preview,
            cmd::save_copy,
            cmd::pdf_info,
            cmd::pdf_merge,
            cmd::pdf_split,
            cmd::pdf_from_images,
            cmd::qr_generate,
            cmd::qr_read,
            cmd::qr_save,
            cmd::dev_json,
            cmd::dev_base64,
            cmd::dev_url,
            cmd::dev_hash,
            cmd::dev_hash_file,
            cmd::dev_uuid,
            cmd::dev_time,
            cmd::color_parse,
            cmd::color_palette,
            cmd::units_catalog,
            cmd::units_convert,
            cmd::bg_status,
            cmd::bg_ensure_model,
            cmd::bg_remove,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("OneKit failed to start: {err}");
        std::process::exit(1);
    }
}
