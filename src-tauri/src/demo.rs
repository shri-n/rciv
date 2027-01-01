//! Development-only sample library, enabled with `RCIV_DEMO=1`.
//! Useful to preview the UI against the mockups without API keys.

use rusqlite::{params, Connection};

use crate::db::media::{data_json, sync_media_tags};
use crate::db::{entry_id, list_item_id, new_id, now_ms};

const DAY: i64 = 86_400_000;

#[allow(clippy::too_many_arguments)]
fn insert_media(
    conn: &Connection,
    id: &str,
    kind: &str,
    source: &str,
    source_id: Option<&str>,
    title: &str,
    year: i64,
    total: Option<i64>,
    unit: Option<&str>,
    overview: &str,
    genres: &[&str],
    ext_rating: Option<f64>,
    facts: &[(&str, &str)],
) -> Result<(), String> {
    let genres: Vec<String> = genres.iter().map(|s| s.to_string()).collect();
    let genre_tags: Vec<(String, String)> = genres
        .iter()
        .map(|g| ("genre".to_string(), g.clone()))
        .collect();
    let facts: Vec<(String, String)> = facts
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let data = data_json(
        &Some(overview.to_string()),
        &genres,
        ext_rating,
        &facts,
    );
    let now = now_ms();
    conn.execute(
        "INSERT INTO media (id, type, source, source_id, title, year, cover, total, unit, data, fetched_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9, ?10, ?10)",
        params![id, kind, source, source_id, title, year, total, unit, data, now],
    )
    .map_err(|e| e.to_string())?;
    sync_media_tags(conn, id, &genre_tags)?;
    Ok(())
}

fn insert_entry(conn: &Connection, media_id: &str, status: &str, favorite: bool, added_at: i64) -> Result<String, String> {
    let id = entry_id(media_id);
    conn.execute(
        "INSERT INTO entries (id, media_id, status, status_override, favorite, added_at, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, ?5, ?5)",
        params![id, media_id, status, if favorite { 1 } else { 0 }, added_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(id)
}

fn insert_session(
    conn: &Connection,
    entry_id: &str,
    status: &str,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    position: i64,
    position_season: Option<i64>,
    rating: Option<f64>,
    review: Option<&str>,
    reviewed_at: Option<i64>,
) -> Result<String, String> {
    let id = new_id();
    let created_at = ended_at.or(started_at).unwrap_or_else(now_ms);
    conn.execute(
        "INSERT INTO sessions (id, entry_id, status, started_at, ended_at, position, position_season, rating, review, spoiler, reviewed_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?11, ?11)",
        params![
            id,
            entry_id,
            status,
            started_at,
            ended_at,
            position,
            position_season,
            rating,
            review,
            reviewed_at,
            created_at
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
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
        "INSERT INTO events (id, session_id, type, value, season, unit, note, at, updated_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?8)",
        params![new_id(), session_id, kind, value, season, unit, note, at],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn seed_demo(conn: &Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM entries WHERE deleted_at IS NULL", [], |r| r.get(0))
        .unwrap_or(0);
    if count > 0 {
        return Ok(());
    }
    let now = now_ms();

    // 1. Frieren — active anime, 14/28
    let id = "anilist:anime:154587";
    insert_media(conn, id, "anime", "anilist", Some("154587"), "Frieren: Beyond Journey's End", 2023, Some(28), Some("ep"),
        "After the party of heroes defeated the Demon King, the elf mage Frieren sets out to understand the fleeting lives of the humans she once travelled with.",
        &["Adventure", "Drama", "Fantasy"], Some(8.9), &[("Format", "TV"), ("Status", "Finished")])?;
    let entry = insert_entry(conn, id, "active", false, now - 21 * DAY)?;
    let sess = insert_session(conn, &entry, "active", Some(now - 20 * DAY), None, 14, Some(1), None, None, None)?;
    insert_event(conn, &sess, "started", Some(0), Some(1), Some("ep"), None, now - 20 * DAY)?;
    insert_event(conn, &sess, "progress", Some(4), Some(1), Some("ep"), None, now - 12 * DAY)?;
    insert_event(conn, &sess, "progress", Some(12), Some(1), Some("ep"), None, now - 3 * DAY)?;
    insert_event(conn, &sess, "progress", Some(14), Some(1), Some("ep"), None, now - 2 * 3_600_000)?;

    // 2. Piranesi — active book, p 143/272
    let id = "googlebooks:book:demo-piranesi";
    insert_media(conn, id, "book", "googlebooks", Some("demo-piranesi"), "Piranesi", 2020, Some(272), Some("pg"),
        "A man lives in a vast, infinite house of statues and tides, filling his journals with careful observations of the Beauty of the House.",
        &["Fiction", "Fantasy", "Mystery"], Some(4.2), &[("Author", "Susanna Clarke"), ("Published", "2020")])?;
    let entry = insert_entry(conn, id, "active", true, now - 12 * DAY)?;
    let sess = insert_session(conn, &entry, "active", Some(now - 12 * DAY), None, 143, None, None, None, None)?;
    insert_event(conn, &sess, "started", Some(0), None, Some("pg"), None, now - 12 * DAY)?;
    insert_event(conn, &sess, "progress", Some(64), None, Some("pg"), None, now - 7 * DAY)?;
    insert_event(conn, &sess, "note", None, None, Some("pg"), Some("The Beauty of the House is immeasurable; its Kindness infinite."), now - 5 * DAY)?;
    insert_event(conn, &sess, "progress", Some(143), None, Some("pg"), None, now - 3 * 3_600_000)?;

    // 3. Game of Thrones — active TV with seasons, S3 E7/10
    let id = "tmdb:tv:1399";
    insert_media(conn, id, "tv", "tmdb", Some("1399"), "Game of Thrones", 2011, Some(73), Some("ep"),
        "Nine noble families fight for control over the lands of Westeros, while an ancient enemy returns after being dormant for a millennia.",
        &["Drama", "Fantasy", "Action & Adventure"], Some(8.4), &[("Seasons", "8"), ("Episodes", "73"), ("Status", "Ended")])?;
    let season_counts = [10i64, 10, 10, 10, 10, 10, 7, 6];
    for (i, count) in season_counts.iter().enumerate() {
        let n = i as i64 + 1;
        let sid = format!("{id}:s{n}");
        insert_media(conn, &sid, "season", "tmdb", Some(&format!("1399:s{n}")), &format!("Season {n}"), 2011 + i as i64, Some(*count), Some("ep"), "", &[], None, &[])?;
        conn.execute(
            "INSERT INTO edges (id, parent_id, child_id, kind, position, chrono_position, updated_at) VALUES (?1, ?2, ?3, 'structure', ?4, ?4, ?5)",
            params![format!("struct:{id}:{sid}"), id, sid, n, now],
        ).map_err(|e| e.to_string())?;
    }
    let entry = insert_entry(conn, id, "active", true, now - 45 * DAY)?;
    let sess = insert_session(conn, &entry, "active", Some(now - 44 * DAY), None, 7, Some(3), None, None, None)?;
    insert_event(conn, &sess, "started", Some(0), Some(1), Some("ep"), None, now - 44 * DAY)?;
    insert_event(conn, &sess, "progress", Some(4), Some(1), Some("ep"), None, now - 40 * DAY)?;
    insert_event(conn, &sess, "note", None, Some(1), Some("ep"), Some("They really did it."), now - 38 * DAY)?;
    insert_event(conn, &sess, "progress", Some(10), Some(1), Some("ep"), None, now - 37 * DAY)?;
    insert_event(conn, &sess, "progress", Some(10), Some(2), Some("ep"), None, now - 25 * DAY)?;
    insert_event(conn, &sess, "paused", Some(0), Some(3), Some("ep"), None, now - 20 * DAY)?;
    insert_event(conn, &sess, "resumed", Some(0), Some(3), Some("ep"), None, now - 12 * DAY)?;
    insert_event(conn, &sess, "progress", Some(7), Some(3), Some("ep"), None, now - 1 * DAY)?;

    // 4. Dune: Part Two — finished movie
    let id = "tmdb:movie:693134";
    insert_media(conn, id, "movie", "tmdb", Some("693134"), "Dune: Part Two", 2024, Some(166), Some("min"),
        "Paul Atreides unites with Chani and the Fremen while seeking revenge against the conspirators who destroyed his family.",
        &["Science Fiction", "Adventure"], Some(8.1), &[("Runtime", "166 min"), ("Status", "Released")])?;
    let entry = insert_entry(conn, id, "completed", true, now - 8 * DAY)?;
    let sess = insert_session(conn, &entry, "completed", Some(now - 7 * DAY), Some(now - 5 * DAY), 166, None,
        Some(4.5),
        Some("Sand, worms and perfectly calibrated scale. Villeneuve trusts the image to carry the politics, and it works."),
        Some(now - 5 * DAY))?;
    insert_event(conn, &sess, "started", Some(0), None, Some("min"), None, now - 7 * DAY)?;
    insert_event(conn, &sess, "finished", Some(166), None, Some("min"), None, now - 5 * DAY)?;

    // 5. Berserk — active manga
    let id = "anilist:manga:30002";
    insert_media(conn, id, "manga", "anilist", Some("30002"), "Berserk", 1989, Some(364), Some("ch"),
        "Guts, a wandering swordsman, carves his own path through a dark medieval world of demons, ambition and fate.",
        &["Action", "Adventure", "Drama", "Horror", "Fantasy"], Some(9.4), &[("Format", "Manga"), ("Status", "Hiatus")])?;
    let entry = insert_entry(conn, id, "active", false, now - 60 * DAY)?;
    let sess = insert_session(conn, &entry, "active", Some(now - 60 * DAY), None, 97, None, None, None, None)?;
    insert_event(conn, &sess, "started", Some(0), None, Some("ch"), None, now - 60 * DAY)?;
    insert_event(conn, &sess, "progress", Some(97), None, Some("ch"), None, now - 4 * DAY)?;

    // 6. Elden Ring — paused game
    let id = "rawg:game:326292";
    insert_media(conn, id, "game", "rawg", Some("326292"), "Elden Ring", 2022, Some(60), Some("h"),
        "Rise, Tarnished, and be guided by grace to brandish the power of the Elden Ring and become an Elden Lord in the Lands Between.",
        &["Action", "RPG", "Adventure"], Some(4.4), &[("Developer", "FromSoftware"), ("Metacritic", "96")])?;
    let entry = insert_entry(conn, id, "paused", false, now - 70 * DAY)?;
    let sess = insert_session(conn, &entry, "paused", Some(now - 70 * DAY), None, 23, None, None, None, None)?;
    insert_event(conn, &sess, "started", Some(0), None, Some("h"), None, now - 70 * DAY)?;
    insert_event(conn, &sess, "progress", Some(23), None, Some("h"), None, now - 44 * DAY)?;
    insert_event(conn, &sess, "paused", Some(23), None, Some("h"), None, now - 40 * DAY)?;

    // 7. Arrival — planned movie
    let id = "tmdb:movie:329865";
    insert_media(conn, id, "movie", "tmdb", Some("329865"), "Arrival", 2016, Some(116), Some("min"),
        "A linguist is recruited by the military to assist in translating alien communications after twelve mysterious spacecraft appear around the world.",
        &["Science Fiction", "Drama", "Mystery"], Some(7.6), &[("Runtime", "116 min")])?;
    insert_entry(conn, id, "planned", false, now - 2 * DAY)?;

    // 8. The Hobbit — finished book
    let id = "googlebooks:book:demo-hobbit";
    insert_media(conn, id, "book", "googlebooks", Some("demo-hobbit"), "The Hobbit", 1937, Some(310), Some("pg"),
        "Bilbo Baggins is swept into a quest to reclaim the lost Dwarf Kingdom of Erebor from the dragon Smaug.",
        &["Fantasy", "Fiction"], Some(4.1), &[("Author", "J. R. R. Tolkien")])?;
    let entry = insert_entry(conn, id, "completed", false, now - 24 * DAY)?;
    let sess = insert_session(conn, &entry, "completed", Some(now - 24 * DAY), Some(now - 18 * DAY), 310, None, Some(4.0), Some("Comfort food, and the dragon still rules."), Some(now - 18 * DAY))?;
    insert_event(conn, &sess, "started", Some(0), None, Some("pg"), None, now - 24 * DAY)?;
    insert_event(conn, &sess, "finished", Some(310), None, Some("pg"), None, now - 18 * DAY)?;

    // 9. Chainsaw Man — finished anime (rewatch)
    let id = "anilist:anime:127230";
    insert_media(conn, id, "anime", "anilist", Some("127230"), "Chainsaw Man", 2022, Some(12), Some("ep"),
        "Denji is a teenage boy living with a Chainsaw Devil named Pochita. After his death, Pochita merges with him and Denji becomes Chainsaw Man.",
        &["Action", "Supernatural"], Some(8.5), &[("Format", "TV")])?;
    let entry = insert_entry(conn, id, "completed", false, now - 120 * DAY)?;
    let sess1 = insert_session(conn, &entry, "completed", Some(now - 120 * DAY), Some(now - 110 * DAY), 12, Some(1), Some(3.5), None, Some(now - 110 * DAY))?;
    insert_event(conn, &sess1, "started", Some(0), Some(1), Some("ep"), None, now - 120 * DAY)?;
    insert_event(conn, &sess1, "finished", Some(12), Some(1), Some("ep"), None, now - 110 * DAY)?;
    let sess2 = insert_session(conn, &entry, "completed", Some(now - 12 * DAY), Some(now - 9 * DAY), 12, Some(1), Some(4.0), Some("Even better the second time; the direction is doing so much with silence."), Some(now - 9 * DAY))?;
    insert_event(conn, &sess2, "started", Some(0), Some(1), Some("ep"), None, now - 12 * DAY)?;
    insert_event(conn, &sess2, "finished", Some(12), Some(1), Some("ep"), None, now - 9 * DAY)?;

    // 10. Hades — finished game
    let id = "rawg:game:274755";
    insert_media(conn, id, "game", "rawg", Some("274755"), "Hades", 2020, Some(30), Some("h"),
        "Defy the god of the dead as you hack and slash out of the Underworld in this rogue-like dungeon crawler.",
        &["Action", "Indie", "RPG"], Some(4.4), &[("Developer", "Supergiant Games")])?;
    let entry = insert_entry(conn, id, "completed", true, now - 45 * DAY)?;
    let sess = insert_session(conn, &entry, "completed", Some(now - 45 * DAY), Some(now - 40 * DAY), 30, None, Some(4.5), Some("One more run. One more run. One more run."), Some(now - 40 * DAY))?;
    insert_event(conn, &sess, "started", Some(0), None, Some("h"), None, now - 45 * DAY)?;
    insert_event(conn, &sess, "finished", Some(30), None, Some("h"), None, now - 40 * DAY)?;

    // lists
    let list_id = new_id();
    conn.execute(
        "INSERT INTO lists (id, name, description, ranked, pinned, updated_at) VALUES (?1, 'All-time favourites', 'The ones that stuck.', 1, 1, ?2)",
        params![list_id, now],
    ).map_err(|e| e.to_string())?;
    for (i, media) in ["tmdb:movie:693134", "googlebooks:book:demo-piranesi", "anilist:anime:127230"].iter().enumerate() {
        conn.execute(
            "INSERT INTO list_items (id, list_id, media_id, position, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![list_item_id(&list_id, media), list_id, media, i as i64 + 1, now],
        ).map_err(|e| e.to_string())?;
    }
    let list2 = new_id();
    conn.execute(
        "INSERT INTO lists (id, name, description, ranked, pinned, updated_at) VALUES (?1, 'Watch with friends', NULL, 0, 0, ?2)",
        params![list2, now],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO list_items (id, list_id, media_id, position, updated_at) VALUES (?1, ?2, 'tmdb:movie:329865', 1, ?3)",
        params![list_item_id(&list2, "tmdb:movie:329865"), list2, now],
    ).map_err(|e| e.to_string())?;

    // goals for the current year
    let year = chrono::Local::now().year();
    use chrono::Datelike;
    for (kind, target) in [("book", 30i64), ("movie", 20i64), ("all", 100i64)] {
        conn.execute(
            "INSERT INTO goals (id, type, year, target, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_id(), kind, year, target, now],
        ).map_err(|e| e.to_string())?;
    }
    Ok(())
}
