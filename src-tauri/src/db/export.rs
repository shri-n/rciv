use rusqlite::types::ValueRef;
use rusqlite::Connection;
use serde_json::{json, Map, Value};

use super::now_ms;

fn value_ref_to_json(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(b) => Value::String(format!("<{} bytes>", b.len())),
    }
}

/// Dump every non-deleted row of a table. Optional extra WHERE clause.
fn table_dump(conn: &Connection, table: &str, extra_where: Option<&str>) -> Result<Vec<Value>, String> {
    let mut sql = format!("SELECT * FROM {table}");
    let has_deleted: bool = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .ok()
        .and_then(|mut s| {
            s.query_map([], |r| r.get::<_, String>(1)).ok().map(|rows| {
                rows.filter_map(|r| r.ok()).collect::<Vec<_>>()
            })
        })
        .map(|cols| cols.iter().any(|c| c == "deleted_at"))
        .unwrap_or(false);
    let mut conds: Vec<String> = Vec::new();
    if has_deleted {
        conds.push("deleted_at IS NULL".into());
    }
    if let Some(extra) = extra_where {
        conds.push(extra.into());
    }
    if !conds.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conds.join(" AND "));
    }
    let mut stmt = conn.prepare(&sql).map_err(|e| format!("export {table}: {e}"))?;
    let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    let mut rows = stmt.query([]).map_err(|e| format!("export {table}: {e}"))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("export {table}: {e}"))? {
        let mut obj = Map::new();
        for (i, name) in names.iter().enumerate() {
            let v = row.get_ref(i).map_err(|e| format!("export {table}: {e}"))?;
            obj.insert(name.clone(), value_ref_to_json(v));
        }
        out.push(Value::Object(obj));
    }
    Ok(out)
}

/// Full library export as pretty-printed JSON (a backup, not the sync feed).
pub fn export_json(conn: &Connection) -> Result<String, String> {
    let device_id = super::get_meta(conn, "device_id").unwrap_or_default();
    let mut root = Map::new();
    root.insert("format".into(), json!("rciv-backup-v1"));
    root.insert("exportedAt".into(), json!(now_ms()));
    root.insert("deviceId".into(), json!(device_id));
    root.insert("media".into(), Value::Array(table_dump(conn, "media", None)?));
    root.insert("edges".into(), Value::Array(table_dump(conn, "edges", None)?));
    root.insert("entries".into(), Value::Array(table_dump(conn, "entries", None)?));
    root.insert("sessions".into(), Value::Array(table_dump(conn, "sessions", None)?));
    root.insert("events".into(), Value::Array(table_dump(conn, "events", None)?));
    root.insert("lists".into(), Value::Array(table_dump(conn, "lists", None)?));
    root.insert("listItems".into(), Value::Array(table_dump(conn, "list_items", None)?));
    root.insert("tags".into(), Value::Array(table_dump(conn, "tags", None)?));
    root.insert("entryTags".into(), Value::Array(table_dump(conn, "entry_tags", None)?));
    root.insert("mediaTags".into(), Value::Array(table_dump(conn, "media_tags", None)?));
    root.insert("goals".into(), Value::Array(table_dump(conn, "goals", None)?));
    serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())
}
