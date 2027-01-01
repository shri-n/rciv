use rusqlite::{params, Connection, OptionalExtension};

use super::{entry_tag_id, now_ms, tag_id};

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in tags {
        let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > 60 {
            continue;
        }
        if out.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(name);
        if out.len() >= 30 {
            break;
        }
    }
    out
}

pub fn entry_tags(conn: &Connection, entry_id: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.name FROM entry_tags et
             JOIN tags t ON t.id = et.tag_id
             WHERE et.entry_id = ?1 AND et.deleted_at IS NULL AND t.deleted_at IS NULL
             ORDER BY t.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([entry_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// Every personal tag currently attached to at least one active library entry.
pub fn list_personal_tags(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT t.name FROM tags t
             JOIN entry_tags et ON et.tag_id = t.id AND et.deleted_at IS NULL
             JOIN entries e ON e.id = et.entry_id AND e.deleted_at IS NULL
             WHERE t.deleted_at IS NULL
             ORDER BY t.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

fn ensure_tag(conn: &Connection, name: &str, now: i64) -> Result<String, String> {
    let existing: Option<(String, Option<i64>)> = conn
        .query_row(
            "SELECT id, deleted_at FROM tags
             WHERE lower(name) = lower(?1)
             ORDER BY deleted_at IS NOT NULL, updated_at DESC
             LIMIT 1",
            [name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some((id, deleted_at)) = existing {
        if deleted_at.is_some() {
            conn.execute(
                "UPDATE tags SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2",
                params![now, id],
            )
            .map_err(|e| format!("Could not restore tag: {e}"))?;
        }
        return Ok(id);
    }
    let id = tag_id(name);
    conn.execute(
        "INSERT INTO tags (id, name, updated_at) VALUES (?1, ?2, ?3)",
        params![id, name, now],
    )
    .map_err(|e| format!("Could not create tag: {e}"))?;
    Ok(id)
}

/// Replace the personal tags on the library entry for `media_id`.
/// Imported metadata tags live in `media_tags` and are untouched.
pub fn set_entry_tags(conn: &Connection, media_id: &str, tags: &[String]) -> Result<Vec<String>, String> {
    let entry_id: String = conn
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1 AND deleted_at IS NULL",
            [media_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Add this title to your library before tagging it.".to_string())?;
    let clean = normalize_tags(tags);
    let now = now_ms();

    // Soft-delete existing links, then upsert/resurrect the wanted ones.
    conn.execute(
        "UPDATE entry_tags SET deleted_at = ?1, updated_at = ?1
         WHERE entry_id = ?2 AND deleted_at IS NULL",
        params![now, entry_id],
    )
    .map_err(|e| format!("Could not update personal tags: {e}"))?;

    for name in &clean {
        let tag_id = ensure_tag(conn, name, now)?;
        conn.execute(
            "INSERT INTO entry_tags (id, entry_id, tag_id, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, NULL)
             ON CONFLICT(entry_id, tag_id) DO UPDATE SET
               deleted_at = NULL, updated_at = excluded.updated_at",
            params![entry_tag_id(&entry_id, &tag_id), entry_id, tag_id, now],
        )
        .map_err(|e| format!("Could not attach tag: {e}"))?;
    }

    entry_tags(conn, &entry_id)
}
