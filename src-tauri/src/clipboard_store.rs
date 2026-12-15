use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{fail, AppResult};

const PASSWORD_PROCESSES: &[&str] = &[
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "lastpass",
    "dashlane",
    "enpass",
    "keeperpassword",
    "keeper",
    "nordpass",
    "protonpass",
    "proton pass",
    "roboform",
    "sticky password",
    "stickypassword",
    "gopass",
    "passbolt",
    "bw.exe",
    "keychain access",
    "keychainaccess",
];

/// Windows password managers mark the clipboard with
/// `ExcludeClipboardContentFromMonitorProcessing`. macOS password managers,
/// including 1Password, Bitwarden, and Keychain Access, mark it with the
/// NSPasteboard types `org.nspasteboard.ConcealedType` and
/// `org.nspasteboard.TransientType`, and sometimes name themselves in
/// `org.nspasteboard.source`.
pub fn should_skip(formats: &[String], owner_exe: Option<&str>) -> bool {
    if formats.iter().any(|format| {
        let lower = format.to_ascii_lowercase();
        lower == "excludeclipboardcontentfrommonitorprocessing"
            || lower == "org.nspasteboard.concealedtype"
            || lower == "org.nspasteboard.transienttype"
            || lower.contains("1password")
            || lower.contains("bitwarden")
            || lower.contains("agilebits")
    }) {
        return true;
    }
    let Some(owner) = owner_exe else {
        return false;
    };
    let owner = owner.to_ascii_lowercase().replace('\\', "/");
    let file = owner.rsplit('/').next().unwrap_or(&owner);
    let stem = file.trim_end_matches(".exe");
    PASSWORD_PROCESSES.iter().any(|name| {
        let name = name.trim_end_matches(".exe");
        stem == name || stem.contains(name)
    })
}

pub fn content_hash(kind: &str, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.as_bytes());
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: String,
    pub kind: String,
    pub text: Option<String>,
    pub image_path: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
    pub bytes: i64,
    pub preview: String,
}

fn preview_of(kind: &str, text: Option<&str>) -> String {
    if kind == "image" {
        return "Image".into();
    }
    let flat = text
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = flat.chars();
    let head: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn row_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipItem> {
    let kind: String = row.get(1)?;
    let text: Option<String> = row.get(2)?;
    Ok(ClipItem {
        id: row.get(0)?,
        preview: preview_of(&kind, text.as_deref()),
        kind,
        text,
        image_path: row.get(3)?,
        pinned: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
        bytes: row.get(6)?,
    })
}

pub fn list_items(conn: &Connection, query: &str) -> AppResult<Vec<ClipItem>> {
    let like = format!("%{}%", query.trim().replace('%', ""));
    let mut stmt = conn.prepare(
        "SELECT id, kind, text, image_path, pinned, created_at, bytes FROM clipboard_items
         WHERE (?1 = '%%' OR IFNULL(text, '') LIKE ?1)
         ORDER BY pinned DESC, created_at DESC",
    )?;
    let rows = stmt.query_map([like], row_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn get_item(conn: &Connection, id: &str) -> AppResult<ClipItem> {
    conn.query_row(
        "SELECT id, kind, text, image_path, pinned, created_at, bytes FROM clipboard_items WHERE id = ?1",
        [id],
        row_item,
    )
    .map_err(|_| fail("That clipboard item is no longer here."))
}

pub struct NewClip {
    pub id: Option<String>,
    pub kind: String,
    pub text: Option<String>,
    pub image_path: Option<String>,
    pub bytes: i64,
    pub hash: String,
}

pub fn insert_item(conn: &Connection, item: NewClip, cap: i64) -> AppResult<Option<ClipItem>> {
    if item.hash.is_empty() {
        return Ok(None);
    }
    let now = chrono::Utc::now().timestamp_millis();
    let duplicate: Option<String> = conn
        .query_row(
            "SELECT id FROM clipboard_items WHERE content_hash = ?1 ORDER BY created_at DESC LIMIT 1",
            [&item.hash],
            |row| row.get(0),
        )
        .ok();
    if let Some(id) = duplicate {
        conn.execute(
            "UPDATE clipboard_items SET created_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        return Ok(Some(get_item(conn, &id)?));
    }
    let id = item
        .id
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    conn.execute(
        "INSERT INTO clipboard_items (id, kind, text, image_path, pinned, created_at, bytes, content_hash)
         VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7)",
        params![
            id,
            item.kind,
            item.text,
            item.image_path,
            now,
            item.bytes,
            item.hash
        ],
    )?;
    for path in enforce_cap(conn, cap)? {
        let _ = std::fs::remove_file(path);
    }
    Ok(Some(get_item(conn, &id)?))
}

/// Drop the oldest unpinned rows past `cap`. Pinned rows stay. Returns image paths to delete.
pub fn enforce_cap(conn: &Connection, cap: i64) -> AppResult<Vec<String>> {
    let cap = cap.max(1);
    let total: i64 =
        conn.query_row("SELECT COUNT(*) FROM clipboard_items", [], |row| row.get(0))?;
    if total <= cap {
        return Ok(Vec::new());
    }
    let extra = total - cap;
    let mut stmt = conn.prepare(
        "SELECT id, image_path FROM clipboard_items WHERE pinned = 0 ORDER BY created_at ASC LIMIT ?1",
    )?;
    let rows = stmt.query_map([extra], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    let mut doomed = Vec::new();
    for row in rows {
        doomed.push(row?);
    }
    drop(stmt);
    let mut paths = Vec::new();
    for (id, path) in doomed {
        conn.execute("DELETE FROM clipboard_items WHERE id = ?1", [&id])?;
        if let Some(path) = path {
            paths.push(path);
        }
    }
    Ok(paths)
}

pub fn set_pinned(conn: &Connection, id: &str, pinned: bool) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE clipboard_items SET pinned = ?2 WHERE id = ?1",
        params![id, if pinned { 1 } else { 0 }],
    )?;
    if changed == 0 {
        return Err(fail("That clipboard item is no longer here."));
    }
    Ok(())
}

pub fn delete_item(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    let path: Option<Option<String>> = conn
        .query_row(
            "SELECT image_path FROM clipboard_items WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .ok();
    conn.execute("DELETE FROM clipboard_items WHERE id = ?1", [id])?;
    Ok(path.flatten())
}

pub fn clear_unpinned(conn: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT image_path FROM clipboard_items WHERE pinned = 0 AND image_path IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut paths = Vec::new();
    for row in rows {
        paths.push(row?);
    }
    drop(stmt);
    conn.execute("DELETE FROM clipboard_items WHERE pinned = 0", [])?;
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;

    fn text_item(text: &str) -> NewClip {
        NewClip {
            id: None,
            kind: "text".into(),
            bytes: text.len() as i64,
            hash: content_hash("text", text.as_bytes()),
            text: Some(text.into()),
            image_path: None,
        }
    }

    #[test]
    fn cap_drops_oldest_unpinned_and_keeps_pins() {
        let conn = open_memory().unwrap();
        for index in 0..5 {
            insert_item(&conn, text_item(&format!("item-{index}")), 100).unwrap();
        }
        let items = list_items(&conn, "").unwrap();
        for (index, item) in items.iter().enumerate() {
            let stamp = item
                .text
                .as_deref()
                .and_then(|text| text.rsplit('-').next())
                .and_then(|n| n.parse::<i64>().ok())
                .unwrap_or(index as i64);
            conn.execute(
                "UPDATE clipboard_items SET created_at = ?2 WHERE id = ?1",
                params![item.id, stamp],
            )
            .unwrap();
        }
        let pinned = list_items(&conn, "item-0").unwrap();
        set_pinned(&conn, &pinned[0].id, true).unwrap();
        let removed = enforce_cap(&conn, 3).unwrap();
        assert!(removed.is_empty());
        let left = list_items(&conn, "").unwrap();
        assert_eq!(left.len(), 3);
        assert!(left
            .iter()
            .any(|item| item.pinned && item.text.as_deref() == Some("item-0")));
        assert!(left
            .iter()
            .all(|item| item.text.as_deref() != Some("item-1")));
    }

    #[test]
    fn search_pin_and_clear() {
        let conn = open_memory().unwrap();
        insert_item(&conn, text_item("alpha secret"), 100).unwrap();
        insert_item(&conn, text_item("beta note"), 100).unwrap();
        let found = list_items(&conn, "beta").unwrap();
        assert_eq!(found.len(), 1);
        set_pinned(&conn, &found[0].id, true).unwrap();
        clear_unpinned(&conn).unwrap();
        let left = list_items(&conn, "").unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].text.as_deref(), Some("beta note"));
    }

    #[test]
    fn copying_the_same_text_again_moves_it_to_the_top() {
        let conn = open_memory().unwrap();
        let first = insert_item(&conn, text_item("same"), 100).unwrap().unwrap();
        let second = insert_item(&conn, text_item("same"), 100).unwrap().unwrap();
        assert_eq!(first.id, second.id);
        assert!(second.created_at >= first.created_at);
        assert_eq!(list_items(&conn, "").unwrap().len(), 1);
    }

    #[test]
    fn password_managers_and_the_windows_exclusion_format_are_skipped() {
        assert!(should_skip(
            &["ExcludeClipboardContentFromMonitorProcessing".into()],
            None
        ));
        assert!(should_skip(
            &[],
            Some(r"C:\Program Files\Bitwarden\bitwarden.exe")
        ));
        assert!(should_skip(&[], Some("/usr/bin/keepassxc")));
        assert!(!should_skip(
            &["CF_UNICODETEXT".into()],
            Some("notepad.exe")
        ));
        assert!(!should_skip(&[], Some("Code.exe")));
        assert!(should_skip(
            &["org.nspasteboard.ConcealedType".into()],
            None
        ));
        assert!(should_skip(
            &["org.nspasteboard.TransientType".into()],
            None
        ));
        assert!(should_skip(&[], Some("1Password")));
        assert!(should_skip(&[], Some("Bitwarden")));
        assert!(should_skip(&[], Some("Keychain Access")));
    }
}
