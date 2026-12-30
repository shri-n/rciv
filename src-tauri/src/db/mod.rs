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
];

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

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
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

#[allow(dead_code)]
pub fn set_meta(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}
