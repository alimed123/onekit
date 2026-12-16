use chrono::{NaiveDate, TimeZone};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{fail, AppResult};

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind {
    None,
    Daily,
    Weekly,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatUnit {
    Minutes,
    Hours,
    Days,
    Weeks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeat {
    pub kind: RepeatKind,
    pub every: i32,
    pub unit: RepeatUnit,
}

impl Repeat {
    pub fn none() -> Self {
        Self {
            kind: RepeatKind::None,
            every: 1,
            unit: RepeatUnit::Days,
        }
    }

    pub fn daily() -> Self {
        Self {
            kind: RepeatKind::Daily,
            every: 1,
            unit: RepeatUnit::Days,
        }
    }

    pub fn is_none(self) -> bool {
        self.kind == RepeatKind::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickPlan {
    pub fire: bool,
    pub status: &'static str,
    pub due_at: i64,
    pub snooze_until: Option<i64>,
}

/// Decide what one reminder should do at `now`.
///
/// A repeating reminder that was missed while the PC slept fires once. The
/// following due time jumps to the first slot strictly after `now`, so a week
/// offline does not dump a week of toasts.
pub fn plan_tick(
    status: &str,
    due_at: i64,
    snooze_until: Option<i64>,
    repeat: Repeat,
    now: i64,
) -> TickPlan {
    let wait = TickPlan {
        fire: false,
        status: "scheduled",
        due_at,
        snooze_until,
    };
    if status == "done" || status == "pending" {
        return TickPlan {
            fire: false,
            status: if status == "done" { "done" } else { "pending" },
            due_at,
            snooze_until: None,
        };
    }
    if status == "snoozed" {
        let until = snooze_until.unwrap_or(due_at);
        if until > now {
            return TickPlan {
                fire: false,
                status: "snoozed",
                due_at,
                snooze_until: Some(until),
            };
        }
        return after_fire(due_at, repeat, now);
    }
    if due_at > now {
        return wait;
    }
    after_fire(due_at, repeat, now)
}

fn after_fire(due_at: i64, repeat: Repeat, now: i64) -> TickPlan {
    if repeat.is_none() {
        return TickPlan {
            fire: true,
            status: "pending",
            due_at,
            snooze_until: None,
        };
    }
    let next = next_occurrence(due_at, now, repeat).unwrap_or(now.saturating_add(DAY_MS));
    TickPlan {
        fire: true,
        status: "scheduled",
        due_at: next,
        snooze_until: None,
    }
}

/// The next time this series should fire. When `due` is still in the future it
/// stays put. Otherwise the series is stepped forward until the result is after `now`.
pub fn next_occurrence(due: i64, now: i64, repeat: Repeat) -> Option<i64> {
    if repeat.is_none() {
        return None;
    }
    if due > now {
        return Some(due);
    }
    let mut cursor = due;
    for _ in 0..20_000 {
        cursor = add_step(cursor, repeat)?;
        if cursor > now {
            return Some(cursor);
        }
    }
    None
}

fn add_step(ms: i64, repeat: Repeat) -> Option<i64> {
    let every = (repeat.every.max(1) as i64).min(10_000);
    let delta = match repeat.kind {
        RepeatKind::None => return None,
        RepeatKind::Daily => every.checked_mul(DAY_MS)?,
        RepeatKind::Weekly => every.checked_mul(7)?.checked_mul(DAY_MS)?,
        RepeatKind::Custom => match repeat.unit {
            RepeatUnit::Minutes => every.checked_mul(60_000)?,
            RepeatUnit::Hours => every.checked_mul(3_600_000)?,
            RepeatUnit::Days => every.checked_mul(DAY_MS)?,
            RepeatUnit::Weeks => every.checked_mul(7)?.checked_mul(DAY_MS)?,
        },
    };
    ms.checked_add(delta)
}

pub fn parse_repeat(kind: &str, every: i32, unit: &str) -> AppResult<Repeat> {
    let kind = match kind {
        "none" | "" => RepeatKind::None,
        "daily" => RepeatKind::Daily,
        "weekly" => RepeatKind::Weekly,
        "custom" => RepeatKind::Custom,
        other => return Err(fail(format!("Unknown repeat \"{other}\"."))),
    };
    let unit = match unit {
        "minute" | "minutes" => RepeatUnit::Minutes,
        "hour" | "hours" => RepeatUnit::Hours,
        "day" | "days" | "" => RepeatUnit::Days,
        "week" | "weeks" => RepeatUnit::Weeks,
        other => return Err(fail(format!("Unknown repeat unit \"{other}\"."))),
    };
    if kind == RepeatKind::Custom && every < 1 {
        return Err(fail("Custom repeat needs an interval of at least 1."));
    }
    Ok(Repeat {
        kind,
        every: every.max(1),
        unit,
    })
}

pub fn repeat_parts(repeat: Repeat) -> (&'static str, i32, &'static str) {
    let kind = match repeat.kind {
        RepeatKind::None => "none",
        RepeatKind::Daily => "daily",
        RepeatKind::Weekly => "weekly",
        RepeatKind::Custom => "custom",
    };
    let unit = match repeat.unit {
        RepeatUnit::Minutes => "minutes",
        RepeatUnit::Hours => "hours",
        RepeatUnit::Days => "days",
        RepeatUnit::Weeks => "weeks",
    };
    (kind, repeat.every.max(1), unit)
}

/// 09:00 local on a `YYYY-MM-DD` task due date, stored as a UTC instant.
pub fn morning_millis(date: &str) -> AppResult<i64> {
    let naive_date = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d")
        .map_err(|_| fail("A task due date looks like 2026-04-02."))?;
    let naive = naive_date
        .and_hms_opt(9, 0, 0)
        .ok_or_else(|| fail("Could not build 09:00 on that date."))?;
    let local = chrono::Local
        .from_local_datetime(&naive)
        .single()
        .or_else(|| chrono::Local.from_local_datetime(&naive).earliest())
        .ok_or_else(|| fail("That due date is not a real local time."))?;
    Ok(local.timestamp_millis())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeReminder {
    pub id: String,
    pub title: String,
    pub due_at: i64,
    pub status: String,
    pub repeat_kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub title: String,
    pub body: String,
    pub due_at: i64,
    pub repeat_kind: String,
    pub repeat_every: i32,
    pub repeat_unit: String,
    pub task_id: Option<String>,
    pub status: String,
    pub snooze_until: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub delivery: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderDraft {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub body: String,
    pub due_at: i64,
    #[serde(default)]
    pub repeat_kind: String,
    #[serde(default = "one")]
    pub repeat_every: i32,
    #[serde(default)]
    pub repeat_unit: String,
    #[serde(default)]
    pub delivery: String,
}

fn one() -> i32 {
    1
}

#[derive(Debug, Clone)]
pub struct Fired {
    pub id: String,
    pub title: String,
    pub body: String,
    pub due_at: i64,
    pub repeat_kind: String,
    pub repeat_every: i32,
    pub repeat_unit: String,
    pub delivery: String,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn row_reminder(row: &rusqlite::Row<'_>) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: row.get(0)?,
        title: row.get(1)?,
        body: row.get(2)?,
        due_at: row.get(3)?,
        repeat_kind: row.get(4)?,
        repeat_every: row.get(5)?,
        repeat_unit: row.get(6)?,
        task_id: row.get(7)?,
        status: row.get(8)?,
        snooze_until: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        delivery: row.get(12)?,
    })
}

const SELECT: &str = "SELECT id, title, body, due_at, repeat_kind, repeat_every, repeat_unit, task_id, status, snooze_until, created_at, updated_at, delivery FROM reminders";

pub fn list_reminders(conn: &Connection, include_done: bool) -> AppResult<Vec<Reminder>> {
    let sql = if include_done {
        format!("{SELECT} ORDER BY due_at ASC")
    } else {
        format!("{SELECT} WHERE status != 'done' ORDER BY CASE status WHEN 'pending' THEN 0 WHEN 'snoozed' THEN 1 ELSE 2 END, due_at ASC")
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], row_reminder)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn home_reminders(conn: &Connection, limit: usize) -> AppResult<Vec<HomeReminder>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, due_at, status, repeat_kind FROM reminders
         WHERE status != 'done'
         ORDER BY CASE status WHEN 'pending' THEN 0 WHEN 'snoozed' THEN 1 ELSE 2 END, due_at ASC
         LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit as i64], |row| {
        Ok(HomeReminder {
            id: row.get(0)?,
            title: row.get(1)?,
            due_at: row.get(2)?,
            status: row.get(3)?,
            repeat_kind: row.get(4)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn save_reminder(conn: &Connection, draft: ReminderDraft) -> AppResult<Reminder> {
    let title = draft.title.trim();
    if title.is_empty() {
        return Err(fail("A reminder needs a title."));
    }
    if draft.due_at <= 0 {
        return Err(fail("Pick a date and time."));
    }
    let repeat = parse_repeat(&draft.repeat_kind, draft.repeat_every, &draft.repeat_unit)?;
    let (kind, every, unit) = repeat_parts(repeat);
    let delivery = normalize_delivery(&draft.delivery);
    let now = now_ms();
    let id = draft
        .id
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let exists: bool = conn
        .query_row("SELECT 1 FROM reminders WHERE id = ?1", [&id], |_| Ok(()))
        .is_ok();
    if exists {
        conn.execute(
            "UPDATE reminders SET title = ?2, body = ?3, due_at = ?4, repeat_kind = ?5, repeat_every = ?6, repeat_unit = ?7, delivery = ?8, status = 'scheduled', snooze_until = NULL, updated_at = ?9 WHERE id = ?1",
            params![
                id,
                title,
                draft.body.trim(),
                draft.due_at,
                kind,
                every,
                unit,
                delivery,
                now
            ],
        )?;
    } else {
        conn.execute(
            "INSERT INTO reminders (id, title, body, due_at, repeat_kind, repeat_every, repeat_unit, task_id, status, snooze_until, last_fired_at, created_at, updated_at, delivery)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, 'scheduled', NULL, NULL, ?8, ?8, ?9)",
            params![
                id,
                title,
                draft.body.trim(),
                draft.due_at,
                kind,
                every,
                unit,
                now,
                delivery
            ],
        )?;
    }
    get_reminder(conn, &id)
}

pub fn normalize_delivery(value: &str) -> &'static str {
    match value.trim() {
        "slack" => "slack",
        "both" => "both",
        "default" => "default",
        _ => "desktop",
    }
}

pub fn set_delivery(conn: &Connection, id: &str, delivery: &str) -> AppResult<Reminder> {
    let current = get_reminder(conn, id)?;
    if current.task_id.is_some() {
        return Err(fail("Task reminders use the delivery default in Settings."));
    }
    let delivery = match normalize_delivery(delivery) {
        "default" => "desktop",
        other => other,
    };
    conn.execute(
        "UPDATE reminders SET delivery = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, delivery, now_ms()],
    )?;
    get_reminder(conn, id)
}

pub fn get_reminder(conn: &Connection, id: &str) -> AppResult<Reminder> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), [id], row_reminder)
        .map_err(|_| fail("That reminder is no longer here."))
}

pub fn snooze_reminder(conn: &Connection, id: &str, minutes: i64) -> AppResult<Reminder> {
    if !(1..=7 * 24 * 60).contains(&minutes) {
        return Err(fail("Snooze between 1 minute and 7 days."));
    }
    let until = now_ms() + minutes * 60_000;
    let changed = conn.execute(
        "UPDATE reminders SET status = 'snoozed', snooze_until = ?2, updated_at = ?3 WHERE id = ?1 AND status != 'done'",
        params![id, until, now_ms()],
    )?;
    if changed == 0 {
        return Err(fail("That reminder is no longer here."));
    }
    get_reminder(conn, id)
}

pub fn complete_reminder(conn: &Connection, id: &str) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE reminders SET status = 'done', snooze_until = NULL, updated_at = ?2 WHERE id = ?1",
        params![id, now_ms()],
    )?;
    if changed == 0 {
        return Err(fail("That reminder is no longer here."));
    }
    Ok(())
}

pub fn delete_reminder(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM reminders WHERE id = ?1", [id])?;
    Ok(())
}

pub fn delete_task_reminder(conn: &Connection, task_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM reminders WHERE task_id = ?1", [task_id])?;
    Ok(())
}

/// Keep a task's due date attached to one reminder at 09:00 local.
pub fn sync_task_reminder(
    conn: &Connection,
    task_id: &str,
    title: &str,
    status: &str,
    due_date: Option<&str>,
) -> AppResult<()> {
    let now = now_ms();
    if status == "done" || due_date.map(str::trim).unwrap_or("").is_empty() {
        conn.execute(
            "UPDATE reminders SET status = 'done', snooze_until = NULL, updated_at = ?2 WHERE task_id = ?1 AND status != 'done'",
            params![task_id, now],
        )?;
        return Ok(());
    }
    let due_at = morning_millis(due_date.unwrap_or(""))?;
    let title = title.trim();
    let existing: Option<(String, i64)> = conn
        .query_row(
            "SELECT id, due_at FROM reminders WHERE task_id = ?1",
            [task_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();
    if let Some((id, previous_due)) = existing {
        if previous_due != due_at {
            conn.execute(
                "UPDATE reminders SET title = ?2, due_at = ?3, status = 'scheduled', snooze_until = NULL, updated_at = ?4 WHERE id = ?1",
                params![id, title, due_at, now],
            )?;
        } else {
            conn.execute(
                "UPDATE reminders SET title = ?2, status = CASE WHEN status = 'done' THEN 'scheduled' ELSE status END, updated_at = ?3 WHERE id = ?1",
                params![id, title, now],
            )?;
        }
    } else {
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO reminders (id, title, body, due_at, repeat_kind, repeat_every, repeat_unit, task_id, status, snooze_until, last_fired_at, created_at, updated_at)
             VALUES (?1, ?2, '', ?3, 'none', 1, 'days', ?4, 'scheduled', NULL, NULL, ?5, ?5)",
            params![id, title, due_at, task_id, now],
        )?;
    }
    Ok(())
}

pub fn sync_open_tasks(conn: &Connection) -> AppResult<()> {
    let mut stmt = conn.prepare("SELECT id, title, status, due_date FROM tasks")?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row?);
    }
    drop(stmt);
    for (id, title, status, due) in tasks {
        sync_task_reminder(conn, &id, &title, &status, due.as_deref())?;
    }
    Ok(())
}

/// Apply the scheduler to every open reminder and return the ones that should toast.
pub fn tick(conn: &Connection, now: i64) -> AppResult<Vec<Fired>> {
    let open = list_reminders(conn, false)?;
    let mut fired = Vec::new();
    for reminder in open {
        let repeat = parse_repeat(
            &reminder.repeat_kind,
            reminder.repeat_every,
            &reminder.repeat_unit,
        )?;
        let plan = plan_tick(
            &reminder.status,
            reminder.due_at,
            reminder.snooze_until,
            repeat,
            now,
        );
        if !plan.fire
            && plan.status == reminder.status
            && plan.due_at == reminder.due_at
            && plan.snooze_until == reminder.snooze_until
        {
            continue;
        }
        conn.execute(
            "UPDATE reminders SET status = ?2, due_at = ?3, snooze_until = ?4, last_fired_at = CASE WHEN ?5 = 1 THEN ?6 ELSE last_fired_at END, updated_at = ?6 WHERE id = ?1",
            params![
                reminder.id,
                plan.status,
                plan.due_at,
                plan.snooze_until,
                if plan.fire { 1 } else { 0 },
                now
            ],
        )?;
        if plan.fire {
            fired.push(Fired {
                id: reminder.id,
                title: reminder.title,
                body: reminder.body,
                due_at: reminder.due_at,
                repeat_kind: reminder.repeat_kind,
                repeat_every: reminder.repeat_every,
                repeat_unit: reminder.repeat_unit,
                delivery: reminder.delivery,
            });
        }
    }
    Ok(fired)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;

    #[test]
    fn missed_daily_fires_once_and_lands_in_the_future() {
        let now = 1_700_000_000_000;
        let due = now - 6 * DAY_MS;
        let plan = plan_tick("scheduled", due, None, Repeat::daily(), now);
        assert!(plan.fire);
        assert_eq!(plan.status, "scheduled");
        assert!(plan.due_at > now);
        assert!(plan.due_at - now <= DAY_MS);
    }

    #[test]
    fn a_week_of_missed_custom_hours_still_fires_once() {
        let now = 1_700_000_000_000;
        let due = now - 10 * 3_600_000;
        let repeat = Repeat {
            kind: RepeatKind::Custom,
            every: 2,
            unit: RepeatUnit::Hours,
        };
        let plan = plan_tick("scheduled", due, None, repeat, now);
        assert!(plan.fire);
        assert!(plan.due_at > now);
        assert!(plan.due_at - now <= 2 * 3_600_000);
    }

    #[test]
    fn snooze_waits_then_fires_without_repeating_the_toast() {
        let now = 1_700_000_000_000;
        let waiting = plan_tick(
            "snoozed",
            now - DAY_MS,
            Some(now + 60_000),
            Repeat::none(),
            now,
        );
        assert!(!waiting.fire);
        let due = plan_tick("snoozed", now - DAY_MS, Some(now - 1), Repeat::none(), now);
        assert!(due.fire);
        assert_eq!(due.status, "pending");
        let again = plan_tick("pending", due.due_at, None, Repeat::none(), now + 5_000);
        assert!(!again.fire);
    }

    #[test]
    fn weekly_step_is_seven_days() {
        let due = 1_700_000_000_000;
        let repeat = Repeat {
            kind: RepeatKind::Weekly,
            every: 1,
            unit: RepeatUnit::Weeks,
        };
        let next = next_occurrence(due, due, repeat).unwrap();
        assert_eq!(next - due, 7 * DAY_MS);
    }

    #[test]
    fn tick_persists_catch_up_and_snooze() {
        let conn = open_memory().unwrap();
        let now = 1_700_000_000_000;
        conn.execute(
            "INSERT INTO reminders (id, title, body, due_at, repeat_kind, repeat_every, repeat_unit, task_id, status, snooze_until, last_fired_at, created_at, updated_at)
             VALUES ('a', 'Stand up', '', ?1, 'daily', 1, 'days', NULL, 'scheduled', NULL, NULL, ?1, ?1)",
            [now - 3 * DAY_MS],
        )
        .unwrap();
        let fired = tick(&conn, now).unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].title, "Stand up");
        let again = tick(&conn, now).unwrap();
        assert!(again.is_empty());
        snooze_reminder(&conn, "a", 10).unwrap();
        let stored = get_reminder(&conn, "a").unwrap();
        assert_eq!(stored.status, "snoozed");
        let quiet = tick(&conn, now).unwrap();
        assert!(quiet.is_empty());
    }

    #[test]
    fn task_due_dates_become_a_morning_reminder() {
        let conn = open_memory().unwrap();
        sync_task_reminder(
            &conn,
            "task-1",
            "Ship the build",
            "todo",
            Some("2026-06-02"),
        )
        .unwrap();
        let items = list_reminders(&conn, false).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Ship the build");
        assert!(items[0].task_id.as_deref() == Some("task-1"));
        let expected = morning_millis("2026-06-02").unwrap();
        assert_eq!(items[0].due_at, expected);
        sync_task_reminder(
            &conn,
            "task-1",
            "Ship the build",
            "done",
            Some("2026-06-02"),
        )
        .unwrap();
        assert!(list_reminders(&conn, false).unwrap().is_empty());
    }
}
