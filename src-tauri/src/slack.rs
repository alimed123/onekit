use chrono::TimeZone;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::error::{fail, AppResult};
use crate::license;
use crate::platform;
use crate::schedule;
use crate::settings;
use crate::AppState;

pub const WEBHOOK_KEY: &str = "slack.webhook";
pub const KEY_FILE: &str = "slack.key";
pub const HELP_URL: &str = "https://api.slack.com/messaging/webhooks";

const PREFIX: &str = "https://hooks.slack.com/services/";

static FLUSHING: AtomicBool = AtomicBool::new(false);

/// A Slack incoming webhook, and nothing else.
pub fn validate_webhook(url: &str) -> Result<&str, String> {
    let url = url.trim();
    if !url.starts_with(PREFIX) || url.len() <= PREFIX.len() {
        return Err("A Slack webhook starts with https://hooks.slack.com/services/.".into());
    }
    let rest = &url[PREFIX.len()..];
    if rest.contains("://")
        || rest.contains('@')
        || rest.contains('?')
        || rest.contains('#')
        || rest.chars().any(|ch| ch.is_whitespace() || !ch.is_ascii())
    {
        return Err("That webhook URL is not a Slack incoming webhook.".into());
    }
    Ok(url)
}

/// Desktop toast, Slack post. Slack is skipped without Pro or a saved webhook,
/// and the toast is kept so the reminder is not silent.
pub fn channels(
    choice: &str,
    default_choice: &str,
    pro: bool,
    webhook_ready: bool,
) -> (bool, bool) {
    let chosen = match choice {
        "desktop" | "slack" | "both" => choice,
        _ => match default_choice {
            "slack" | "both" => default_choice,
            _ => "desktop",
        },
    };
    let (mut desktop, mut slack) = match chosen {
        "slack" => (false, true),
        "both" => (true, true),
        _ => (true, false),
    };
    if slack && (!pro || !webhook_ready) {
        desktop = true;
        slack = false;
    }
    (desktop, slack)
}

pub fn repeat_summary(kind: &str, every: i32, unit: &str) -> Option<String> {
    match kind {
        "daily" => Some("Repeats daily".into()),
        "weekly" => Some("Repeats weekly".into()),
        "custom" => {
            let every = every.max(1);
            Some(format!("Repeats every {every} {}", unit_word(every, unit)))
        }
        _ => None,
    }
}

fn unit_word(every: i32, unit: &str) -> &'static str {
    let singular = matches!(
        unit,
        "minute" | "minutes" | "hour" | "hours" | "day" | "days" | "week" | "weeks"
    );
    if !singular {
        return "times";
    }
    let plural = every != 1;
    match (unit.trim_end_matches('s'), plural) {
        ("minute", false) => "minute",
        ("minute", true) => "minutes",
        ("hour", false) => "hour",
        ("hour", true) => "hours",
        ("week", false) => "week",
        ("week", true) => "weeks",
        (_, false) => "day",
        (_, true) => "days",
    }
}

pub fn format_due(due_at: i64) -> String {
    let Some(local) = chrono::Local.timestamp_millis_opt(due_at).single() else {
        return "the scheduled time".into();
    };
    local.format("%a %d %b %Y, %H:%M").to_string()
}

pub fn reminder_payload(
    title: &str,
    notes: &str,
    due_label: &str,
    repeat: Option<&str>,
) -> serde_json::Value {
    let title = clip(title.trim(), 150);
    let title = if title.is_empty() {
        "Reminder".to_string()
    } else {
        title
    };
    let mut blocks = vec![serde_json::json!({
        "type": "header",
        "text": { "type": "plain_text", "text": title, "emoji": false }
    })];
    let notes = clip(notes.trim(), 2900);
    if !notes.is_empty() {
        blocks.push(serde_json::json!({
            "type": "section",
            "text": { "type": "mrkdwn", "text": notes }
        }));
    }
    let mut context = vec![serde_json::json!({
        "type": "mrkdwn",
        "text": format!("Due {due_label}")
    })];
    if let Some(repeat) = repeat.map(str::trim).filter(|line| !line.is_empty()) {
        context.push(serde_json::json!({
            "type": "mrkdwn",
            "text": clip(repeat, 200)
        }));
    }
    blocks.push(serde_json::json!({
        "type": "context",
        "elements": context
    }));
    serde_json::json!({
        "text": format!("Reminder: {title}"),
        "blocks": blocks
    })
}

fn clip(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.chars().count() >= max_chars {
            break;
        }
        out.push(ch);
    }
    out
}

pub fn enqueue_fired(conn: &Connection, item: &schedule::Fired, now: i64) -> AppResult<()> {
    let repeat = repeat_summary(&item.repeat_kind, item.repeat_every, &item.repeat_unit);
    let payload = reminder_payload(
        &item.title,
        &item.body,
        &format_due(item.due_at),
        repeat.as_deref(),
    );
    let text = serde_json::to_string(&payload)?;
    enqueue(conn, &text, now)?;
    Ok(())
}

pub fn enqueue(conn: &Connection, payload: &str, now: i64) -> AppResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO slack_outbox (id, payload, attempts, next_attempt_at, last_error, created_at)
         VALUES (?1, ?2, 0, ?3, '', ?3)",
        params![id, payload, now],
    )?;
    Ok(id)
}

#[derive(Debug, Clone)]
pub struct OutboxJob {
    pub id: String,
    pub payload: String,
}

pub fn due_jobs(conn: &Connection, now: i64) -> AppResult<Vec<OutboxJob>> {
    let mut stmt = conn.prepare(
        "SELECT id, payload FROM slack_outbox
         WHERE next_attempt_at <= ?1 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map([now], |row| {
        Ok(OutboxJob {
            id: row.get(0)?,
            payload: row.get(1)?,
        })
    })?;
    let mut jobs = Vec::new();
    for row in rows {
        jobs.push(row?);
    }
    Ok(jobs)
}

pub fn has_due(conn: &Connection, now: i64) -> AppResult<bool> {
    Ok(!due_jobs(conn, now)?.is_empty())
}

pub fn backoff_ms(attempts: i64) -> i64 {
    let shift = attempts.saturating_sub(1).clamp(0, 10) as u32;
    5_000i64
        .checked_shl(shift)
        .unwrap_or(3_600_000)
        .min(3_600_000)
}

pub fn mark_sent(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM slack_outbox WHERE id = ?1", [id])?;
    Ok(())
}

pub fn mark_retry(conn: &Connection, id: &str, now: i64, message: &str) -> AppResult<()> {
    let attempts: i64 = conn
        .query_row(
            "SELECT attempts FROM slack_outbox WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap_or(0)
        + 1;
    let next = now.saturating_add(backoff_ms(attempts));
    conn.execute(
        "UPDATE slack_outbox SET attempts = ?2, next_attempt_at = ?3, last_error = ?4 WHERE id = ?1",
        params![id, attempts, next, scrub(message)],
    )?;
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FlushStats {
    pub sent: usize,
    pub failed: usize,
    pub waiting: usize,
}

pub fn flush<F>(
    conn: &Connection,
    now: i64,
    webhook: Option<&str>,
    mut send: F,
) -> AppResult<FlushStats>
where
    F: FnMut(&str, &str) -> Result<(), String>,
{
    let jobs = due_jobs(conn, now)?;
    let mut stats = FlushStats::default();
    let Some(webhook) = webhook.filter(|url| validate_webhook(url).is_ok()) else {
        stats.waiting = jobs.len();
        return Ok(stats);
    };
    for job in jobs {
        match send(webhook, &job.payload) {
            Ok(()) => {
                mark_sent(conn, &job.id)?;
                stats.sent += 1;
            }
            Err(message) => {
                mark_retry(conn, &job.id, now, &message)?;
                stats.failed += 1;
            }
        }
    }
    Ok(stats)
}

pub fn post_webhook(webhook: &str, payload: &str) -> Result<(), String> {
    let webhook = validate_webhook(webhook)
        .map_err(|_| "The saved webhook is not a Slack incoming webhook.".to_string())?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not start the Slack request.".to_string())?;
    // Do not format the reqwest error: its Display includes the webhook URL.
    let response = client
        .post(webhook)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(payload.to_owned())
        .send()
        .map_err(|err| -> String {
            if err.is_timeout() {
                "Slack did not respond in time. The message stays queued.".into()
            } else {
                "Could not reach Slack. The message stays queued.".into()
            }
        })?;
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        return Ok(());
    }
    let body = response.text().unwrap_or_default();
    Err(safe_status(status, &body))
}

pub fn safe_status(status: u16, body: &str) -> String {
    match status {
        404 => "Slack could not find that webhook. Check the URL in Settings.".into(),
        429 => "Slack asked OneKit to wait. The message stays queued.".into(),
        500..=599 => "Slack is unavailable. The message stays queued.".into(),
        _ => {
            let token = body.trim();
            if !token.is_empty()
                && token.len() <= 40
                && token
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                format!("Slack did not accept the message ({token}).")
            } else {
                "Slack did not accept the message.".into()
            }
        }
    }
}

fn scrub(message: &str) -> String {
    let cleaned = message.replace("https://hooks.slack.com", "the Slack webhook");
    let mut out = String::new();
    for ch in cleaned.chars().take(180) {
        out.push(ch);
    }
    out
}

pub fn webhook_ready(conn: &Connection, key_path: &Path) -> AppResult<bool> {
    Ok(read_webhook(conn, key_path)?.is_some())
}

pub fn read_webhook(conn: &Connection, key_path: &Path) -> AppResult<Option<String>> {
    let Some(stored) = settings::get(conn, WEBHOOK_KEY)? else {
        return Ok(None);
    };
    if stored.trim().is_empty() {
        return Ok(None);
    }
    let Ok(bytes) = std::fs::read(key_path) else {
        return Ok(None);
    };
    if bytes.len() != 32 {
        return Ok(None);
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    match open_secret(&key, &stored) {
        Ok(url) if validate_webhook(&url).is_ok() => Ok(Some(url)),
        _ => Ok(None),
    }
}

pub fn write_webhook(conn: &Connection, key_path: &Path, webhook: &str) -> AppResult<()> {
    let webhook = validate_webhook(webhook).map_err(fail)?;
    let key = load_or_create_key(key_path)?;
    let sealed = seal(&key, webhook)?;
    settings::set(conn, WEBHOOK_KEY, &sealed)
}

pub fn clear_webhook(conn: &Connection) -> AppResult<()> {
    settings::set(conn, WEBHOOK_KEY, "")
}

fn load_or_create_key(path: &Path) -> AppResult<[u8; 32]> {
    if let Ok(bytes) = std::fs::read(path) {
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
    }
    let mut key = [0u8; 32];
    getrandom::getrandom(&mut key).map_err(|_| fail("Could not create a local key."))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_key(path, &key)?;
    Ok(key)
}

fn write_key(path: &Path, key: &[u8; 32]) -> AppResult<()> {
    use std::io::Write;
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(key)?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, key)?;
    }
    Ok(())
}

fn seal(key: &[u8; 32], plain: &str) -> AppResult<String> {
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce).map_err(|_| fail("Could not seal the Slack webhook."))?;
    let mut cipher = plain.as_bytes().to_vec();
    xor_stream(key, &nonce, &mut cipher);
    let tag = mac(key, &nonce, &cipher);
    let mut packed = Vec::with_capacity(16 + 32 + cipher.len());
    packed.extend_from_slice(&nonce);
    packed.extend_from_slice(&tag);
    packed.extend_from_slice(&cipher);
    Ok(hex::encode(packed))
}

fn open_secret(key: &[u8; 32], stored: &str) -> Result<String, ()> {
    let packed = hex::decode(stored.trim()).map_err(|_| ())?;
    if packed.len() < 48 {
        return Err(());
    }
    let nonce: [u8; 16] = packed[..16].try_into().map_err(|_| ())?;
    let tag = &packed[16..48];
    let mut plain = packed[48..].to_vec();
    if !mac_eq(tag, &mac(key, &nonce, &plain)) {
        return Err(());
    }
    xor_stream(key, &nonce, &mut plain);
    String::from_utf8(plain).map_err(|_| ())
}

fn xor_stream(key: &[u8; 32], nonce: &[u8; 16], data: &mut [u8]) {
    let mut offset = 0;
    let mut counter = 0u32;
    while offset < data.len() {
        let mut hasher = Sha256::new();
        hasher.update(b"onekit-slack-stream-v1");
        hasher.update(key);
        hasher.update(nonce);
        hasher.update(counter.to_le_bytes());
        let block = hasher.finalize();
        for byte in block {
            if offset >= data.len() {
                break;
            }
            data[offset] ^= byte;
            offset += 1;
        }
        counter = counter.wrapping_add(1);
    }
}

fn mac(key: &[u8; 32], nonce: &[u8; 16], ciphertext: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"onekit-slack-mac-v1");
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(ciphertext);
    hasher.update(key);
    hasher.finalize().into()
}

fn mac_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right) {
        diff |= a ^ b;
    }
    diff == 0
}

fn test_payload() -> serde_json::Value {
    reminder_payload(
        "OneKit",
        "This is a test from Settings. Reminders you send to Slack will look like this.",
        &format_due(chrono::Utc::now().timestamp_millis()),
        None,
    )
}

pub fn poke(app: AppHandle) {
    if FLUSHING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    std::thread::spawn(move || {
        let _ = run_flush(&app);
        FLUSHING.store(false, Ordering::Release);
    });
}

fn run_flush(app: &AppHandle) -> AppResult<()> {
    let path = key_file(app)?;
    let now = chrono::Utc::now().timestamp_millis();
    let (webhook, jobs) = with_db(app, |conn| {
        Ok((read_webhook(conn, &path)?, due_jobs(conn, now)?))
    })?;
    let Some(webhook) = webhook else {
        return Ok(());
    };
    let mut results = Vec::new();
    for job in jobs {
        results.push((job.id, post_webhook(&webhook, &job.payload)));
    }
    let stamp = chrono::Utc::now().timestamp_millis();
    with_db(app, |conn| {
        for (id, result) in results {
            match result {
                Ok(()) => mark_sent(conn, &id)?,
                Err(message) => mark_retry(conn, &id, stamp, &message)?,
            }
        }
        Ok(())
    })
}

fn key_file(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| fail(err.to_string()))?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(KEY_FILE))
}

fn with_db<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
    let state = app.state::<AppState>();
    let conn = state
        .db
        .lock()
        .map_err(|_| fail("OneKit couldn't lock its database."))?;
    f(&conn)
}

fn require_pro(conn: &Connection) -> AppResult<()> {
    if license::unlocked(conn)? {
        Ok(())
    } else {
        Err(fail(
            "Slack delivery is part of Pro. The trial includes it.",
        ))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlackStatus {
    pub configured: bool,
}

#[tauri::command]
pub fn slack_status(app: AppHandle) -> AppResult<SlackStatus> {
    let path = key_file(&app)?;
    let configured = with_db(&app, |conn| webhook_ready(conn, &path))?;
    Ok(SlackStatus { configured })
}

#[tauri::command]
pub fn slack_save(app: AppHandle, webhook: String) -> AppResult<SlackStatus> {
    let path = key_file(&app)?;
    with_db(&app, |conn| {
        require_pro(conn)?;
        write_webhook(conn, &path, &webhook)
    })?;
    Ok(SlackStatus { configured: true })
}

#[tauri::command]
pub fn slack_clear(app: AppHandle) -> AppResult<SlackStatus> {
    with_db(&app, clear_webhook)?;
    Ok(SlackStatus { configured: false })
}

#[tauri::command]
pub fn slack_test(app: AppHandle) -> AppResult<()> {
    let path = key_file(&app)?;
    let webhook = with_db(&app, |conn| {
        require_pro(conn)?;
        read_webhook(conn, &path)?.ok_or_else(|| fail("Save a Slack webhook first."))
    })?;
    let payload = serde_json::to_string(&test_payload())?;
    post_webhook(&webhook, &payload).map_err(fail)
}

#[tauri::command]
pub fn slack_open_help() -> AppResult<()> {
    platform::open_url(HELP_URL).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use chrono::TimeZone;

    #[test]
    fn webhook_must_be_a_slack_services_url() {
        assert!(validate_webhook("https://hooks.slack.com/services/T1/B2/abc").is_ok());
        assert!(validate_webhook(" https://hooks.slack.com/services/T1/B2/abc ").is_ok());
        assert!(validate_webhook("https://example.com/services/T1/B2/abc").is_err());
        assert!(validate_webhook("https://hooks.slack.com/services/").is_err());
        assert!(validate_webhook("https://hooks.slack.com/services/T1/B2/abc?x=1").is_err());
        assert!(validate_webhook("http://hooks.slack.com/services/T1/B2/abc").is_err());
    }

    #[test]
    fn payload_includes_title_notes_due_and_repeat() {
        let value = reminder_payload(
            "Stand up",
            "Bring the notes",
            "Tue 16 Dec 2026, 09:00",
            Some("Repeats daily"),
        );
        let text = value.to_string();
        assert!(text.contains("Stand up"));
        assert!(text.contains("Bring the notes"));
        assert!(text.contains("Tue 16 Dec 2026, 09:00"));
        assert!(text.contains("Repeats daily"));
        assert_eq!(value["blocks"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn payload_omits_blank_notes_and_a_one_shot_repeat() {
        let value = reminder_payload("Stand up", "  ", "Tue 16 Dec 2026, 09:00", None);
        assert_eq!(value["blocks"].as_array().unwrap().len(), 2);
        assert!(!value.to_string().contains("Repeats"));
        assert!(repeat_summary("none", 1, "days").is_none());
        assert_eq!(
            repeat_summary("custom", 2, "hours").as_deref(),
            Some("Repeats every 2 hours")
        );
    }

    #[test]
    fn due_label_uses_local_time() {
        let due = 1_700_000_000_000;
        let expected = chrono::Local
            .timestamp_millis_opt(due)
            .single()
            .unwrap()
            .format("%a %d %b %Y, %H:%M")
            .to_string();
        assert_eq!(format_due(due), expected);
    }

    #[test]
    fn slack_falls_back_to_the_desktop_without_pro_or_a_webhook() {
        assert_eq!(channels("slack", "desktop", true, true), (false, true));
        assert_eq!(channels("slack", "desktop", false, true), (true, false));
        assert_eq!(channels("slack", "desktop", true, false), (true, false));
        assert_eq!(channels("both", "desktop", true, true), (true, true));
        assert_eq!(channels("default", "both", true, true), (true, true));
        assert_eq!(channels("desktop", "slack", true, true), (true, false));
    }

    #[test]
    fn sealed_webhook_is_not_plaintext_and_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("slack.key");
        let conn = open_memory().unwrap();
        let url = "https://hooks.slack.com/services/T123/B456/secretTokenValue";
        write_webhook(&conn, &path, url).unwrap();
        let stored: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'slack.webhook'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!stored.contains("secretTokenValue"));
        assert!(!stored.contains("hooks.slack.com"));
        assert_eq!(read_webhook(&conn, &path).unwrap().as_deref(), Some(url));
        let mut flipped = hex::decode(&stored).unwrap();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        settings::set(&conn, WEBHOOK_KEY, &hex::encode(flipped)).unwrap();
        assert!(read_webhook(&conn, &path).unwrap().is_none());
    }

    #[test]
    fn status_text_never_echoes_a_webhook() {
        let message = safe_status(400, "see https://hooks.slack.com/services/T/B/secret");
        assert!(!message.contains("secret"));
        assert!(!message.contains("hooks.slack.com"));
        assert_eq!(
            safe_status(400, "invalid_payload"),
            "Slack did not accept the message (invalid_payload)."
        );
    }

    #[test]
    fn retry_queue_backs_off_then_sends() {
        let conn = open_memory().unwrap();
        let now = 1_000_000_i64;
        let url = "https://hooks.slack.com/services/T1/B2/abc";
        enqueue(&conn, "{\"text\":\"hi\"}", now).unwrap();
        let waiting = flush(&conn, now, None, |_url, _body| Ok(())).unwrap();
        assert_eq!(waiting.waiting, 1);
        assert_eq!(waiting.sent, 0);
        let attempts: i64 = conn
            .query_row("SELECT attempts FROM slack_outbox", [], |row| row.get(0))
            .unwrap();
        assert_eq!(attempts, 0);

        let mut calls = 0;
        let failed = flush(&conn, now, Some(url), |hook, body| {
            calls += 1;
            assert_eq!(hook, url);
            assert!(body.contains("hi"));
            Err("offline".into())
        })
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(failed.failed, 1);
        assert!(due_jobs(&conn, now).unwrap().is_empty());
        let next: i64 = conn
            .query_row("SELECT next_attempt_at FROM slack_outbox", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(next, now + backoff_ms(1));
        assert_eq!(backoff_ms(1), 5_000);
        assert!(backoff_ms(20) <= 3_600_000);

        let early = flush(&conn, now + 1_000, Some(url), |_hook, _body| {
            panic!("retried before the backoff");
        });
        assert!(early.is_ok());
        let sent = flush(&conn, next, Some(url), |_hook, _body| Ok(())).unwrap();
        assert_eq!(sent.sent, 1);
        assert!(due_jobs(&conn, next + 1).unwrap().is_empty());
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM slack_outbox", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }
}
