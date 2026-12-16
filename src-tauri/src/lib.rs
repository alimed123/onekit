mod annotate;
mod calc;
mod clipboard_store;
mod cmd;
mod db;
mod desktop;
mod error;
mod expander;
mod hotkey;
mod license;
#[cfg(target_os = "macos")]
mod macos;
mod ocr;
mod platform;
mod schedule;
mod settings;
mod shot;
mod slack;
mod snippets;
mod tools;

use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

use crate::tools::background::BgEngine;

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub bg: Arc<Mutex<BgEngine>>,
    pub previous_hwnd: AtomicIsize,
    pub clipboard_ignore: Mutex<Option<String>>,
    pub capture_restore_main: AtomicBool,
}

pub fn run() {
    if let Err(err) = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--tray"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open_file(&dir.join("onekit.db"))?;
            app.manage(AppState {
                db: Arc::new(Mutex::new(conn)),
                bg: Arc::new(Mutex::new(BgEngine::default())),
                previous_hwnd: AtomicIsize::new(0),
                clipboard_ignore: Mutex::new(None),
                capture_restore_main: AtomicBool::new(false),
            });
            desktop::install(app)?;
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
            desktop::settings_get,
            desktop::settings_save,
            desktop::hotkeys_suspend,
            desktop::hotkeys_resume,
            desktop::quick_copy,
            desktop::surface_dismiss,
            desktop::surface_navigate,
            desktop::quick_eval,
            desktop::clipboard_list,
            desktop::clipboard_pin,
            desktop::clipboard_delete,
            desktop::clipboard_clear,
            desktop::clipboard_preview,
            desktop::clipboard_paste,
            desktop::open_clipboard_window,
            desktop::reminders_list,
            desktop::reminders_save,
            desktop::reminders_snooze,
            desktop::reminders_done,
            desktop::reminders_delete,
            desktop::reminders_set_delivery,
            slack::slack_status,
            slack::slack_save,
            slack::slack_clear,
            slack::slack_test,
            slack::slack_open_help,
            shot::begin_capture,
            shot::cancel_capture,
            shot::capture_region,
            shot::capture_window_list,
            shot::capture_window,
            shot::read_image_url,
            shot::annotate_effect,
            shot::annotate_export,
            shot::annotate_stage,
            shot::annotate_copy,
            license::license_status,
            license::license_activate,
            license::license_deactivate,
            license::license_refresh,
            license::license_set_checkout,
            license::license_open_checkout,
            ocr::ocr_languages,
            ocr::ocr_set_language,
            ocr::begin_ocr,
            ocr::ocr_region,
            ocr::ocr_file,
            ocr::ocr_clipboard,
            snippets::snippets_list,
            snippets::snippets_save,
            snippets::snippets_delete,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("OneKit failed to start: {err}");
        std::process::exit(1);
    }
}
