use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use super::media::{child_seasons, get_media, load_media_tags, SeasonRow};
use super::tags::entry_tags;
use super::progress::{
    build_progress_info, compute_progress, derive_collection_rollups, latest_session, session_info,
    all_sessions, SessionRow,
};
use crate::models::{LibraryPage, DiaryPage, 
    Card, ChildItem, ContinueItem, Detail, DiaryItem, EntryInfo, EventInfo, HomeView, LibraryFilter,
    MediaInfo, MediaTag, RecentFinish, ReviewInfo,
};

struct CardSource {
    entry_id: String,
    media_id: String,
    title: String,
    kind: String,
    source: String,
    year: Option<i64>,
    cover: Option<String>,
    total: Option<i64>,
    unit: Option<String>,
    status: String,
    status_override: bool,
    favorite: bool,
    added_at: i64,
    updated_at: i64,
}

struct CardSnapshot {
    card: Card,
    calc: super::progress::ProgressCalc,
}

fn load_all_sessions_by_entry(conn: &Connection) -> Result<HashMap<String, (SessionRow, i64)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT entry_id, id, status, started_at, ended_at, position, position_season,
                    rating, review, spoiler, reviewed_at, created_at
             FROM sessions WHERE deleted_at IS NULL ORDER BY created_at ASC, id ASC",
        )
        .map_err(|e| e.to_string())?;
    let mut map: HashMap<String, (SessionRow, i64)> = HashMap::new();
    let rows = stmt
        .query_map([], |r| {
            let entry_id: String = r.get(0)?;
            let s = SessionRow {
                id: r.get(1)?,
                entry_id: entry_id.clone(),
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
            };
            Ok((entry_id, s))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (entry_id, s) = row.map_err(|e| e.to_string())?;
        let count = map.get(&entry_id).map(|(_, c)| *c + 1).unwrap_or(1);
        map.insert(entry_id, (s, count));
    }
    Ok(map)
}

fn load_seasons_by_parent(conn: &Connection) -> Result<HashMap<String, Vec<SeasonRow>>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT g.parent_id, COALESCE(g.position, 0), m.id, m.title, m.total, m.cover, m.year, m.source
             FROM edges g JOIN media m ON m.id = g.child_id
             WHERE g.kind = 'structure' AND g.deleted_at IS NULL AND m.deleted_at IS NULL AND m.type = 'season'
             ORDER BY g.parent_id, COALESCE(g.position, 0)",
        )
        .map_err(|e| e.to_string())?;
    let mut map: HashMap<String, Vec<SeasonRow>> = HashMap::new();
    let rows = stmt
        .query_map([], |r| {
            let parent: String = r.get(0)?;
            Ok((
                parent,
                SeasonRow {
                    season: r.get(1)?,
                    media_id: r.get(2)?,
                    title: r.get(3)?,
                    total: r.get(4)?,
                    cover: r.get(5)?,
                    year: r.get(6)?,
                    source: r.get(7)?,
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (parent, season) = row.map_err(|e| e.to_string())?;
        map.entry(parent).or_default().push(season);
    }
    Ok(map)
}

fn snapshot_cards(conn: &Connection) -> Result<Vec<CardSnapshot>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.status, e.status_override, e.favorite, e.added_at, e.updated_at,
                    m.id, m.type, m.source, m.title, m.year, m.cover, m.total, m.unit
             FROM entries e JOIN media m ON m.id = e.media_id
             WHERE e.deleted_at IS NULL AND m.deleted_at IS NULL
             ORDER BY e.added_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let sources: Vec<CardSource> = stmt
        .query_map([], |r| {
            Ok(CardSource {
                entry_id: r.get(0)?,
                status: r.get(1)?,
                status_override: r.get::<_, i64>(2)? != 0,
                favorite: r.get::<_, i64>(3)? != 0,
                added_at: r.get(4)?,
                updated_at: r.get(5)?,
                media_id: r.get(6)?,
                kind: r.get(7)?,
                source: r.get(8)?,
                title: r.get(9)?,
                year: r.get(10)?,
                cover: r.get(11)?,
                total: r.get(12)?,
                unit: r.get(13)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let seasons_map = load_seasons_by_parent(conn)?;
    let sessions_map = load_all_sessions_by_entry(conn)?;
    let collection_rollups = derive_collection_rollups(conn)?;

    let mut out = Vec::with_capacity(sources.len());
    for src in sources {
        let seasons = seasons_map.get(&src.media_id).cloned().unwrap_or_default();
        let latest = sessions_map.get(&src.entry_id).map(|(s, _)| s);
        let mut calc = compute_progress(&seasons, src.total, src.unit.as_deref(), latest);
        let mut status = src.status.clone();
        if src.kind == "collection" {
            if let Some(rollup) = collection_rollups.get(&src.media_id) {
                if !src.status_override {
                    status = rollup.status.clone();
                }
                // progress on a collection is always rolled up from its children
                if rollup.total > 0 {
                    calc.watched = rollup.done;
                    calc.total = Some(rollup.total);
                    calc.percent = (rollup.done as f64 / rollup.total as f64) * 100.0;
                    calc.label = format!("{}/{}", rollup.done, rollup.total);
                    calc.position = rollup.done;
                    calc.position_season = None;
                    calc.next_label = None;
                }
            }
        }
        let finished_at = latest.and_then(|s| if s.status == "completed" { s.ended_at } else { None });
        let card = Card {
            id: src.media_id.clone(),
            title: src.title,
            kind: src.kind,
            year: src.year,
            cover: src.cover,
            unit: src.unit,
            total: calc.total,
            status,
            favorite: src.favorite,
            position: calc.position,
            position_season: calc.position_season,
            watched: calc.watched,
            percent: calc.percent,
            progress_label: calc.label.clone(),
            rating: latest.and_then(|s| s.rating),
            session_id: latest.map(|s| s.id.clone()),
            added_at: src.added_at,
            updated_at: src.updated_at,
            finished_at,
            has_seasons: !seasons.is_empty(),
            source: src.source,
        };
        out.push(CardSnapshot { card, calc });
    }
    Ok(out)
}

/// Page through the filtered/sorted library. `limit <= 0` uses the default, clamped to 500.
pub fn library_page(
    conn: &Connection,
    f: &LibraryFilter,
    limit: i64,
    offset: i64,
) -> Result<LibraryPage, String> {
    let all = library(conn, f)?;
    let total = all.len() as i64;
    let limit = if limit <= 0 { 60 } else { limit.min(500) } as usize;
    let offset = offset.max(0) as usize;
    let items = all.into_iter().skip(offset).take(limit).collect();
    Ok(LibraryPage { items, total })
}

pub fn library(conn: &Connection, f: &LibraryFilter) -> Result<Vec<Card>, String> {
    let snapshots = snapshot_cards(conn)?;
    let mut cards: Vec<Card> = snapshots.into_iter().map(|s| s.card).collect();

    if let Some(list_id) = f.list.as_deref().filter(|s| !s.is_empty()) {
        let mut stmt = conn
            .prepare("SELECT media_id FROM list_items WHERE list_id = ?1 AND deleted_at IS NULL")
            .map_err(|e| e.to_string())?;
        let ids: HashSet<String> = stmt
            .query_map([list_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        cards.retain(|c| ids.contains(&c.id));
    }
    if let Some(tag) = f.tag.as_deref().filter(|s| !s.is_empty()) {
        let mut stmt = conn
            .prepare(
                "SELECT et.entry_id FROM entry_tags et JOIN tags t ON t.id = et.tag_id
                 WHERE t.name = ?1 AND et.deleted_at IS NULL AND t.deleted_at IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let entry_ids: HashSet<String> = stmt
            .query_map([tag], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        let mut map: HashMap<String, String> = HashMap::new();
        let mut stmt2 = conn
            .prepare("SELECT id, media_id FROM entries WHERE deleted_at IS NULL")
            .map_err(|e| e.to_string())?;
        let rows = stmt2
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        for row in rows {
            if let Ok((eid, mid)) = row {
                if entry_ids.contains(&eid) {
                    map.insert(mid, eid);
                }
            }
        }
        cards.retain(|c| map.contains_key(&c.id));
    }
    if let Some(collection_id) = f.collection_id.as_deref().filter(|s| !s.trim().is_empty()) {
        let mut stmt = conn
            .prepare(
                "WITH RECURSIVE descendants(id) AS (
                   SELECT child_id FROM edges
                   WHERE parent_id = ?1 AND kind = 'collection' AND deleted_at IS NULL
                   UNION
                   SELECT g.child_id FROM edges g
                     JOIN descendants d ON g.parent_id = d.id
                   WHERE g.kind = 'collection' AND g.deleted_at IS NULL
                 )
                 SELECT id FROM descendants",
            )
            .map_err(|e| e.to_string())?;
        let ids: HashSet<String> = stmt
            .query_map([collection_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        cards.retain(|c| ids.contains(&c.id));
    }
    if let Some(tag) = f.meta_tag.as_deref().filter(|s| !s.trim().is_empty()) {
        let kind = f.meta_tag_kind.as_deref().filter(|s| !s.trim().is_empty());
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT media_id FROM media_tags
                 WHERE name = ?1 AND deleted_at IS NULL AND (?2 IS NULL OR kind = ?2)",
            )
            .map_err(|e| e.to_string())?;
        let ids: HashSet<String> = stmt
            .query_map(params![tag.trim(), kind], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        cards.retain(|c| ids.contains(&c.id));
    }
    if let Some(kind) = f.kind.as_deref().filter(|s| !s.is_empty() && *s != "all") {
        cards.retain(|c| c.kind == kind);
    }
    if let Some(status) = f.status.as_deref().filter(|s| !s.is_empty() && *s != "any") {
        cards.retain(|c| c.status == status);
    }
    if let Some(fav) = f.favorite {
        cards.retain(|c| c.favorite == fav);
    }
    if let Some(q) = f.q.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        cards.retain(|c| c.title.to_lowercase().contains(&q));
    }

    let sort = f.sort.as_deref().unwrap_or("recent");
    match sort {
        "title" => cards.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
        "added" => cards.sort_by(|a, b| b.added_at.cmp(&a.added_at)),
        "rating" => cards.sort_by(|a, b| {
            b.rating
                .unwrap_or(-1.0)
                .partial_cmp(&a.rating.unwrap_or(-1.0))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.title.cmp(&b.title))
        }),
        "year" => cards.sort_by(|a, b| {
            b.year
                .unwrap_or(0)
                .cmp(&a.year.unwrap_or(0))
                .then_with(|| a.title.cmp(&b.title))
        }),
        "progress" => cards.sort_by(|a, b| {
            b.percent
                .partial_cmp(&a.percent)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.title.cmp(&b.title))
        }),
        "finished" => cards.sort_by(|a, b| {
            b.finished_at
                .unwrap_or(0)
                .cmp(&a.finished_at.unwrap_or(0))
                .then_with(|| a.title.cmp(&b.title))
        }),
        _ => cards.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.title.cmp(&b.title))),
    }
    Ok(cards)
}

fn quick_log(unit: Option<&str>) -> (&'static str, i64, String) {
    match unit {
        Some("ep") => ("progress", 1, "+1 ep".into()),
        Some("pg") => ("progress", 10, "+10 pg".into()),
        Some("ch") => ("progress", 1, "+1 ch".into()),
        Some("h") => ("progress", 1, "+1 h".into()),
        Some("min") => ("finish", 0, "Watched".into()),
        _ => ("progress", 1, "+1".into()),
    }
}

pub fn home(conn: &Connection) -> Result<HomeView, String> {
    let snapshots = snapshot_cards(conn)?;

    let mut continue_items: Vec<ContinueItem> = Vec::new();
    for snap in &snapshots {
        if snap.card.status != "active" {
            continue;
        }
        let Some(session_id) = snap.card.session_id.clone() else {
            continue;
        };
        let (action, step, label) = quick_log(snap.card.unit.as_deref());
        let next_label = if action == "finish" {
            None
        } else {
            match snap.calc.next_label.clone() {
                Some(n) => Some(n),
                None => None,
            }
        };
        let progress_label = snap.card.progress_label.clone();
        continue_items.push(ContinueItem {
            card: snap.card.clone(),
            session_id,
            progress_label,
            quick_action: action.into(),
            quick_step: step,
            quick_label: label,
            next_label,
        });
    }
    // Show the most recently added titles first. Sorting by added_at keeps the
    // order stable when logging progress on the home screen.
    continue_items.sort_by(|a, b| {
        b.card
            .added_at
            .cmp(&a.card.added_at)
            .then_with(|| a.card.title.cmp(&b.card.title))
    });
    continue_items.truncate(12);

    // recently finished
    let mut recent: Vec<RecentFinish> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT m.id, m.title, m.type, m.year, m.cover, s.rating, s.ended_at,
                        (SELECT COUNT(*) FROM sessions s2 WHERE s2.entry_id = s.entry_id AND s2.deleted_at IS NULL)
                 FROM sessions s
                 JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
                 JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
                 WHERE s.deleted_at IS NULL AND s.ended_at IS NOT NULL
                 ORDER BY s.ended_at DESC, s.created_at DESC, s.id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<f64>>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, title, kind, year, cover, rating, finished_at, count) = row.map_err(|e| e.to_string())?;
            if seen.contains(&id) {
                continue;
            }
            seen.insert(id.clone());
            recent.push(RecentFinish {
                id,
                title,
                kind,
                year,
                cover,
                rating,
                finished_at,
                rewatch: count > 1,
            });
            if recent.len() >= 12 {
                break;
            }
        }
    }

    let library_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM entries e JOIN media m ON m.id = e.media_id
             WHERE e.deleted_at IS NULL AND m.deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(HomeView {
        continue_items,
        recently_finished: recent,
        library_count,
    })
}

pub fn detail(conn: &Connection, media_id: &str) -> Result<Detail, String> {
    let media = get_media(conn, media_id)?.ok_or_else(|| "Media not found.".to_string())?;
    let data = media.data();
    let seasons = child_seasons(conn, media_id)?;
    let seasons_map = load_seasons_by_parent(conn)?;

    let entry_row: Option<(String, String, i64, i64, i64)> = conn
        .query_row(
            "SELECT id, status, status_override, favorite, added_at FROM entries
             WHERE media_id = ?1 AND deleted_at IS NULL",
            [media_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let entry_id = entry_row.as_ref().map(|e| e.0.clone());
    let latest = match &entry_id {
        Some(eid) => latest_session(conn, eid)?,
        None => None,
    };
    let sessions = match &entry_id {
        Some(eid) => all_sessions(conn, eid)?,
        None => vec![],
    };
    let session_number = sessions.len() as i64;
    let calc = compute_progress(&seasons, media.total, media.unit.as_deref(), latest.as_ref());
    let collection_rollups = derive_collection_rollups(conn)?;
    let collection_rollup = if media.kind == "collection" {
        collection_rollups.get(media_id).cloned()
    } else {
        None
    };

    let mut progress = if entry_row.is_some() {
        let mut p = build_progress_info(&calc, &seasons, latest.as_ref());
        p.unit = media.unit.clone();
        Some(p)
    } else {
        None
    };
    if let Some(p) = progress.as_mut() {
        if let Some(rollup) = &collection_rollup {
            // collection progress is derived from child entries, never stored on the parent
            p.watched = rollup.done;
            p.total = Some(rollup.total);
            p.percent = if rollup.total > 0 {
                (rollup.done as f64 / rollup.total as f64) * 100.0
            } else {
                0.0
            };
            p.next_label = None;
            p.current_season = None;
            p.current_episode = None;
            p.seasons = vec![];
        } else if p.seasons.is_empty() {
            p.current_episode = if media.unit.as_deref() == Some("ep") {
                Some(calc.watched)
            } else {
                None
            };
        }
    }

    let entry = if let Some((id, raw_status, status_override, favorite, added_at)) = &entry_row {
        let mut display_status = raw_status.clone();
        if *status_override == 0 {
            if let Some(rollup) = &collection_rollup {
                display_status = rollup.status.clone();
            }
        }
        Some(EntryInfo {
            id: id.clone(),
            status: display_status,
            raw_status: raw_status.clone(),
            status_override: *status_override != 0,
            favorite: *favorite != 0,
            added_at: *added_at,
        })
    } else {
        None
    };

    // timeline events
    let mut events: Vec<EventInfo> = Vec::new();
    if let Some(eid) = &entry_id {
        if media.kind == "collection" {
            let mut stmt = conn
                .prepare(
                    // Recursively gather collection descendants and merge their child events.
                    "WITH RECURSIVE descendants(id) AS (
                       SELECT g.child_id FROM edges g
                       WHERE g.parent_id = ?1 AND g.kind = 'collection' AND g.deleted_at IS NULL
                       UNION
                       SELECT g.child_id FROM edges g
                         JOIN descendants d ON g.parent_id = d.id
                       WHERE g.kind = 'collection' AND g.deleted_at IS NULL
                     )
                     SELECT ev.id, ev.session_id, ev.type, ev.value, ev.season,
                            COALESCE(ev.unit, m.unit), ev.note, ev.at,
                            CASE WHEN e.id = ?2 THEN NULL ELSE m.title END
                     FROM events ev
                     JOIN sessions s ON s.id = ev.session_id AND s.deleted_at IS NULL
                     JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
                     JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
                     WHERE ev.deleted_at IS NULL
                       AND (e.id = ?2 OR e.media_id IN (SELECT id FROM descendants))
                     ORDER BY COALESCE(NULLIF(ev.created_at, 0), ev.at) ASC,
                              s.created_at ASC, s.id ASC,
                              CASE WHEN ev.type = 'started' THEN 0
                                   WHEN ev.type = 'finished' THEN 2
                                   ELSE 1 END ASC,
                              ev.at ASC, ev.updated_at ASC, ev.id ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![media.id, eid], |r| {
                    Ok(EventInfo {
                        id: r.get(0)?,
                        session_id: r.get(1)?,
                        kind: r.get(2)?,
                        value: r.get(3)?,
                        season: r.get(4)?,
                        unit: r.get(5)?,
                        note: r.get(6)?,
                        at: r.get(7)?,
                        media_title: r.get(8)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                events.push(row.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT ev.id, ev.session_id, ev.type, ev.value, ev.season, COALESCE(ev.unit, ?2), ev.note, ev.at
                     FROM events ev JOIN sessions s ON s.id = ev.session_id AND s.deleted_at IS NULL
                     WHERE s.entry_id = ?1 AND ev.deleted_at IS NULL
                     ORDER BY COALESCE(NULLIF(ev.created_at, 0), ev.at) ASC,
                              s.created_at ASC, s.id ASC,
                              CASE WHEN ev.type = 'started' THEN 0
                                   WHEN ev.type = 'finished' THEN 2
                                   ELSE 1 END ASC,
                              ev.at ASC, ev.updated_at ASC, ev.id ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![eid, media.unit], |r| {
                    Ok(EventInfo {
                        id: r.get(0)?,
                        session_id: r.get(1)?,
                        kind: r.get(2)?,
                        value: r.get(3)?,
                        season: r.get(4)?,
                        unit: r.get(5)?,
                        note: r.get(6)?,
                        at: r.get(7)?,
                        media_title: None,
                    })
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                events.push(row.map_err(|e| e.to_string())?);
            }
        }
    }

    // children: seasons first, then collection children
    let mut children: Vec<ChildItem> = Vec::new();
    for (idx, s) in seasons.iter().enumerate() {
        let watched = calc.season_watched.get(idx).copied().unwrap_or(0);
        let done = s.total.map(|t| t > 0 && watched >= t).unwrap_or(false);
        let current = calc.current_idx == Some(idx) && !done;
        children.push(ChildItem {
            id: s.media_id.clone(),
            title: s.title.clone(),
            kind: "season".into(),
            year: s.year,
            cover: s.cover.clone(),
            total: s.total,
            watched,
            done,
            current,
            position: if current { calc.position } else { watched },
            season: Some(s.season),
            in_library: false,
            source: s.source.clone(),
        });
    }
    {
        let mut stmt = conn
            .prepare(
                "SELECT g.child_id FROM edges g JOIN media m ON m.id = g.child_id AND m.deleted_at IS NULL
                 WHERE g.parent_id = ?1 AND g.kind = 'collection' AND g.deleted_at IS NULL
                 ORDER BY COALESCE(g.chrono_position, g.position, 0), m.title",
            )
            .map_err(|e| e.to_string())?;
        let child_ids: Vec<String> = stmt
            .query_map([media_id], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect();
        for cid in child_ids {
            let snap = cards_for_ids(conn, &[cid.clone()], &seasons_map)?;
            if let Some(snap) = snap.into_iter().next() {
                let done = snap.card.status == "completed";
                children.push(ChildItem {
                    id: snap.card.id.clone(),
                    title: snap.card.title.clone(),
                    kind: snap.card.kind.clone(),
                    year: snap.card.year,
                    cover: snap.card.cover.clone(),
                    total: snap.card.total,
                    watched: snap.card.watched,
                    done,
                    current: snap.card.status == "active" && !done,
                    position: snap.card.position,
                    season: None,
                    in_library: true,
                    source: snap.card.source.clone(),
                });
            } else if let Some(m) = get_media(conn, &cid)? {
                children.push(ChildItem {
                    id: m.id,
                    title: m.title,
                    kind: m.kind,
                    year: m.year,
                    cover: m.cover,
                    total: m.total,
                    watched: 0,
                    done: false,
                    current: false,
                    position: 0,
                    season: None,
                    in_library: false,
                    source: m.source,
                });
            }
        }
    }

    let reviews: Vec<ReviewInfo> = sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| s.rating.is_some() || s.review.as_deref().map(|r| !r.is_empty()).unwrap_or(false))
        .map(|(i, s)| ReviewInfo {
            session_id: s.id.clone(),
            number: (i + 1) as i64,
            rating: s.rating,
            review: s.review.clone(),
            spoiler: s.spoiler,
            reviewed_at: s.reviewed_at,
            finished_at: s.ended_at,
        })
        .collect();

    let mut tags = load_media_tags(conn, &media.id)?;
    for g in &data.genres {
        let g = g.trim();
        if g.is_empty() {
            continue;
        }
        if !tags
            .iter()
            .any(|t| t.kind == "genre" && t.name.eq_ignore_ascii_case(g))
        {
            tags.push(MediaTag {
                kind: "genre".into(),
                name: g.to_string(),
            });
        }
    }

    let personal_tags = match &entry_id {
        Some(eid) => entry_tags(conn, eid)?,
        None => Vec::new(),
    };

    Ok(Detail {
        media: MediaInfo {
            id: media.id,
            title: media.title,
            kind: media.kind,
            year: media.year,
            cover: media.cover,
            total: calc.total.or(media.total),
            unit: media.unit,
            overview: Some(data.overview).filter(|s| !s.is_empty()),
            genres: data.genres,
            source: media.source,
            source_id: media.source_id,
            external_rating: data.external_rating,
            extra: data.facts,
            tags,
            edited: media.edited,
        },
        entry,
        progress,
        session: latest.as_ref().map(|s| session_info(s, session_number.max(1))),
        sessions_count: session_number,
        events,
        children,
        reviews,
        personal_tags,
    })
}

fn cards_for_ids(
    conn: &Connection,
    ids: &[String],
    seasons_map: &HashMap<String, Vec<SeasonRow>>,
) -> Result<Vec<CardSnapshot>, String> {
    let all = snapshot_cards(conn)?;
    let wanted: HashSet<&String> = ids.iter().collect();
    let _ = seasons_map;
    Ok(all
        .into_iter()
        .filter(|s| wanted.contains(&s.card.id))
        .collect())
}

/// Page through diary entries (newest first). `limit <= 0` returns everything.
pub fn diary_page(
    conn: &Connection,
    include_progress: bool,
    limit: i64,
    offset: i64,
) -> Result<DiaryPage, String> {
    let filter = if include_progress {
        "ev.type IN ('finished','progress','note','started','paused','resumed','dropped')"
    } else {
        "ev.type IN ('finished')"
    };
    let from = "FROM events ev
         JOIN sessions s ON s.id = ev.session_id AND s.deleted_at IS NULL
         JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
         JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
         WHERE ev.deleted_at IS NULL";
    let count_sql = format!("SELECT COUNT(*) {from} AND {filter}");
    let total: i64 = conn
        .query_row(&count_sql, [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let limit = if limit <= 0 { -1 } else { limit.min(500) };
    let offset = offset.max(0);
    let sql = format!(
        "SELECT ev.id, m.id, ev.session_id, m.title, m.type, m.year, m.cover, s.rating, s.review, s.spoiler,
                ev.type, ev.at, ev.note, ev.value, ev.season, COALESCE(ev.unit, m.unit),
                (SELECT COUNT(*) FROM sessions s2 WHERE s2.entry_id = s.entry_id AND s2.deleted_at IS NULL AND (s2.created_at, s2.id) <= (s.created_at, s.id)),
                m.data
         {from} AND {filter}
         ORDER BY ev.at DESC, ev.updated_at DESC, ev.id DESC
         LIMIT ?1 OFFSET ?2"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit, offset], |r| {
            let data: Option<String> = r.get(17)?;
            let data: super::media::MediaData = data
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default();
            let _ = data;
            Ok(DiaryItem {
                id: r.get(0)?,
                media_id: r.get(1)?,
                session_id: r.get(2)?,
                title: r.get(3)?,
                kind: r.get(4)?,
                year: r.get(5)?,
                cover: r.get(6)?,
                rating: r.get(7)?,
                review: r.get(8)?,
                spoiler: r.get::<_, i64>(9)? != 0,
                event_type: r.get(10)?,
                at: r.get(11)?,
                note: r.get(12)?,
                value: r.get(13)?,
                season: r.get(14)?,
                unit: r.get(15)?,
                rewatch: r.get::<_, i64>(16)? > 1,
            })
        })
        .map_err(|e| e.to_string())?;
    let items = rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())?;
    Ok(DiaryPage { items, total })
}

pub fn diary(conn: &Connection, include_progress: bool) -> Result<Vec<DiaryItem>, String> {
    let filter = if include_progress {
        "ev.type IN ('finished','progress','note','started','paused','resumed','dropped')"
    } else {
        "ev.type IN ('finished')"
    };
    let sql = format!(
        "SELECT ev.id, m.id, ev.session_id, m.title, m.type, m.year, m.cover, s.rating, s.review, s.spoiler,
                ev.type, ev.at, ev.note, ev.value, ev.season, COALESCE(ev.unit, m.unit),
                (SELECT COUNT(*) FROM sessions s2 WHERE s2.entry_id = s.entry_id AND s2.deleted_at IS NULL AND (s2.created_at, s2.id) <= (s.created_at, s.id)),
                m.data
         FROM events ev
         JOIN sessions s ON s.id = ev.session_id AND s.deleted_at IS NULL
         JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
         JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
         WHERE ev.deleted_at IS NULL AND {filter}
         ORDER BY ev.at DESC, ev.updated_at DESC, ev.id DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let data: Option<String> = r.get(17)?;
            let data: super::media::MediaData = data
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default();
            let _ = data;
            Ok(DiaryItem {
                id: r.get(0)?,
                media_id: r.get(1)?,
                session_id: r.get(2)?,
                title: r.get(3)?,
                kind: r.get(4)?,
                year: r.get(5)?,
                cover: r.get(6)?,
                rating: r.get(7)?,
                review: r.get(8)?,
                spoiler: r.get::<_, i64>(9)? != 0,
                event_type: r.get(10)?,
                at: r.get(11)?,
                note: r.get(12)?,
                value: r.get(13)?,
                season: r.get(14)?,
                unit: r.get(15)?,
                rewatch: r.get::<_, i64>(16)? > 1,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}
