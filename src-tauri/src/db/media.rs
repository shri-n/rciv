use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::{entry_id, get_meta, media_tag_id, new_id, now_ms, set_meta};
use crate::api::{SearchDraft, SeasonDraft};
use crate::models::{CustomMediaDraft, Fact, MediaEdit, MediaTag, SearchHit};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaData {
    #[serde(default)]
    pub overview: String,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub external_rating: Option<f64>,
    #[serde(default)]
    pub facts: Vec<Fact>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MediaRow {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub source_id: Option<String>,
    pub title: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub data: Option<String>,
    pub fetched_at: Option<i64>,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
    pub edited: bool,
}

impl MediaRow {
    pub fn data(&self) -> MediaData {
        self.data
            .as_deref()
            .and_then(|s| serde_json::from_str::<MediaData>(s).ok())
            .unwrap_or_default()
    }

    pub fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            kind: r.get(1)?,
            source: r.get(2)?,
            source_id: r.get(3)?,
            title: r.get(4)?,
            year: r.get(5)?,
            cover: r.get(6)?,
            total: r.get(7)?,
            unit: r.get(8)?,
            data: r.get(9)?,
            fetched_at: r.get(10)?,
            updated_at: r.get(11)?,
            deleted_at: r.get(12)?,
            edited: r.get::<_, i64>(13)? != 0,
        })
    }
}

pub const MEDIA_COLS: &str =
    "id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at, deleted_at, edited";

#[derive(Debug, Clone)]
pub struct SeasonRow {
    pub season: i64,
    pub media_id: String,
    pub title: String,
    pub total: Option<i64>,
    pub cover: Option<String>,
    pub year: Option<i64>,
    pub source: String,
}

pub fn data_json(
    overview: &Option<String>,
    genres: &[String],
    external_rating: Option<f64>,
    facts: &[(String, String)],
) -> String {
    let data = MediaData {
        overview: overview.clone().unwrap_or_default(),
        genres: genres.to_vec(),
        external_rating,
        facts: facts
            .iter()
            .map(|(label, value)| Fact {
                label: label.clone(),
                value: value.clone(),
            })
            .collect(),
    };
    serde_json::to_string(&data).unwrap_or_else(|_| "{}".into())
}

/// Replace the imported metadata tags for a media row. Soft-deletes stale rows
/// while reusing existing `(media_id, kind, name)` rows via upsert.
pub fn sync_media_tags(
    conn: &Connection,
    media_id: &str,
    tags: &[(String, String)],
) -> Result<(), String> {
    let now = now_ms();
    conn.execute(
        "UPDATE media_tags SET deleted_at = ?1, updated_at = ?1
         WHERE media_id = ?2 AND deleted_at IS NULL",
        params![now, media_id],
    )
    .map_err(|e| format!("Could not update tags: {e}"))?;
    for (kind, name) in tags {
        let kind = kind.trim();
        let name = name.trim();
        if kind.is_empty() || name.is_empty() {
            continue;
        }
        conn.execute(
            "INSERT INTO media_tags (id, media_id, kind, name, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)
             ON CONFLICT(media_id, kind, name) DO UPDATE SET
               updated_at = excluded.updated_at, deleted_at = NULL",
            params![media_tag_id(media_id, kind, name), media_id, kind, name, now],
        )
        .map_err(|e| format!("Could not save tags: {e}"))?;
    }
    Ok(())
}

/// Replace only one tag kind (used when locally edited genres change).
fn sync_tag_kind(
    conn: &Connection,
    media_id: &str,
    kind: &str,
    names: &[String],
) -> Result<(), String> {
    let now = now_ms();
    conn.execute(
        "UPDATE media_tags SET deleted_at = ?1, updated_at = ?1
         WHERE media_id = ?2 AND kind = ?3 AND deleted_at IS NULL",
        params![now, media_id, kind],
    )
    .map_err(|e| format!("Could not update tags: {e}"))?;
    for name in names {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        conn.execute(
            "INSERT INTO media_tags (id, media_id, kind, name, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)
             ON CONFLICT(media_id, kind, name) DO UPDATE SET
               updated_at = excluded.updated_at, deleted_at = NULL",
            params![media_tag_id(media_id, kind, name), media_id, kind, name, now],
        )
        .map_err(|e| format!("Could not save tags: {e}"))?;
    }
    Ok(())
}

fn tags_from_draft(d: &SearchDraft) -> Vec<(String, String)> {
    let mut tags = d.tags.clone();
    for g in &d.genres {
        let g = g.trim();
        if g.is_empty() {
            continue;
        }
        if !tags
            .iter()
            .any(|(k, n)| k == "genre" && n.eq_ignore_ascii_case(g))
        {
            tags.push(("genre".to_string(), g.to_string()));
        }
    }
    tags
}

pub fn load_media_tags(conn: &Connection, media_id: &str) -> Result<Vec<MediaTag>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT kind, name FROM media_tags
             WHERE media_id = ?1 AND deleted_at IS NULL
             ORDER BY kind ASC, name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([media_id], |r| {
            Ok(MediaTag {
                kind: r.get(0)?,
                name: r.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// One-time backfill of genre tags for media cached before metadata tags existed.
pub fn backfill_genre_tags(conn: &Connection) -> rusqlite::Result<()> {
    if get_meta(conn, "media_tags_backfilled").is_some() {
        return Ok(());
    }
    let rows: Vec<(String, String)> = {
        let mut stmt = conn.prepare("SELECT id, data FROM media WHERE deleted_at IS NULL AND data IS NOT NULL")?;
        let mapped = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        mapped.filter_map(|r| r.ok()).collect()
    };
    let now = now_ms();
    for (id, data) in rows {
        let Ok(parsed) = serde_json::from_str::<MediaData>(&data) else {
            continue;
        };
        for genre in parsed.genres {
            let genre = genre.trim();
            if genre.is_empty() {
                continue;
            }
            conn.execute(
                "INSERT INTO media_tags (id, media_id, kind, name, updated_at, deleted_at)
                 VALUES (?1, ?2, 'genre', ?3, ?4, NULL)
                 ON CONFLICT(media_id, kind, name) DO UPDATE SET deleted_at = NULL, updated_at = excluded.updated_at",
                params![media_tag_id(&id, "genre", genre), id, genre, now],
            )?;
        }
    }
    set_meta(conn, "media_tags_backfilled", "1")?;
    Ok(())
}

pub fn get_media(conn: &Connection, id: &str) -> Result<Option<MediaRow>, String> {
    conn.query_row(
        &format!("SELECT {MEDIA_COLS} FROM media WHERE id = ?1 AND deleted_at IS NULL"),
        [id],
        MediaRow::from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// Cached seasons for a parent show, ordered by season number.
pub fn child_seasons(conn: &Connection, parent_id: &str) -> Result<Vec<SeasonRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(g.position, 0), m.id, m.title, m.total, m.cover, m.year, m.source
             FROM edges g JOIN media m ON m.id = g.child_id
             WHERE g.parent_id = ?1 AND g.kind = 'structure' AND g.deleted_at IS NULL AND m.deleted_at IS NULL
             ORDER BY COALESCE(g.position, 0), m.title",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([parent_id], |r| {
            Ok(SeasonRow {
                season: r.get(0)?,
                media_id: r.get(1)?,
                title: r.get(2)?,
                total: r.get(3)?,
                cover: r.get(4)?,
                year: r.get(5)?,
                source: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

/// Insert or refresh a media row (and its seasons, for full detail drafts).
/// Rows the user has edited locally are left untouched.
pub fn upsert_draft(conn: &Connection, d: &SearchDraft) -> Result<MediaRow, String> {
    upsert_draft_inner(conn, d, false)
}

/// Overwrite a media row with fresh source data and clear the local-edited flag.
/// Used by "Reset to imported data" in the detail view.
pub fn upsert_draft_force(conn: &Connection, d: &SearchDraft) -> Result<MediaRow, String> {
    upsert_draft_inner(conn, d, true)
}

fn upsert_draft_inner(conn: &Connection, d: &SearchDraft, force: bool) -> Result<MediaRow, String> {
    let id = d.media_id();
    let now = now_ms();
    // keep previously fetched facts if the incoming draft doesn't carry them (search hits)
    let prev = get_media(conn, &id)?;
    if !force {
        if let Some(existing) = &prev {
            if existing.edited {
                // keep the user's metadata, but still learn structure (season list) from full details
                if !d.seasons.is_empty() {
                    sync_seasons(conn, &id, d)?;
                }
                return Ok(existing.clone());
            }
        }
    }
    let prev_data = prev.as_ref().map(|m| m.data()).unwrap_or_default();
    let merged_data = MediaData {
        overview: d
            .overview
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(if d.facts.is_empty() && d.genres.is_empty() {
                prev_data.overview.clone()
            } else {
                String::new()
            }),
        genres: if d.genres.is_empty() {
            prev_data.genres.clone()
        } else {
            d.genres.clone()
        },
        external_rating: d.external_rating.or(prev_data.external_rating),
        facts: if d.facts.is_empty() {
            prev_data.facts.clone()
        } else {
            d.facts
                .iter()
                .map(|(label, value)| Fact {
                    label: label.clone(),
                    value: value.clone(),
                })
                .collect()
        },
    };
    let data = serde_json::to_string(&merged_data).unwrap_or_else(|_| "{}".into());
    let total = d.total.or(if d.facts.is_empty() { prev.as_ref().and_then(|m| m.total) } else { None });
    let unit = d
        .unit
        .clone()
        .or_else(|| prev.as_ref().and_then(|m| m.unit.clone()));

    conn.execute(
        "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, NULL)
         ON CONFLICT(id) DO UPDATE SET
           type = excluded.type, source = excluded.source, source_id = excluded.source_id,
           title = excluded.title, year = COALESCE(excluded.year, media.year),
           cover = COALESCE(excluded.cover, media.cover),
           total = excluded.total, unit = excluded.unit, data = excluded.data,
           fetched_at = excluded.fetched_at, updated_at = excluded.updated_at, deleted_at = NULL",
        params![
            id,
            d.kind,
            d.source,
            d.source_id,
            d.title,
            d.year,
            d.cover,
            total,
            unit,
            data,
            now
        ],
    )
    .map_err(|e| format!("Could not save media: {e}"))?;

    if force {
        conn.execute("UPDATE media SET edited = 0 WHERE id = ?1", [&id])
            .map_err(|e| e.to_string())?;
    }

    let incoming_tags = tags_from_draft(d);
    if d.detailed {
        sync_media_tags(conn, &id, &incoming_tags)?;
    } else if !incoming_tags.is_empty() {
        // Search hits only seed tags when nothing richer is cached yet.
        let existing: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM media_tags WHERE media_id = ?1 AND deleted_at IS NULL",
                [&id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if existing == 0 {
            sync_media_tags(conn, &id, &incoming_tags)?;
        }
    }

    if !d.seasons.is_empty() {
        sync_seasons(conn, &id, d)?;
    }

    get_media(conn, &id)?.ok_or_else(|| "Media row disappeared after saving".to_string())
}

fn sync_seasons(conn: &Connection, parent_id: &str, d: &SearchDraft) -> Result<(), String> {
    let now = now_ms();
    let mut keep: Vec<String> = Vec::new();
    for s in &d.seasons {
        insert_season(conn, parent_id, &d.source, &d.source_id, s, now)?;
        keep.push(format!("{parent_id}:s{}", s.season));
    }
    // soft-delete seasons that are no longer reported
    let mut stmt = conn
        .prepare("SELECT child_id FROM edges WHERE parent_id = ?1 AND kind = 'structure' AND deleted_at IS NULL")
        .map_err(|e| e.to_string())?;
    let existing: Vec<String> = stmt
        .query_map([parent_id], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    for child in existing {
        if !keep.contains(&child) {
            conn.execute(
                "UPDATE media SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
                params![now, child],
            )
            .map_err(|e| e.to_string())?;
            conn.execute(
                "UPDATE edges SET deleted_at = ?1, updated_at = ?1 WHERE parent_id = ?2 AND child_id = ?3",
                params![now, parent_id, child],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn insert_season(
    conn: &Connection,
    parent_id: &str,
    source: &str,
    parent_source_id: &str,
    s: &SeasonDraft,
    now: i64,
) -> Result<(), String> {
    let season_id = format!("{parent_id}:s{}", s.season);
    let season_source_id = format!("{parent_source_id}:s{}", s.season);
    let data = data_json(
        &Some(s.overview.clone().unwrap_or_default()),
        &[],
        None,
        &[],
    );
    conn.execute(
        "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at, deleted_at)
         VALUES (?1, 'season', ?2, ?3, ?4, ?5, ?6, ?7, 'ep', ?8, ?9, ?9, NULL)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, year = excluded.year,
           cover = excluded.cover, total = excluded.total, data = excluded.data,
           fetched_at = excluded.fetched_at, updated_at = excluded.updated_at, deleted_at = NULL",
        params![
            season_id,
            source,
            season_source_id,
            s.title,
            s.year,
            s.cover,
            s.total,
            data,
            now
        ],
    )
    .map_err(|e| format!("Could not save season: {e}"))?;

    let edge_id = format!("struct:{parent_id}:{season_id}");
    conn.execute(
        "INSERT INTO edges (id, parent_id, child_id, kind, position, chrono_position, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, 'structure', ?4, ?4, ?5, NULL)
         ON CONFLICT(parent_id, child_id, kind) DO UPDATE SET position = excluded.position,
           chrono_position = excluded.chrono_position, updated_at = excluded.updated_at, deleted_at = NULL",
        params![edge_id, parent_id, season_id, s.season, now],
    )
    .map_err(|e| format!("Could not save season link: {e}"))?;
    Ok(())
}

/// Find an existing library entry for an imported/manual row with the same title, kind and
/// (when both have one) year. Legacy imports have no API source ids, so this keeps search from
/// claiming a title is not in the library.
fn fallback_title_tokens(raw: &str) -> Vec<String> {
    let normalized = raw
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>();
    let mut tokens: Vec<String> = normalized
        .split_whitespace()
        .map(String::from)
        .collect();
    if tokens.first().map(String::as_str) == Some("the") && tokens.len() > 1 {
        tokens.remove(0);
    }
    tokens
}

fn tokens_subsequence(needle: &[String], haystack: &[String]) -> bool {
    let mut pos = 0usize;
    for wanted in needle {
        let Some(found) = haystack[pos..].iter().position(|t| t == wanted) else {
            return false;
        };
        pos += found + 1;
    }
    true
}

fn tokens_match(cand: &[String], old: &[String]) -> bool {
    if cand.is_empty() || old.is_empty() {
        return false;
    }
    if cand == old {
        return true;
    }
    let shorter_len = cand.len().min(old.len());
    if cand[..shorter_len] == old[..shorter_len] {
        return true;
    }
    if cand.len() >= old.len() && cand[cand.len() - old.len()..] == old[..] {
        return true;
    }
    if old.len() >= cand.len() && old[old.len() - cand.len()..] == cand[..] {
        return true;
    }
    tokens_subsequence(cand, old) || tokens_subsequence(old, cand)
}

fn fallback_title_matches(candidate: &str, existing: &str) -> bool {
    let cand = fallback_title_tokens(candidate);
    let old = fallback_title_tokens(existing);
    if cand.is_empty() || old.is_empty() {
        return false;
    }
    if cand.concat() == old.concat() {
        return true;
    }
    tokens_match(&cand, &old)
}

fn matching_custom_library_id(
    conn: &Connection,
    kind: &str,
    title: &str,
    year: Option<i64>,
) -> Result<Option<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.title
             FROM entries e JOIN media m ON m.id = e.media_id
             WHERE e.deleted_at IS NULL AND m.deleted_at IS NULL
               AND m.source = 'custom' AND m.type = ?1
               AND (?2 IS NULL OR m.year IS NULL OR ABS(m.year - ?2) <= 1)
             ORDER BY CASE WHEN m.year = ?2 THEN 0 ELSE 1 END, m.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![kind, year], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, existing_title) = row.map_err(|e| e.to_string())?;
        if fallback_title_matches(title, &existing_title) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Cache search results in `media` and return hits annotated with library membership.
pub fn cache_search(conn: &Connection, drafts: &[SearchDraft]) -> Result<Vec<SearchHit>, String> {
    let mut out = Vec::new();
    for d in drafts {
        let row = upsert_draft(conn, d)?;
        let canonical_in_library: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM entries WHERE media_id = ?1 AND deleted_at IS NULL)",
                [&row.id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let matched_custom = if canonical_in_library {
            None
        } else {
            matching_custom_library_id(conn, &row.kind, &row.title, row.year)?
        };
        let in_library = canonical_in_library || matched_custom.is_some();
        let library_media_id = if canonical_in_library {
            Some(row.id.clone())
        } else {
            matched_custom
        };
        let data = row.data();
        out.push(SearchHit {
            media_id: row.id,
            title: row.title,
            kind: row.kind,
            year: row.year,
            cover: row.cover,
            source: row.source,
            source_id: row.source_id.unwrap_or_default(),
            total: row.total,
            unit: row.unit,
            overview: Some(data.overview).filter(|s| !s.is_empty()),
            genres: data.genres,
            external_rating: data.external_rating,
            in_library,
            library_media_id,
        });
    }
    Ok(out)
}

/// Create (or undelete) the entry for a cached media row.
pub fn ensure_entry(conn: &Connection, media_id: &str) -> Result<String, String> {
    let now = now_ms();
    let existing: Option<(String, Option<i64>)> = conn
        .query_row(
            "SELECT id, deleted_at FROM entries WHERE media_id = ?1",
            [media_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match existing {
        Some((id, deleted_at)) => {
            if deleted_at.is_some() {
                // Re-adding a previously removed title starts a clean entry instead of
                // resurrecting its old status, favorite flag or added date.
                conn.execute(
                    "UPDATE entries SET deleted_at = NULL, status = 'planned', status_override = 0,
                       favorite = 0, added_at = ?1, updated_at = ?1 WHERE id = ?2",
                    params![now, id],
                )
                .map_err(|e| e.to_string())?;
            } else {
                conn.execute(
                    "UPDATE entries SET updated_at = ?1 WHERE id = ?2",
                    params![now, id],
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(id)
        }
        None => {
            let id = entry_id(media_id);
            conn.execute(
                "INSERT INTO entries (id, media_id, status, status_override, favorite, added_at, updated_at)
                 VALUES (?1, ?2, 'planned', 0, 0, ?3, ?3)",
                params![id, media_id, now],
            )
            .map_err(|e| format!("Could not add to library: {e}"))?;
            Ok(id)
        }
    }
}

pub fn add_custom(conn: &Connection, draft: &CustomMediaDraft) -> Result<String, String> {
    let title = draft.title.trim();
    if title.is_empty() {
        return Err("Title is required.".into());
    }
    let kinds = ["movie", "tv", "anime", "manga", "book", "game", "comic", "collection"];
    if !kinds.contains(&draft.kind.as_str()) {
        return Err(format!("Unknown media type: {}", draft.kind));
    }
    let now = now_ms();
    let id = format!("custom:{}:{}", draft.kind, new_id());
    let unit = draft
        .unit
        .clone()
        .filter(|u| !u.trim().is_empty())
        .or_else(|| default_unit(&draft.kind).map(String::from));
    let total = draft.total.filter(|t| *t > 0);
    let data = data_json(
        &draft.overview.clone().filter(|s| !s.trim().is_empty()),
        &draft.genres,
        None,
        &[],
    );
    conn.execute(
        "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at)
         VALUES (?1, ?2, 'custom', NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            id,
            draft.kind,
            title,
            draft.year,
            draft.cover.clone().filter(|c| !c.trim().is_empty()),
            total,
            unit,
            data,
            now
        ],
    )
    .map_err(|e| format!("Could not save media: {e}"))?;
    sync_tag_kind(conn, &id, "genre", &draft.genres)?;
    ensure_entry(conn, &id)?;
    Ok(id)
}

/// Apply local metadata edits to a media row (cached detail or a library item).
/// Edits are flagged with `edited = 1` so search/API refreshes do not overwrite them.
pub fn edit_media(conn: &Connection, media_id: &str, edit: &MediaEdit) -> Result<(), String> {
    let prev = get_media(conn, media_id)?
        .ok_or_else(|| "Media not found.".to_string())?;

    let title = edit.title.trim();
    if title.is_empty() {
        return Err("Title cannot be empty.".into());
    }
    if title.chars().count() > 300 {
        return Err("Title is too long (max 300 characters).".into());
    }
    if let Some(y) = edit.year {
        if !(0..=9999).contains(&y) {
            return Err("Year must be between 0 and 9999.".into());
        }
    }
    if let Some(t) = edit.total {
        if !(1..=100_000_000).contains(&t) {
            return Err("Total must be a positive number.".into());
        }
    }
    let unit = edit
        .unit
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(|u| u.to_string());
    if let Some(u) = &unit {
        if u.chars().count() > 16 {
            return Err("Unit is too long (max 16 characters).".into());
        }
    }
    let cover = edit
        .cover
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| c.to_string());
    if let Some(c) = &cover {
        if c.len() > 2000 {
            return Err("Cover URL is too long.".into());
        }
        if !(c.starts_with("http://") || c.starts_with("https://")) {
            return Err("Cover URL must start with http:// or https://.".into());
        }
    }
    let overview = edit
        .overview
        .as_deref()
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(|o| o.to_string());

    // keep existing rating/facts, replace the editable parts of the data blob
    let prev_data = prev.data();
    let mut genres: Vec<String> = Vec::new();
    for g in &edit.genres {
        let g = g.trim();
        if g.is_empty() || g.chars().count() > 60 {
            continue;
        }
        if !genres.iter().any(|x| x.eq_ignore_ascii_case(g)) {
            genres.push(g.to_string());
        }
        if genres.len() >= 30 {
            break;
        }
    }
    let data = MediaData {
        overview: overview.unwrap_or_default(),
        genres,
        external_rating: prev_data.external_rating,
        facts: prev_data.facts,
    };
    let data_str = serde_json::to_string(&data).unwrap_or_else(|_| "{}".into());
    let now = now_ms();

    conn.execute(
        "UPDATE media SET title = ?1, year = ?2, cover = ?3, total = ?4, unit = ?5, data = ?6,
           edited = 1, updated_at = ?7 WHERE id = ?8 AND deleted_at IS NULL",
        params![
            title,
            edit.year,
            cover,
            edit.total,
            unit,
            data_str,
            now,
            media_id
        ],
    )
    .map_err(|e| format!("Could not save edits: {e}"))?;
    sync_tag_kind(conn, media_id, "genre", &data.genres)?;
    // bump the library entry so "Recently updated" reflects the edit
    conn.execute(
        "UPDATE entries SET updated_at = ?1 WHERE media_id = ?2 AND deleted_at IS NULL",
        params![now, media_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn default_unit(kind: &str) -> Option<&'static str> {
    match kind {
        "movie" => Some("min"),
        "tv" | "anime" => Some("ep"),
        "manga" | "comic" => Some("ch"),
        "book" => Some("pg"),
        "game" => Some("h"),
        _ => None,
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "movie" => "Movies",
        "tv" => "TV",
        "anime" => "Anime",
        "manga" => "Manga",
        "book" => "Books",
        "game" => "Games",
        "comic" => "Comics",
        "season" => "Season",
        "collection" => "Collection",
        _ => "Other",
    }
}

