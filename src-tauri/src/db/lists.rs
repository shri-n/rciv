use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use super::library::library;
use super::{list_item_id, new_id, now_ms};
use crate::models::{LibraryFilter, ListDetail, ListSummary};

fn summary_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ListSummary> {
    Ok(ListSummary {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        ranked: r.get::<_, i64>(3)? != 0,
        pinned: r.get::<_, i64>(4)? != 0,
        smart_filter: r.get(5)?,
        count: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

pub fn list_lists(conn: &Connection) -> Result<Vec<ListSummary>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT l.id, l.name, l.description, l.ranked, l.pinned, l.smart_filter,
                    (SELECT COUNT(*) FROM list_items li WHERE li.list_id = l.id AND li.deleted_at IS NULL) AS cnt,
                    l.updated_at
             FROM lists l WHERE l.deleted_at IS NULL
             ORDER BY l.pinned DESC, l.updated_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], summary_from_row)
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

pub fn create_list(
    conn: &Connection,
    name: &str,
    description: Option<&str>,
    ranked: bool,
    pinned: bool,
) -> Result<ListSummary, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The list needs a name.".into());
    }
    let id = new_id();
    let now = now_ms();
    let desc = description.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    conn.execute(
        "INSERT INTO lists (id, name, description, ranked, pinned, smart_filter, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
        params![id, name, desc, if ranked { 1 } else { 0 }, if pinned { 1 } else { 0 }, now],
    )
    .map_err(|e| format!("Could not create list: {e}"))?;
    Ok(ListSummary {
        id,
        name: name.to_string(),
        description: desc,
        ranked,
        pinned,
        smart_filter: None,
        count: 0,
        updated_at: now,
    })
}

pub fn set_list_pinned(conn: &Connection, list_id: &str, pinned: bool) -> Result<(), String> {
    let now = now_ms();
    let changed = conn
        .execute(
            "UPDATE lists SET pinned = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![if pinned { 1 } else { 0 }, now, list_id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("List not found.".into());
    }
    Ok(())
}

pub fn delete_list(conn: &Connection, list_id: &str) -> Result<(), String> {
    let now = now_ms();
    conn.execute(
        "UPDATE lists SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![now, list_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE list_items SET deleted_at = ?1, updated_at = ?1 WHERE list_id = ?2 AND deleted_at IS NULL",
        params![now, list_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_detail(conn: &Connection, list_id: &str) -> Result<ListDetail, String> {
    let list = conn
        .query_row(
            "SELECT l.id, l.name, l.description, l.ranked, l.pinned, l.smart_filter,
                    (SELECT COUNT(*) FROM list_items li WHERE li.list_id = l.id AND li.deleted_at IS NULL) AS cnt,
                    l.updated_at
             FROM lists l WHERE l.id = ?1 AND l.deleted_at IS NULL",
            [list_id],
            summary_from_row,
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "List not found.".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT media_id FROM list_items WHERE list_id = ?1 AND deleted_at IS NULL
             ORDER BY COALESCE(position, 9223372036854775807), id ASC",
        )
        .map_err(|e| e.to_string())?;
    let order: Vec<String> = stmt
        .query_map([list_id], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let filter = LibraryFilter {
        list: Some(list_id.to_string()),
        sort: Some("title".into()),
        ..Default::default()
    };
    let mut cards = library(conn, &filter)?;
    let pos: HashMap<&String, usize> = order.iter().enumerate().map(|(i, id)| (id, i)).collect();
    cards.sort_by_key(|c| pos.get(&c.id).copied().unwrap_or(usize::MAX));

    Ok(ListDetail { list, items: cards })
}

pub fn add_to_list(conn: &Connection, list_id: &str, media_id: &str) -> Result<(), String> {
    let now = now_ms();
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM lists WHERE id = ?1 AND deleted_at IS NULL",
            [list_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if exists.is_none() {
        return Err("List not found.".into());
    }
    let in_lib: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM entries WHERE media_id = ?1 AND deleted_at IS NULL",
            [media_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if in_lib.is_none() {
        return Err("Add the title to your library first.".into());
    }
    let existing: Option<(String, Option<i64>)> = conn
        .query_row(
            "SELECT id, deleted_at FROM list_items WHERE list_id = ?1 AND media_id = ?2",
            params![list_id, media_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match existing {
        Some((id, _)) => {
            conn.execute(
                "UPDATE list_items SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2",
                params![now, id],
            )
            .map_err(|e| e.to_string())?;
        }
        None => {
            let position: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(position), 0) + 1 FROM list_items WHERE list_id = ?1 AND deleted_at IS NULL",
                    [list_id],
                    |r| r.get(0),
                )
                .unwrap_or(1);
            conn.execute(
                "INSERT INTO list_items (id, list_id, media_id, position, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![list_item_id(list_id, media_id), list_id, media_id, position, now],
            )
            .map_err(|e| format!("Could not add to list: {e}"))?;
        }
    }
    conn.execute(
        "UPDATE lists SET updated_at = ?1 WHERE id = ?2",
        params![now, list_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Replace the ranking order of a ranked list's items.
/// `media_ids` must list every item currently in the list exactly once.
pub fn reorder_list(conn: &Connection, list_id: &str, media_ids: &[String]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let ranked: i64 = tx
        .query_row(
            "SELECT ranked FROM lists WHERE id = ?1 AND deleted_at IS NULL",
            [list_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "List not found.".to_string())?;
    if ranked == 0 {
        return Err("Only ranked lists can be reordered.".into());
    }
    let existing: HashSet<String> = {
        let mut stmt = tx
            .prepare(
                "SELECT media_id FROM list_items
                 WHERE list_id = ?1 AND deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([list_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    };
    let incoming: HashSet<String> = media_ids.iter().cloned().collect();
    if incoming.len() != media_ids.len() || incoming != existing {
        return Err("The list items changed. Reload and try again.".into());
    }
    let now = now_ms();
    for (idx, media_id) in media_ids.iter().enumerate() {
        let pos = (idx + 1) as i64;
        tx.execute(
            "UPDATE list_items SET position = ?1, updated_at = ?2
             WHERE list_id = ?3 AND media_id = ?4 AND deleted_at IS NULL",
            params![pos, now, list_id, media_id],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute(
        "UPDATE lists SET updated_at = ?1 WHERE id = ?2",
        params![now, list_id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn remove_from_list(conn: &Connection, list_id: &str, media_id: &str) -> Result<(), String> {
    let now = now_ms();
    conn.execute(
        "UPDATE list_items SET deleted_at = ?1, updated_at = ?1 WHERE list_id = ?2 AND media_id = ?3 AND deleted_at IS NULL",
        params![now, list_id, media_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE lists SET updated_at = ?1 WHERE id = ?2",
        params![now, list_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}


