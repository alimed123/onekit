use std::time::Duration;

use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use sha2::{Digest, Sha256};

use crate::error::{fail, AppResult};
use crate::platform;
use crate::settings;
use crate::AppState;

pub const DAY_MS: i64 = 86_400_000;
pub const TRIAL_DAYS: i64 = 14;
pub const GRACE_DAYS: i64 = 7;
pub const CHECKOUT_PLACEHOLDER: &str = "https://example.com/onekit-pro";

const TRIAL_START: &str = "license.trial_start";
const INSTANCE: &str = "license.instance";
const SEAL: &str = "license.seal";
const ACTIVATED: &str = "license.activated";
const VALIDATED: &str = "license.validated_at";
const KEY: &str = "license.key";
const LEMON_INSTANCE: &str = "license.lemon_instance";
const CHECKOUT: &str = "license.checkout";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Trial { days_left: i64 },
    Pro,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub trial_start: i64,
    pub activated: bool,
    pub last_validated: Option<i64>,
    pub tampered: bool,
}

/// Trial length, offline grace, and a clock that jumped backwards.
/// A matching activation inside the grace window stays Pro while offline.
pub fn judge(now: i64, record: &Record) -> (Phase, &'static str) {
    if record.tampered {
        return (Phase::Expired, "tampered");
    }
    if now + DAY_MS < record.trial_start {
        return (Phase::Expired, "clock");
    }
    let now = now.max(record.trial_start);
    if record.activated {
        let fresh = record
            .last_validated
            .is_some_and(|at| now.saturating_sub(at) <= GRACE_DAYS * DAY_MS);
        return if fresh {
            (Phase::Pro, "licensed")
        } else {
            (Phase::Expired, "grace")
        };
    }
    let end = record.trial_start + TRIAL_DAYS * DAY_MS;
    if now >= end {
        return (Phase::Expired, "trial-ended");
    }
    let left = end - now;
    let days = (left + DAY_MS - 1) / DAY_MS;
    (Phase::Trial { days_left: days }, "trial")
}

pub fn seal(instance: &str, trial_start: i64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"onekit-license-v1|");
    hasher.update(instance.as_bytes());
    hasher.update(b"|");
    hasher.update(trial_start.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    pub instance_id: String,
}

pub trait LicenseProvider {
    fn activate(&self, key: &str, instance_name: &str) -> Result<Activation, String>;
    fn validate(&self, key: &str, instance_id: &str) -> Result<Activation, String>;
    fn deactivate(&self, key: &str, instance_id: &str) -> Result<(), String>;
}

pub struct LemonSqueezy {
    base: String,
}

impl LemonSqueezy {
    pub fn new() -> Self {
        Self {
            base: "https://api.lemonsqueezy.com/v1/licenses".into(),
        }
    }
}

impl LicenseProvider for LemonSqueezy {
    fn activate(&self, key: &str, instance_name: &str) -> Result<Activation, String> {
        let body = post(
            &format!("{}/activate", self.base),
            &[("license_key", key), ("instance_name", instance_name)],
        )?;
        interpret("activate", &body)
    }

    fn validate(&self, key: &str, instance_id: &str) -> Result<Activation, String> {
        let body = post(
            &format!("{}/validate", self.base),
            &[("license_key", key), ("instance_id", instance_id)],
        )?;
        interpret("validate", &body)
    }

    fn deactivate(&self, key: &str, instance_id: &str) -> Result<(), String> {
        let body = post(
            &format!("{}/deactivate", self.base),
            &[("license_key", key), ("instance_id", instance_id)],
        )?;
        interpret("deactivate", &body).map(|_| ())
    }
}

pub fn interpret(kind: &str, body: &str) -> Result<Activation, String> {
    let value: serde_json::Value = serde_json::from_str(body).map_err(|_| {
        "Lemon Squeezy returned a response OneKit could not read.".to_string()
    })?;
    if let Some(message) = value.get("error").and_then(|item| item.as_str()) {
        if !message.is_empty() {
            return Err(message.to_string());
        }
    }
    let status = value
        .pointer("/license_key/status")
        .and_then(|item| item.as_str())
        .unwrap_or("");
    if status == "expired" || status == "disabled" {
        return Err(format!("This license is {status}."));
    }
    let accepted = match kind {
        "activate" => value.get("activated").and_then(|item| item.as_bool()) == Some(true),
        "validate" => {
            value.get("valid").and_then(|item| item.as_bool()) == Some(true)
                || value.get("activated").and_then(|item| item.as_bool()) == Some(true)
        }
        "deactivate" => value.get("deactivated").and_then(|item| item.as_bool()) != Some(false),
        _ => false,
    };
    if !accepted {
        return Err("Lemon Squeezy did not accept this license.".into());
    }
    Ok(Activation {
        instance_id: value
            .pointer("/instance/id")
            .and_then(|item| item.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

fn post(url: &str, fields: &[(&str, &str)]) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|err| err.to_string())?;
    let response = client
        .post(url)
        .header("Accept", "application/json")
        .form(fields)
        .send()
        .map_err(|err| {
            if err.is_timeout() || err.is_connect() {
                format!("Could not reach Lemon Squeezy ({err})")
            } else {
                err.to_string()
            }
        })?;
    response.text().map_err(|err| err.to_string())
}

pub fn offline_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("could not reach")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connect")
        || lower.contains("dns")
        || lower.contains("network")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseView {
    pub phase: String,
    pub label: String,
    pub detail: String,
    pub days_left: i64,
    pub unlocked: bool,
    pub checkout_url: String,
    pub masked_key: String,
    pub can_deactivate: bool,
}

pub fn ensure(conn: &Connection) -> AppResult<Record> {
    let instance = match settings::get(conn, INSTANCE)? {
        Some(value) if !value.is_empty() => value,
        _ => {
            let created = uuid::Uuid::new_v4().to_string();
            settings::set(conn, INSTANCE, &created)?;
            created
        }
    };
    let now = Utc::now().timestamp_millis();
    let start = match settings::number(conn, TRIAL_START, 0)? {
        0 => {
            settings::set(conn, TRIAL_START, &now.to_string())?;
            settings::set(conn, SEAL, &seal(&instance, now))?;
            now
        }
        value => value,
    };
    let stored = settings::get(conn, SEAL)?.unwrap_or_default();
    let tampered = stored != seal(&instance, start);
    Ok(Record {
        trial_start: start,
        activated: settings::flag(conn, ACTIVATED, false)?,
        last_validated: match settings::number(conn, VALIDATED, 0)? {
            0 => None,
            value => Some(value),
        },
        tampered,
    })
}

pub fn view(conn: &Connection) -> AppResult<LicenseView> {
    let record = ensure(conn)?;
    let now = Utc::now().timestamp_millis();
    present(conn, now, &record)
}

fn present(conn: &Connection, now: i64, record: &Record) -> AppResult<LicenseView> {
    let (phase, reason) = judge(now, record);
    let (name, days, unlocked) = match &phase {
        Phase::Trial { days_left } => ("trial", *days_left, true),
        Phase::Pro => ("pro", 0, true),
        Phase::Expired => ("expired", 0, false),
    };
    let label = match &phase {
        Phase::Trial { days_left } => format!("Trial with {days_left} days left"),
        Phase::Pro => "Pro".into(),
        Phase::Expired => "Expired".into(),
    };
    let detail = match reason {
        "trial" => "Every Pro tool is included until the trial ends. The rest of OneKit stays free either way.",
        "licensed" => "This device is activated. OneKit can keep working offline for 7 days between checks.",
        "grace" => "The saved activation needs a check with Lemon Squeezy. Connect and choose Check again. Your other tools keep working.",
        "trial-ended" => "The 14-day trial has ended. Paste a license key to unlock Pro tools again. Everything else stays free.",
        "tampered" => "The local trial record does not match. Paste a license key to activate this device. Deleting the app database would start a new trial.",
        "clock" => "The system clock is behind the trial start, so Pro stays locked until the clock is corrected or a license is activated.",
        _ => "Paste a license key or buy Pro. Free tools stay available.",
    };
    let key = settings::get(conn, KEY)?.unwrap_or_default();
    Ok(LicenseView {
        phase: name.into(),
        label,
        detail: detail.into(),
        days_left: days,
        unlocked,
        checkout_url: checkout_url(conn)?,
        masked_key: mask(&key),
        can_deactivate: record.activated && !key.is_empty(),
    })
}

fn checkout_url(conn: &Connection) -> AppResult<String> {
    Ok(settings::get(conn, CHECKOUT)?
        .filter(|value| value.starts_with("https://") || value.starts_with("http://"))
        .unwrap_or_else(|| CHECKOUT_PLACEHOLDER.into()))
}

fn mask(key: &str) -> String {
    let key = key.trim();
    if key.is_empty() {
        return String::new();
    }
    let tail = key.chars().rev().take(4).collect::<String>().chars().rev().collect::<String>();
    format!("••••{tail}")
}

pub fn set_checkout(conn: &Connection, url: &str) -> AppResult<LicenseView> {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(fail("The checkout link needs to start with https://"));
    }
    settings::set(conn, CHECKOUT, url)?;
    view(conn)
}

pub fn activate_key(conn: &Connection, key: &str, provider: &dyn LicenseProvider) -> AppResult<LicenseView> {
    let key = key.trim();
    if key.len() < 8 || key.chars().any(|ch| ch.is_control()) {
        return Err(fail("Paste the license key from your receipt."));
    }
    let record = ensure(conn)?;
    let instance = settings::get(conn, INSTANCE)?.unwrap_or_default();
    let name = format!("OneKit-{}", instance.chars().take(8).collect::<String>());
    let activation = provider.activate(key, &name).map_err(fail)?;
    let now = Utc::now().timestamp_millis();
    settings::set(conn, KEY, key)?;
    settings::set(conn, LEMON_INSTANCE, &activation.instance_id)?;
    settings::set(conn, ACTIVATED, "true")?;
    settings::set(conn, VALIDATED, &now.to_string())?;
    let _ = record;
    view(conn)
}

pub fn deactivate_device(conn: &Connection, provider: &dyn LicenseProvider) -> AppResult<LicenseView> {
    let key = settings::get(conn, KEY)?.unwrap_or_default();
    let instance = settings::get(conn, LEMON_INSTANCE)?.unwrap_or_default();
    if !key.is_empty() && !instance.is_empty() {
        if let Err(err) = provider.deactivate(&key, &instance) {
            if !offline_error(&err) {
                return Err(fail(err));
            }
            return Err(fail(
                "OneKit could not reach Lemon Squeezy, so this device is still activated. Try again when you are online.",
            ));
        }
    }
    settings::set(conn, ACTIVATED, "false")?;
    settings::set(conn, VALIDATED, "0")?;
    settings::set(conn, LEMON_INSTANCE, "")?;
    settings::set(conn, KEY, "")?;
    view(conn)
}

/// Re-check a saved key. A network failure leaves the cached activation in place.
pub fn refresh(conn: &Connection, provider: &dyn LicenseProvider, force: bool) -> AppResult<LicenseView> {
    let record = ensure(conn)?;
    let key = settings::get(conn, KEY)?.unwrap_or_default();
    let instance = settings::get(conn, LEMON_INSTANCE)?.unwrap_or_default();
    let now = Utc::now().timestamp_millis();
    let due = record
        .last_validated
        .map(|at| now.saturating_sub(at) > DAY_MS)
        .unwrap_or(true);
    if record.activated && !key.is_empty() && !instance.is_empty() && (force || due) {
        match provider.validate(&key, &instance) {
            Ok(_) => settings::set(conn, VALIDATED, &now.to_string())?,
            Err(err) if offline_error(&err) => {}
            Err(_) => {
                settings::set(conn, ACTIVATED, "false")?;
                settings::set(conn, VALIDATED, "0")?;
            }
        }
    }
    view(conn)
}

pub fn unlocked(conn: &Connection) -> AppResult<bool> {
    Ok(view(conn)?.unlocked)
}

fn locked<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
    let state = app.state::<AppState>();
    let conn = state.db.lock().map_err(|_| fail("OneKit couldn't lock its database."))?;
    f(&conn)
}

#[tauri::command]
pub fn license_status(app: AppHandle) -> AppResult<LicenseView> {
    locked(&app, view)
}

#[tauri::command]
pub fn license_activate(app: AppHandle, key: String) -> AppResult<LicenseView> {
    locked(&app, |conn| activate_key(conn, &key, &LemonSqueezy::new()))
}

#[tauri::command]
pub fn license_deactivate(app: AppHandle) -> AppResult<LicenseView> {
    locked(&app, |conn| deactivate_device(conn, &LemonSqueezy::new()))
}

#[tauri::command]
pub fn license_refresh(app: AppHandle) -> AppResult<LicenseView> {
    locked(&app, |conn| refresh(conn, &LemonSqueezy::new(), true))
}

#[tauri::command]
pub fn license_set_checkout(app: AppHandle, url: String) -> AppResult<LicenseView> {
    locked(&app, |conn| set_checkout(conn, &url))
}

#[tauri::command]
pub fn license_open_checkout(app: AppHandle) -> AppResult<()> {
    let url = locked(&app, checkout_url)?;
    platform::open_url(&url).map_err(fail)
}

pub fn spawn_refresh(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let Ok(conn) = state.db.lock() else {
            return;
        };
        let _ = refresh(&conn, &LemonSqueezy::new(), false);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(start: i64, activated: bool, validated: Option<i64>, tampered: bool) -> Record {
        Record {
            trial_start: start,
            activated,
            last_validated: validated,
            tampered,
        }
    }

    #[test]
    fn trial_counts_down_and_then_expires() {
        let start = 1_000_000;
        let (phase, reason) = judge(start, &record(start, false, None, false));
        assert_eq!(phase, Phase::Trial { days_left: 14 });
        assert_eq!(reason, "trial");
        let almost = start + 13 * DAY_MS + 1;
        assert_eq!(judge(almost, &record(start, false, None, false)).0, Phase::Trial { days_left: 1 });
        let ended = start + 14 * DAY_MS;
        assert_eq!(judge(ended, &record(start, false, None, false)).0, Phase::Expired);
    }

    #[test]
    fn grace_period_keeps_pro_offline_for_seven_days() {
        let start = 0;
        let validated = 50 * DAY_MS;
        let inside = validated + 7 * DAY_MS;
        let (phase, _) = judge(inside, &record(start, true, Some(validated), false));
        assert_eq!(phase, Phase::Pro);
        let outside = validated + 7 * DAY_MS + 1;
        let (phase, reason) = judge(outside, &record(start, true, Some(validated), false));
        assert_eq!(phase, Phase::Expired);
        assert_eq!(reason, "grace");
        assert_eq!(judge(inside, &record(start, true, None, false)).0, Phase::Expired);
    }

    #[test]
    fn tamper_and_clock_rollback_do_not_extend_the_trial() {
        let start = 10 * DAY_MS;
        assert_eq!(judge(start, &record(start, false, None, true)).1, "tampered");
        assert_eq!(judge(start - DAY_MS - 1, &record(start, false, None, false)).1, "clock");
        let seal_a = seal("device", start);
        assert_ne!(seal_a, seal("device", start + 1));
        assert_eq!(seal_a, seal("device", start));
    }

    #[test]
    fn lemon_responses_activate_validate_and_reject() {
        let ok = r#"{"activated":true,"error":null,"license_key":{"status":"active"},"instance":{"id":"inst-1"}}"#;
        assert_eq!(interpret("activate", ok).unwrap().instance_id, "inst-1");
        let valid = r#"{"valid":true,"license_key":{"status":"active"},"instance":{"id":"inst-1"}}"#;
        assert!(interpret("validate", valid).is_ok());
        let expired = r#"{"valid":false,"error":null,"license_key":{"status":"expired"}}"#;
        assert!(interpret("validate", expired).unwrap_err().contains("expired"));
        let rejected = r#"{"activated":false,"error":"license_key not found"}"#;
        assert!(interpret("activate", rejected).is_err());
    }
}
