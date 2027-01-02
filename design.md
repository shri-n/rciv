# rciv: Design Summary

Personal, single-user, Letterboxd-style tracker for movies, TV, anime, manga, books and games. Local-first, native on Windows, macOS, Linux and Android, no hosted backend.

## Architecture: everything in Rust, UI only in the frontend
- **Rust (Tauri 2 core):** SQLite, migrations, API adapters, sync, roll-ups, status derivation, stats, key storage.
- **Frontend (Svelte 5 + Vite + Tailwind + DaisyUI):** rendering, routing, animations. It calls `invoke` and nothing else. It never sees SQL, API keys or sync.
- **No Tauri plugins** for sql, http or store; Rust handles all three.
- **Types:** generate TS types and typed `invoke` wrappers from Rust structs with `tauri-specta` (or `ts-rs`).
- **Events:** Rust emits `sync-merged` so the UI refreshes when new data arrives.

### Crates
```
rusqlite (features: bundled)   rusqlite_migration   serde / serde_json
reqwest (json, rustls-tls)     tokio                uuid (v4)
keyring (API keys in OS keychain)   notify (watch sync folder)   tauri-specta
```
- **No ORM:** `rusqlite` with plain SQL. Real transactions (needed for the sync merge), smallest binary, and the roll-ups and CTEs are SQL anyway. `bundled` compiles SQLite in, which avoids Android linking issues.
- One `Connection` in a `Mutex`, held in Tauri state.
- Alternatives if you change your mind: SeaORM (heavy, async), Diesel (steep), sqlx (async, no ORM).

### Layout
```
src-tauri/
  migrations/001_init.sql
  src/
    lib.rs            register commands, open DB, run migrations
    db/               conn + migrations + queries per area
    api/              tmdb.rs anilist.rs hardcover.rs rawg.rs  (trait Source)
    sync/             export.rs merge.rs (one transaction), watch.rs
    commands/         library search detail stats lists diary settings
    models.rs         serde structs shared with the UI
src/                  routes/  components/  (UI only)
```

### Command contract
One command per screen, returning exactly what it renders.
```rust
#[tauri::command]
fn library(db: State<Db>, f: LibraryFilter) -> Result<Vec<Card>, String>
#[tauri::command]
async fn search(db: State<Db>, q: String, kind: String) -> Result<Vec<SearchHit>, String>
#[tauri::command]
fn log_progress(db: State<Db>, session: String, value: i64) -> Result<(), String>
```
```ts
const cards = await invoke<Card[]>('library', { f });
```

## Data sources (one adapter per source, normalized schema)
| Type | Source |
|---|---|
| Movies, TV | TMDB |
| Anime, manga | AniList (GraphQL, no key) or Jikan |
| Books | Hardcover (primary) or Google Books, Open Library as fallback |
| Games | RAWG (IGDB if data quality annoys you) |
| Comics | ComicVine (optional) |

Adapters implement `trait Source { search(q), get(id) }` and return normalized structs. Cache all results in `media`. Manual entry as fallback. Keys are entered once in Settings and stored in the OS keychain (`keyring`), never compiled in or committed. TMDB/RAWG are non-commercial and need attribution.

## Sync (direct HTTP over the LAN, all in Rust)
```
Phone app ──POST /sync (Bearer token, JSON)──► Desktop app (axum, desktop only)
```
- Direct device-to-device sync, no Syncthing and no JSONL change files.
- **IDs:** independently createable rows use deterministic UUIDv5 IDs: `entries` (media id), `tags`
  (lowercased name), collection `edges` (parent, child, kind), `list_items` (list, media),
  `entry_tags` (entry, tag), `media_tags` (media, kind, name). Sessions, events, lists, custom media
  and API structure edges (`struct:parent:child`) keep random/other IDs. Re-adding a deleted row
  updates it and clears `deleted_at`. Renaming a tag means delete the old row, create the new one and
  move its links.
- **Sessions** have `created_at` (backfilled from `started_at`/`updated_at`); ordering never relies on
  SQLite `rowid`.
- **Data:** every table except local-only `meta` syncs, including all `media` rows and soft-deleted
  rows. `updated_at` is a strictly increasing ms clock per device.
- **Merge:** one rule for every table: insert if the ID is new, otherwise overwrite only if the
  incoming `updated_at` is newer (last-write-wins by each device's clock, so keep clocks automatic).
  Each merge runs in one transaction with deferred foreign keys. Merging the same rows twice changes
  nothing.
- **Protocol:** phone records its time, collects local rows with `updated_at >= last local sync`,
  POSTs them with `since_peer` (last PC time, 0 first time) and `schema_version`. PC rejects a
  different schema version; otherwise it records its time, collects rows changed since `since_peer`,
  merges the phone's rows and replies with its rows and its new time. Phone merges the reply and
  stores both new times in `meta` atomically; on any failure it saves neither.
- **Server:** `axum` desktop-only task while the app is open, default port `47800`, body limit 64 MB
  for the first sync, bearer token in the OS keychain (`sync_token`). Settings shows this PC's LAN IP,
  port and token.
- **Client:** `reqwest` in Rust on the phone; never holds the DB lock across `.await`. Settings stores
  the PC host/port and token, has a Sync button and shows the last sync time.
- **UI refresh:** Rust emits `sync-merged` (`SyncMerged`) after a merge; the frontend listens through
  generated bindings and reloads open screens.
- **Limits:** plain HTTP — trusted local networks only. Devices sync when both apps are reachable;
  no always-on relay. JSON backup export stays separate (sync is not a backup).
- **Later:** LAN discovery/pairing QR, TLS, LAN transport behind a trait if needed.

## Data model
- UUID primary keys. `updated_at` (ms) and soft `deleted_at` on every table.
- **media:** cached metadata, or custom items (franchises, manual entries). API ids are deterministic (`tmdb:movie:603`).
- **edges:** parent/child. `kind = structure` (show › season › episode, from API) or `collection` (MCU › film, user-made; multi-parent and nestable). Has `position` and `chrono_position`. Block cycles with a recursive CTE.
- **entries:** what you track (status, favorite). Statuses: planned, active, paused, dropped, completed. Parent status is derived unless overridden.
- **sessions:** one run-through (rewatches are new sessions). Holds the progress **pointer** (`position`, `position_season`), dates, rating and review.
- **events:** `started | progress | note | paused | resumed | dropped | finished`, with value, season, note, optional child `media_id`, and `at`. Timeline, diary and stats are queries over these.
- **lists / list_items** (manual, ranked, or smart via a saved filter JSON), **tags / entry_tags**, **goals**, **meta** (local only).
- Progress and status on parents are rolled up by query. Nothing is stored on the parent.

## Progress tracking (no checkbox spam)
Store one pointer per session; everything before it counts as done.
- **+1** (long-press for +5/+10), type a number, slider
- **Watched through here** on any episode, plus **Finish season/volume**
- Each update writes one event ("Ep 4 → 7"). Backdating is optional.

## Screens
- **Nav:** bottom tabs on Android, left sidebar on desktop. Search bar on every screen.
- **Home:** active cards with a progress bar and quick-log, recently finished, up next.
- **Search:** type chips, results badged if already in the library, Add button.
- **Library:** filters (type, status, rating, year, tags, list), sort, grid/list/tree, hide-children toggle.
- **Detail:** breadcrumb, poster, status, rating, segmented season bar. Tabs: **About** (API data as sections that animate in), **My journey** (vertical timeline of events and notes, "include children" toggle, dates), **Review** (per session, with history), **Children** (grid/list, watched dimmed, Next up).
- **Diary:** Letterboxd-style, grouped by month (day, cover, title, year, rating, rewatch, review). It is a query over finishes, with a toggle for progress entries.
- **Stats:** week, month, year, all time and custom range. Counts by type, average rating, rating distribution, time/pages/episodes, genres, heatmap, monthly bars, goal rings.
- **Lists:** manual, ranked, smart.
- **Extras:** Letterboxd/MAL/AniList/Goodreads import, JSON export, tags, favorites, spoiler toggle, duplicate merge, year recap, command palette (Ctrl+K), sync status and "Sync now". Later: release calendar and alerts.

App icon source: `src-tauri/icons/rciv-mark.svg`

## Setup
```bash
npm create tauri-app@latest rciv      # TypeScript, Svelte
npm i -D tailwindcss @tailwindcss/vite daisyui
npm i svelte-spa-router
npm run tauri android init                  # when ready for the phone
cd src-tauri && cargo add rusqlite --features bundled \
  && cargo add rusqlite_migration serde serde_json uuid --features uuid/v4 \
  && cargo add reqwest --features json,rustls-tls \
  && cargo add tokio keyring notify tauri-specta
```
Migrations (`rusqlite_migration`):
```rust
use rusqlite_migration::{Migrations, M};
static MIGRATIONS: &[M] = &[M::up(include_str!("../migrations/001_init.sql"))];
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Migrations::from_slice(MIGRATIONS).to_latest(&mut conn).unwrap();
    Ok(conn)
}
// manage(Mutex::new(conn)) in Tauri setup, using app_data_dir()
```

## Schema (`001_init.sql`)
```sql
CREATE TABLE media (
  id TEXT PRIMARY KEY, type TEXT NOT NULL, source TEXT NOT NULL, source_id TEXT,
  title TEXT NOT NULL, year INTEGER, cover TEXT, total INTEGER, unit TEXT,
  data TEXT, fetched_at INTEGER, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE UNIQUE INDEX media_src ON media(source, source_id) WHERE source_id IS NOT NULL;
CREATE TABLE edges (
  id TEXT PRIMARY KEY, parent_id TEXT NOT NULL REFERENCES media(id),
  child_id TEXT NOT NULL REFERENCES media(id),
  kind TEXT NOT NULL CHECK (kind IN ('structure','collection')),
  position INTEGER, chrono_position INTEGER,
  updated_at INTEGER NOT NULL, deleted_at INTEGER, UNIQUE (parent_id, child_id, kind));
CREATE TABLE entries (
  id TEXT PRIMARY KEY, media_id TEXT NOT NULL UNIQUE REFERENCES media(id),
  status TEXT NOT NULL DEFAULT 'planned'
    CHECK (status IN ('planned','active','paused','dropped','completed')),
  status_override INTEGER DEFAULT 0, favorite INTEGER DEFAULT 0, added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE TABLE sessions (
  id TEXT PRIMARY KEY, entry_id TEXT NOT NULL REFERENCES entries(id),
  status TEXT NOT NULL DEFAULT 'active', started_at INTEGER, ended_at INTEGER,
  position INTEGER DEFAULT 0, position_season INTEGER, rating REAL,
  review TEXT, spoiler INTEGER DEFAULT 0, reviewed_at INTEGER,
  updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE TABLE events (
  id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(id),
  media_id TEXT REFERENCES media(id),
  type TEXT NOT NULL CHECK (type IN
    ('started','progress','note','paused','resumed','dropped','finished')),
  value INTEGER, season INTEGER, unit TEXT, note TEXT, at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE INDEX ev_session ON events(session_id, at);
CREATE INDEX ev_at ON events(at);
CREATE TABLE lists (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT, ranked INTEGER DEFAULT 0,
  smart_filter TEXT, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE TABLE list_items (
  id TEXT PRIMARY KEY, list_id TEXT NOT NULL REFERENCES lists(id),
  media_id TEXT NOT NULL REFERENCES media(id), position INTEGER,
  updated_at INTEGER NOT NULL, deleted_at INTEGER, UNIQUE (list_id, media_id));
CREATE TABLE tags (id TEXT PRIMARY KEY, name TEXT UNIQUE NOT NULL,
  updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE TABLE entry_tags (id TEXT PRIMARY KEY, entry_id TEXT NOT NULL, tag_id TEXT NOT NULL,
  updated_at INTEGER NOT NULL, deleted_at INTEGER, UNIQUE (entry_id, tag_id));
CREATE TABLE goals (id TEXT PRIMARY KEY, type TEXT, year INTEGER, target INTEGER,
  updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);  -- local only, never synced
```
Collection roll-up:
```sql
SELECT COUNT(*) total, SUM(e.status='completed') done
FROM edges g JOIN entries e ON e.media_id=g.child_id AND e.deleted_at IS NULL
WHERE g.parent_id=? AND g.kind='collection' AND g.deleted_at IS NULL;
```

## Build order
1. Rust: DB open, migration, models, `meta` (device id)
2. Rust: export/merge, tested with two local DBs (`cargo test`)
3. Rust: `Source` trait + TMDB adapter; commands for search, add, library
4. UI shell: nav, Library, Search
5. Detail view, timeline, progress commands
6. Home, Stats, Diary, Lists
7. Imports (Letterboxd, MAL, Goodreads)
8. HTTP sync (deterministic IDs, server, client, settings UI)