-- Sessions keep random IDs and are ordered by created_at, not by SQLite rowid
-- (rowid order is meaningless after merging rows from another device).
ALTER TABLE sessions ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
UPDATE sessions SET created_at = COALESCE(started_at, ended_at, updated_at);
