//! One-time importer for the old MediaVault SQLite database (`media` + `activity_log`).
//!
//! The old schema is denormalized and has no external source ids, so imported rows are stored as
//! `source = 'custom'` with deterministic ids (`custom:<kind>:legacy-<old id>`). Re-running the
//! import skips rows that already exist, making it safe to retry.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate, TimeZone};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::Value;

use super::media::{data_json, sync_media_tags};
use super::{collection_edge_id, entry_id, entry_tag_id, get_meta, list_item_id, links, media_tag_id, new_id, now_ms, set_meta, tags};
use crate::models::LegacyImportSummary;

struct LegacyMedia {
    id: i64,
    title: String,
    kind: String,
    year: Option<i64>,
    duration: Option<String>,
    director: Option<String>,
    cast_list: Option<String>,
    studios: Option<String>,
    writers: Option<String>,
    description: Option<String>,
    tags: Option<String>,
    genres: Option<String>,
    rating: Option<f64>,
    poster: Option<String>,
    review: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    progress: i64,
    total_progress: i64,
    status: Option<String>,
    seasons: Option<String>,
}

struct LegacyEvent {
    id: i64,
    event_type: String,
    at: Option<i64>,
    review: String,
    progress: i64,
}

#[derive(Debug, Clone)]
struct LegacySeason {
    number: i64,
    title: String,
    total: i64,
    watched: i64,
}

/// Default location of the old MediaVault database on Linux.
pub fn default_path() -> PathBuf {
    if let Ok(config) = std::env::var("XDG_CONFIG_HOME") {
        if !config.trim().is_empty() {
            return PathBuf::from(config).join("mediavault").join("mediavault.db");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("mediavault")
            .join("mediavault.db");
    }
    PathBuf::from("mediavault.db")
}

fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home);
        }
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn parse_date_ms(raw: Option<&str>) -> Option<i64> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let mut parts = s.split(['/', '-']);
    let y: i32 = parts.next()?.trim().parse().ok()?;
    let m: u32 = parts.next()?.trim().parse().ok()?;
    let d: u32 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(y, m, d)?;
    Local
        .from_local_datetime(&date.and_hms_opt(12, 0, 0)?)
        .single()
        .map(|dt| dt.timestamp_millis())
}

fn parse_json_strings(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else { return Vec::new() };
    let text = raw.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let Ok(values) = serde_json::from_str::<Vec<Value>>(text) else {
        return Vec::new();
    };
    values
        .into_iter()
        .filter_map(|v| match v {
            Value::String(s) => Some(s.trim().to_string()),
            _ => None,
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_seasons(raw: Option<&str>) -> Vec<LegacySeason> {
    let Some(raw) = raw else { return Vec::new() };
    let Ok(values) = serde_json::from_str::<Vec<Value>>(raw.trim()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, v) in values.into_iter().enumerate() {
        let number = v
            .get("number")
            .and_then(Value::as_i64)
            .filter(|n| (1..=1000).contains(n))
            .unwrap_or((i + 1) as i64);
        let title = v
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("Season {number}"));
        let total = v
            .get("episodesTotal")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let watched = v
            .get("episodesWatched")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        out.push(LegacySeason {
            number,
            title,
            total,
            watched,
        });
    }
    out.sort_by_key(|s| s.number);
    out.dedup_by_key(|s| s.number);
    out
}

fn map_kind(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "film" | "movie" | "movies" => Some("movie"),
        "series" | "tv" | "tv series" => Some("tv"),
        "anime" => Some("anime"),
        "games" | "game" => Some("game"),
        "books" | "book" => Some("book"),
        "manga" => Some("manga"),
        _ => None,
    }
}

fn map_status(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "completed" => "completed",
        "watching" => "active",
        "on-hold" => "paused",
        "dropped" => "dropped",
        "plan-to-watch" => "planned",
        _ => "planned",
    }
}

fn parse_duration(raw: Option<&str>) -> (Option<i64>, Option<String>) {
    let Some(raw) = raw else { return (None, None) };
    let s = raw.trim();
    if s.is_empty() {
        return (None, None);
    }
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    let num = digits.parse::<i64>().ok().unwrap_or(0);
    let rest = s[digits.len()..].trim().to_ascii_lowercase();
    let unit = match rest.as_str() {
        "eps" | "ep" | "episode" | "episodes" => Some("ep"),
        "m" | "min" | "mins" | "minute" | "minutes" => Some("min"),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some("h"),
        "pg" | "page" | "pages" => Some("pg"),
        "ch" | "chs" | "chapter" | "chapters" => Some("ch"),
        "vol" | "vols" | "volume" | "volumes" => Some("vol"),
        _ => None,
    };
    (if num > 0 { Some(num) } else { None }, unit.map(String::from))
}

fn default_unit(kind: &str) -> Option<&'static str> {
    match kind {
        "movie" => Some("min"),
        "tv" | "anime" => Some("ep"),
        "manga" | "comic" => Some("ch"),
        "book" => Some("pg"),
        "game" => Some("h"),
        _ => None,
    }
}

/// Pointer (position, season) for a show with legacy season rows.
fn pointer_from_seasons(
    seasons: &[LegacySeason],
    status: &str,
) -> (i64, Option<i64>) {
    if seasons.is_empty() {
        return (0, None);
    }
    if status == "completed" {
        if let Some(s) = seasons.iter().rev().find(|s| s.total > 0) {
            return (s.total, Some(s.number));
        }
        if let Some(s) = seasons.last() {
            return (s.watched, Some(s.number));
        }
        return (0, None);
    }
    if let Some(s) = seasons
        .iter()
        .find(|s| s.total > 0 && s.watched < s.total)
    {
        return (s.watched.min(s.total), Some(s.number));
    }
    if let Some(s) = seasons.iter().rev().find(|s| s.total > 0) {
        return (s.total, Some(s.number));
    }
    if let Some(s) = seasons.iter().find(|s| s.total > 0) {
        return (s.watched, Some(s.number));
    }
    if let Some(s) = seasons.first() {
        return (s.watched, Some(s.number));
    }
    (0, None)
}

/// Convert an overall legacy progress count into (position in season, season number).
fn pointer_from_overall(seasons: &[LegacySeason], overall: i64) -> (i64, Option<i64>) {
    if seasons.is_empty() {
        return (overall, None);
    }
    let remaining = overall.max(0);
    let mut consumed = 0i64;
    let mut last = (0i64, Some(seasons[0].number));
    for s in seasons {
        if s.total <= 0 {
            continue;
        }
        if remaining < consumed + s.total {
            return (remaining - consumed, Some(s.number));
        }
        consumed += s.total;
        last = (s.total, Some(s.number));
        if remaining == consumed {
            // On the exact boundary: keep this season full so the next season starts at E0.
            return (s.total, Some(s.number));
        }
    }
    last
}

fn is_system_note(note: &str) -> bool {
    let n = note.trim();
    if n.is_empty() {
        return true;
    }
    if n.starts_with("Status changed to ") {
        return true;
    }
    if let Some(rest) = n.strip_prefix("Rated ") {
        if let Some((_, after)) = rest.split_once('/') {
            if after.trim() == "5" && rest.split_once('/').unwrap().0.trim().parse::<f64>().is_ok() {
                return true;
            }
        }
    }
    false
}

fn load_legacy_conn(path: &Path) -> Result<Connection, String> {
    if !path.is_file() {
        return Err(format!("MediaVault database not found at {}", path.display()));
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let has_media: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='media'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Not a readable SQLite database: {e}"))?;
    if has_media == 0 {
        return Err("That database has no MediaVault `media` table.".into());
    }
    Ok(conn)
}

/// Import all MediaVault media/entries from `legacy_path` into `conn`.
pub fn import_mediavault(
    conn: &Connection,
    legacy_path: &Path,
) -> Result<LegacyImportSummary, String> {
    let legacy = load_legacy_conn(legacy_path)?;
    import_from_conn(conn, &legacy)
}

/// Import from an already-open legacy database connection.
pub(crate) fn import_from_conn(
    conn: &Connection,
    legacy: &Connection,
) -> Result<LegacyImportSummary, String> {
    let has_activity: bool = legacy
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='activity_log')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    let mut events_by_media: HashMap<i64, Vec<LegacyEvent>> = HashMap::new();
    if has_activity {
        let mut stmt = legacy
            .prepare(
                "SELECT id, media_id, event_type, event_date, COALESCE(review, ''),
                        COALESCE(progress, 0)
                 FROM activity_log ORDER BY media_id, id",
            )
            .map_err(|e| format!("Could not read activity_log: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(1)?,
                    LegacyEvent {
                        id: r.get(0)?,
                        event_type: r.get(2)?,
                        at: parse_date_ms(r.get::<_, Option<String>>(3)?.as_deref()),
                        review: r.get(4)?,
                        progress: r.get(5)?,
                    },
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (media_id, ev) = row.map_err(|e| e.to_string())?;
            events_by_media.entry(media_id).or_default().push(ev);
        }
    }

    let mut stmt = legacy
        .prepare(
            "SELECT id, title, type, year, duration, director, cast_list, studios, writers,
                    description, tags, genres, rating, poster, review, start_date, end_date,
                    COALESCE(progress, 0), COALESCE(total_progress, 0), status, seasons
             FROM media ORDER BY id ASC",
        )
        .map_err(|e| format!("Could not read media: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LegacyMedia {
                id: r.get(0)?,
                title: r.get(1)?,
                kind: r.get(2)?,
                year: r.get(3)?,
                duration: r.get(4)?,
                director: r.get(5)?,
                cast_list: r.get(6)?,
                studios: r.get(7)?,
                writers: r.get(8)?,
                description: r.get(9)?,
                tags: r.get(10)?,
                genres: r.get(11)?,
                rating: r.get(12)?,
                poster: r.get(13)?,
                review: r.get(14)?,
                start_date: r.get(15)?,
                end_date: r.get(16)?,
                progress: r.get(17)?,
                total_progress: r.get(18)?,
                status: r.get(19)?,
                seasons: r.get(20)?,
            })
        })
        .map_err(|e| format!("Could not read media: {e}"))?;
    let legacy_rows: Vec<LegacyMedia> = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("Could not read media rows: {e}"))?;
    drop(stmt);

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut summary = LegacyImportSummary::default();

    for m in legacy_rows {
        let Some(kind) = map_kind(&m.kind) else {
            summary.skipped += 1;
            continue;
        };
        let media_id = format!("custom:{kind}:legacy-{}", m.id);
        let marker_key = format!("legacy_mediavault:{}", m.id);
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM media WHERE id = ?1)",
                [&media_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists || get_meta(&tx, &marker_key).is_some() {
            summary.skipped += 1;
            continue;
        }

        let now = now_ms();
        let title = m.title.trim();
        if title.is_empty() {
            summary.skipped += 1;
            continue;
        }
        let status = map_status(m.status.as_deref());
        let seasons = parse_seasons(m.seasons.as_deref());
        let (duration_total, duration_unit) = parse_duration(m.duration.as_deref());
        // Old Series rows often stored per-episode runtime ("50m") with total_progress = 0.
        let is_tv_runtime = kind == "tv" && duration_unit.as_deref() == Some("min");
        let unit = if is_tv_runtime {
            Some("ep".to_string())
        } else {
            duration_unit
                .clone()
                .or_else(|| default_unit(kind).map(String::from))
        };
        let total = if is_tv_runtime {
            (m.total_progress > 0).then_some(m.total_progress)
        } else if matches!(unit.as_deref(), Some("min")) && duration_total.is_some() {
            duration_total
        } else if m.total_progress > 0 {
            Some(m.total_progress)
        } else {
            duration_total
        };

        let (position, position_season) = if !seasons.is_empty() {
            pointer_from_seasons(&seasons, status)
        } else {
            let mut pos = if let Some(t) = total {
                if t > 0 {
                    m.progress.clamp(0, t)
                } else {
                    m.progress.max(0)
                }
            } else {
                m.progress.max(0)
            };
            if status == "completed" && matches!(unit.as_deref(), Some("min")) {
                if let Some(t) = total {
                    pos = t;
                }
            }
            (pos, None)
        };

        let genres = parse_json_strings(m.genres.as_deref());
        let overview = m
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let cover = m
            .poster
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let data = data_json(&overview, &genres, None, &[]);

        tx.execute(
            "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data,
                                fetched_at, updated_at, deleted_at, edited)
             VALUES (?1, ?2, 'custom', NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, NULL, 0)",
            params![
                media_id,
                kind,
                title,
                m.year,
                cover,
                total,
                unit,
                data,
                now
            ],
        )
        .map_err(|e| format!("Could not import '{}': {e}", title))?;
        set_meta(&tx, &marker_key, &media_id).map_err(|e| e.to_string())?;

        // Imported metadata tags (genres + old credits columns).
        let mut media_tags: Vec<(String, String)> = genres
            .iter()
            .map(|g| ("genre".to_string(), g.clone()))
            .collect();
        for (tag_kind, raw) in [
            ("director", m.director.as_deref()),
            ("cast", m.cast_list.as_deref()),
            ("studio", m.studios.as_deref()),
            ("writer", m.writers.as_deref()),
        ] {
            for name in parse_json_strings(raw) {
                media_tags.push((tag_kind.to_string(), name));
            }
        }
        if !media_tags.is_empty() {
            sync_media_tags(&tx, &media_id, &media_tags)?;
        }

        // Personal tags live on the entry; the old "IMDb Import" marker is housekeeping.
        let personal_tags: Vec<String> = parse_json_strings(m.tags.as_deref())
            .into_iter()
            .filter(|t| !t.eq_ignore_ascii_case("imdb import"))
            .collect();

        let events = events_by_media.remove(&m.id).unwrap_or_default();
        let mut sorted_events = events;
        sorted_events.sort_by_key(|e| (e.at.unwrap_or(i64::MAX), e.id));

        let mut start_at = sorted_events
            .iter()
            .filter(|e| e.event_type == "start")
            .filter_map(|e| e.at)
            .min()
            .or_else(|| parse_date_ms(m.start_date.as_deref()));
        let mut end_at = sorted_events
            .iter()
            .filter(|e| e.event_type == "completed")
            .filter_map(|e| e.at)
            .max()
            .or_else(|| parse_date_ms(m.end_date.as_deref()));
        if let (Some(s), Some(e)) = (start_at, end_at) {
            if s > e {
                start_at = Some(e);
                end_at = Some(s);
            }
        }

        let rating = m.rating.filter(|r| *r > 0.0);
        let review = m
            .review
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        let added_at = start_at
            .or(end_at)
            .or_else(|| sorted_events.iter().filter_map(|e| e.at).min())
            .unwrap_or(now);
        let entry_id = entry_id(&media_id);
        tx.execute(
            "INSERT INTO entries (id, media_id, status, status_override, favorite, added_at, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, 1, 0, ?4, ?5, NULL)",
            params![entry_id, media_id, status, added_at, now],
        )
        .map_err(|e| format!("Could not import entry '{}': {e}", title))?;

        if !personal_tags.is_empty() {
            for t in tags::set_entry_tags(&tx, &media_id, &personal_tags)? {
                let _ = t;
            }
        }

        // Seasons become child media rows linked with structure edges.
        for s in &seasons {
            let season_id = format!("custom:season:legacy-{}-s{}", m.id, s.number);
            let season_total = if s.total > 0 { Some(s.total) } else { None };
            let season_data = data_json(&None, &[], None, &[]);
            tx.execute(
                "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data,
                                    fetched_at, updated_at, deleted_at, edited)
                 VALUES (?1, 'season', 'custom', NULL, ?2, NULL, NULL, ?3, 'ep', ?4, ?5, ?5, NULL, 0)",
                params![season_id, s.title, season_total, season_data, now],
            )
            .map_err(|e| format!("Could not import season {} of '{}': {e}", s.number, title))?;
            links::link_child_inner(
                &tx,
                &media_id,
                &season_id,
                "structure",
                Some(s.number),
                Some(s.number),
            )?;
            summary.seasons += 1;
        }

        let first_season = seasons.first().map(|s| s.number);
        let mut session_refs: Vec<(String, i64)> = Vec::new();
        let mut main_session_id: Option<String> = None;

        let has_main_session = status != "planned"
            || !sorted_events.is_empty()
            || rating.is_some()
            || review.is_some()
            || m.progress > 0;

        if has_main_session {
            let session_id = new_id();
            main_session_id = Some(session_id.clone());
            let created_at = start_at.or(end_at).unwrap_or(added_at);
            let started_at = match status {
                "completed" => start_at.or(end_at),
                _ => start_at,
            };
            let ended_at = if status == "completed" { end_at } else { None };
            tx.execute(
                "INSERT INTO sessions (id, entry_id, status, started_at, ended_at, position,
                                       position_season, rating, review, spoiler, reviewed_at,
                                       created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, 0, NULL, ?8, ?9, NULL)",
                params![
                    session_id,
                    entry_id,
                    status,
                    started_at,
                    ended_at,
                    position,
                    position_season,
                    created_at,
                    now
                ],
            )
            .map_err(|e| format!("Could not import session for '{}': {e}", title))?;
            summary.sessions += 1;
            session_refs.push((session_id.clone(), created_at));

            let mut has_start_event = false;
            let mut has_finish_event = false;

            for ev in &sorted_events {
                let at = ev.at.unwrap_or(created_at);
                match ev.event_type.as_str() {
                    "start" => {
                        has_start_event = true;
                        insert_event(
                            &tx,
                            &session_id,
                            "started",
                            Some(0),
                            first_season,
                            unit.as_deref(),
                            None,
                            at,
                        )?;
                        summary.events += 1;
                    }
                    "completed" => {
                        has_finish_event = true;
                        insert_event(
                            &tx,
                            &session_id,
                            "finished",
                            Some(position),
                            position_season,
                            unit.as_deref(),
                            None,
                            at,
                        )?;
                        summary.events += 1;
                    }
                    "progress" => {
                        let (value, season) = if !seasons.is_empty() {
                            pointer_from_overall(&seasons, ev.progress)
                        } else {
                            let v = match total {
                                Some(t) if t > 0 => ev.progress.clamp(0, t),
                                _ => ev.progress.max(0),
                            };
                            (v, None)
                        };
                        insert_event(
                            &tx,
                            &session_id,
                            "progress",
                            Some(value),
                            season,
                            unit.as_deref(),
                            None,
                            at,
                        )?;
                        summary.events += 1;
                    }
                    "note" => {
                        let note = ev.review.trim();
                        if !is_system_note(note) {
                            insert_event(
                                &tx,
                                &session_id,
                                "note",
                                None,
                                position_season,
                                unit.as_deref(),
                                Some(note),
                                at,
                            )?;
                            summary.events += 1;
                        }
                    }
                    _ => {}
                }
            }

            if started_at.is_some() && !has_start_event {
                insert_event(
                    &tx,
                    &session_id,
                    "started",
                    Some(0),
                    first_season,
                    unit.as_deref(),
                    None,
                    started_at.unwrap(),
                )?;
                summary.events += 1;
            }
            if status == "completed" && ended_at.is_some() && !has_finish_event {
                insert_event(
                    &tx,
                    &session_id,
                    "finished",
                    Some(position),
                    position_season,
                    unit.as_deref(),
                    None,
                    ended_at.unwrap(),
                )?;
                summary.events += 1;
            }
            if matches!(status, "paused" | "dropped") {
                if let Some(at) = end_at.or_else(|| sorted_events.iter().filter_map(|e| e.at).max()) {
                    insert_event(
                        &tx,
                        &session_id,
                        status,
                        Some(position),
                        position_season,
                        unit.as_deref(),
                        None,
                        at,
                    )?;
                    summary.events += 1;
                }
            }
        }

        // Legacy rewatch events become additional completed runs. The old app could log the
        // same rewatch multiple times on one day (and sometimes on the completion day itself),
        // so keep at most one rewatch per day and drop same-day completion artifacts.
        let mut rewatch_by_day: HashMap<NaiveDate, &LegacyEvent> = HashMap::new();
        for ev in sorted_events.iter().filter(|e| e.event_type == "rewatch") {
            let at = ev.at.unwrap_or(added_at);
            let Some(day) = Local.timestamp_millis_opt(at).single().map(|d| d.date_naive()) else {
                continue;
            };
            match rewatch_by_day.get(&day) {
                Some(existing)
                    if !(existing.review.trim().is_empty() && !ev.review.trim().is_empty()) => {}
                _ => {
                    rewatch_by_day.insert(day, ev);
                }
            }
        }
        let main_end_day = end_at
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
            .map(|d| d.date_naive());
        let mut rewatch_events: Vec<(NaiveDate, &LegacyEvent)> = rewatch_by_day.into_iter().collect();
        rewatch_events.sort_by_key(|(_, ev)| (ev.at.unwrap_or(i64::MAX), ev.id));
        for (day, ev) in rewatch_events {
            let at = ev.at.unwrap_or(added_at);
            let review_text = ev.review.trim().to_string();
            if main_end_day == Some(day) {
                if !review_text.is_empty() {
                    if let Some(main_id) = &main_session_id {
                        insert_event(
                            &tx,
                            main_id,
                            "note",
                            None,
                            position_season,
                            unit.as_deref(),
                            Some(&review_text),
                            at,
                        )?;
                        summary.events += 1;
                    }
                }
                continue;
            }
            let session_id = new_id();
            let review_opt = if review_text.is_empty() {
                None
            } else {
                Some(review_text)
            };
            let reviewed_at = review_opt.as_ref().map(|_| at);
            tx.execute(
                "INSERT INTO sessions (id, entry_id, status, started_at, ended_at, position,
                                       position_season, rating, review, spoiler, reviewed_at,
                                       created_at, updated_at, deleted_at)
                 VALUES (?1, ?2, 'completed', ?3, ?3, ?4, ?5, NULL, ?6, 0, ?7, ?8, ?9, NULL)",
                params![
                    session_id,
                    entry_id,
                    at,
                    position,
                    position_season,
                    review_opt,
                    reviewed_at,
                    at,
                    now
                ],
            )
            .map_err(|e| format!("Could not import rewatch of '{}': {e}", title))?;
            summary.sessions += 1;
            session_refs.push((session_id.clone(), at));
            insert_event(
                &tx,
                &session_id,
                "finished",
                Some(position),
                position_season,
                unit.as_deref(),
                None,
                at,
            )?;
            summary.events += 1;
        }

        // Old media.rating/review are row-level; attach them to the latest run so library cards
        // (which read the latest session) show the same rating/review.
        if !session_refs.is_empty() && (rating.is_some() || review.is_some()) {
            if let Some((latest_id, _)) = session_refs
                .iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
            {
                let reviewed_at = Some(end_at.unwrap_or(added_at));
                if let Some(r) = review.as_deref() {
                    tx.execute(
                        "UPDATE sessions SET rating = COALESCE(?1, rating),
                           review = CASE WHEN TRIM(COALESCE(review, '')) = '' THEN ?2 ELSE review END,
                           reviewed_at = CASE WHEN ?2 IS NOT NULL THEN COALESCE(reviewed_at, ?3) ELSE reviewed_at END
                         WHERE id = ?4",
                        params![rating, r, reviewed_at, latest_id],
                    )
                    .map_err(|e| format!("Could not attach review for '{}': {e}", title))?;
                } else {
                    tx.execute(
                        "UPDATE sessions SET rating = COALESCE(?1, rating),
                           reviewed_at = CASE WHEN ?1 IS NOT NULL THEN COALESCE(reviewed_at, ?2) ELSE reviewed_at END
                         WHERE id = ?3",
                        params![rating, reviewed_at, latest_id],
                    )
                    .map_err(|e| format!("Could not attach rating for '{}': {e}", title))?;
                }
                // If the latest run got the old review, keep no empty duplicate on earlier runs.
            }
        }

        summary.imported += 1;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(summary)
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
    conn.execute(
        "INSERT INTO events (id, session_id, media_id, type, value, season, unit, note, at, updated_at)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            new_id(),
            session_id,
            kind,
            value,
            season,
            unit,
            note.filter(|n| !n.is_empty()),
            at,
            now_ms()
        ],
    )
    .map_err(|e| format!("Could not import event: {e}"))?;
    Ok(())
}

/// Expand a user-entered path (supports `~`) for the Tauri command.
pub fn resolve_path(raw: Option<&str>) -> PathBuf {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => expand_tilde(s),
        None => default_path(),
    }
}


// ---------------------------------------------------------------------------
// Source id recovery and rekeying
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LegacyCandidate {
    pub media_id: String,
    pub kind: String,
    pub title: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
}

/// Rows still stored as imported/unresolved legacy custom media (parents only).
pub fn list_unresolved_legacy(
    conn: &Connection,
    limit: Option<i64>,
) -> Result<Vec<LegacyCandidate>, String> {
    let mut sql = "SELECT id, type, title, year, cover
                   FROM media
                   WHERE source = 'custom' AND deleted_at IS NULL
                     AND type != 'season' AND type != 'collection'
                     AND id LIKE 'custom:%:legacy-%'
                   ORDER BY id ASC".to_string();
    if let Some(n) = limit.filter(|n| *n > 0) {
        sql.push_str(&format!(" LIMIT {n}"));
    }
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LegacyCandidate {
                media_id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                year: r.get(3)?,
                cover: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// Recover an AniList id from an AniList CDN cover URL (`.../bx12345-....jpg`).
pub fn infer_source_from_cover(kind: &str, cover: Option<&str>) -> Option<(String, String)> {
    if !matches!(kind, "anime" | "manga") {
        return None;
    }
    let cover = cover?;
    if !cover.contains("anilistcdn") {
        return None;
    }
    let file = cover.split('?').next()?.rsplit('/').next()?;
    let rest = file
        .strip_prefix("bx")
        .or_else(|| file.strip_prefix('b'))?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    Some(("anilist".to_string(), digits))
}

fn title_tokens(raw: &str) -> Vec<String> {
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

fn token_subsequence(needle: &[String], haystack: &[String]) -> bool {
    let mut pos = 0usize;
    for wanted in needle {
        let Some(found) = haystack[pos..].iter().position(|t| t == wanted) else {
            return false;
        };
        pos += found + 1;
    }
    true
}

fn titles_match(a: &str, b: &str) -> bool {
    let a = title_tokens(a);
    let b = title_tokens(b);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.concat() == b.concat() {
        return true;
    }
    if a == b {
        return true;
    }
    let shorter = a.len().min(b.len());
    if a[..shorter] == b[..shorter] {
        return true;
    }
    if a.len() >= b.len() && a[a.len() - b.len()..] == b[..] {
        return true;
    }
    if b.len() >= a.len() && b[b.len() - a.len()..] == a[..] {
        return true;
    }
    token_subsequence(&a, &b) || token_subsequence(&b, &a)
}

fn cover_file(url: Option<&str>) -> Option<String> {
    let url = url?;
    let no_query = url.split('?').next().unwrap_or(url);
    let file = no_query.rsplit('/').next()?;
    if file.is_empty() || !file.contains('.') {
        return None;
    }
    Some(file.to_lowercase())
}

/// Match a legacy row against the configured source APIs.
/// Poster/filename equality is strongest, then exact normalized title + year.
pub async fn resolve_candidate(candidate: &LegacyCandidate) -> Result<Option<(String, String)>, String> {
    if let Some(inferred) =
        infer_source_from_cover(&candidate.kind, candidate.cover.as_deref())
    {
        return Ok(Some(inferred));
    }
    if matches!(candidate.kind.as_str(), "movie" | "tv") && crate::keys::get_key("tmdb").is_none() {
        return Err("TMDB API key is not configured.".into());
    }
    if candidate.kind == "game" && crate::keys::get_key("rawg").is_none() {
        return Err("RAWG API key is not configured.".into());
    }
    let drafts = crate::api::search::search_legacy(
        &candidate.kind,
        &candidate.title,
        candidate.year,
    )
    .await?;
    let old_cover = cover_file(candidate.cover.as_deref());
    let mut best: Option<(i32, String, String)> = None;
    for d in drafts {
        let mut score = 0;
        if old_cover.is_some() && old_cover == cover_file(d.cover.as_deref()) {
            score += 100;
        }
        let title_match = titles_match(&candidate.title, &d.title);
        let year_match = match (candidate.year, d.year) {
            (Some(a), Some(b)) => (a - b).abs() <= 1,
            _ => true,
        };
        if title_match && year_match {
            score += 50;
        } else if title_match && (candidate.year.is_none() || d.year.is_none()) {
            score += 30;
        }
        if score >= 50 && best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, d.source, d.source_id));
        }
    }
    Ok(best.map(|(_, s, id)| (s, id)))
}

fn cleanup_cached_canonical(tx: &Connection, canonical_id: &str) -> Result<bool, String> {
    let has_entry: i64 = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE media_id = ?1)",
            [canonical_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if has_entry != 0 {
        return Ok(false);
    }
    let child_ids: Vec<String> = {
        let mut stmt = tx
            .prepare("SELECT child_id FROM edges WHERE parent_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([canonical_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for child in &child_ids {
        tx.execute("DELETE FROM media_tags WHERE media_id = ?1", [child])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM edges WHERE parent_id = ?1 OR child_id = ?1", [child])
            .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM media WHERE id = ?1 AND type = 'season' AND NOT EXISTS (SELECT 1 FROM entries WHERE media_id = ?1)",
            [child],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute("DELETE FROM media_tags WHERE media_id = ?1", [canonical_id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM edges WHERE parent_id = ?1 OR child_id = ?1", [canonical_id])
        .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM media WHERE id = ?1", [canonical_id])
        .map_err(|e| e.to_string())?;
    Ok(true)
}

fn move_seasons_after_rekey(
    tx: &Connection,
    old_parent: &str,
    new_parent: &str,
    source: &str,
    source_id: &str,
) -> Result<(), String> {
    let seasons: Vec<(String, Option<i64>)> = {
        let mut stmt = tx
            .prepare(
                "SELECT g.child_id, g.position
                 FROM edges g JOIN media m ON m.id = g.child_id
                 WHERE g.parent_id = ?1 AND g.kind = 'structure' AND g.deleted_at IS NULL
                   AND m.deleted_at IS NULL AND m.type = 'season'",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_parent], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (old_child, pos) in seasons {
        let number = pos.unwrap_or(0);
        let new_child = format!("{new_parent}:s{number}");
        let new_edge = format!("struct:{new_parent}:{new_child}");
        let new_child_source_id = format!("{source_id}:s{number}");
        tx.execute(
            "UPDATE edges SET id = ?1, parent_id = ?2, child_id = ?3 WHERE parent_id = ?4 AND child_id = ?5 AND kind = 'structure'",
            params![new_edge, new_parent, new_child, old_parent, old_child],
        )
        .map_err(|e| format!("Could not rekey season edge: {e}"))?;
        tx.execute(
            "UPDATE media SET id = ?1, source = ?2, source_id = ?3 WHERE id = ?4",
            params![new_child, source, new_child_source_id, old_child],
        )
        .map_err(|e| format!("Could not rekey season media: {e}"))?;
    }
    Ok(())
}

fn move_other_refs(tx: &Connection, old_id: &str, new_id: &str) -> Result<(), String> {
    tx.execute("UPDATE events SET media_id = ?1 WHERE media_id = ?2", params![new_id, old_id])
        .map_err(|e| e.to_string())?;
    let list_items: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, list_id FROM list_items WHERE media_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (old_item_id, list_id) in list_items {
        let new_item_id = list_item_id(&list_id, new_id);
        tx.execute(
            "UPDATE list_items SET id = ?1, media_id = ?2 WHERE id = ?3",
            params![new_item_id, new_id, old_item_id],
        )
        .map_err(|e| e.to_string())?;
    }
    let media_tags: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT kind, name FROM media_tags WHERE media_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (kind, name) in media_tags {
        let new_mt_id = media_tag_id(new_id, &kind, &name);
        tx.execute(
            "UPDATE media_tags SET id = ?1, media_id = ?2 WHERE media_id = ?3 AND kind = ?4 AND name = ?5",
            params![new_mt_id, new_id, old_id, kind, name],
        )
        .map_err(|e| e.to_string())?;
    }
    // Collection edges touching the rekeyed title.
    let collection_edges: Vec<(String, String, String)> = {
        let mut stmt = tx
            .prepare(
                "SELECT id, parent_id, child_id FROM edges
                 WHERE kind = 'collection' AND (parent_id = ?1 OR child_id = ?1)",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (edge_id, parent, child) in collection_edges {
        let new_parent = if parent == old_id { new_id.to_string() } else { parent };
        let new_child = if child == old_id { new_id.to_string() } else { child };
        let new_edge = collection_edge_id(&new_parent, &new_child);
        tx.execute(
            "UPDATE edges SET id = ?1, parent_id = ?2, child_id = ?3 WHERE id = ?4",
            params![new_edge, new_parent, new_child, edge_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn merge_into_existing(
    tx: &Connection,
    old_id: &str,
    new_id: &str,
    source: &str,
    source_id: &str,
) -> Result<(), String> {
    let now = now_ms();
    let old_entry: Option<String> = tx
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1",
            [old_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let new_entry: String = tx
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1 AND deleted_at IS NULL",
            [new_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if let Some(old_entry) = old_entry {
        tx.execute(
            "UPDATE sessions SET entry_id = ?1, updated_at = ?2 WHERE entry_id = ?3",
            params![new_entry, now, old_entry],
        )
        .map_err(|e| e.to_string())?;
        let old_entry_tags: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT tag_id FROM entry_tags WHERE entry_id = ?1 AND deleted_at IS NULL")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([&old_entry], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| e.to_string())?
        };
        for tag_id in old_entry_tags {
            let new_et_id = entry_tag_id(&new_entry, &tag_id);
            tx.execute(
                "INSERT INTO entry_tags (id, entry_id, tag_id, updated_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, NULL)
                 ON CONFLICT(entry_id, tag_id) DO UPDATE SET deleted_at = NULL, updated_at = excluded.updated_at",
                params![new_et_id, new_entry, tag_id, now],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute("DELETE FROM entry_tags WHERE entry_id = ?1", [&old_entry])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM entries WHERE id = ?1", [&old_entry])
            .map_err(|e| e.to_string())?;
    }
    // Union imported metadata tags onto the canonical row.
    let old_media_tags: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT kind, name FROM media_tags WHERE media_id = ?1 AND deleted_at IS NULL")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (kind, name) in old_media_tags {
        let mt_id = media_tag_id(new_id, &kind, &name);
        tx.execute(
            "INSERT INTO media_tags (id, media_id, kind, name, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL)
             ON CONFLICT(media_id, kind, name) DO UPDATE SET deleted_at = NULL, updated_at = excluded.updated_at",
            params![mt_id, new_id, kind, name, now],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute("DELETE FROM media_tags WHERE media_id = ?1", [old_id])
        .map_err(|e| e.to_string())?;
    // Move or drop legacy season rows.
    let canonical_has_seasons: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM edges WHERE parent_id = ?1 AND kind = 'structure' AND deleted_at IS NULL",
            [new_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if canonical_has_seasons == 0 {
        move_seasons_after_rekey(tx, old_id, new_id, source, source_id)?;
    } else {
        let old_children: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT child_id FROM edges WHERE parent_id = ?1 AND kind = 'structure'")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([old_id], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| e.to_string())?
        };
        tx.execute("DELETE FROM edges WHERE parent_id = ?1 AND kind = 'structure'", [old_id])
            .map_err(|e| e.to_string())?;
        for child in old_children {
            tx.execute("DELETE FROM media_tags WHERE media_id = ?1", [&child])
                .map_err(|e| e.to_string())?;
            tx.execute(
                "UPDATE media SET deleted_at = COALESCE(deleted_at, ?1), updated_at = ?1 WHERE id = ?2 AND type = 'season'",
                params![now, child],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    tx.execute("UPDATE events SET media_id = ?1 WHERE media_id = ?2", params![new_id, old_id])
        .map_err(|e| e.to_string())?;
    // list items + collection edges move without a media PK change.
    let list_items: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, list_id FROM list_items WHERE media_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([old_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?
    };
    for (old_item_id, list_id) in list_items {
        let new_item_id = list_item_id(&list_id, new_id);
        tx.execute(
            "INSERT OR IGNORE INTO list_items (id, list_id, media_id, position, updated_at, deleted_at)
             SELECT ?1, list_id, ?2, position, ?3, deleted_at FROM list_items WHERE id = ?4",
            params![new_item_id, new_id, now, old_item_id],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM list_items WHERE id = ?1", [old_item_id])
            .map_err(|e| e.to_string())?;
    }
    tx.execute(
        "UPDATE entries SET updated_at = ?1 WHERE id = ?2",
        params![now, new_entry],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE media SET deleted_at = COALESCE(deleted_at, ?1), updated_at = ?1 WHERE id = ?2",
        params![now, old_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}


fn mark_rekeyed(tx: &Connection, old_id: &str, new_id: &str) -> Result<(), String> {
    if let Some((_, num)) = old_id.rsplit_once("legacy-") {
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            set_meta(tx, &format!("legacy_mediavault:{num}"), new_id)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}


/// Bump `updated_at` on every row touched by a media tree so incremental sync sends rekeys/merges.
fn touch_media_sync_rows(tx: &Connection, media_id: &str, now: i64) -> Result<(), String> {
    let season_pattern = format!("{media_id}:s%");
    for sql in [
        "UPDATE media SET updated_at = ?1 WHERE id = ?2 OR id LIKE ?3",
        "UPDATE edges SET updated_at = ?1 WHERE parent_id = ?2 OR child_id = ?2",
        "UPDATE entries SET updated_at = ?1 WHERE media_id = ?2",
        "UPDATE sessions SET updated_at = ?1 WHERE entry_id IN (SELECT id FROM entries WHERE media_id = ?2)",
        "UPDATE entry_tags SET updated_at = ?1 WHERE entry_id IN (SELECT id FROM entries WHERE media_id = ?2)",
        "UPDATE events SET updated_at = ?1 WHERE media_id = ?2 OR session_id IN (SELECT s.id FROM sessions s JOIN entries e ON e.id = s.entry_id WHERE e.media_id = ?2)",
        "UPDATE media_tags SET updated_at = ?1 WHERE media_id = ?2 OR media_id LIKE ?3",
        "UPDATE list_items SET updated_at = ?1 WHERE media_id = ?2",
    ] {
        if sql.contains("?3") {
            tx.execute(sql, params![now, media_id, season_pattern])
        } else {
            tx.execute(sql, params![now, media_id])
        }
        .map_err(|e| format!("Could not touch sync timestamps: {e}"))?;
    }
    Ok(())
}

/// Rekey an imported legacy row to the canonical `<source>:<kind>:<source_id>` id.
/// If the canonical row is already in the library, its history is merged into that row.
pub fn rekey_imported_media(
    conn: &Connection,
    old_id: &str,
    source: &str,
    source_id: &str,
) -> Result<bool, String> {
    let source_id = source_id.trim();
    if source_id.is_empty() {
        return Ok(false);
    }
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let old: Option<(String, String, String)> = tx
        .query_row(
            "SELECT type, title, source FROM media WHERE id = ?1 AND deleted_at IS NULL",
            [old_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((kind, _title, old_source)) = old else {
        return Ok(false);
    };
    if old_source != "custom" || kind == "season" || kind == "collection" {
        return Ok(false);
    }
    let new_id = format!("{source}:{kind}:{source_id}");
    if new_id == old_id {
        return Ok(false);
    }

    tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;

    let canonical_exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM media WHERE id = ?1)",
            [&new_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if canonical_exists {
        let has_entry: i64 = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM entries WHERE media_id = ?1 AND deleted_at IS NULL)",
                [&new_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if has_entry != 0 {
            merge_into_existing(&tx, old_id, &new_id, source, source_id)?;
            mark_rekeyed(&tx, old_id, &new_id)?;
            touch_media_sync_rows(&tx, &new_id, now_ms())?;
            tx.commit().map_err(|e| e.to_string())?;
            return Ok(true);
        }
        cleanup_cached_canonical(&tx, &new_id)?;
    }

    move_seasons_after_rekey(&tx, old_id, &new_id, source, source_id)?;
    move_other_refs(&tx, old_id, &new_id)?;

    let old_entry: Option<String> = tx
        .query_row(
            "SELECT id FROM entries WHERE media_id = ?1",
            [old_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(old_entry) = old_entry {
        let new_entry = entry_id(&new_id);
        tx.execute(
            "UPDATE sessions SET entry_id = ?1 WHERE entry_id = ?2",
            params![new_entry, old_entry],
        )
        .map_err(|e| e.to_string())?;
        let tag_ids: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT tag_id FROM entry_tags WHERE entry_id = ?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([&old_entry], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| e.to_string())?
        };
        for tag_id in tag_ids {
            let new_et_id = entry_tag_id(&new_entry, &tag_id);
            tx.execute(
                "UPDATE entry_tags SET id = ?1, entry_id = ?2 WHERE entry_id = ?3 AND tag_id = ?4",
                params![new_et_id, new_entry, old_entry, tag_id],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute(
            "UPDATE entries SET id = ?1, media_id = ?2 WHERE id = ?3",
            params![new_entry, new_id, old_entry],
        )
        .map_err(|e| e.to_string())?;
    }

    tx.execute(
        "UPDATE media SET id = ?1, source = ?2, source_id = ?3 WHERE id = ?4",
        params![new_id, source, source_id, old_id],
    )
    .map_err(|e| format!("Could not rekey media {old_id}: {e}"))?;
    mark_rekeyed(&tx, old_id, &new_id)?;
    touch_media_sync_rows(&tx, &new_id, now_ms())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(true)
}
