use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::{Action, ActionType, NotificationExt};

use rusqlite::Connection;

use crate::clipboard_store::{self, NewClip};
use crate::error::{fail, AppResult};
use crate::expander;
use crate::hotkey;
use crate::license;
use crate::platform;
use crate::schedule::{self, ReminderDraft};
use crate::settings::{self, SettingsDraft, SettingsView};
use crate::shot;
use crate::slack;
use crate::snippets;
use crate::AppState;

static HANDLE: OnceLock<AppHandle> = OnceLock::new();
static EXPANDER_PAUSE: OnceLock<CheckMenuItem<tauri::Wry>> = OnceLock::new();

fn with_db<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
    let state = app.state::<AppState>();
    let conn = state
        .db
        .lock()
        .map_err(|_| fail("OneKit couldn't lock its database."))?;
    f(&conn)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Nav {
    tool: String,
    action: String,
    paths: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteResult {
    pub copied: bool,
    pub pasted: bool,
    pub message: String,
}

pub fn install(app: &tauri::App) -> AppResult<()> {
    let handle = app.handle().clone();
    let _ = HANDLE.set(handle.clone());
    install_tray(app)?;
    install_close_behavior(&handle);
    install_notifications(&handle)?;
    let message = register_hotkeys(&handle);
    if !message.is_empty() {
        let _ = handle.emit("onekit-toast", message);
    }
    if std::env::args().any(|arg| arg == "--tray") {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.hide();
        }
    }
    let _ = with_db(&handle, schedule::sync_open_tasks);
    let _ = with_db(&handle, license::ensure);
    let _ = with_db(&handle, snippets::seed);
    let paused = with_db(&handle, |conn| {
        settings::flag(conn, settings::EXPANDER_PAUSED, false)
    })
    .unwrap_or(false);
    expander::install(&handle, paused);
    if let Some(item) = EXPANDER_PAUSE.get() {
        let _ = item.set_checked(paused);
    }
    license::spawn_refresh(handle.clone());
    spawn_watcher(handle.clone());
    spawn_scheduler(handle.clone());
    slack::poke(handle);
    Ok(())
}

fn install_tray(app: &tauri::App) -> AppResult<()> {
    let show = MenuItem::with_id(app, "show", "Open OneKit", true, None::<&str>)?;
    let launcher = MenuItem::with_id(app, "launcher", "Quick launcher", true, None::<&str>)?;
    let clipboard = MenuItem::with_id(app, "clipboard", "Clipboard history", true, None::<&str>)?;
    let shot = MenuItem::with_id(app, "shot", "Take a screenshot", true, None::<&str>)?;
    let paused = with_db(app.handle(), |conn| {
        settings::flag(conn, settings::EXPANDER_PAUSED, false)
    })
    .unwrap_or(false);
    let expander_pause = CheckMenuItem::with_id(
        app,
        "expander-pause",
        "Pause text expander",
        true,
        paused,
        None::<&str>,
    )?;
    let _ = EXPANDER_PAUSE.set(expander_pause.clone());
    let quit = MenuItem::with_id(app, "quit", "Quit OneKit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&show, &launcher, &clipboard, &shot, &expander_pause, &quit],
    )?;
    let mut builder = TrayIconBuilder::with_id("onekit")
        .menu(&menu)
        .tooltip("OneKit")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "launcher" => open_launcher(app),
            "clipboard" => open_clipboard(app),
            "shot" => {
                let _ = shot::begin_capture(app.clone());
            }
            "expander-pause" => toggle_expander(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    #[cfg(target_os = "macos")]
    if let Some(icon) = tray_template_icon() {
        builder = builder.icon_templated(icon);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .build(app)
        .map_err(|err| fail(format!("Could not create the tray icon: {err}")))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn tray_template_icon() -> Option<tauri::image::Image<'static>> {
    let decoded = image::load_from_memory(include_bytes!("../icons/tray-template.png")).ok()?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(tauri::image::Image::new_owned(
        rgba.into_raw(),
        width,
        height,
    ))
}

fn install_close_behavior(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let keep = with_db(&handle, |conn| {
                settings::flag(conn, settings::KEEP_TRAY, true)
            })
            .unwrap_or(true);
            if keep {
                api.prevent_close();
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.hide();
                }
            } else {
                handle.exit(0);
            }
        }
    });
}

fn install_notifications(app: &AppHandle) -> AppResult<()> {
    app.notification()
        .register_action_types(vec![ActionType::builder("reminder")
            .actions(vec![
                Action::builder("snooze", "Snooze 10 min").build(),
                Action::builder("done", "Done").build(),
            ])
            .build()])
        .map_err(|err| fail(err.to_string()))?;
    app.notification()
        .on_action(|performed| {
            let Some(app) = HANDLE.get() else {
                return;
            };
            let Some(id) = performed.notification().and_then(|note| {
                note.extra()
                    .get("reminderId")
                    .and_then(|value| match value {
                        serde_json::Value::String(text) => Some(text.clone()),
                        other => Some(other.to_string()),
                    })
            }) else {
                return;
            };
            let state = app.state::<AppState>();
            let Ok(conn) = state.db.lock() else {
                return;
            };
            match performed.action_id() {
                "done" => {
                    let _ = schedule::complete_reminder(&conn, &id);
                }
                "snooze" => {
                    let _ = schedule::snooze_reminder(&conn, &id, 10);
                }
                "tap" => {
                    drop(conn);
                    show_main(app);
                    let _ = app.emit(
                        "onekit-nav",
                        Nav {
                            tool: "reminders".into(),
                            action: String::new(),
                            paths: Vec::new(),
                        },
                    );
                    return;
                }
                _ => {}
            }
            drop(conn);
            let _ = app.emit("reminders-changed", ());
        })
        .map_err(|err| fail(err.to_string()))?;
    Ok(())
}

pub fn register_hotkeys(app: &AppHandle) -> String {
    let state = app.state::<AppState>();
    let Ok(conn) = state.db.lock() else {
        return "OneKit couldn't lock its database.".into();
    };
    let launcher = settings::hotkey(&conn, settings::LAUNCHER_HOTKEY, settings::DEFAULT_LAUNCHER)
        .unwrap_or_else(|_| settings::DEFAULT_LAUNCHER.into());
    let clipboard = settings::hotkey(
        &conn,
        settings::CLIPBOARD_HOTKEY,
        settings::DEFAULT_CLIPBOARD,
    )
    .unwrap_or_else(|_| settings::DEFAULT_CLIPBOARD.into());
    let shot = settings::hotkey(&conn, settings::SHOT_HOTKEY, settings::DEFAULT_SHOT)
        .unwrap_or_else(|_| settings::DEFAULT_SHOT.into());
    let ocr = settings::hotkey(&conn, settings::OCR_HOTKEY, settings::DEFAULT_OCR)
        .unwrap_or_else(|_| settings::DEFAULT_OCR.into());
    let parsed = match hotkey::distinct(&[
        ("Launcher", &launcher),
        ("Clipboard", &clipboard),
        ("Screenshot", &shot),
        ("OCR", &ocr),
    ]) {
        Ok(values) => values,
        Err(err) => {
            let _ = settings::store_hotkey_error(&conn, &err);
            return err;
        }
    };
    drop(conn);
    let _ = app.global_shortcut().unregister_all();
    let mut errors = Vec::new();
    for (label, accel) in parsed {
        let action = match label.as_str() {
            "Launcher" => "launcher",
            "Clipboard" => "clipboard",
            "OCR" => "ocr",
            _ => "screenshot",
        };
        let action = action.to_string();
        if let Err(err) = app
            .global_shortcut()
            .on_shortcut(accel.as_str(), move |app, _, event| {
                if event.state != ShortcutState::Pressed {
                    return;
                }
                on_hotkey(app, &action);
            })
        {
            errors.push(format!(
                "{label} ({}) could not be registered: {err}",
                hotkey::pretty(&accel)
            ));
        }
    }
    let message = errors.join(" ");
    let _ = with_db(app, |conn| settings::store_hotkey_error(conn, &message));
    if !message.is_empty() {
        let _ = app
            .notification()
            .builder()
            .title("Shortcut not registered")
            .body(&message)
            .show();
    }
    message
}

fn on_hotkey(app: &AppHandle, action: &str) {
    match action {
        "launcher" => open_launcher(app),
        "clipboard" => open_clipboard(app),
        "screenshot" => {
            let _ = shot::begin_capture(app.clone());
        }
        "ocr" => {
            let _ = crate::ocr::begin_ocr(app.clone());
        }
        _ => {}
    }
}

fn toggle_expander(app: &AppHandle) {
    let next = !expander::paused();
    expander::set_paused(next);
    let _ = with_db(app, |conn| {
        settings::set(
            conn,
            settings::EXPANDER_PAUSED,
            if next { "true" } else { "false" },
        )
    });
    if let Some(item) = EXPANDER_PAUSE.get() {
        let _ = item.set_checked(next);
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn open_launcher(app: &AppHandle) {
    let _ = open_palette(app, "launcher", 680.0, 520.0);
}

fn open_clipboard(app: &AppHandle) {
    platform::remember_foreground(&app.state::<AppState>().previous_hwnd);
    let _ = open_palette(app, "clipboard", 560.0, 640.0);
}

fn open_palette(app: &AppHandle, label: &str, width: f64, height: f64) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let script = format!("window.__ONEKIT_SURFACE__='{label}';");
    WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("OneKit")
        .inner_size(width, height)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .focused(true)
        .visible(true)
        .initialization_script(script)
        .build()
        .map_err(|err| fail(format!("Could not open the {label} window: {err}")))?;
    Ok(())
}

fn spawn_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_generation = 0u64;
        let mut last_hash = String::new();
        loop {
            std::thread::sleep(Duration::from_millis(450));
            let paused = app
                .state::<AppState>()
                .db
                .lock()
                .ok()
                .and_then(|conn| settings::flag(&conn, settings::CLIP_PAUSED, false).ok())
                .unwrap_or(false);
            let Some(sample) = platform::probe() else {
                continue;
            };
            // Windows reports a new sequence number when the same text is copied again.
            // Other platforms have no sequence number, so the content hash is the change signal.
            let recopied = cfg!(windows) && sample.generation != last_generation;
            let changed = sample.hash != last_hash || recopied;
            last_generation = sample.generation;
            last_hash = sample.hash.clone();
            if !changed || paused || sample.skipped || sample.hash.is_empty() {
                continue;
            }
            let ignored = app
                .state::<AppState>()
                .clipboard_ignore
                .lock()
                .ok()
                .and_then(|mut slot| {
                    if slot.as_deref() == Some(sample.hash.as_str()) {
                        *slot = None;
                        Some(())
                    } else {
                        None
                    }
                })
                .is_some();
            if ignored {
                continue;
            }
            let cap = app
                .state::<AppState>()
                .db
                .lock()
                .ok()
                .and_then(|conn| settings::number(&conn, settings::CLIP_CAP, 200).ok())
                .unwrap_or(200);
            let stored = if let Some(text) = sample.text {
                let item = NewClip {
                    id: None,
                    kind: "text".into(),
                    bytes: text.len() as i64,
                    hash: sample.hash,
                    text: Some(text),
                    image_path: None,
                };
                app.state::<AppState>()
                    .db
                    .lock()
                    .ok()
                    .and_then(|conn| clipboard_store::insert_item(&conn, item, cap).ok())
                    .flatten()
            } else if let Some(image) = sample.image {
                store_image(&app, image, sample.hash, cap)
            } else {
                None
            };
            if stored.is_some() {
                let _ = app.emit("clipboard-changed", ());
            }
        }
    });
}

fn store_image(
    app: &AppHandle,
    image: image::RgbaImage,
    hash: String,
    cap: i64,
) -> Option<clipboard_store::ClipItem> {
    let dir = app.path().app_data_dir().ok()?.join("clipboard");
    std::fs::create_dir_all(&dir).ok()?;
    let id = uuid::Uuid::new_v4().to_string();
    let path = dir.join(format!("{id}.png"));
    let bytes = crate::annotate::encode_png(&image).ok()?;
    std::fs::write(&path, &bytes).ok()?;
    let item = NewClip {
        id: Some(id),
        kind: "image".into(),
        text: None,
        image_path: Some(path.display().to_string()),
        bytes: bytes.len() as i64,
        hash,
    };
    let inserted = app
        .state::<AppState>()
        .db
        .lock()
        .ok()
        .and_then(|conn| clipboard_store::insert_item(&conn, item, cap).ok())
        .flatten();
    if inserted.is_none() {
        let _ = std::fs::remove_file(&path);
    }
    inserted
}

fn spawn_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        let now = chrono::Utc::now().timestamp_millis();
        let batch = app.state::<AppState>().db.lock().ok().and_then(|conn| {
            let fired = schedule::tick(&conn, now).ok()?;
            let pro = license::unlocked(&conn).unwrap_or(false);
            let default = settings::get(&conn, settings::REMINDER_DELIVERY)
                .ok()
                .flatten()
                .unwrap_or_else(|| "desktop".into());
            let ready = app
                .path()
                .app_data_dir()
                .ok()
                .and_then(|dir| {
                    slack::webhook_ready(&conn, &dir.join(slack::KEY_FILE))
                        .ok()
                        .filter(|ready| *ready)
                })
                .is_some();
            let mut desktop = Vec::new();
            let mut queued = false;
            for item in fired {
                let (show, post) = slack::channels(&item.delivery, &default, pro, ready);
                let posted = post && slack::enqueue_fired(&conn, &item, now).is_ok();
                queued |= posted;
                if show || (post && !posted) {
                    desktop.push(item);
                }
            }
            let pending = slack::has_due(&conn, now).unwrap_or(false);
            Some((desktop, queued || pending))
        });
        if let Some((desktop, flush)) = batch {
            for item in desktop {
                let body = if item.body.trim().is_empty() {
                    item.title.clone()
                } else {
                    item.body.clone()
                };
                let _ = app
                    .notification()
                    .builder()
                    .title("OneKit")
                    .body(body)
                    .action_type_id("reminder")
                    .extra("reminderId", item.id)
                    .show();
                let _ = app.emit("reminders-changed", ());
            }
            if flush {
                slack::poke(app.clone());
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    });
}

fn startup_enabled(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

fn remove_files(paths: Vec<String>) {
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

#[tauri::command]
pub fn settings_get(app: AppHandle) -> AppResult<SettingsView> {
    let enabled = startup_enabled(&app);
    with_db(&app, |conn| settings::view(conn, enabled))
}

#[tauri::command]
pub fn settings_save(app: AppHandle, draft: SettingsDraft) -> AppResult<SettingsView> {
    let labeled = hotkey::distinct(&[
        ("Launcher", &draft.launcher_hotkey),
        ("Clipboard", &draft.clipboard_hotkey),
        ("Screenshot", &draft.screenshot_hotkey),
        ("OCR", &draft.ocr_hotkey),
    ])
    .map_err(fail)?;
    with_db(&app, |conn| {
        settings::store_preferences(conn, &draft)?;
        let mut hotkeys = [String::new(), String::new(), String::new(), String::new()];
        for (label, accel) in &labeled {
            let slot = match label.as_str() {
                "Launcher" => 0,
                "Clipboard" => 1,
                "OCR" => 3,
                _ => 2,
            };
            hotkeys[slot] = accel.clone();
        }
        settings::store_hotkeys(conn, &hotkeys[0], &hotkeys[1], &hotkeys[2], &hotkeys[3])
    })?;
    expander::set_paused(draft.expander_paused);
    if let Some(item) = EXPANDER_PAUSE.get() {
        let _ = item.set_checked(draft.expander_paused);
    }
    let auto = app.autolaunch();
    let startup = if draft.launch_at_startup {
        auto.enable()
    } else {
        auto.disable()
    };
    startup.map_err(|err| fail(format!("Could not update launch on startup: {err}")))?;
    let message = register_hotkeys(&app);
    if !message.is_empty() {
        return Err(fail(message));
    }
    let enabled = startup_enabled(&app);
    with_db(&app, |conn| settings::view(conn, enabled))
}

#[tauri::command]
pub fn hotkeys_suspend(app: AppHandle) -> AppResult<()> {
    app.global_shortcut()
        .unregister_all()
        .map_err(|err| fail(format!("Could not pause shortcuts: {err}")))?;
    Ok(())
}

#[tauri::command]
pub fn hotkeys_resume(app: AppHandle) -> AppResult<()> {
    let message = register_hotkeys(&app);
    if !message.is_empty() {
        return Err(fail(message));
    }
    Ok(())
}

#[tauri::command]
pub fn quick_copy(app: AppHandle, text: String) -> AppResult<()> {
    let state = app.state::<AppState>();
    if let Ok(mut ignore) = state.clipboard_ignore.lock() {
        *ignore = Some(clipboard_store::content_hash("text", text.as_bytes()));
    }
    platform::write_text(&text).map_err(fail)?;
    Ok(())
}

#[tauri::command]
pub fn surface_dismiss(window: tauri::Window) -> AppResult<()> {
    let _ = window.close();
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavRequest {
    pub tool: String,
    pub action: String,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[tauri::command]
pub fn surface_navigate(
    app: AppHandle,
    window: tauri::Window,
    request: NavRequest,
) -> AppResult<()> {
    show_main(&app);
    app.emit(
        "onekit-nav",
        Nav {
            tool: request.tool,
            action: request.action,
            paths: request.paths,
        },
    )
    .map_err(|err| fail(err.to_string()))?;
    let _ = window.close();
    Ok(())
}

#[tauri::command]
pub fn quick_eval(input: String) -> Option<crate::calc::QuickValue> {
    crate::calc::quick_eval(&input)
}

#[tauri::command]
pub fn clipboard_list(app: AppHandle, query: String) -> AppResult<Vec<clipboard_store::ClipItem>> {
    with_db(&app, |conn| clipboard_store::list_items(conn, &query))
}

#[tauri::command]
pub fn clipboard_pin(app: AppHandle, id: String, pinned: bool) -> AppResult<()> {
    with_db(&app, |conn| clipboard_store::set_pinned(conn, &id, pinned))
}

#[tauri::command]
pub fn clipboard_delete(app: AppHandle, id: String) -> AppResult<()> {
    let path = with_db(&app, |conn| clipboard_store::delete_item(conn, &id))?;
    if let Some(path) = path {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

#[tauri::command]
pub fn clipboard_clear(app: AppHandle) -> AppResult<()> {
    remove_files(with_db(&app, clipboard_store::clear_unpinned)?);
    Ok(())
}

#[tauri::command]
pub fn clipboard_preview(app: AppHandle, id: String) -> AppResult<String> {
    let path = with_db(&app, |conn| {
        Ok(clipboard_store::get_item(conn, &id)?.image_path)
    })?;
    let Some(path) = path else {
        return Ok(String::new());
    };
    shot::read_image_url(app, path)
}

#[tauri::command]
pub fn clipboard_paste(app: AppHandle, id: String) -> AppResult<PasteResult> {
    let item = with_db(&app, |conn| clipboard_store::get_item(conn, &id))?;
    let state = app.state::<AppState>();
    if let Some(text) = item.text.clone() {
        if let Ok(mut ignore) = state.clipboard_ignore.lock() {
            *ignore = Some(clipboard_store::content_hash("text", text.as_bytes()));
        }
        platform::write_text(&text).map_err(fail)?;
    } else if let Some(path) = item.image_path.clone() {
        let image = image::open(&path)
            .map_err(|err| fail(format!("Could not read the clipboard image: {err}")))?
            .to_rgba8();
        if let Ok(mut ignore) = state.clipboard_ignore.lock() {
            *ignore = Some(clipboard_store::content_hash("image", image.as_raw()));
        }
        platform::write_image(&image).map_err(fail)?;
    } else {
        return Err(fail("That clipboard item is empty."));
    }
    if let Some(window) = app.get_webview_window("clipboard") {
        let _ = window.hide();
    }
    let pasted = platform::paste_previous(&app.state::<AppState>().previous_hwnd);
    if !pasted {
        if let Some(window) = app.get_webview_window("clipboard") {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
    let message = if pasted {
        "Copied and pasted into the previous window.".into()
    } else if cfg!(target_os = "macos") {
        "Copied. If it did not land in the previous window, press Cmd+V.".into()
    } else {
        "Copied. If it did not land in the previous window, press Ctrl+V.".into()
    };
    Ok(PasteResult {
        copied: true,
        pasted,
        message,
    })
}

#[tauri::command]
pub fn open_clipboard_window(app: AppHandle) -> AppResult<()> {
    open_clipboard(&app);
    Ok(())
}

#[tauri::command]
pub fn reminders_list(app: AppHandle, include_done: bool) -> AppResult<Vec<schedule::Reminder>> {
    with_db(&app, |conn| schedule::list_reminders(conn, include_done))
}

#[tauri::command]
pub fn reminders_save(app: AppHandle, draft: ReminderDraft) -> AppResult<schedule::Reminder> {
    let reminder = with_db(&app, |conn| schedule::save_reminder(conn, draft))?;
    let _ = app.emit("reminders-changed", ());
    Ok(reminder)
}

#[tauri::command]
pub fn reminders_snooze(app: AppHandle, id: String, minutes: i64) -> AppResult<schedule::Reminder> {
    let reminder = with_db(&app, |conn| schedule::snooze_reminder(conn, &id, minutes))?;
    let _ = app.emit("reminders-changed", ());
    Ok(reminder)
}

#[tauri::command]
pub fn reminders_done(app: AppHandle, id: String) -> AppResult<()> {
    with_db(&app, |conn| schedule::complete_reminder(conn, &id))?;
    let _ = app.emit("reminders-changed", ());
    Ok(())
}

#[tauri::command]
pub fn reminders_delete(app: AppHandle, id: String) -> AppResult<()> {
    with_db(&app, |conn| schedule::delete_reminder(conn, &id))?;
    let _ = app.emit("reminders-changed", ());
    Ok(())
}

#[tauri::command]
pub fn reminders_set_delivery(
    app: AppHandle,
    id: String,
    delivery: String,
) -> AppResult<schedule::Reminder> {
    let reminder = with_db(&app, |conn| schedule::set_delivery(conn, &id, &delivery))?;
    let _ = app.emit("reminders-changed", ());
    Ok(reminder)
}
