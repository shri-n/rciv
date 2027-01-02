use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Row};

use super::media::{child_seasons, get_media, SeasonRow};
use super::{new_id, now_ms};
use crate::models::{ProgressInfo, SeasonProgress, SessionInfo};

#[derive(Debug, Clone)]
pub struct SessionRow {
    pub id: String,
    pub entry_id: String,
    pub status: String,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub position: i64,
    pub position_season: Option<i64>,
    pub rating: Option<f64>,
    pub review: Option<String>,
    pub spoiler: bool,
    pub reviewed_at: Option<i64>,
    #[allow(dead_code)]
    pub created_at: i64,
}

pub const SESSION_COLS: &str =
    "id, entry_id, status, started_at, ended_at, position, position_season, rating, review, spoiler, reviewed_at, created_at";

impl SessionRow {
    pub fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            entry_id: r.get(1)?,
            status: r.get(2)?,
            started_at: r.get(3)?,
            ended_at: r.get(4)?,
            position: r.get(5)?,
            position_season: r.get(6)?,
            rating: r.get(7)?,
            review: r.get(8)?,
            spoiler: r.get::<_, i64>(9)? != 0,
            reviewed_at: r.get(10)?,
            created_at: r.get(11)?,
        })
    }
}

pub fn latest_session(conn: &Connection, entry_id: &str) -> Result<Option<SessionRow>, String> {
    conn.query_row(
        &format!(
            "SELECT {SESSION_COLS} FROM sessions WHERE entry_id = ?1 AND deleted_at IS NULL ORDER BY created_at DESC, id DESC LIMIT 1"
        ),
        [entry_id],
        SessionRow::from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn all_sessions(conn: &Connection, entry_id: &str) -> Result<Vec<SessionRow>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SESSION_COLS} FROM sessions WHERE entry_id = ?1 AND deleted_at IS NULL ORDER BY created_at ASC, id ASC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([entry_id], SessionRow::from_row)
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

pub fn session_by_id(conn: &Connection, session_id: &str) -> Result<Option<SessionRow>, String> {
    conn.query_row(
        &format!("SELECT {SESSION_COLS} FROM sessions WHERE id = ?1 AND deleted_at IS NULL"),
        [session_id],
        SessionRow::from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

#[derive(Debug, Clone)]
pub struct ProgressCalc {
    pub watched: i64,
    pub total: Option<i64>,
    pub percent: f64,
    pub position: i64,
    pub position_season: Option<i64>,
    pub label: String,
    pub next_label: Option<String>,
    /// per-season watched counts, same order as `seasons`
    pub season_watched: Vec<i64>,
    pub current_idx: Option<usize>,
}

pub fn format_progress_label(
    seasons: &[SeasonRow],
    total: Option<i64>,
    unit: Option<&str>,
    position: i64,
    position_season: Option<i64>,
    watched: i64,
) -> String {
    if let Some(first) = seasons.first() {
        let season = seasons
            .iter()
            .find(|s| Some(s.season) == position_season)
            .unwrap_or(first);
        let pos = position.max(0);
        match season.total {
            Some(t) if t > 0 => format!("S{} E{}/{}", season.season, pos.min(t), t),
            _ => format!("S{} E{}", season.season, pos),
        }
    } else {
        match unit {
            Some("ep") => format!("E {} of {}", watched, opt_total(total)),
            Some("pg") => format!("p {} of {}", watched, opt_total(total)),
            Some("ch") => format!("ch {} of {}", watched, opt_total(total)),
            Some("h") => format!("{} of {} h", watched, opt_total(total)),
            Some("min") => {
                if let Some(t) = total {
                    if t > 0 && watched >= t {
                        "Watched".into()
                    } else {
                        format!("{} of {} min", watched, t)
                    }
                } else {
                    format!("{} min", watched)
                }
            }
            _ => format!("{} of {}", watched, opt_total(total)),
        }
    }
}

fn opt_total(total: Option<i64>) -> String {
    total.map(|t| t.to_string()).unwrap_or_else(|| "?".into())
}

/// Progress pointer → watched counts, labels and next-up hint.
pub fn compute_progress(
    seasons: &[SeasonRow],
    media_total: Option<i64>,
    unit: Option<&str>,
    session: Option<&SessionRow>,
) -> ProgressCalc {
    let completed = session.map(|s| s.status == "completed").unwrap_or(false);
    let pos = session.map(|s| s.position.max(0)).unwrap_or(0);

    if !seasons.is_empty() {
        let idx = session
            .and_then(|s| s.position_season)
            .and_then(|ps| seasons.iter().position(|s| s.season == ps))
            .unwrap_or(0);
        let mut season_watched = vec![0i64; seasons.len()];
        for (i, s) in seasons.iter().enumerate() {
            if i < idx {
                season_watched[i] = s.total.unwrap_or(0);
            } else if i == idx {
                let cur = if completed {
                    s.total.unwrap_or(pos)
                } else {
                    match s.total {
                        Some(t) => pos.min(t),
                        None => pos,
                    }
                };
                season_watched[i] = cur;
                if completed {
                    // everything before the pointer completes as well
                    for j in 0..idx {
                        season_watched[j] = seasons[j].total.unwrap_or(0);
                    }
                }
            }
        }
        let watched: i64 = season_watched.iter().sum();
        let total = media_total.or_else(|| {
            if seasons.iter().all(|s| s.total.is_some()) {
                Some(seasons.iter().filter_map(|s| s.total).sum())
            } else {
                None
            }
        });
        let percent = match total {
            Some(t) if t > 0 => ((watched as f64 / t as f64) * 100.0).clamp(0.0, 100.0),
            _ => 0.0,
        };
        let finished = completed || total.map(|t| t > 0 && watched >= t).unwrap_or(false);
        let cur = &seasons[idx];
        let label = format_progress_label(
            seasons,
            total,
            unit,
            if completed { cur.total.unwrap_or(pos) } else { pos },
            Some(cur.season),
            watched,
        );
        let next_label = if finished {
            None
        } else {
            match cur.total {
                Some(t) if pos < t => Some(format!("E{}", pos + 1)),
                _ => seasons.get(idx + 1).map(|n| format!("S{} E1", n.season)),
            }
        };
        return ProgressCalc {
            watched,
            total,
            percent,
            position: pos,
            position_season: Some(cur.season),
            label,
            next_label,
            season_watched,
            current_idx: Some(idx),
        };
    }

    let watched = if completed {
        media_total.unwrap_or(pos).max(pos)
    } else {
        pos
    };
    let total = media_total;
    let percent = match total {
        Some(t) if t > 0 => ((watched as f64 / t as f64) * 100.0).clamp(0.0, 100.0),
        _ => 0.0,
    };
    let finished = completed || total.map(|t| t > 0 && watched >= t).unwrap_or(false);
    let label = format_progress_label(&[], total, unit, pos, None, watched);
    let next_label = if finished {
        None
    } else {
        match total {
            Some(t) if t > 0 && watched < t => match unit {
                Some("ep") => Some(format!("E{}", watched + 1)),
                Some("pg") => Some(format!("p {}", watched + 1)),
                Some("ch") => Some(format!("Ch {}", watched + 1)),
                Some("h") => Some(format!("{}h", watched + 1)),
                _ => None,
            },
            _ => None,
        }
    };
    ProgressCalc {
        watched,
        total,
        percent,
        position: pos,
        position_season: session.and_then(|s| s.position_season),
        label,
        next_label,
        season_watched: vec![],
        current_idx: None,
    }
}

pub fn build_progress_info(calc: &ProgressCalc, seasons: &[SeasonRow], session: Option<&SessionRow>) -> ProgressInfo {
    let season_progress = seasons
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let watched = calc.season_watched.get(i).copied().unwrap_or(0);
            let done = s.total.map(|t| t > 0 && watched >= t).unwrap_or(false);
            SeasonProgress {
                season: s.season,
                media_id: s.media_id.clone(),
                title: s.title.clone(),
                total: s.total,
                watched,
                done,
                cover: s.cover.clone(),
                year: s.year,
                current: calc.current_idx == Some(i) && !done,
                position: if calc.current_idx == Some(i) {
                    session.map(|x| x.position).unwrap_or(0)
                } else {
                    watched
                },
            }
        })
        .collect();
    ProgressInfo {
        watched: calc.watched,
        total: calc.total,
        unit: None,
        percent: calc.percent,
        current_season: calc.position_season,
        current_episode: if !seasons.is_empty() { Some(calc.position) } else { None },
        next_label: calc.next_label.clone(),
        seasons: season_progress,
    }
}

pub fn session_info(s: &SessionRow, number: i64) -> SessionInfo {
    SessionInfo {
        id: s.id.clone(),
        status: s.status.clone(),
        started_at: s.started_at,
        ended_at: s.ended_at,
        position: s.position,
        position_season: s.position_season,
        rating: s.rating,
        review: s.review.clone(),
        spoiler: s.spoiler,
        reviewed_at: s.reviewed_at,
        number,
        rewatch: number > 1,
    }
}

/// Rolled-up state of a collection parent, computed from its children's entries.
#[derive(Debug, Clone, Default)]
pub struct CollectionRollup {
    pub total: i64,
    pub done: i64,
    pub status: String,
}

/// Per collection parent media id → rollup. Nothing is stored on the parent.
pub fn derive_collection_rollups(conn: &Connection) -> Result<HashMap<String, CollectionRollup>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT g.parent_id, COUNT(*),
                    SUM(CASE WHEN e.status = 'completed' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.status = 'active' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.status = 'paused' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.status = 'dropped' THEN 1 ELSE 0 END)
             FROM edges g JOIN entries e ON e.media_id = g.child_id AND e.deleted_at IS NULL
             WHERE g.kind = 'collection' AND g.deleted_at IS NULL
             GROUP BY g.parent_id",
        )
        .map_err(|e| e.to_string())?;
    let mut map: HashMap<String, CollectionRollup> = HashMap::new();
    let rows = stmt
        .query_map([], |r| {
            let parent: String = r.get(0)?;
            let total: i64 = r.get(1)?;
            let done: i64 = r.get(2)?;
            let active: i64 = r.get(3)?;
            let paused: i64 = r.get(4)?;
            let dropped: i64 = r.get(5)?;
            Ok((parent, total, done, active, paused, dropped))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (parent, total, done, active, paused, dropped) = row.map_err(|e| e.to_string())?;
        if total <= 0 {
            continue;
        }
        let status = if done >= total {
            "completed"
        } else if active > 0 || done > 0 {
            // partially finished or currently being worked on counts as active
            "active"
        } else if paused > 0 {
            "paused"
        } else if dropped > 0 {
            "dropped"
        } else {
            "planned"
        };
        map.insert(
            parent,
            CollectionRollup {
                total,
                done,
                status: status.to_string(),
            },
        );
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// Mutations
// ---------------------------------------------------------------------------

struct EntryCtx {
    entry_id: String,
    kind: String,
    unit: Option<String>,
    total: Option<i64>,
    seasons: Vec<SeasonRow>,
}

fn entry_ctx_by_session(conn: &Connection, session_id: &str) -> Result<(SessionRow, EntryCtx), String> {
    let session = session_by_id(conn, session_id)?
        .ok_or_else(|| "Session not found.".to_string())?;
    let entry = entry_ctx_by_entry(conn, &session.entry_id)?;
    Ok((session, entry))
}

fn entry_ctx_by_entry(conn: &Connection, entry_id: &str) -> Result<EntryCtx, String> {
    let media_id: String = conn
        .query_row(
            "SELECT media_id FROM entries WHERE id = ?1 AND deleted_at IS NULL",
            [entry_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Entry not found.".to_string())?;
    let media = get_media(conn, &media_id)?.ok_or_else(|| "Media not found.".to_string())?;
    let seasons = child_seasons(conn, &media_id)?;
    Ok(EntryCtx {
        entry_id: entry_id.to_string(),
        kind: media.kind,
        unit: media.unit,
        total: media.total,
        seasons,
    })
}

fn media_ctx_by_media(conn: &Connection, media_id: &str) -> Result<EntryCtx, String> {
    let entry_id: String = conn
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1 AND deleted_at IS NULL",
            [media_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "This item is not in your library.".to_string())?;
    entry_ctx_by_entry(conn, &entry_id)
}

fn insert_event(
    conn: &Connection,
    session_id: &str,
    kind: &str,
    value: Option<i64>,
    season: Option<i64>,
    unit: Option<&str>,
    note: Option<&str>,
    at: i64,
) -> Result<(), String> {
    // `at` is the business date (can be backdated); `created_at` is the real action order;
    // `updated_at` is always wall-clock so sync last-write-wins keeps working.
    let now = now_ms();
    conn.execute(
        "INSERT INTO events (id, session_id, media_id, type, value, season, unit, note, at, updated_at, created_at)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![new_id(), session_id, kind, value, season, unit, note, at, now],
    )
    .map_err(|e| format!("Could not write event: {e}"))?;
    Ok(())
}

/// When something is backdated to before the session start, move the start date
/// (and its `started` event) along with it so the timeline stays in order.
fn backdate_start_if_needed(
    conn: &Connection,
    session_id: &str,
    started_at: Option<i64>,
    at: i64,
    now: i64,
) -> Result<(), String> {
    if let Some(st) = started_at {
        if at < st {
            conn.execute(
                "UPDATE sessions SET started_at = ?1, updated_at = ?2 WHERE id = ?3",
                params![at, now, session_id],
            )
            .map_err(|e| e.to_string())?;
            conn.execute(
                "UPDATE events SET at = ?1, updated_at = ?2
                 WHERE session_id = ?3 AND type = 'started' AND at = ?4 AND deleted_at IS NULL",
                params![at, now, session_id, st],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn new_session(conn: &Connection, ctx: &EntryCtx, at: i64, with_started_event: bool) -> Result<SessionRow, String> {
    let id = new_id();
    let first_season = ctx.seasons.first().map(|s| s.season);
    let created = now_ms();
    conn.execute(
        "INSERT INTO sessions (id, entry_id, status, started_at, ended_at, position, position_season, created_at, updated_at)
         VALUES (?1, ?2, 'active', ?3, NULL, 0, ?4, ?5, ?5)",
        params![id, ctx.entry_id, at, first_season, created],
    )
    .map_err(|e| format!("Could not start session: {e}"))?;
    if with_started_event {
        insert_event(conn, &id, "started", Some(0), first_season, ctx.unit.as_deref(), None, at)?;
    }
    session_by_id(conn, &id)?.ok_or_else(|| "Session disappeared".to_string())
}


/// Set the progress pointer. `value` is the position within `season`
/// (episode number for shows, absolute units for flat media).
pub fn log_progress(
    conn: &Connection,
    session_id: &str,
    value: i64,
    season: Option<i64>,
    note: Option<String>,
    at: Option<i64>,
) -> Result<(), String> {
    let (session, ctx) = entry_ctx_by_session(conn, session_id)?;
    if session.status == "completed" {
        return Err("This run is already finished. Start a rewatch to log more.".into());
    }
    let now = now_ms();
    let at = at.unwrap_or(now);
    let note_clean = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());

    // Games only finish when manually marked completed: store/metadata totals
    // (e.g. RAWG "time to beat") are estimates that vary per player.
    let is_game = ctx.kind == "game";
    let (new_pos, new_season, finished) = if !ctx.seasons.is_empty() {
        let target_season = season
            .or(session.position_season)
            .unwrap_or(ctx.seasons[0].season);
        let idx = ctx
            .seasons
            .iter()
            .position(|s| s.season == target_season)
            .ok_or_else(|| format!("Season {target_season} is not part of this title."))?;
        let cur = &ctx.seasons[idx];
        let wanted = value.max(0);
        match cur.total {
            Some(t) if t > 0 && wanted >= t => {
                if let Some(next) = ctx.seasons.get(idx + 1) {
                    (0, Some(next.season), false)
                } else {
                    (t, Some(cur.season), !is_game)
                }
            }
            _ => (wanted, Some(cur.season), false),
        }
    } else if is_game {
        (value.max(0), session.position_season, false)
    } else {
        let wanted = value.max(0);
        match ctx.total {
            Some(t) if t > 0 => {
                let clamped = wanted.min(t);
                (clamped, session.position_season, clamped >= t)
            }
            _ => (wanted, session.position_season, false),
        }
    };

    let kind = if finished { "finished" } else { "progress" };
    insert_event(
        conn,
        &session.id,
        kind,
        Some(new_pos),
        new_season,
        ctx.unit.as_deref(),
        note_clean.as_deref(),
        at,
    )?;
    if let Some(prev) = latest_session(conn, &ctx.entry_id)? {
        if prev.id == session.id && prev.status == "paused" {
            // resuming by logging progress
            insert_event(conn, &session.id, "resumed", None, new_season, ctx.unit.as_deref(), None, at)?;
        }
    }
    conn.execute(
        "UPDATE sessions SET position = ?1, position_season = ?2, status = ?3, ended_at = ?4,
           started_at = COALESCE(started_at, ?5), updated_at = ?6 WHERE id = ?7",
        params![
            new_pos,
            new_season,
            if finished { "completed" } else { "active" },
            if finished { Some(at) } else { None },
            at,
            now,
            session.id
        ],
    )
    .map_err(|e| format!("Could not update session: {e}"))?;
    // Keep the start event before progress even when logging earlier on the same day
    // (the start dialog uses local noon while quick logs use the current time).
    backdate_start_if_needed(conn, &session.id, session.started_at, at, now)?;
    conn.execute(
        "UPDATE entries SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![if finished { "completed" } else { "active" }, now, ctx.entry_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn add_note(conn: &Connection, session_id: &str, note: &str, at: Option<i64>) -> Result<(), String> {
    let text = note.trim();
    if text.is_empty() {
        return Err("The note is empty.".into());
    }
    let session = session_by_id(conn, session_id)?.ok_or_else(|| "Session not found.".to_string())?;
    let now = now_ms();
    let at = at.unwrap_or(now);
    let unit: Option<String> = conn
        .query_row(
            "SELECT m.unit FROM entries e JOIN media m ON m.id = e.media_id WHERE e.id = ?1",
            [&session.entry_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    insert_event(conn, session_id, "note", None, session.position_season, unit.as_deref(), Some(text), at)?;
    backdate_start_if_needed(conn, session_id, session.started_at, at, now)?;
    conn.execute(
        "UPDATE sessions SET started_at = COALESCE(started_at, ?1), updated_at = ?2 WHERE id = ?3",
        params![at, now, session_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn set_status(conn: &Connection, media_id: &str, status: &str, at: Option<i64>) -> Result<(), String> {
    if !["planned", "active", "paused", "dropped", "completed"].contains(&status) {
        return Err(format!("Unknown status: {status}"));
    }
    let ctx = media_ctx_by_media(conn, media_id)?;
    let now = now_ms();
    let at = at.unwrap_or(now);
    let latest = latest_session(conn, &ctx.entry_id)?;
    match status {
        "planned" => {
            conn.execute(
                "UPDATE entries SET status = 'planned', status_override = 1, updated_at = ?1 WHERE id = ?2",
                params![now, ctx.entry_id],
            )
            .map_err(|e| e.to_string())?;
        }
        "active" => {
            match latest {
                Some(s) if s.status == "active" => {}
                Some(s) if s.status == "completed" => {
                    new_session(conn, &ctx, at, true)?;
                }
                Some(s) => {
                    conn.execute(
                        "UPDATE sessions SET status = 'active', ended_at = NULL, updated_at = ?1 WHERE id = ?2",
                        params![now, s.id],
                    )
                    .map_err(|e| e.to_string())?;
                    backdate_start_if_needed(conn, &s.id, s.started_at, at, now)?;
                    insert_event(
                        conn,
                        &s.id,
                        if s.status == "paused" { "resumed" } else { "started" },
                        Some(s.position),
                        s.position_season,
                        ctx.unit.as_deref(),
                        None,
                        at,
                    )?;
                }
                None => {
                    new_session(conn, &ctx, at, true)?;
                }
            }
            conn.execute(
                "UPDATE entries SET status = 'active', status_override = 1, updated_at = ?1 WHERE id = ?2",
                params![now, ctx.entry_id],
            )
            .map_err(|e| e.to_string())?;
        }
        "paused" | "dropped" => {
            let s = match latest {
                Some(s) if s.status != "completed" => s,
                Some(_) => new_session(conn, &ctx, at, true)?,
                None => new_session(conn, &ctx, at, true)?,
            };
            backdate_start_if_needed(conn, &s.id, s.started_at, at, now)?;
            conn.execute(
                "UPDATE sessions SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status, now, s.id],
            )
            .map_err(|e| e.to_string())?;
            insert_event(conn, &s.id, status, Some(s.position), s.position_season, ctx.unit.as_deref(), None, at)?;
            conn.execute(
                "UPDATE entries SET status = ?1, status_override = 1, updated_at = ?2 WHERE id = ?3",
                params![status, now, ctx.entry_id],
            )
            .map_err(|e| e.to_string())?;
        }
        "completed" => {
            match latest {
                Some(s) if s.status == "completed" => {
                    // already finished
                }
                Some(s) => {
                    backdate_start_if_needed(conn, &s.id, s.started_at, at, now)?;
                    insert_event(
                        conn,
                        &s.id,
                        "finished",
                        Some(ctx.total.unwrap_or(s.position).max(s.position)),
                        s.position_season,
                        ctx.unit.as_deref(),
                        None,
                        at,
                    )?;
                    conn.execute(
                        "UPDATE sessions SET status = 'completed', ended_at = ?1, started_at = COALESCE(started_at, ?1), updated_at = ?2 WHERE id = ?3",
                        params![at, now, s.id],
                    )
                    .map_err(|e| e.to_string())?;
                }
                None => {
                    let s = new_session(conn, &ctx, at, false)?;
                    let total = ctx.total.unwrap_or(0);
                    let pos = if !ctx.seasons.is_empty() {
                        let last = ctx.seasons.last().unwrap();
                        (last.season, last.total.unwrap_or(0))
                    } else {
                        (ctx.seasons.first().map(|s| s.season).unwrap_or(0), total)
                    };
                    conn.execute(
                        "UPDATE sessions SET status = 'completed', position = ?1, position_season = ?2, ended_at = ?3, updated_at = ?4 WHERE id = ?5",
                        params![pos.1, Some(pos.0).filter(|_| !ctx.seasons.is_empty()), at, now, s.id],
                    )
                    .map_err(|e| e.to_string())?;
                    insert_event(conn, &s.id, "finished", Some(pos.1), Some(pos.0).filter(|_| !ctx.seasons.is_empty()), ctx.unit.as_deref(), None, at)?;
                }
            }
            conn.execute(
                "UPDATE entries SET status = 'completed', status_override = 1, updated_at = ?1 WHERE id = ?2",
                params![now, ctx.entry_id],
            )
            .map_err(|e| e.to_string())?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

/// Start a fresh run-through (rewatch) for a title.
pub fn start_rewatch(conn: &Connection, media_id: &str, at: Option<i64>) -> Result<String, String> {
    let ctx = media_ctx_by_media(conn, media_id)?;
    let now = now_ms();
    let at = at.unwrap_or(now);
    if let Some(s) = latest_session(conn, &ctx.entry_id)? {
        if s.status != "completed" && s.status != "dropped" {
            return Err("You already have a run in progress.".into());
        }
    }
    let s = new_session(conn, &ctx, at, true)?;
    conn.execute(
        "UPDATE entries SET status = 'active', updated_at = ?1 WHERE id = ?2",
        params![now, ctx.entry_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(s.id)
}

/// Change the business date of one event. If it is the session's start/finish
/// event, keep the session's `started_at` / `ended_at` in sync.
pub fn update_event_at(conn: &Connection, event_id: &str, at: i64) -> Result<(), String> {
    if at <= 0 {
        return Err("Enter a valid date.".into());
    }
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT session_id, type FROM events WHERE id = ?1 AND deleted_at IS NULL",
            [event_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (session_id, kind) = row.ok_or_else(|| "Event not found.".to_string())?;
    let now = now_ms();
    conn.execute(
        "UPDATE events SET at = ?1, updated_at = ?2 WHERE id = ?3",
        params![at, now, event_id],
    )
    .map_err(|e| e.to_string())?;
    let session = session_by_id(conn, &session_id)?;
    if let Some(s) = session {
        match kind.as_str() {
            "started" => {
                conn.execute(
                    "UPDATE sessions SET started_at = ?1, updated_at = ?2 WHERE id = ?3",
                    params![at, now, s.id],
                )
                .map_err(|e| e.to_string())?;
            }
            "finished" => {
                backdate_start_if_needed(conn, &s.id, s.started_at, at, now)?;
                conn.execute(
                    "UPDATE sessions SET ended_at = ?1, started_at = COALESCE(started_at, ?1), updated_at = ?2 WHERE id = ?3",
                    params![at, now, s.id],
                )
                .map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Recompute a session's pointer, dates and status from its remaining timeline events.
/// Called after an event is edited or deleted so the session/entry never drift from the log.
fn recompute_session_state(conn: &Connection, session_id: &str, now: i64) -> Result<(), String> {
    let session = match session_by_id(conn, session_id)? {
        Some(s) => s,
        None => return Ok(()),
    };
    let mut stmt = conn
        .prepare(
            "SELECT type, value, season, at
             FROM events
             WHERE session_id = ?1 AND deleted_at IS NULL
             ORDER BY COALESCE(NULLIF(created_at, 0), at) ASC,
                      at ASC, updated_at ASC, id ASC",
        )
        .map_err(|e| e.to_string())?;
    let events = stmt
        .query_map([session_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let latest_progress = events
        .iter()
        .rev()
        .find(|(kind, _, _, _)| kind == "progress" || kind == "finished");
    let (position, position_season) = match latest_progress {
        Some((_, value, season, _)) => (value.unwrap_or(0), *season),
        None => (0, session.position_season),
    };

    let mut status = "active".to_string();
    let mut ended_at: Option<i64> = None;
    for (kind, _, _, at) in &events {
        match kind.as_str() {
            "started" | "resumed" => {
                status = "active".into();
                ended_at = None;
            }
            "progress" => {
                if status != "completed" {
                    status = "active".into();
                }
            }
            "paused" => {
                status = "paused".into();
                ended_at = None;
            }
            "dropped" => {
                status = "dropped".into();
                ended_at = None;
            }
            "finished" => {
                status = "completed".into();
                ended_at = Some(*at);
            }
            _ => {}
        }
    }
    let started_at = events.first().map(|(_, _, _, at)| *at).or(session.started_at);

    conn.execute(
        "UPDATE sessions
         SET status = ?1, ended_at = ?2, position = ?3, position_season = ?4,
             started_at = ?5, updated_at = ?6
         WHERE id = ?7",
        params![status, ended_at, position, position_season, started_at, now, session_id],
    )
    .map_err(|e| e.to_string())?;

    // Only the latest session drives the entry's displayed status; editing an old
    // rewatch must not overwrite the current run's state.
    let is_latest = latest_session(conn, &session.entry_id)?
        .map(|s| s.id == session_id)
        .unwrap_or(false);
    if is_latest {
        conn.execute(
            "UPDATE entries SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![status, now, session.entry_id],
        )
        .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "UPDATE entries SET updated_at = ?1 WHERE id = ?2",
            params![now, session.entry_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Edit a progress event's value and optionally its date.
pub fn update_progress_event(
    conn: &Connection,
    event_id: &str,
    value: i64,
    at: Option<i64>,
) -> Result<(), String> {
    if value < 0 {
        return Err("Progress cannot be negative.".into());
    }
    if let Some(at) = at {
        if at <= 0 {
            return Err("Enter a valid date.".into());
        }
    }
    let row: Option<(String, String, i64)> = conn
        .query_row(
            "SELECT session_id, type, at FROM events WHERE id = ?1 AND deleted_at IS NULL",
            [event_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (session_id, kind, old_at) = row.ok_or_else(|| "Event not found.".to_string())?;
    if kind != "progress" {
        return Err("Only progress events can be edited here.".into());
    }
    let now = now_ms();
    let new_at = at.unwrap_or(old_at);
    conn.execute(
        "UPDATE events SET value = ?1, at = ?2, updated_at = ?3 WHERE id = ?4",
        params![value, new_at, now, event_id],
    )
    .map_err(|e| format!("Could not update progress event: {e}"))?;
    recompute_session_state(conn, &session_id, now)
}

/// Edit a note event's text and optionally its date.
pub fn update_note_event(
    conn: &Connection,
    event_id: &str,
    note: &str,
    at: Option<i64>,
) -> Result<(), String> {
    let text = note.trim();
    if text.is_empty() {
        return Err("The note is empty.".into());
    }
    if let Some(at) = at {
        if at <= 0 {
            return Err("Enter a valid date.".into());
        }
    }
    let row: Option<(String, String, i64)> = conn
        .query_row(
            "SELECT session_id, type, at FROM events WHERE id = ?1 AND deleted_at IS NULL",
            [event_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (session_id, kind, old_at) = row.ok_or_else(|| "Event not found.".to_string())?;
    if kind != "note" {
        return Err("Only note events can be edited here.".into());
    }
    let now = now_ms();
    let new_at = at.unwrap_or(old_at);
    conn.execute(
        "UPDATE events SET note = ?1, at = ?2, updated_at = ?3 WHERE id = ?4",
        params![text, new_at, now, event_id],
    )
    .map_err(|e| format!("Could not update note: {e}"))?;
    recompute_session_state(conn, &session_id, now)
}

/// Delete (soft-delete) any timeline event and reconcile the session it belonged to.
pub fn delete_event(conn: &Connection, event_id: &str) -> Result<(), String> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT session_id, type FROM events WHERE id = ?1 AND deleted_at IS NULL",
            [event_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (session_id, _kind) = row.ok_or_else(|| "Event not found.".to_string())?;
    let now = now_ms();
    conn.execute(
        "UPDATE events SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, event_id],
    )
    .map_err(|e| format!("Could not delete event: {e}"))?;
    recompute_session_state(conn, &session_id, now)
}

pub fn save_review(
    conn: &Connection,
    session_id: &str,
    rating: Option<f64>,
    review: Option<String>,
    spoiler: bool,
) -> Result<(), String> {
    if let Some(r) = rating {
        if !(0.0..=5.0).contains(&r) {
            return Err("Rating must be between 0 and 5.".into());
        }
    }
    let session = session_by_id(conn, session_id)?.ok_or_else(|| "Session not found.".to_string())?;
    let review_clean = review
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty());
    let has_content = rating.is_some() || review_clean.is_some();
    let now = now_ms();
    conn.execute(
        "UPDATE sessions SET rating = ?1, review = ?2, spoiler = ?3,
           reviewed_at = CASE WHEN ?4 THEN COALESCE(reviewed_at, ?5) ELSE NULL END,
           updated_at = ?5 WHERE id = ?6",
        params![rating, review_clean, if spoiler { 1 } else { 0 }, has_content, now, session.id],
    )
    .map_err(|e| format!("Could not save review: {e}"))?;
    Ok(())
}

pub fn set_favorite(conn: &Connection, media_id: &str, favorite: bool) -> Result<(), String> {
    let ctx = media_ctx_by_media(conn, media_id)?;
    conn.execute(
        "UPDATE entries SET favorite = ?1, updated_at = ?2 WHERE id = ?3",
        params![if favorite { 1 } else { 0 }, now_ms(), ctx.entry_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_entry(conn: &Connection, media_id: &str) -> Result<(), String> {
    let now = now_ms();
    let entry_id: Option<String> = conn
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1 AND deleted_at IS NULL",
            [media_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(entry_id) = entry_id else {
        return Ok(());
    };
    conn.execute(
        "UPDATE entries SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, entry_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE sessions SET deleted_at = ?1, updated_at = ?1 WHERE entry_id = ?2 AND deleted_at IS NULL",
        params![now, entry_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE events SET deleted_at = ?1, updated_at = ?1 WHERE session_id IN (SELECT id FROM sessions WHERE entry_id = ?2)",
        params![now, entry_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE list_items SET deleted_at = ?1, updated_at = ?1 WHERE media_id = ?2 AND deleted_at IS NULL",
        params![now, media_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE entry_tags SET deleted_at = ?1, updated_at = ?1 WHERE entry_id = ?2 AND deleted_at IS NULL",
        params![now, entry_id],
    )
    .map_err(|e| e.to_string())?;
    // remove the item from any user collections it belongs to
    conn.execute(
        "UPDATE entries SET updated_at = ?1 WHERE deleted_at IS NULL AND media_id IN (
           SELECT parent_id FROM edges
           WHERE child_id = ?2 AND kind = 'collection' AND deleted_at IS NULL
         )",
        params![now, media_id],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE edges SET deleted_at = ?1, updated_at = ?1
         WHERE child_id = ?2 AND kind = 'collection' AND deleted_at IS NULL",
        params![now, media_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
