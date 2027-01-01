pub mod export;
pub mod library;
pub mod links;
pub mod lists;
pub mod media;
pub mod progress;
pub mod stats;
pub mod tags;
pub mod timeline;

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static MIGRATIONS: &[M] = &[
    M::up(include_str!("../../migrations/001_init.sql")),
    M::up(include_str!("../../migrations/002_media_edits.sql")),
    M::up(include_str!("../../migrations/003_list_pinned.sql")),
    M::up(include_str!("../../migrations/004_media_tags.sql")),
    M::up(include_str!("../../migrations/005_sessions_created_at.sql")),
    M::up(include_str!("../../migrations/006_events_created_at.sql")),
    M::up(include_str!("../../migrations/007_event_finish_creation_order.sql")),
];

/// Schema version sent with sync requests. Both devices must run the same migrations.
pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

/// App-wide database handle, managed as Tauri state. One connection behind a Mutex.
pub struct Db {
    pub conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Connection> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut conn = Connection::open(path)?;
        configure(&mut conn, true)?;
        Ok(conn)
    }

    #[allow(dead_code)]
    pub fn open_in_memory() -> rusqlite::Result<Connection> {
        let mut conn = Connection::open_in_memory()?;
        configure(&mut conn, false)?;
        Ok(conn)
    }
}

fn configure(conn: &mut Connection, file_backed: bool) -> rusqlite::Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    if file_backed {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
    }
    Migrations::from_slice(MIGRATIONS)
        .to_latest(conn)
        .expect("database migrations failed");
    ensure_meta(conn)?;
    media::backfill_genre_tags(conn)?;
    Ok(())
}

/// Strictly increasing wall-clock milliseconds, so two writes in the same
/// millisecond still get distinct `updated_at` values for last-write-wins sync.
pub fn now_ms() -> i64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LAST: AtomicI64 = AtomicI64::new(0);
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut prev = LAST.load(Ordering::Relaxed);
    loop {
        let next = wall.max(prev.saturating_add(1));
        match LAST.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(actual) => prev = actual,
        }
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn ensure_meta(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO meta(key, value) VALUES ('device_id', ?1)",
        [new_id()],
    )?;
    Ok(())
}

pub fn get_meta(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .ok()
}

pub fn set_meta(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

/// Fixed namespace for deterministic sync IDs shared by every rciv install.
const ID_NAMESPACE: uuid::Uuid = uuid::uuid!("3f9c8e2a-6b1d-4c7e-9a5f-2d8b4c6e1f70");

/// Deterministic UUIDv5 from unambiguous length-prefixed parts.
fn stable_id(parts: &[&str]) -> String {
    let mut input = String::new();
    for part in parts {
        input.push_str(&part.len().to_string());
        input.push(':');
        input.push_str(part);
        input.push(';');
    }
    uuid::Uuid::new_v5(&ID_NAMESPACE, input.as_bytes()).to_string()
}

/// Deterministic IDs for tables that two devices can create independently.
/// Sessions, events, lists, custom media and API structure edges keep random/other IDs.
pub fn entry_id(media_id: &str) -> String {
    stable_id(&["entry", media_id])
}

pub fn tag_id(name: &str) -> String {
    stable_id(&["tag", &name.to_lowercase()])
}

pub fn collection_edge_id(parent_id: &str, child_id: &str) -> String {
    stable_id(&["edge", "collection", parent_id, child_id])
}

pub fn list_item_id(list_id: &str, media_id: &str) -> String {
    stable_id(&["list_item", list_id, media_id])
}

pub fn entry_tag_id(entry_id: &str, tag_id: &str) -> String {
    stable_id(&["entry_tag", entry_id, tag_id])
}

pub fn media_tag_id(media_id: &str, kind: &str, name: &str) -> String {
    stable_id(&["media_tag", media_id, kind, name])
}
