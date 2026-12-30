-- Pinned lists stay at the top of the Lists view regardless of updates.
ALTER TABLE lists ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
