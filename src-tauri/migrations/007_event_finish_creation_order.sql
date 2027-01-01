-- Date-only finish events are anchored at local noon; if other events for the same
-- session happened later that day (e.g. a note logged before hitting finish), keep the
-- finish event after them in creation-order timelines.
UPDATE events
SET created_at = (
  SELECT MAX(COALESCE(NULLIF(e2.created_at, 0), e2.at)) + 1000
  FROM events e2
  WHERE e2.session_id = events.session_id
    AND e2.deleted_at IS NULL
    AND date(e2.at / 1000, 'unixepoch', 'localtime') = date(events.at / 1000, 'unixepoch', 'localtime')
)
WHERE type = 'finished'
  AND created_at = at
  AND EXISTS (
    SELECT 1 FROM events e2
    WHERE e2.session_id = events.session_id
      AND e2.deleted_at IS NULL
      AND date(e2.at / 1000, 'unixepoch', 'localtime') = date(events.at / 1000, 'unixepoch', 'localtime')
      AND e2.at > events.at
  );
