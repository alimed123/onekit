use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::error::{fail, AppResult};
use crate::license;
use crate::settings;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub folder: String,
    pub trigger: String,
    pub replacement: String,
    pub enabled: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetDraft {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub folder: String,
    pub trigger: String,
    pub replacement: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub trigger: String,
    pub replacement: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    pub text: String,
    pub cursor: Option<usize>,
}

/// Longest enabled trigger that is a suffix of the buffer.
/// A one-character trigger is ignored so a single letter cannot expand.
pub fn find_trigger<'a>(buffer: &str, rules: &'a [Rule]) -> Option<&'a Rule> {
    let mut best: Option<&Rule> = None;
    for rule in rules {
        if !rule.enabled || rule.trigger.chars().count() < 2 {
            continue;
        }
        if buffer.ends_with(&rule.trigger)
            && best
                .map(|current| rule.trigger.chars().count() > current.trigger.chars().count())
                .unwrap_or(true)
        {
            best = Some(rule);
        }
    }
    best
}

/// `{date}`, `{time}`, `{clipboard}`, and the first `{cursor}`.
/// The cursor index is a character offset into the expanded text.
pub fn substitute(template: &str, date: &str, time: &str, clipboard: &str) -> Expansion {
    let mut text = String::new();
    let mut cursor = None;
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        text.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('}') {
            let name = &after[..end];
            match name {
                "date" => text.push_str(date),
                "time" => text.push_str(time),
                "clipboard" => text.push_str(clipboard),
                "cursor" => {
                    if cursor.is_none() {
                        cursor = Some(text.chars().count());
                    }
                }
                _ => {
                    text.push('{');
                    text.push_str(name);
                    text.push('}');
                }
            }
            rest = &after[end + 1..];
        } else {
            text.push_str(&rest[start..]);
            rest = "";
        }
    }
    text.push_str(rest);
    Expansion { text, cursor }
}

pub fn seed(conn: &Connection) -> AppResult<()> {
    if settings::flag(conn, "snippets.seeded", false)? {
        return Ok(());
    }
    let samples = [
        ("Addresses", ";addr", "1 Example Street\nSample City"),
        ("Dates", ";date", "{date}"),
        ("Signatures", ";sig", "Kind regards,\n{cursor}\nSample Name"),
        ("Email", ";mail", "sample@example.com"),
    ];
    for (folder, trigger, replacement) in samples {
        let now = Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO snippets (id, folder, trigger, replacement, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
            params![Uuid::new_v4().to_string(), folder, trigger, replacement, now],
        )?;
    }
    settings::set(conn, "snippets.seeded", "true")?;
    Ok(())
}

pub fn list(conn: &Connection) -> AppResult<Vec<Snippet>> {
    let mut stmt = conn.prepare(
        "SELECT id, folder, trigger, replacement, enabled, updated_at
         FROM snippets ORDER BY folder COLLATE NOCASE, trigger COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Snippet {
            id: row.get(0)?,
            folder: row.get(1)?,
            trigger: row.get(2)?,
            replacement: row.get(3)?,
            enabled: row.get::<_, i64>(4)? == 1,
            updated_at: row.get(5)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn rules(conn: &Connection) -> AppResult<Vec<Rule>> {
    Ok(list(conn)?
        .into_iter()
        .map(|item| Rule {
            trigger: item.trigger,
            replacement: item.replacement,
            enabled: item.enabled,
        })
        .collect())
}

pub fn save(conn: &Connection, draft: &SnippetDraft) -> AppResult<Snippet> {
    let trigger = draft.trigger.trim();
    if trigger.chars().count() < 2 {
        return Err(fail("A trigger needs at least two characters, like ;addr."));
    }
    if trigger.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err(fail("Keep the trigger to a short token without spaces."));
    }
    if draft.replacement.is_empty() {
        return Err(fail("Write the text that should replace the trigger."));
    }
    let folder = draft.folder.trim();
    let now = Utc::now().timestamp_millis();
    let id = draft.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    let taken: i64 = conn.query_row(
        "SELECT COUNT(*) FROM snippets WHERE trigger = ?1 AND id != ?2",
        params![trigger, id],
        |row| row.get(0),
    )?;
    if taken > 0 {
        return Err(fail("Another snippet already uses that trigger."));
    }
    conn.execute(
        "INSERT INTO snippets (id, folder, trigger, replacement, enabled, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(id) DO UPDATE SET
           folder = excluded.folder,
           trigger = excluded.trigger,
           replacement = excluded.replacement,
           enabled = excluded.enabled,
           updated_at = excluded.updated_at",
        params![id, folder, trigger, draft.replacement, if draft.enabled { 1 } else { 0 }, now],
    )?;
    conn.query_row(
        "SELECT id, folder, trigger, replacement, enabled, updated_at FROM snippets WHERE id = ?1",
        [&id],
        |row| {
            Ok(Snippet {
                id: row.get(0)?,
                folder: row.get(1)?,
                trigger: row.get(2)?,
                replacement: row.get(3)?,
                enabled: row.get::<_, i64>(4)? == 1,
                updated_at: row.get(5)?,
            })
        },
    )
    .map_err(Into::into)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM snippets WHERE id = ?1", [id])?;
    Ok(())
}

fn locked<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
    let state = app.state::<AppState>();
    let conn = state.db.lock().map_err(|_| fail("OneKit couldn't lock its database."))?;
    f(&conn)
}

fn require_pro(conn: &Connection) -> AppResult<()> {
    if license::unlocked(conn)? {
        Ok(())
    } else {
        Err(fail(
            "Snippets are a OneKit Pro tool. Open License to see the trial or paste a key. Saved snippets stay on this computer.",
        ))
    }
}

#[tauri::command]
pub fn snippets_list(app: AppHandle) -> AppResult<Vec<Snippet>> {
    locked(&app, list)
}

#[tauri::command]
pub fn snippets_save(app: AppHandle, draft: SnippetDraft) -> AppResult<Snippet> {
    locked(&app, |conn| {
        require_pro(conn)?;
        save(conn, &draft)
    })
}

#[tauri::command]
pub fn snippets_delete(app: AppHandle, id: String) -> AppResult<()> {
    locked(&app, |conn| {
        require_pro(conn)?;
        delete(conn, &id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(trigger: &str, replacement: &str, enabled: bool) -> Rule {
        Rule {
            trigger: trigger.into(),
            replacement: replacement.into(),
            enabled,
        }
    }

    #[test]
    fn longest_enabled_suffix_wins() {
        let rules = vec![
            rule(";a", "short", true),
            rule(";addr", "1 Example Street", true),
            rule(";mail", "sample@example.com", false),
        ];
        let found = find_trigger("hello ;addr", &rules).unwrap();
        assert_eq!(found.replacement, "1 Example Street");
        assert!(find_trigger("hello ;mail", &rules).is_none());
        assert!(find_trigger(";a", &rules).unwrap().replacement == "short");
        assert!(find_trigger(";", &[rule(";", "nope", true)]).is_none());
    }

    #[test]
    fn variables_and_the_first_cursor() {
        let expansion = substitute(
            "On {date} at {time}. See {clipboard}. {cursor}Then {cursor} and {name}.",
            "2026-12-15",
            "09:05",
            "copied",
        );
        assert_eq!(
            expansion.text,
            "On 2026-12-15 at 09:05. See copied. Then  and {name}."
        );
        assert_eq!(expansion.cursor, Some("On 2026-12-15 at 09:05. See copied. ".chars().count()));
        let only = substitute("{cursor}", "", "", "");
        assert_eq!(only.text, "");
        assert_eq!(only.cursor, Some(0));
    }
}
