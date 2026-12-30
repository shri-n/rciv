CREATE TABLE media_tags (
  id TEXT PRIMARY KEY,
  media_id TEXT NOT NULL REFERENCES media(id),
  kind TEXT NOT NULL,
  name TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER,
  UNIQUE (media_id, kind, name));
CREATE INDEX media_tags_name ON media_tags(name, kind);
CREATE INDEX media_tags_media ON media_tags(media_id);
