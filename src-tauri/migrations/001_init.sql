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
