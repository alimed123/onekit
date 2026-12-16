use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::hotkey;

pub const LAUNCHER_HOTKEY: &str = "hotkey.launcher";
pub const CLIPBOARD_HOTKEY: &str = "hotkey.clipboard";
pub const SHOT_HOTKEY: &str = "hotkey.screenshot";
pub const OCR_HOTKEY: &str = "hotkey.ocr";
pub const KEEP_TRAY: &str = "tray.keep";
pub const CLIP_PAUSED: &str = "clipboard.paused";
pub const CLIP_CAP: &str = "clipboard.cap";
pub const HOTKEY_ERROR: &str = "hotkey.error";
pub const UPDATES_AUTO: &str = "updates.auto";
pub const EXPANDER_PAUSED: &str = "expander.paused";
pub const REMINDER_DELIVERY: &str = "reminders.delivery";

#[cfg(target_os = "macos")]
pub const DEFAULT_LAUNCHER: &str = "Option+Space";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_LAUNCHER: &str = "Alt+Space";
#[cfg(target_os = "macos")]
pub const DEFAULT_CLIPBOARD: &str = "Cmd+Shift+V";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_CLIPBOARD: &str = "Ctrl+Shift+V";
#[cfg(target_os = "macos")]
pub const DEFAULT_SHOT: &str = "Cmd+Shift+S";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_SHOT: &str = "Ctrl+Shift+S";
#[cfg(target_os = "macos")]
pub const DEFAULT_OCR: &str = "Cmd+Shift+T";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_OCR: &str = "Ctrl+Shift+T";

pub fn get(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let value = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .ok();
    Ok(value)
}

pub fn set(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn flag(conn: &Connection, key: &str, default: bool) -> AppResult<bool> {
    Ok(match get(conn, key)? {
        Some(value) => value == "true",
        None => default,
    })
}

pub fn number(conn: &Connection, key: &str, default: i64) -> AppResult<i64> {
    Ok(get(conn, key)?
        .and_then(|value| value.parse().ok())
        .unwrap_or(default))
}

pub fn hotkey(conn: &Connection, key: &str, default: &str) -> AppResult<String> {
    Ok(get(conn, key)?.unwrap_or_else(|| default.to_string()))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub launcher_hotkey: String,
    pub clipboard_hotkey: String,
    pub screenshot_hotkey: String,
    pub ocr_hotkey: String,
    pub launcher_label: String,
    pub clipboard_label: String,
    pub screenshot_label: String,
    pub ocr_label: String,
    pub keep_in_tray: bool,
    pub launch_at_startup: bool,
    pub clipboard_paused: bool,
    pub clipboard_cap: i64,
    pub hotkey_error: String,
    pub updates_auto: bool,
    pub expander_paused: bool,
    pub reminder_delivery: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDraft {
    pub launcher_hotkey: String,
    pub clipboard_hotkey: String,
    pub screenshot_hotkey: String,
    pub ocr_hotkey: String,
    pub keep_in_tray: bool,
    pub launch_at_startup: bool,
    pub clipboard_paused: bool,
    pub clipboard_cap: i64,
    pub updates_auto: bool,
    pub expander_paused: bool,
    pub reminder_delivery: String,
}

pub fn view(conn: &Connection, launch_at_startup: bool) -> AppResult<SettingsView> {
    let launcher_hotkey = hotkey(conn, LAUNCHER_HOTKEY, DEFAULT_LAUNCHER)?;
    let clipboard_hotkey = hotkey(conn, CLIPBOARD_HOTKEY, DEFAULT_CLIPBOARD)?;
    let screenshot_hotkey = hotkey(conn, SHOT_HOTKEY, DEFAULT_SHOT)?;
    let ocr_hotkey = hotkey(conn, OCR_HOTKEY, DEFAULT_OCR)?;
    Ok(SettingsView {
        launcher_label: hotkey::pretty(&launcher_hotkey),
        clipboard_label: hotkey::pretty(&clipboard_hotkey),
        screenshot_label: hotkey::pretty(&screenshot_hotkey),
        ocr_label: hotkey::pretty(&ocr_hotkey),
        launcher_hotkey,
        clipboard_hotkey,
        screenshot_hotkey,
        ocr_hotkey,
        keep_in_tray: flag(conn, KEEP_TRAY, true)?,
        launch_at_startup,
        clipboard_paused: flag(conn, CLIP_PAUSED, false)?,
        clipboard_cap: number(conn, CLIP_CAP, 200)?,
        hotkey_error: get(conn, HOTKEY_ERROR)?.unwrap_or_default(),
        updates_auto: flag(conn, UPDATES_AUTO, true)?,
        expander_paused: flag(conn, EXPANDER_PAUSED, false)?,
        reminder_delivery: delivery_choice(
            &get(conn, REMINDER_DELIVERY)?.unwrap_or_else(|| "desktop".into()),
        )
        .to_string(),
    })
}

pub fn delivery_choice(value: &str) -> &'static str {
    match value {
        "slack" => "slack",
        "both" => "both",
        _ => "desktop",
    }
}

pub fn store_preferences(conn: &Connection, draft: &SettingsDraft) -> AppResult<()> {
    set(
        conn,
        KEEP_TRAY,
        if draft.keep_in_tray { "true" } else { "false" },
    )?;
    set(
        conn,
        CLIP_PAUSED,
        if draft.clipboard_paused {
            "true"
        } else {
            "false"
        },
    )?;
    set(
        conn,
        CLIP_CAP,
        &draft.clipboard_cap.clamp(20, 2_000).to_string(),
    )?;
    set(
        conn,
        UPDATES_AUTO,
        if draft.updates_auto { "true" } else { "false" },
    )?;
    set(
        conn,
        EXPANDER_PAUSED,
        if draft.expander_paused {
            "true"
        } else {
            "false"
        },
    )?;
    set(
        conn,
        REMINDER_DELIVERY,
        delivery_choice(&draft.reminder_delivery),
    )?;
    Ok(())
}

pub fn store_hotkeys(
    conn: &Connection,
    launcher: &str,
    clipboard: &str,
    shot: &str,
    ocr: &str,
) -> AppResult<()> {
    set(conn, LAUNCHER_HOTKEY, launcher)?;
    set(conn, CLIPBOARD_HOTKEY, clipboard)?;
    set(conn, SHOT_HOTKEY, shot)?;
    set(conn, OCR_HOTKEY, ocr)?;
    Ok(())
}

pub fn store_hotkey_error(conn: &Connection, message: &str) -> AppResult<()> {
    set(conn, HOTKEY_ERROR, message)
}
