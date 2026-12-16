use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{fail, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummary {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub excerpt: String,
    pub pinned: bool,
    pub tags: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub folder_id: Option<String>,
    pub title: String,
    pub body: String,
    pub pinned: bool,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDraft {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub color: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub notes: String,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDraft {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub priority: String,
    #[serde(default)]
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub path: String,
    pub kind: String,
    pub label: String,
    pub opened_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeSnapshot {
    pub pinned_notes: Vec<NoteSummary>,
    pub today_tasks: Vec<Task>,
    pub recent_files: Vec<RecentFile>,
    pub reminders: Vec<crate::schedule::HomeReminder>,
    pub open_tasks: i64,
    pub notes_count: i64,
}

pub fn open_file(path: &std::path::Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    migrate(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_memory() -> AppResult<Connection> {
    let conn = Connection::open_in_memory()?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA busy_timeout = 3000;

        CREATE TABLE IF NOT EXISTS folders (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS notes (
            id TEXT PRIMARY KEY,
            folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            pinned INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tags (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE
        );

        CREATE TABLE IF NOT EXISTS note_tags (
            note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
            tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
            PRIMARY KEY (note_id, tag_id)
        );

        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            color TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY,
            project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
            title TEXT NOT NULL,
            notes TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL,
            priority TEXT NOT NULL,
            due_date TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            completed_at INTEGER
        );

        CREATE TABLE IF NOT EXISTS recent_files (
            path TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            label TEXT NOT NULL,
            opened_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS clipboard_items (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            text TEXT,
            image_path TEXT,
            pinned INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            bytes INTEGER NOT NULL DEFAULT 0,
            content_hash TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS reminders (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            body TEXT NOT NULL DEFAULT '',
            due_at INTEGER NOT NULL,
            repeat_kind TEXT NOT NULL,
            repeat_every INTEGER NOT NULL DEFAULT 1,
            repeat_unit TEXT NOT NULL DEFAULT 'day',
            task_id TEXT,
            status TEXT NOT NULL,
            snooze_until INTEGER,
            last_fired_at INTEGER,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            delivery TEXT NOT NULL DEFAULT 'default'
        );

        CREATE TABLE IF NOT EXISTS slack_outbox (
            id TEXT PRIMARY KEY,
            payload TEXT NOT NULL,
            attempts INTEGER NOT NULL DEFAULT 0,
            next_attempt_at INTEGER NOT NULL,
            last_error TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_notes_updated ON notes(updated_at);
        CREATE INDEX IF NOT EXISTS idx_tasks_due ON tasks(due_date);
        CREATE INDEX IF NOT EXISTS idx_clipboard_created ON clipboard_items(created_at);
        CREATE INDEX IF NOT EXISTS idx_reminders_due ON reminders(due_at);
        CREATE INDEX IF NOT EXISTS idx_reminders_task ON reminders(task_id);

        CREATE TABLE IF NOT EXISTS snippets (
            id TEXT PRIMARY KEY,
            folder TEXT NOT NULL DEFAULT '',
            trigger TEXT NOT NULL,
            replacement TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_snippets_trigger ON snippets(trigger);
        ",
    )?;
    ensure_column(
        conn,
        "reminders",
        "delivery",
        "TEXT NOT NULL DEFAULT 'default'",
    )?;
    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, definition: &str) -> AppResult<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(());
        }
    }
    conn.execute(
        &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
        [],
    )?;
    Ok(())
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn today_string() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn excerpt(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = flat.chars();
    let text: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        format!("{text}…")
    } else {
        text
    }
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn tags_for(conn: &Connection, note_id: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
         JOIN note_tags nt ON nt.tag_id = t.id
         WHERE nt.note_id = ?1
         ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([note_id], |row| row.get(0))?;
    let mut tags = Vec::new();
    for row in rows {
        tags.push(row?);
    }
    Ok(tags)
}

pub fn list_notes(
    conn: &Connection,
    folder_id: Option<&str>,
    query: &str,
    tag: &str,
) -> AppResult<Vec<NoteSummary>> {
    let pattern = like_pattern(query);
    let mut stmt = conn.prepare(
        "SELECT id, folder_id, title, body, pinned, updated_at FROM notes
         WHERE (?1 IS NULL OR folder_id = ?1)
           AND (?2 = '' OR title LIKE ?3 ESCAPE '\\' OR body LIKE ?3 ESCAPE '\\')
           AND (?4 = '' OR EXISTS (
                SELECT 1 FROM note_tags nt
                JOIN tags t ON t.id = nt.tag_id
                WHERE nt.note_id = notes.id AND t.name = ?4 COLLATE NOCASE
           ))
         ORDER BY pinned DESC, updated_at DESC",
    )?;
    let rows = stmt.query_map(params![folder_id, query, pattern, tag], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, i64>(5)?,
        ))
    })?;
    let mut notes = Vec::new();
    for row in rows {
        let (id, folder_id, title, body, pinned, updated_at) = row?;
        notes.push(NoteSummary {
            tags: tags_for(conn, &id)?,
            id,
            folder_id,
            title,
            excerpt: excerpt(&body),
            pinned: pinned != 0,
            updated_at,
        });
    }
    Ok(notes)
}

fn like_pattern(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

pub fn get_note(conn: &Connection, id: &str) -> AppResult<Note> {
    let mut stmt = conn.prepare(
        "SELECT id, folder_id, title, body, pinned, created_at, updated_at FROM notes WHERE id = ?1",
    )?;
    let mut rows = stmt.query(params![id])?;
    let Some(row) = rows.next()? else {
        return Err(fail("That note is no longer here."));
    };
    Ok(Note {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        pinned: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        tags: tags_for(conn, id)?,
    })
}

pub fn save_note(conn: &Connection, draft: NoteDraft) -> AppResult<Note> {
    let title = {
        let trimmed = draft.title.trim();
        if trimmed.is_empty() {
            "Untitled".to_string()
        } else {
            trimmed.chars().take(200).collect()
        }
    };
    if draft.body.len() > 2_000_000 {
        return Err(fail("That note is larger than 2 million characters."));
    }
    let folder_id = blank_to_none(draft.folder_id);
    if let Some(folder) = &folder_id {
        let found: i64 = conn.query_row(
            "SELECT COUNT(*) FROM folders WHERE id = ?1",
            [folder],
            |row| row.get(0),
        )?;
        if found == 0 {
            return Err(fail("That folder no longer exists."));
        }
    }
    let now = now_ms();
    let id = match blank_to_none(draft.id) {
        Some(id) => {
            let updated = conn.execute(
                "UPDATE notes SET folder_id = ?1, title = ?2, body = ?3, pinned = ?4, updated_at = ?5 WHERE id = ?6",
                params![folder_id, title, draft.body, i64::from(draft.pinned), now, id],
            )?;
            if updated == 0 {
                return Err(fail("That note is no longer here."));
            }
            id
        }
        None => {
            let id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO notes (id, folder_id, title, body, pinned, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    id,
                    folder_id,
                    title,
                    draft.body,
                    i64::from(draft.pinned),
                    now
                ],
            )?;
            id
        }
    };
    set_tags(conn, &id, &draft.tags)?;
    get_note(conn, &id)
}

fn set_tags(conn: &Connection, note_id: &str, tags: &[String]) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM note_tags WHERE note_id = ?1", [note_id])?;
    for raw in tags {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        let name: String = name.chars().take(40).collect();
        let tag_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO tags (id, name) VALUES (?1, ?2) ON CONFLICT(name) DO NOTHING",
            params![tag_id, name],
        )?;
        let stored: String = tx.query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            [&name],
            |row| row.get(0),
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO note_tags (note_id, tag_id) VALUES (?1, ?2)",
            params![note_id, stored],
        )?;
    }
    tx.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM note_tags)",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn delete_note(conn: &Connection, id: &str) -> AppResult<()> {
    let removed = conn.execute("DELETE FROM notes WHERE id = ?1", [id])?;
    if removed == 0 {
        return Err(fail("That note is no longer here."));
    }
    conn.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM note_tags)",
        [],
    )?;
    Ok(())
}

pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> AppResult<()> {
    let updated = conn.execute(
        "UPDATE notes SET pinned = ?1 WHERE id = ?2",
        params![i64::from(pinned), id],
    )?;
    if updated == 0 {
        return Err(fail("That note is no longer here."));
    }
    Ok(())
}

pub fn list_folders(conn: &Connection) -> AppResult<Vec<Folder>> {
    let mut stmt =
        conn.prepare("SELECT id, name, created_at FROM folders ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], |row| {
        Ok(Folder {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;
    let mut folders = Vec::new();
    for row in rows {
        folders.push(row?);
    }
    Ok(folders)
}

pub fn create_folder(conn: &Connection, name: &str) -> AppResult<Folder> {
    let name = name.trim();
    if name.is_empty() {
        return Err(fail("Give the folder a name."));
    }
    let folder = Folder {
        id: Uuid::new_v4().to_string(),
        name: name.chars().take(80).collect(),
        created_at: now_ms(),
    };
    conn.execute(
        "INSERT INTO folders (id, name, created_at) VALUES (?1, ?2, ?3)",
        params![folder.id, folder.name, folder.created_at],
    )?;
    Ok(folder)
}

pub fn rename_folder(conn: &Connection, id: &str, name: &str) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(fail("Give the folder a name."));
    }
    let name: String = name.chars().take(80).collect();
    let updated = conn.execute(
        "UPDATE folders SET name = ?1 WHERE id = ?2",
        params![name, id],
    )?;
    if updated == 0 {
        return Err(fail("That folder is no longer here."));
    }
    Ok(())
}

pub fn delete_folder(conn: &Connection, id: &str) -> AppResult<()> {
    let removed = conn.execute("DELETE FROM folders WHERE id = ?1", [id])?;
    if removed == 0 {
        return Err(fail("That folder is no longer here."));
    }
    Ok(())
}

fn clean_status(status: &str) -> AppResult<&str> {
    match status {
        "todo" | "doing" | "done" => Ok(status),
        _ => Err(fail("Status must be todo, doing, or done.")),
    }
}

fn clean_priority(priority: &str) -> AppResult<&str> {
    match priority {
        "low" | "normal" | "high" | "urgent" => Ok(priority),
        _ => Err(fail("Priority must be low, normal, high, or urgent.")),
    }
}

fn clean_date(value: Option<String>) -> AppResult<Option<String>> {
    let Some(value) = blank_to_none(value) else {
        return Ok(None);
    };
    chrono::NaiveDate::parse_from_str(&value, "%Y-%m-%d")
        .map_err(|_| fail("Due dates use the form YYYY-MM-DD."))?;
    Ok(Some(value))
}

fn map_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        notes: row.get(3)?,
        status: row.get(4)?,
        priority: row.get(5)?,
        due_date: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        completed_at: row.get(9)?,
    })
}

const TASK_COLUMNS: &str =
    "id, project_id, title, notes, status, priority, due_date, created_at, updated_at, completed_at";

pub fn list_tasks(
    conn: &Connection,
    project_id: Option<&str>,
    status: Option<&str>,
    today_only: bool,
    today: &str,
) -> AppResult<Vec<Task>> {
    let status = status.filter(|value| !value.is_empty());
    let mut stmt = conn.prepare(&format!(
        "SELECT {TASK_COLUMNS} FROM tasks
         WHERE (?1 IS NULL OR project_id = ?1)
           AND (?2 IS NULL OR status = ?2)
           AND (?3 = 0 OR (
                due_date IS NOT NULL AND due_date <= ?4 AND (status != 'done' OR due_date = ?4)
           ))"
    ))?;
    let rows = stmt.query_map(
        params![project_id, status, i64::from(today_only), today],
        map_task,
    )?;
    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row?);
    }
    tasks.sort_by(|left, right| {
        priority_rank(&left.priority)
            .cmp(&priority_rank(&right.priority))
            .then(left.due_date.cmp(&right.due_date))
            .then(right.updated_at.cmp(&left.updated_at))
    });
    Ok(tasks)
}

fn priority_rank(priority: &str) -> u8 {
    match priority {
        "urgent" => 0,
        "high" => 1,
        "normal" => 2,
        _ => 3,
    }
}

pub fn save_task(conn: &Connection, draft: TaskDraft) -> AppResult<Task> {
    let title = draft.title.trim();
    if title.is_empty() {
        return Err(fail("Give the task a title."));
    }
    let title: String = title.chars().take(240).collect();
    if draft.notes.len() > 20_000 {
        return Err(fail("That task note is too long."));
    }
    let status = if draft.status.trim().is_empty() {
        "todo"
    } else {
        clean_status(draft.status.trim())?
    };
    let priority = if draft.priority.trim().is_empty() {
        "normal"
    } else {
        clean_priority(draft.priority.trim())?
    };
    let due_date = clean_date(draft.due_date)?;
    let project_id = blank_to_none(draft.project_id);
    if let Some(project) = &project_id {
        let found: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE id = ?1",
            [project],
            |row| row.get(0),
        )?;
        if found == 0 {
            return Err(fail("That project no longer exists."));
        }
    }
    let now = now_ms();
    let completed_at = if status == "done" { Some(now) } else { None };
    let id = match blank_to_none(draft.id) {
        Some(id) => {
            let existing: Option<Option<i64>> = conn
                .query_row(
                    "SELECT completed_at FROM tasks WHERE id = ?1",
                    [&id],
                    |row| row.get(0),
                )
                .ok();
            let Some(previous) = existing else {
                return Err(fail("That task is no longer here."));
            };
            let completed_at = if status == "done" {
                previous.or(Some(now))
            } else {
                None
            };
            conn.execute(
                "UPDATE tasks SET project_id = ?1, title = ?2, notes = ?3, status = ?4, priority = ?5,
                 due_date = ?6, updated_at = ?7, completed_at = ?8 WHERE id = ?9",
                params![project_id, title, draft.notes, status, priority, due_date, now, completed_at, id],
            )?;
            id
        }
        None => {
            let id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO tasks (id, project_id, title, notes, status, priority, due_date, created_at, updated_at, completed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
                params![id, project_id, title, draft.notes, status, priority, due_date, now, completed_at],
            )?;
            id
        }
    };
    get_task(conn, &id)
}

pub fn get_task(conn: &Connection, id: &str) -> AppResult<Task> {
    conn.query_row(
        &format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?1"),
        [id],
        map_task,
    )
    .map_err(|_| fail("That task is no longer here."))
}

pub fn delete_task(conn: &Connection, id: &str) -> AppResult<()> {
    let removed = conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
    if removed == 0 {
        return Err(fail("That task is no longer here."));
    }
    Ok(())
}

pub fn set_task_status(conn: &Connection, id: &str, status: &str) -> AppResult<Task> {
    let status = clean_status(status)?;
    let now = now_ms();
    let current = get_task(conn, id)?;
    let completed_at = if status == "done" {
        current.completed_at.or(Some(now))
    } else {
        None
    };
    conn.execute(
        "UPDATE tasks SET status = ?1, updated_at = ?2, completed_at = ?3 WHERE id = ?4",
        params![status, now, completed_at, id],
    )?;
    get_task(conn, id)
}

pub fn list_projects(conn: &Connection) -> AppResult<Vec<Project>> {
    let mut stmt = conn
        .prepare("SELECT id, name, color, created_at FROM projects ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], |row| {
        Ok(Project {
            id: row.get(0)?,
            name: row.get(1)?,
            color: row.get(2)?,
            created_at: row.get(3)?,
        })
    })?;
    let mut projects = Vec::new();
    for row in rows {
        projects.push(row?);
    }
    Ok(projects)
}

pub fn create_project(conn: &Connection, name: &str, color: &str) -> AppResult<Project> {
    let name = name.trim();
    if name.is_empty() {
        return Err(fail("Give the project a name."));
    }
    let color = if color.trim().is_empty() {
        "#e07a3d"
    } else {
        color.trim()
    };
    let project = Project {
        id: Uuid::new_v4().to_string(),
        name: name.chars().take(80).collect(),
        color: color.chars().take(32).collect(),
        created_at: now_ms(),
    };
    conn.execute(
        "INSERT INTO projects (id, name, color, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![project.id, project.name, project.color, project.created_at],
    )?;
    Ok(project)
}

pub fn delete_project(conn: &Connection, id: &str) -> AppResult<()> {
    let removed = conn.execute("DELETE FROM projects WHERE id = ?1", [id])?;
    if removed == 0 {
        return Err(fail("That project is no longer here."));
    }
    Ok(())
}

pub fn touch_recent(conn: &Connection, path: &str, kind: &str, label: &str) -> AppResult<()> {
    if path.trim().is_empty() {
        return Ok(());
    }
    let now = now_ms();
    conn.execute(
        "INSERT INTO recent_files (path, kind, label, opened_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(path) DO UPDATE SET kind = excluded.kind, label = excluded.label, opened_at = excluded.opened_at",
        params![path, kind, label, now],
    )?;
    conn.execute(
        "DELETE FROM recent_files WHERE path NOT IN (
            SELECT path FROM recent_files ORDER BY opened_at DESC LIMIT 12
         )",
        [],
    )?;
    Ok(())
}

pub fn list_recent(conn: &Connection, limit: i64) -> AppResult<Vec<RecentFile>> {
    let mut stmt = conn.prepare(
        "SELECT path, kind, label, opened_at FROM recent_files ORDER BY opened_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |row| {
        Ok(RecentFile {
            path: row.get(0)?,
            kind: row.get(1)?,
            label: row.get(2)?,
            opened_at: row.get(3)?,
        })
    })?;
    let mut files = Vec::new();
    for row in rows {
        files.push(row?);
    }
    Ok(files)
}

pub fn home_snapshot(conn: &Connection, today: &str) -> AppResult<HomeSnapshot> {
    let pinned_notes = {
        let mut all = list_notes(conn, None, "", "")?;
        all.retain(|note| note.pinned);
        all.truncate(6);
        all
    };
    let today_tasks = list_tasks(conn, None, None, true, today)?;
    let recent_files = list_recent(conn, 8)?;
    let open_tasks: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE status != 'done'",
        [],
        |row| row.get(0),
    )?;
    let notes_count: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))?;
    let reminders = crate::schedule::home_reminders(conn, 6)?;
    Ok(HomeSnapshot {
        pinned_notes,
        today_tasks,
        recent_files,
        reminders,
        open_tasks,
        notes_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_round_trip_search_pin_and_tag() {
        let conn = open_memory().unwrap();
        let folder = create_folder(&conn, "Desk").unwrap();
        let note = save_note(
            &conn,
            NoteDraft {
                id: None,
                folder_id: Some(folder.id.clone()),
                title: "Ship OneKit".into(),
                body: "Keep it local and quiet.".into(),
                pinned: false,
                tags: vec!["launch".into(), "private".into()],
            },
        )
        .unwrap();
        assert_eq!(note.tags.len(), 2);
        let found = list_notes(&conn, Some(&folder.id), "quiet", "launch").unwrap();
        assert_eq!(found.len(), 1);
        set_pinned(&conn, &note.id, true).unwrap();
        let pinned = get_note(&conn, &note.id).unwrap();
        assert!(pinned.pinned);
        delete_note(&conn, &note.id).unwrap();
        assert!(list_notes(&conn, None, "", "").unwrap().is_empty());
    }

    #[test]
    fn today_view_includes_overdue_and_hides_future() {
        let conn = open_memory().unwrap();
        let today = "2026-12-12";
        save_task(
            &conn,
            TaskDraft {
                id: None,
                project_id: None,
                title: "Overdue".into(),
                notes: String::new(),
                status: "todo".into(),
                priority: "high".into(),
                due_date: Some("2026-12-01".into()),
            },
        )
        .unwrap();
        save_task(
            &conn,
            TaskDraft {
                id: None,
                project_id: None,
                title: "Later".into(),
                notes: String::new(),
                status: "todo".into(),
                priority: "low".into(),
                due_date: Some("2026-12-20".into()),
            },
        )
        .unwrap();
        let today_tasks = list_tasks(&conn, None, None, true, today).unwrap();
        assert_eq!(today_tasks.len(), 1);
        assert_eq!(today_tasks[0].title, "Overdue");
        let done = set_task_status(&conn, &today_tasks[0].id, "done").unwrap();
        assert!(done.completed_at.is_some());
        let still = list_tasks(&conn, None, None, true, today).unwrap();
        assert!(still.is_empty());
    }

    #[test]
    fn recent_files_stay_unique_and_capped() {
        let conn = open_memory().unwrap();
        touch_recent(&conn, "/tmp/a.png", "image", "a.png").unwrap();
        touch_recent(&conn, "/tmp/a.png", "image", "a.png").unwrap();
        let recent = list_recent(&conn, 12).unwrap();
        assert_eq!(recent.len(), 1);
    }
}
