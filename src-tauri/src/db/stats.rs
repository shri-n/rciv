use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use rusqlite::Connection;

use super::media::{kind_label, MediaData};
use crate::models::{
    DayActivity, GenreCount, GenreRating, GoalView, LibraryStats, MonthStat, PeriodComparison,
    RatingBucket, StatsView, TagGroup, TitleStat, TypeCount,
};

#[derive(Debug, Clone)]
struct FinishedSession {
    kind: String,
    unit: Option<String>,
    total: Option<i64>,
    position: i64,
    rating: Option<f64>,
    ended_at: i64,
    genres: Vec<String>,
    media_id: String,
    title: String,
    year: Option<i64>,
    favorite: bool,
    rewatch: bool,
}

/// Imported tag kinds shown on the stats page, in display order.
const TAG_KIND_LABELS: &[(&str, &str)] = &[
    ("director", "Directors"),
    ("author", "Authors"),
    ("studio", "Studios"),
    ("developer", "Developers"),
    ("publisher", "Publishers"),
    ("creator", "Creators"),
    ("writer", "Writers"),
    ("artist", "Artists"),
    ("keyword", "Keywords"),
    ("tag", "Tags"),
    ("language", "Languages"),
    ("country", "Countries"),
    ("franchise", "Franchises"),
    ("series", "Series"),
    ("platform", "Platforms"),
];

fn local_ms(year: i32, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> i64 {
    Local
        .with_ymd_and_hms(year, month, day, hour, min, sec)
        .single()
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

fn month_abbrev(m: u32) -> &'static str {
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    M.get((m.saturating_sub(1)) as usize).copied().unwrap_or("?")
}

fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

fn load_finished(conn: &Connection) -> Result<Vec<FinishedSession>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT m.type, m.unit, m.total, s.position, s.rating, s.ended_at, m.data,
                    m.id, m.year, COALESCE(e.favorite, 0),
                    (SELECT COUNT(*) FROM sessions s2
                     WHERE s2.entry_id = s.entry_id AND s2.deleted_at IS NULL AND (s2.created_at, s2.id) <= (s.created_at, s.id)),
                    m.title
             FROM sessions s
             JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             WHERE s.deleted_at IS NULL AND s.ended_at IS NOT NULL
             ORDER BY s.ended_at ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let data: Option<String> = r.get(6)?;
            let data: MediaData = data
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default();
            Ok(FinishedSession {
                kind: r.get(0)?,
                unit: r.get(1)?,
                total: r.get(2)?,
                position: r.get(3)?,
                rating: r.get(4)?,
                ended_at: r.get(5)?,
                genres: data.genres,
                media_id: r.get(7)?,
                title: r.get(11)?,
                year: r.get(8)?,
                favorite: r.get::<_, i64>(9)? != 0,
                rewatch: r.get::<_, i64>(10)? > 1,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e| e.to_string())
}

fn sorted_counts(map: HashMap<String, i64>, limit: usize) -> Vec<GenreCount> {
    let mut out: Vec<GenreCount> = map
        .into_iter()
        .map(|(name, count)| GenreCount { name, count })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    out.truncate(limit);
    out
}

fn tag_groups(conn: &Connection, start: i64, end: i64) -> Result<Vec<TagGroup>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT mt.kind, mt.name, COUNT(DISTINCT mt.media_id)
             FROM sessions s
             JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             JOIN media_tags mt ON mt.media_id = m.id AND mt.deleted_at IS NULL
             WHERE s.deleted_at IS NULL AND s.ended_at IS NOT NULL
               AND s.ended_at >= ?1 AND s.ended_at < ?2
             GROUP BY mt.kind, mt.name",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![start, end], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut by_kind: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for row in rows {
        let (kind, name, count) = row.map_err(|e| e.to_string())?;
        by_kind.entry(kind).or_default().insert(name, count);
    }
    let mut out = Vec::new();
    for (kind, label) in TAG_KIND_LABELS {
        if let Some(map) = by_kind.remove(*kind) {
            let items = sorted_counts(map, 5);
            if !items.is_empty() {
                out.push(TagGroup {
                    kind: (*kind).to_string(),
                    label: (*label).to_string(),
                    items,
                });
            }
        }
    }
    Ok(out)
}

fn personal_tags(conn: &Connection, start: i64, end: i64) -> Result<Vec<GenreCount>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.name, COUNT(DISTINCT m.id)
             FROM sessions s
             JOIN entries e ON e.id = s.entry_id AND e.deleted_at IS NULL
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             JOIN entry_tags et ON et.entry_id = e.id AND et.deleted_at IS NULL
             JOIN tags t ON t.id = et.tag_id AND t.deleted_at IS NULL
             WHERE s.deleted_at IS NULL AND s.ended_at IS NOT NULL
               AND s.ended_at >= ?1 AND s.ended_at < ?2
             GROUP BY t.name",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![start, end], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut map = HashMap::new();
    for row in rows {
        let (name, count) = row.map_err(|e| e.to_string())?;
        map.insert(name, count);
    }
    Ok(sorted_counts(map, 8))
}

fn streaks(all: &[FinishedSession]) -> (i64, i64) {
    let dates: BTreeSet<NaiveDate> = all
        .iter()
        .filter_map(|s| Local.timestamp_millis_opt(s.ended_at).single())
        .map(|d| d.date_naive())
        .collect();
    let mut longest = 0i64;
    let mut run = 0i64;
    let mut prev: Option<NaiveDate> = None;
    for &d in &dates {
        run = match prev {
            Some(p) if d == p + Duration::days(1) => run + 1,
            _ => 1,
        };
        longest = longest.max(run);
        prev = Some(d);
    }
    let today = Local::now().date_naive();
    let mut cursor = if dates.contains(&today) {
        Some(today)
    } else if dates.contains(&(today - Duration::days(1))) {
        Some(today - Duration::days(1))
    } else {
        None
    };
    let mut current = 0i64;
    while let Some(d) = cursor {
        if !dates.contains(&d) {
            break;
        }
        current += 1;
        cursor = Some(d - Duration::days(1));
    }
    (current, longest)
}

fn library_stats(conn: &Connection) -> Result<LibraryStats, String> {
    let mut stmt = conn
        .prepare(
            "SELECT e.status, COUNT(*)
             FROM entries e
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             WHERE e.deleted_at IS NULL
             GROUP BY e.status",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .map_err(|e| e.to_string())?;
    let mut out = LibraryStats::default();
    for row in rows {
        let (status, count) = row.map_err(|e| e.to_string())?;
        out.total += count;
        match status.as_str() {
            "completed" => out.completed = count,
            "active" => out.active = count,
            "planned" => out.planned = count,
            "paused" => out.paused = count,
            "dropped" => out.dropped = count,
            _ => {}
        }
    }
    out.favorites = conn
        .query_row(
            "SELECT COUNT(*)
             FROM entries e
             JOIN media m ON m.id = e.media_id AND m.deleted_at IS NULL
             WHERE e.deleted_at IS NULL AND e.favorite = 1",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn session_hours(s: &FinishedSession) -> f64 {
    match s.unit.as_deref() {
        Some("min") => s.total.unwrap_or(90).max(0) as f64 / 60.0,
        Some("ep") => s.total.unwrap_or(s.position).max(0) as f64 * 22.0 / 60.0,
        Some("pg") => s.total.unwrap_or(s.position).max(0) as f64 / 40.0,
        Some("h") => s.total.unwrap_or(s.position).max(0) as f64,
        Some("ch") => s.total.unwrap_or(s.position).max(0) as f64 * 4.0 / 60.0,
        _ => 0.0,
    }
}

fn format_date_range(start: i64, end_exclusive: i64) -> String {
    let a = Local.timestamp_millis_opt(start).single();
    let b = Local
        .timestamp_millis_opt(end_exclusive.saturating_sub(1)).single();
    match (a, b) {
        (Some(a), Some(b)) => {
            if a.date_naive() == b.date_naive() {
                a.format("%b %d, %Y").to_string()
            } else {
                format!("{} – {}", a.format("%b %d"), b.format("%b %d, %Y"))
            }
        }
        _ => "Previous period".into(),
    }
}

/// The immediately preceding range of the same shape, used for period-over-period deltas.
fn previous_range(period: &str, start: i64, end: i64) -> Option<(i64, i64, String)> {
    const DAY_MS: i64 = 86_400_000;
    match period {
        "week" => {
            let s = start - 7 * DAY_MS;
            Some((s, start, format_date_range(s, start)))
        }
        "month" => {
            let dt = Local.timestamp_millis_opt(start).single()?;
            let (y, m) = add_months(dt.year(), dt.month(), -1);
            let s = local_ms(y, m, 1, 0, 0, 0);
            Some((s, start, format!("{} {}", month_abbrev(m), y)))
        }
        "year" => {
            let dt = Local.timestamp_millis_opt(start).single()?;
            let y = dt.year() - 1;
            let s = local_ms(y, 1, 1, 0, 0, 0);
            Some((s, start, y.to_string()))
        }
        "custom" => {
            let span = (end - start).max(1);
            let s = start.saturating_sub(span);
            Some((s, start, format_date_range(s, start)))
        }
        _ => None,
    }
}

struct PeriodMetrics {
    finished: i64,
    avg_rating: Option<f64>,
    time_hours: f64,
    pages: i64,
    episodes: i64,
}

fn period_metrics(all: &[FinishedSession], start: i64, end: i64) -> PeriodMetrics {
    let items: Vec<&FinishedSession> = all
        .iter()
        .filter(|s| s.ended_at >= start && s.ended_at < end)
        .collect();
    let ratings: Vec<f64> = items.iter().filter_map(|s| s.rating).collect();
    let avg_rating = if ratings.is_empty() {
        None
    } else {
        Some(((ratings.iter().sum::<f64>() / ratings.len() as f64) * 100.0).round() / 100.0)
    };
    let time_hours = (items.iter().map(|s| session_hours(s)).sum::<f64>() * 10.0).round() / 10.0;
    let pages: i64 = items
        .iter()
        .filter(|s| s.unit.as_deref() == Some("pg"))
        .map(|s| s.total.unwrap_or(s.position).max(0))
        .sum();
    let episodes: i64 = items
        .iter()
        .filter(|s| s.unit.as_deref() == Some("ep"))
        .map(|s| s.total.unwrap_or(s.position).max(0))
        .sum();
    PeriodMetrics {
        finished: items.len() as i64,
        avg_rating,
        time_hours,
        pages,
        episodes,
    }
}

/// Daily finish counts for the selected range. Long ranges (and all-time) are
/// capped to the most recent 53 weeks so the heatmap stays readable.
fn activity_days(all: &[FinishedSession], start: i64, end: i64, period: &str) -> Vec<DayActivity> {
    let today = Local::now().date_naive();
    let end_day = if period == "all" {
        today
    } else {
        Local
            .timestamp_millis_opt(end.saturating_sub(1))
            .single()
            .map(|d| d.date_naive())
            .unwrap_or(today)
            .min(today)
    };
    let mut start_day = if start == i64::MIN {
        end_day - Duration::days(370)
    } else {
        Local
            .timestamp_millis_opt(start)
            .single()
            .map(|d| d.date_naive())
            .unwrap_or(end_day - Duration::days(370))
    };
    if end_day < start_day {
        start_day = end_day;
    }
    if (end_day - start_day).num_days() > 370 {
        start_day = end_day - Duration::days(370);
    }
    let mut counts: HashMap<NaiveDate, i64> = HashMap::new();
    for s in all {
        if let Some(dt) = Local.timestamp_millis_opt(s.ended_at).single() {
            let d = dt.date_naive();
            if d >= start_day && d <= end_day {
                *counts.entry(d).or_insert(0) += 1;
            }
        }
    }
    let mut out = Vec::new();
    let mut day = start_day;
    while day <= end_day {
        out.push(DayActivity {
            date: day.format("%Y-%m-%d").to_string(),
            count: *counts.get(&day).unwrap_or(&0),
        });
        day += Duration::days(1);
    }
    out
}

fn plural_kind(kind: &str) -> &'static str {
    match kind {
        "movie" => "movies",
        "tv" => "shows",
        "anime" => "anime",
        "manga" => "manga",
        "book" => "books",
        "game" => "games",
        "comic" => "comics",
        "all" => "items",
        _ => "items",
    }
}

pub(crate) struct ResolvedRange {
    pub start: i64,
    pub end: i64,
    pub label: String,
    pub bucket: &'static str,
}

pub(crate) fn resolve_range(period: &str, from: Option<i64>, to: Option<i64>) -> ResolvedRange {
    let now_dt = Local::now();
    let now_ms = now_dt.timestamp_millis();
    match period {
        "week" => {
            let start_day = now_dt.date_naive()
                - Duration::days(now_dt.weekday().num_days_from_monday() as i64);
            let s = local_ms(start_day.year(), start_day.month(), start_day.day(), 0, 0, 0);
            let e = s + Duration::days(7).num_milliseconds();
            ResolvedRange { start: s, end: e, label: "This week".into(), bucket: "day" }
        }
        "month" => {
            let s = local_ms(now_dt.year(), now_dt.month(), 1, 0, 0, 0);
            let (ny, nm) = add_months(now_dt.year(), now_dt.month(), 1);
            let e = local_ms(ny, nm, 1, 0, 0, 0);
            ResolvedRange {
                start: s,
                end: e,
                label: now_dt.format("%B %Y").to_string(),
                bucket: "week",
            }
        }
        "year" => {
            let y = now_dt.year();
            ResolvedRange {
                start: local_ms(y, 1, 1, 0, 0, 0),
                end: local_ms(y + 1, 1, 1, 0, 0, 0),
                label: y.to_string(),
                bucket: "month",
            }
        }
        "custom" => {
            let s = from.unwrap_or(0);
            let e = to.unwrap_or(now_ms + 1);
            let label = match (
                Local.timestamp_millis_opt(s).single(),
                Local.timestamp_millis_opt(e).single(),
            ) {
                (Some(a), Some(b)) => format!("{} – {}", a.format("%b %d, %Y"), b.format("%b %d, %Y")),
                _ => "Custom range".into(),
            };
            let days = ((e - s) as f64 / 86_400_000.0).ceil();
            let bucket = if days <= 14.0 { "day" } else { "month" };
            ResolvedRange { start: s, end: e + 1, label, bucket }
        }
        _ => ResolvedRange {
            start: i64::MIN,
            end: i64::MAX,
            label: "All time".into(),
            bucket: "month",
        },
    }
}

pub fn stats(
    conn: &Connection,
    period: &str,
    from: Option<i64>,
    to: Option<i64>,
) -> Result<StatsView, String> {
    let now_dt = Local::now();
    let range = resolve_range(period, from, to);
    let start = range.start;
    let end = range.end;
    let range_label = range.label;
    let bucket_kind = range.bucket;

    let all = load_finished(conn)?;
    let in_range: Vec<&FinishedSession> = all
        .iter()
        .filter(|s| s.ended_at >= start && s.ended_at < end)
        .collect();

    let finished = in_range.len() as i64;
    let ratings: Vec<f64> = in_range.iter().filter_map(|s| s.rating).collect();
    let avg_rating = if ratings.is_empty() {
        None
    } else {
        Some(((ratings.iter().sum::<f64>() / ratings.len() as f64) * 100.0).round() / 100.0)
    };
    let time_hours = (in_range.iter().map(|s| session_hours(s)).sum::<f64>() * 10.0).round() / 10.0;
    let pages: i64 = in_range
        .iter()
        .filter(|s| s.unit.as_deref() == Some("pg"))
        .map(|s| s.total.unwrap_or(s.position).max(0))
        .sum();
    let episodes: i64 = in_range
        .iter()
        .filter(|s| s.unit.as_deref() == Some("ep"))
        .map(|s| s.total.unwrap_or(s.position).max(0))
        .sum();

    // by type
    let mut type_counts: HashMap<String, i64> = HashMap::new();
    for s in &in_range {
        *type_counts.entry(s.kind.clone()).or_insert(0) += 1;
    }
    let mut by_type: Vec<TypeCount> = type_counts
        .into_iter()
        .map(|(kind, count)| TypeCount {
            label: kind_label(&kind).to_string(),
            kind,
            count,
        })
        .collect();
    by_type.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));

    // rating distribution
    let mut dist = [0i64; 5];
    for r in &ratings {
        // round half-star ratings to the nearest whole star for the histogram
        let idx = (r.round() as i64).clamp(1, 5) as usize - 1;
        dist[idx] += 1;
    }
    let rating_distribution: Vec<RatingBucket> = (0..5)
        .map(|i| RatingBucket {
            stars: i as i64 + 1,
            count: dist[i],
        })
        .collect();

    // top genres
    let mut genre_counts: HashMap<String, i64> = HashMap::new();
    for s in &in_range {
        for g in &s.genres {
            *genre_counts.entry(g.clone()).or_insert(0) += 1;
        }
    }
    let mut top_genres: Vec<GenreCount> = genre_counts
        .into_iter()
        .map(|(name, count)| GenreCount { name, count })
        .collect();
    top_genres.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    top_genres.truncate(6);

    // imported metadata tags (directors, authors, themes, languages, …)
    let tag_groups = tag_groups(conn, start, end)?;
    let personal_tags = personal_tags(conn, start, end)?;

    // average rating per genre
    let mut genre_sums: HashMap<String, (f64, i64)> = HashMap::new();
    for s in &in_range {
        if let Some(r) = s.rating {
            for g in &s.genres {
                let entry = genre_sums.entry(g.clone()).or_insert((0.0, 0));
                entry.0 += r;
                entry.1 += 1;
            }
        }
    }
    let mut genre_ratings: Vec<GenreRating> = genre_sums
        .into_iter()
        .map(|(name, (sum, count))| GenreRating {
            name,
            count,
            avg_rating: ((sum / count as f64) * 100.0).round() / 100.0,
        })
        .collect();
    genre_ratings.sort_by(|a, b| {
        b.avg_rating
            .partial_cmp(&a.avg_rating)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.name.cmp(&b.name))
    });
    genre_ratings.truncate(6);

    // release decades
    let mut decade_counts: HashMap<i64, i64> = HashMap::new();
    for s in &in_range {
        if let Some(y) = s.year {
            *decade_counts.entry((y / 10) * 10).or_insert(0) += 1;
        }
    }
    let mut decades: Vec<(i64, i64)> = decade_counts.into_iter().collect();
    decades.sort_by_key(|(decade, _)| *decade);
    let decades: Vec<GenreCount> = decades
        .into_iter()
        .map(|(decade, count)| GenreCount {
            name: format!("{decade}s"),
            count,
        })
        .collect();

    let rewatches = in_range.iter().filter(|s| s.rewatch).count() as i64;
    let favorites = in_range
        .iter()
        .filter(|s| s.favorite)
        .map(|s| s.media_id.as_str())
        .collect::<HashSet<_>>()
        .len() as i64;
    let (current_streak, longest_streak) = streaks(&all);
    let library = library_stats(conn)?;

    // activity heatmap
    let activity = activity_days(&all, start, end, period);

    // top rated in range: keep each title's highest rating
    let mut top_map: HashMap<String, TitleStat> = HashMap::new();
    let mut finish_counts: HashMap<String, (String, String, i64)> = HashMap::new();
    for s in &in_range {
        let entry = finish_counts
            .entry(s.media_id.clone())
            .or_insert_with(|| (s.title.clone(), s.kind.clone(), 0));
        entry.2 += 1;
        if let Some(r) = s.rating {
            let item = top_map
                .entry(s.media_id.clone())
                .or_insert_with(|| TitleStat {
                    media_id: s.media_id.clone(),
                    title: s.title.clone(),
                    kind: s.kind.clone(),
                    count: 0,
                    rating: None,
                });
            item.count += 1;
            if item.rating.map_or(true, |old| r > old) {
                item.rating = Some(r);
            }
        }
    }
    let mut top_rated: Vec<TitleStat> = top_map.into_values().collect();
    top_rated.sort_by(|a, b| {
        b.rating
            .partial_cmp(&a.rating)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.title.cmp(&b.title))
    });
    top_rated.truncate(5);

    // most rewatched in range: titles finished more than once
    let mut most_rewatched: Vec<TitleStat> = finish_counts
        .into_iter()
        .filter(|(_, (_, _, count))| *count > 1)
        .map(|(media_id, (title, kind, count))| TitleStat {
            media_id,
            title,
            kind,
            count,
            rating: None,
        })
        .collect();
    most_rewatched.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.title.cmp(&b.title)));
    most_rewatched.truncate(5);

    // previous period comparison
    let previous = previous_range(period, start, end).map(|(ps, pe, label)| {
        let m = period_metrics(&all, ps, pe);
        PeriodComparison {
            range_label: label,
            finished: m.finished,
            avg_rating: m.avg_rating,
            time_hours: m.time_hours,
            pages: m.pages,
            episodes: m.episodes,
        }
    });

    // bar buckets
    let (by_month, bucket) = build_buckets(conn, period, &all, start, end, bucket_kind, now_dt.year(), now_dt.month())?;

    // goals
    let goals = goals_for_year(conn, now_dt.year() as i64, &all)?;

    Ok(StatsView {
        period: period.to_string(),
        finished,
        avg_rating,
        time_hours,
        pages,
        episodes,
        by_type,
        by_month,
        bucket: bucket.to_string(),
        rating_distribution,
        top_genres,
        tag_groups,
        personal_tags,
        genre_ratings,
        decades,
        activity,
        top_rated,
        most_rewatched,
        previous,
        rewatches,
        favorites,
        current_streak,
        longest_streak,
        library,
        goals,
        range_label,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_buckets(
    _conn: &Connection,
    period: &str,
    all: &[FinishedSession],
    start: i64,
    end: i64,
    bucket_kind: &str,
    now_year: i32,
    now_month: u32,
) -> Result<(Vec<MonthStat>, &'static str), String> {
    let now_dt = Local::now();
    let mut out: Vec<MonthStat> = Vec::new();
    match bucket_kind {
        "day" => {
            if period == "week" {
                const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                let start_day = now_dt.date_naive()
                    - Duration::days(now_dt.weekday().num_days_from_monday() as i64);
                for (i, label) in DAYS.iter().enumerate() {
                    let d = start_day + Duration::days(i as i64);
                    let s = local_ms(d.year(), d.month(), d.day(), 0, 0, 0);
                    let e = s + Duration::days(1).num_milliseconds();
                    let count = all.iter().filter(|x| x.ended_at >= s && x.ended_at < e).count() as i64;
                    out.push(MonthStat { key: d.format("%Y-%m-%d").to_string(), label: label.to_string(), count });
                }
            } else {
                // custom range, daily buckets
                let start_dt = match Local.timestamp_millis_opt(start).single() {
                    Some(d) => d,
                    None => return Ok((out, "day")),
                };
                let mut d = start_dt.date_naive();
                let end_date = Local
                    .timestamp_millis_opt(end.saturating_sub(1)).single()
                    .map(|x| x.date_naive())
                    .unwrap_or(d + Duration::days(14));
                let mut guard = 0;
                while d <= end_date && guard < 60 {
                    let s = local_ms(d.year(), d.month(), d.day(), 0, 0, 0);
                    let e = s + Duration::days(1).num_milliseconds();
                    let count = all.iter().filter(|x| x.ended_at >= s && x.ended_at < e).count() as i64;
                    out.push(MonthStat {
                        key: d.format("%Y-%m-%d").to_string(),
                        label: d.format("%m/%d").to_string(),
                        count,
                    });
                    d += Duration::days(1);
                    guard += 1;
                }
            }
            return Ok((out, "day"));
        }
        "week" => {
            // weeks of the current month (W1..W5)
            let first = Local.with_ymd_and_hms(now_year, now_month, 1, 0, 0, 0).single().unwrap_or(now_dt);
            let days_in_month = {
                let (ny, nm) = add_months(now_year, now_month, 1);
                (Local.with_ymd_and_hms(ny, nm, 1, 0, 0, 0).single().unwrap_or(now_dt)
                    - Local.with_ymd_and_hms(now_year, now_month, 1, 0, 0, 0).single().unwrap_or(now_dt))
                .num_days()
            };
            let weeks = ((days_in_month as f64) / 7.0).ceil() as i64;
            for w in 0..weeks.max(1) {
                let s = local_ms(now_year, now_month, 1, 0, 0, 0) + w * 7 * 86_400_000;
                let e = s + 7 * 86_400_000;
                let _ = first;
                let count = all.iter().filter(|x| x.ended_at >= s && x.ended_at < e).count() as i64;
                out.push(MonthStat { key: format!("W{}", w + 1), label: format!("W{}", w + 1), count });
            }
            return Ok((out, "week"));
        }
        _ => {
            // month buckets
            if period == "year" {
                for m in 1..=12u32 {
                    let s = local_ms(now_year, m, 1, 0, 0, 0);
                    let (ny, nm) = add_months(now_year, m, 1);
                    let e = local_ms(ny, nm, 1, 0, 0, 0);
                    let count = all.iter().filter(|x| x.ended_at >= s && x.ended_at < e).count() as i64;
                    out.push(MonthStat {
                        key: format!("{now_year}-{m:02}"),
                        label: month_abbrev(m).to_string(),
                        count,
                    });
                }
            } else if period == "all" || period == "custom" {
                let (end_y, end_m) = if period == "all" {
                    (now_year, now_month)
                } else {
                    let d = Local.timestamp_millis_opt(end.saturating_sub(1).max(start)).single().map(|d| d.date_naive());
                    match d {
                        Some(d) => (d.year(), d.month()),
                        None => (now_year, now_month),
                    }
                };
                let start_index: i32;
                if period == "custom" {
                    if let Some(d) = Local.timestamp_millis_opt(start).single() {
                        let months = (end_y - d.year()) * 12 + (end_m as i32 - d.month() as i32);
                        if months > 0 && months <= 23 {
                            start_index = -months;
                        } else {
                            start_index = -11;
                        }
                    } else {
                        start_index = -11;
                    }
                } else {
                    start_index = -11;
                }
                for delta in start_index..=0 {
                    let (y, m) = add_months(end_y, end_m, delta);
                    let s = local_ms(y, m, 1, 0, 0, 0);
                    let (ny, nm) = add_months(y, m, 1);
                    let e = local_ms(ny, nm, 1, 0, 0, 0);
                    let count = all.iter().filter(|x| x.ended_at >= s && x.ended_at < e).count() as i64;
                    out.push(MonthStat {
                        key: format!("{y}-{m:02}"),
                        label: month_abbrev(m).to_string(),
                        count,
                    });
                }
            }
            Ok((out, "month"))
        }
    }
}

fn goals_for_year(
    conn: &Connection,
    year: i64,
    all: &[FinishedSession],
) -> Result<Vec<GoalView>, String> {
    let start = local_ms(year as i32, 1, 1, 0, 0, 0);
    let end = local_ms(year as i32 + 1, 1, 1, 0, 0, 0);
    let mut stmt = conn
        .prepare("SELECT id, COALESCE(type,'all'), year, target FROM goals WHERE deleted_at IS NULL AND year = ?1 ORDER BY id ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([year], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, kind, year, target) = row.map_err(|e| e.to_string())?;
        let current = all
            .iter()
            .filter(|s| {
                s.ended_at >= start
                    && s.ended_at < end
                    && (kind == "all" || s.kind == kind)
            })
            .count() as i64;
        let percent = if target > 0 {
            ((current as f64 / target as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let label = if kind == "all" {
            format!("Goal: {} items", target)
        } else {
            format!("Goal: {} {}", target, plural_kind(&kind))
        };
        out.push(GoalView {
            id,
            kind,
            year,
            target,
            current,
            percent,
            label,
        });
    }
    Ok(out)
}

pub fn list_goals(conn: &Connection, year: i64) -> Result<Vec<GoalView>, String> {
    let all = load_finished(conn)?;
    goals_for_year(conn, year, &all)
}

pub fn set_goal(conn: &Connection, kind: &str, year: i64, target: i64) -> Result<(), String> {
    let kinds = ["movie", "tv", "anime", "manga", "book", "game", "comic", "all"];
    if !kinds.contains(&kind) {
        return Err(format!("Unknown goal type: {kind}"));
    }
    if target <= 0 {
        return Err("The goal target must be at least 1.".into());
    }
    let now = super::now_ms();
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM goals WHERE type = ?1 AND year = ?2 AND deleted_at IS NULL",
            rusqlite::params![kind, year],
            |r| r.get(0),
        )
        .ok();
    match existing {
        Some(id) => {
            conn.execute(
                "UPDATE goals SET target = ?1, updated_at = ?2 WHERE id = ?3",
                rusqlite::params![target, now, id],
            )
            .map_err(|e| e.to_string())?;
        }
        None => {
            conn.execute(
                "INSERT INTO goals (id, type, year, target, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![super::new_id(), kind, year, target, now],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn delete_goal(conn: &Connection, goal_id: &str) -> Result<(), String> {
    let now = super::now_ms();
    conn.execute(
        "UPDATE goals SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        rusqlite::params![now, goal_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}


