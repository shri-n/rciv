-- Events remember when they were actually logged, so the timeline follows action order
-- even when the business date (`at`) is backdated or date-only (e.g. noon).
ALTER TABLE events ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
UPDATE events SET created_at = at WHERE created_at = 0;
