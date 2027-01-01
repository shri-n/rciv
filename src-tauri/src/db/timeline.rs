use std::collections::HashMap;

use rusqlite::Connection;

use super::stats::resolve_range;
use crate::models::{TimelinePoint, TimelineRow, TimelineSession, TimelineView};

struct SessionRow {
    id: String,
    number: i64,
    status: String,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    rating: Option<f64>,
    media_id: String,
    title: String,
    kind: String,
    cover: Option<String>,
    year: Option<i64>,
    total: Option<i64>,
    unit: Option<String>,
}

struct RawEvent {
    kind: String,
    at: i64,
    value: Option<i64>,
    season: Option<i64>,
    unit: Option<String>,
    note: Option<String>,
}

fn flat_percent(value: i64, total: Option<i64>) -> Option<f64> {
    let total = total.filter(|t| *t > 0)?;
    let pct = (value.min(total) as f64 / total as f64) * 100.0;
    Some((pct.clamp(0.0, 100.0) * 100.0).round() / 100.0)
}

fn event_percent(ev: &RawEvent, total: Option<i64>, seasons: &[(i64, Option<i64>)]) -> Option<f64> {
    if ev.kind == "finished" {
        return Some(100.0);
    }
    let value = ev.value?;
    if value < 0 {
        return None;
    }
    if seasons.is_empty() {
        return flat_percent(value, total);
    }
    let season_sum: i64 = seasons.iter().filter_map(|(_, t)| *t).sum();
    let denom = match total {
        Some(t) if t > 0 => t,
        _ => season_sum,
    };
    if denom <= 0 {
        return None;
    }
    let Some(season_num) = ev.season else {
        return flat_percent(value, Some(denom));
    };
    let prior: i64 = seasons
        .iter()
        .filter(|(s, _)| *s < season_num)
        .filter_map(|(_, t)| *t)
        .sum();
    let season_total = seasons
        .iter()
        .find(|(s, _)| *s == season_num)
        .and_then(|(_, t)| *t);
    let in_season = match season_total {
        Some(st) if st > 0 => value.min(st),
        _ => value,
    };
    let pct = ((prior + in_season) as f64 / denom as f64) * 100.0;
    Some((pct.clamp(0.0, 100.0) * 100.0).round() / 100.0)
}

fn load_seasons(conn: &Connection, media_id: &str) -> Result<Vec<(i64, Option<i64>)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(g.position, 0), m.total
             FROM edges g
             JOIN media m ON m.id = g.child_id AND m.deleted_at IS NULL
             WHERE g.parent_id = ?1 AND g.kind = 'structure' AND g.deleted_at IS NULL
               AND m.type = 'season'
             ORDER BY COALESCE(g.position, 0)",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([media_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)))
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

fn load_session_events(
    conn: &Connection,
    session_id: &str,
    unit: Option<&str>,
) -> Result<Vec<RawEvent>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT ev.type, ev.at, ev.value, ev.season, COALESCE(ev.unit, ?2), ev.note
             FROM events ev
             WHERE ev.session_id = ?1 AND ev.deleted_at IS NULL
             ORDER BY COALESCE(NULLIF(ev.created_at, 0), ev.at) ASC,
                      CASE WHEN ev.type = 'started' THEN 0
                           WHEN ev.type = 'finished' THEN 2
                           ELSE 1 END ASC,
                      ev.at ASC, ev.updated_at ASC, ev.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![session_id, unit], |r| {
            Ok(RawEvent {
                kind: r.get(0)?,
                at: r.get(1)?,
                value: r.get(2)?,
                season: r.get(3)?,
                unit: r.get(4)?,
                note: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

pub fn timeline(
    conn: &Connection,
    period: &str,
    from: Option<i64>,
    to: Option<i64>,
) -> Result<TimelineView, String> {
    let range = resolve_range(period, from, to);
    let is_all = !matches!(period, "week" | "month" | "year" | "custom");
    let now = super::now_ms();

    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.status, s.started_at, s.ended_at, s.rating,
                    m.id, m.title, m.type, m.cover, m.year, m.total, m.unit,
                    (SELECT COUNT(*) FROM sessions s2
                     WHERE s2.entry_id = s.entry_id AND s2.deleted_at IS NULL AND (s2.created_at, s2.id) <= (s.created_at, s.id))
             FROM sessions s
             JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             WHERE s.deleted_at IS NULL
               AND (
                 (s.started_at IS NOT NULL AND s.started_at < ?2
                  AND COALESCE(s.ended_at, ?2) >= ?1)
                 OR EXISTS (
                   SELECT 1 FROM events ev
                   WHERE ev.session_id = s.id AND ev.deleted_at IS NULL
                     AND ev.at >= ?1 AND ev.at < ?2
                 )
               )
             ORDER BY lower(m.title) ASC, s.created_at ASC, s.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let session_rows = stmt
        .query_map(rusqlite::params![range.start, range.end], |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                status: r.get(1)?,
                started_at: r.get(2)?,
                ended_at: r.get(3)?,
                rating: r.get(4)?,
                media_id: r.get(5)?,
                title: r.get(6)?,
                kind: r.get(7)?,
                cover: r.get(8)?,
                year: r.get(9)?,
                total: r.get(10)?,
                unit: r.get(11)?,
                number: r.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let session_rows: Vec<SessionRow> = session_rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;

    let mut rows: Vec<TimelineRow> = Vec::new();
    let mut index_by_media: HashMap<String, usize> = HashMap::new();
    let mut seasons_cache: HashMap<String, Vec<(i64, Option<i64>)>> = HashMap::new();

    for s in session_rows {
        let raw_events = load_session_events(conn, &s.id, s.unit.as_deref())?;
        let mut before: Option<RawEvent> = None;
        let mut in_range: Vec<RawEvent> = Vec::new();
        for ev in raw_events {
            if ev.at < range.start {
                before = Some(ev);
            } else if ev.at < range.end {
                in_range.push(ev);
            }
        }
        let mut events = Vec::new();
        if !in_range.is_empty() {
            if let Some(prev) = before {
                events.push(prev);
            }
            events.extend(in_range);
        }

        let seasons = if seasons_cache.contains_key(&s.media_id) {
            seasons_cache.get(&s.media_id).cloned().unwrap_or_default()
        } else {
            let loaded = load_seasons(conn, &s.media_id)?;
            seasons_cache.insert(s.media_id.clone(), loaded.clone());
            loaded
        };

        let points: Vec<TimelinePoint> = events
            .into_iter()
            .map(|ev| {
                let percent = event_percent(&ev, s.total, &seasons);
                TimelinePoint {
                    at: ev.at,
                    kind: ev.kind,
                    value: ev.value,
                    season: ev.season,
                    unit: ev.unit,
                    note: ev.note,
                    percent,
                }
            })
            .collect();

        let session = TimelineSession {
            id: s.id,
            number: s.number.max(1),
            rewatch: s.number > 1,
            status: s.status,
            started_at: s.started_at,
            ended_at: s.ended_at,
            rating: s.rating,
            points,
        };

        match index_by_media.get(&s.media_id) {
            Some(&idx) => rows[idx].sessions.push(session),
            None => {
                index_by_media.insert(s.media_id.clone(), rows.len());
                rows.push(TimelineRow {
                    media_id: s.media_id,
                    title: s.title,
                    kind: s.kind,
                    cover: s.cover,
                    year: s.year,
                    total: s.total,
                    unit: s.unit,
                    sessions: vec![session],
                });
            }
        }
    }

    let (range_start, range_end) = if is_all {
        let mut min = i64::MAX;
        let mut max = i64::MIN;
        for row in &rows {
            for s in &row.sessions {
                for v in [s.started_at, s.ended_at].into_iter().flatten() {
                    min = min.min(v);
                    max = max.max(v);
                }
                for p in &s.points {
                    min = min.min(p.at);
                    max = max.max(p.at);
                }
                if s.status == "active" && s.ended_at.is_none() {
                    max = max.max(now);
                }
            }
        }
        if min > max {
            (now - 30 * 86_400_000, now)
        } else if min == max {
            (min - 12 * 3_600_000, max + 12 * 3_600_000)
        } else {
            (min, max)
        }
    } else {
        (range.start, range.end)
    };

    Ok(TimelineView {
        period: period.to_string(),
        range_start,
        range_end,
        range_label: range.label,
        rows,
    })
}
