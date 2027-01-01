//! Parent/child relationships between media (`edges`): collections and show › season structure.
//! Every mutation runs in a single transaction and blocks cycles with a recursive CTE.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::media::{add_custom, data_json, get_media, MediaData, MediaRow};
use super::progress::derive_collection_rollups;
use super::{collection_edge_id, new_id, now_ms};
use crate::models::{CollectionLink, CustomMediaDraft};

/// True when `parent_id` is already reachable from `child_id` (i.e. linking parent → child
/// would close a loop). Uses a recursive CTE over all active edges.
fn creates_cycle(conn: &Connection, parent_id: &str, child_id: &str) -> Result<bool, String> {
    let exists: i64 = conn
        .query_row(
            "WITH RECURSIVE descendants(id) AS (
               SELECT child_id FROM edges WHERE parent_id = ?1 AND deleted_at IS NULL
               UNION
               SELECT e.child_id FROM edges e
                 JOIN descendants d ON e.parent_id = d.id
                 WHERE e.deleted_at IS NULL
             )
             SELECT EXISTS(SELECT 1 FROM descendants WHERE id = ?2)",
            params![child_id, parent_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(exists != 0)
}

fn validate_link(
    conn: &Connection,
    parent_id: &str,
    child_id: &str,
    kind: &str,
) -> Result<(MediaRow, MediaRow), String> {
    let parent = get_media(conn, parent_id)?.ok_or_else(|| "Parent media not found.".to_string())?;
    let child = get_media(conn, child_id)?.ok_or_else(|| "Child media not found.".to_string())?;
    if parent.id == child.id {
        return Err("A title can't be its own parent.".into());
    }
    match kind {
        "collection" => {
            if parent.kind != "collection" {
                return Err("Only collections can contain collection children.".into());
            }
            if child.kind == "season" {
                return Err("Seasons can't be added to a collection.".into());
            }
        }
        "structure" => {
            if parent.kind == "season" {
                return Err("Seasons can't contain other items.".into());
            }
            if child.kind != "season" {
                return Err("Only seasons can be added as structure children.".into());
            }
        }
        other => return Err(format!("Unknown link kind: {other}")),
    }
    if creates_cycle(conn, parent_id, child_id)? {
        return Err("That would create a loop in the parent/child hierarchy.".into());
    }
    Ok((parent, child))
}

fn touch_parent(conn: &Connection, parent_id: &str, now: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE entries SET updated_at = ?1 WHERE media_id = ?2 AND deleted_at IS NULL",
        params![now, parent_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Link without opening its own transaction (callers that already run in one use this).
pub(crate) fn link_child_inner(
    conn: &Connection,
    parent_id: &str,
    child_id: &str,
    kind: &str,
    position: Option<i64>,
    chrono_position: Option<i64>,
) -> Result<(), String> {
    validate_link(conn, parent_id, child_id, kind)?;
    let now = now_ms();
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM edges WHERE parent_id = ?1 AND child_id = ?2 AND kind = ?3",
            params![parent_id, child_id, kind],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let pos: i64 = match position {
        Some(p) => p,
        None => conn
            .query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM edges
                 WHERE parent_id = ?1 AND kind = ?2 AND deleted_at IS NULL",
                params![parent_id, kind],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?,
    };
    let chrono = chrono_position.or(Some(pos));

    match existing {
        Some(edge_id) => {
            conn.execute(
                "UPDATE edges SET deleted_at = NULL, position = ?1, chrono_position = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![pos, chrono, now, edge_id],
            )
            .map_err(|e| format!("Could not link media: {e}"))?;
        }
        None => {
            let edge_id = if kind == "structure" {
                format!("struct:{parent_id}:{child_id}")
            } else {
                collection_edge_id(parent_id, child_id)
            };
            conn.execute(
                "INSERT INTO edges (id, parent_id, child_id, kind, position, chrono_position, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![edge_id, parent_id, child_id, kind, pos, chrono, now],
            )
            .map_err(|e| format!("Could not link media: {e}"))?;
        }
    }
    touch_parent(conn, parent_id, now)?;
    Ok(())
}

/// Link `child_id` under `parent_id`.
/// `kind = "collection"` requires a collection parent; `kind = "structure"` requires a season child.
pub fn link_child(
    conn: &Connection,
    parent_id: &str,
    child_id: &str,
    kind: &str,
    position: Option<i64>,
    chrono_position: Option<i64>,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    link_child_inner(&tx, parent_id, child_id, kind, position, chrono_position)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Remove a child link. Locally added seasons are soft-deleted once nothing links to them.
pub fn unlink_child(conn: &Connection, parent_id: &str, child_id: &str, kind: &str) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    if kind == "structure" {
        let child = get_media(&tx, child_id)?.ok_or_else(|| "Child media not found.".to_string())?;
        if child.kind != "season" || child.source != "custom" {
            return Err("Only locally added seasons can be removed. Use Reset to imported data for API seasons.".into());
        }
    }
    let edge: Option<(String, Option<i64>)> = tx
        .query_row(
            "SELECT id, deleted_at FROM edges WHERE parent_id = ?1 AND child_id = ?2 AND kind = ?3",
            params![parent_id, child_id, kind],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((edge_id, deleted_at)) = edge else {
        return Err("They aren't linked.".into());
    };
    if deleted_at.is_some() {
        return Err("They aren't linked.".into());
    }
    let now = now_ms();
    tx.execute(
        "UPDATE edges SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, edge_id],
    )
    .map_err(|e| e.to_string())?;

    if kind == "structure" {
        // remove the custom season row when no parent references it anymore
        let remaining: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM edges WHERE child_id = ?1 AND deleted_at IS NULL",
                [child_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if remaining == 0 {
            tx.execute(
                "UPDATE media SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND source = 'custom'",
                params![now, child_id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    touch_parent(&tx, parent_id, now)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Replace the display order of a collection's children.
/// `child_ids` must list every currently linked child exactly once.
pub fn reorder_collection(conn: &Connection, parent_id: &str, child_ids: &[String]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let parent = get_media(&tx, parent_id)?.ok_or_else(|| "Collection not found.".to_string())?;
    if parent.kind != "collection" {
        return Err("Only collections can be reordered.".into());
    }
    let existing: HashSet<String> = {
        let mut stmt = tx
            .prepare(
                "SELECT child_id FROM edges
                 WHERE parent_id = ?1 AND kind = 'collection' AND deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([parent_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    };
    let incoming: HashSet<String> = child_ids.iter().cloned().collect();
    if incoming.len() != child_ids.len() || incoming != existing {
        return Err("The collection items changed. Reload and try again.".into());
    }
    let now = now_ms();
    for (idx, child_id) in child_ids.iter().enumerate() {
        let pos = (idx + 1) as i64;
        tx.execute(
            "UPDATE edges SET position = ?1, chrono_position = ?1, updated_at = ?2
             WHERE parent_id = ?3 AND child_id = ?4 AND kind = 'collection' AND deleted_at IS NULL",
            params![pos, now, parent_id, child_id],
        )
        .map_err(|e| e.to_string())?;
    }
    touch_parent(&tx, parent_id, now)?;
    tx.commit().map_err(|e| e.to_string())
}

/// Add a locally created season under a show (structure edge, type `season`).
/// `season_number` defaults to one past the highest existing season.
pub fn add_season(
    conn: &Connection,
    parent_id: &str,
    season_number: Option<i64>,
    title: Option<String>,
    episodes: Option<i64>,
    year: Option<i64>,
    cover: Option<String>,
) -> Result<String, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let parent = get_media(&tx, parent_id)?.ok_or_else(|| "Media not found.".to_string())?;
    if parent.kind == "season" {
        return Err("Seasons can't have seasons under them.".into());
    }
    let number = match season_number {
        Some(n) => {
            if !(1..=1000).contains(&n) {
                return Err("Season number must be between 1 and 1000.".into());
            }
            n
        }
        None => tx
            .query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM edges
                 WHERE parent_id = ?1 AND kind = 'structure' AND deleted_at IS NULL",
                [parent_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?,
    };
    let taken: i64 = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM edges
               WHERE parent_id = ?1 AND kind = 'structure' AND position = ?2 AND deleted_at IS NULL)",
            params![parent_id, number],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if taken != 0 {
        return Err(format!("Season {number} already exists under this title."));
    }
    if let Some(e) = episodes {
        if !(1..=100_000).contains(&e) {
            return Err("Episodes must be a positive number.".into());
        }
    }
    if let Some(y) = year {
        if !(0..=9999).contains(&y) {
            return Err("Year must be between 0 and 9999.".into());
        }
    }
    let cover = cover
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| c.to_string());
    if let Some(c) = &cover {
        if c.len() > 2000 || !(c.starts_with("http://") || c.starts_with("https://")) {
            return Err("Cover URL must start with http:// or https://.".into());
        }
    }
    let title = title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .unwrap_or_else(|| format!("Season {number}"));
    if title.chars().count() > 200 {
        return Err("Season title is too long (max 200 characters).".into());
    }

    let id = format!("custom:season:{}", new_id());
    let now = now_ms();
    let data = data_json(&None, &[], None, &[]);
    tx.execute(
        "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at)
         VALUES (?1, 'season', 'custom', NULL, ?2, ?3, ?4, ?5, 'ep', ?6, ?7, ?7)",
        params![id, title, year, cover, episodes, data, now],
    )
    .map_err(|e| format!("Could not save season: {e}"))?;
    link_child_inner(&tx, parent_id, &id, "structure", Some(number), Some(number))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

/// Create a custom collection and put `child_id` in it, atomically. Returns the collection's media id.
pub fn create_collection_with_child(conn: &Connection, name: &str, child_id: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("The collection needs a name.".into());
    }
    if name.chars().count() > 200 {
        return Err("Collection name is too long (max 200 characters).".into());
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let child = get_media(&tx, child_id)?.ok_or_else(|| "Media not found.".to_string())?;
    if child.kind == "season" {
        return Err("Seasons can't be added to a collection.".into());
    }
    let draft = CustomMediaDraft {
        title: name.to_string(),
        kind: "collection".into(),
        year: None,
        total: None,
        unit: None,
        cover: None,
        overview: None,
        genres: vec![],
    };
    let cid = add_custom(&tx, &draft)?;
    link_child_inner(&tx, &cid, child_id, "collection", None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(cid)
}

/// Create a new custom media entry and put it inside an existing collection, atomically.
pub fn create_collection_child(
    conn: &Connection,
    parent_id: &str,
    draft: &CustomMediaDraft,
) -> Result<String, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let parent = get_media(&tx, parent_id)?.ok_or_else(|| "Collection not found.".to_string())?;
    if parent.kind != "collection" {
        return Err("Children can only be added this way to a collection.".into());
    }
    if draft.kind == "season" {
        return Err("Use Add season to add a season under a show.".into());
    }
    let new_id = add_custom(&tx, draft)?;
    link_child_inner(&tx, parent_id, &new_id, "collection", None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(new_id)
}

/// All library collections, with roll-up counts and whether `media_id` is already one of their children.
pub fn list_collections(conn: &Connection, media_id: Option<&str>) -> Result<Vec<CollectionLink>, String> {
    let rollups = derive_collection_rollups(conn)?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.title, m.data FROM media m
             JOIN entries e ON e.media_id = m.id AND e.deleted_at IS NULL
             WHERE m.type = 'collection' AND m.deleted_at IS NULL
             ORDER BY m.title COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, name, data) = row.map_err(|e| e.to_string())?;
        if media_id == Some(id.as_str()) {
            continue;
        }
        let data: MediaData = data
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let (total, done) = rollups.get(&id).map(|r| (r.total, r.done)).unwrap_or((0, 0));
        let contains = match media_id {
            Some(mid) => conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM edges
                       WHERE parent_id = ?1 AND child_id = ?2 AND kind = 'collection' AND deleted_at IS NULL)",
                    params![id, mid],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(|e| e.to_string())?
                != 0,
            None => false,
        };
        out.push(CollectionLink {
            id,
            name,
            description: Some(data.overview).filter(|s| !s.is_empty()),
            total,
            done,
            contains,
        });
    }
    Ok(out)
}
