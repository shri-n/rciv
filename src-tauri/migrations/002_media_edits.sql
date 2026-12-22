-- Mark media rows whose metadata has been edited locally, so API refreshes do not clobber the fix.
ALTER TABLE media ADD COLUMN edited INTEGER NOT NULL DEFAULT 0;
