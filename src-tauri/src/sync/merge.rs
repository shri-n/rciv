//! Collect changed rows for export and merge incoming rows (last-write-wins).

use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::Connection;
use serde_json::{Map, Value};

use super::SyncRow;

/// Every table except local-only `meta`. Includes soft-deleted rows; all `media` rows sync.
pub const SYNC_TABLES: &[&str] = &[
    "media",
    "edges",
    "entries",
    "sessions",
    "events",
    "lists",
    "list_items",
    "tags",
    "entry_tags",
    "media_tags",
    "goals",
];

fn value_ref_to_json(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(b) => Value::String(format!("<{} bytes>", b.len())),
    }
}

fn json_to_sql(v: &Value) -> Result<SqlValue, String> {
    Ok(match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(if *b { 1 } else { 0 }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                SqlValue::Integer(i)
            } else if let Some(f) = n.as_f64() {
                SqlValue::Real(f)
            } else {
                return Err(format!("Unsupported number in sync row: {n}"));
            }
        }
        Value::String(s) => SqlValue::Text(s.clone()),
        other => return Err(format!("Unsupported value in sync row: {other}")),
    })
}

/// Collect every row in synced tables with `updated_at >= since`.
/// `since = 0` returns the whole library (first sync).
pub fn collect_rows(conn: &Connection, since: i64) -> Result<Vec<SyncRow>, String> {
    let mut out = Vec::new();
    for table in SYNC_TABLES {
        let sql = format!(
            "SELECT * FROM {table} WHERE updated_at >= ?1 ORDER BY updated_at ASC, id ASC"
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| format!("collect {table}: {e}"))?;
        let names: Vec<String> = stmt.column_names().into_iter().map(|s| s.to_string()).collect();
        let id_idx = names
            .iter()
            .position(|c| c == "id")
            .ok_or_else(|| format!("collect {table}: no id column"))?;
        let upd_idx = names
            .iter()
            .position(|c| c == "updated_at")
            .ok_or_else(|| format!("collect {table}: no updated_at column"))?;
        let mut rows = stmt
            .query([since])
            .map_err(|e| format!("collect {table}: {e}"))?;
        while let Some(row) = rows.next().map_err(|e| format!("collect {table}: {e}"))? {
            let mut fields = Map::new();
            for (i, name) in names.iter().enumerate() {
                let v = row.get_ref(i).map_err(|e| format!("collect {table}: {e}"))?;
                fields.insert(name.clone(), value_ref_to_json(v));
            }
            let id = row
                .get::<_, String>(id_idx)
                .map_err(|e| format!("collect {table}: {e}"))?;
            let updated_at = row
                .get::<_, i64>(upd_idx)
                .map_err(|e| format!("collect {table}: {e}"))?;
            out.push(SyncRow {
                table: table.to_string(),
                id,
                fields,
                updated_at,
            });
        }
    }
    Ok(out)
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("table_info {table}: {e}"))?;
    let cols = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| format!("table_info {table}: {e}"))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| format!("table_info {table}: {e}"))?;
    Ok(cols)
}

/// Merge rows in one transaction with deferred foreign keys.
/// Insert if the ID is new; otherwise overwrite only when incoming `updated_at` is strictly newer.
/// Re-merging the same rows changes nothing. Returns the number of rows written.
#[cfg(not(target_os = "android"))]
pub fn merge_rows(conn: &Connection, rows: &[SyncRow]) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let applied = merge_rows_in_tx(&tx, rows)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(applied)
}

/// Same as [`merge_rows`] but inside an existing transaction (the caller commits).
pub fn merge_rows_in_tx(tx: &Connection, rows: &[SyncRow]) -> Result<usize, String> {
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")
        .map_err(|e| e.to_string())?;
    let mut applied = 0usize;
    let mut column_cache: std::collections::HashMap<String, Vec<String>> = Default::default();
    for row in rows {
        if !SYNC_TABLES.contains(&row.table.as_str()) {
            return Err(format!("Refusing to merge into table {}", row.table));
        }
        let cols = match column_cache.get(&row.table) {
            Some(c) => c.clone(),
            None => {
                let c = table_columns(tx, &row.table)?;
                column_cache.insert(row.table.clone(), c.clone());
                c
            }
        };
        if !cols.iter().any(|c| c == "id") || !cols.iter().any(|c| c == "updated_at") {
            return Err(format!("Table {} has no id/updated_at", row.table));
        }
        // Ignore unknown columns so a minor additive change cannot break a merge.
        let fields: Vec<(&str, &Value)> = cols
            .iter()
            .filter_map(|c| row.fields.get_key_value(c))
            .map(|(k, v)| (k.as_str(), v))
            .collect();
        if !fields.iter().any(|(c, _)| *c == "id") {
            return Err(format!("Sync row for {} is missing its id field", row.table));
        }
        let incoming_updated = row
            .fields
            .get("updated_at")
            .and_then(Value::as_i64)
            .unwrap_or(row.updated_at);
        let existing: Option<i64> = {
            use rusqlite::OptionalExtension;
            let mut stmt = tx
                .prepare(&format!("SELECT updated_at FROM {} WHERE id = ?1", row.table))
                .map_err(|e| e.to_string())?;
            stmt.query_row([&row.id], |r| r.get::<_, i64>(0))
                .optional()
                .map_err(|e| e.to_string())?
        };
        match existing {
            None => {
                let names: Vec<&str> = fields.iter().map(|(k, _)| *k).collect();
                let placeholders: Vec<String> =
                    (1..=names.len()).map(|i| format!("?{i}")).collect();
                let sql = format!(
                    "INSERT INTO {} ({}) VALUES ({})",
                    row.table,
                    names.join(", "),
                    placeholders.join(", ")
                );
                let vals: Vec<SqlValue> = fields
                    .iter()
                    .map(|(_, v)| json_to_sql(v))
                    .collect::<Result<_, _>>()?;
                let refs: Vec<&dyn rusqlite::ToSql> =
                    vals.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
                tx.execute(&sql, refs.as_slice())
                    .map_err(|e| format!("merge insert {} {}: {e}", row.table, row.id))?;
                applied += 1;
            }
            Some(current_updated) if incoming_updated > current_updated => {
                let non_id: Vec<(&str, &Value)> =
                    fields.iter().copied().filter(|(k, _)| *k != "id").collect();
                if non_id.is_empty() {
                    continue;
                }
                let sets: Vec<String> = non_id
                    .iter()
                    .enumerate()
                    .map(|(i, (k, _))| format!("{k} = ?{}", i + 1))
                    .collect();
                let sql = format!(
                    "UPDATE {} SET {} WHERE id = ?{}",
                    row.table,
                    sets.join(", "),
                    non_id.len() + 1
                );
                let mut vals: Vec<SqlValue> = non_id
                    .iter()
                    .map(|(_, v)| json_to_sql(v))
                    .collect::<Result<_, _>>()?;
                vals.push(SqlValue::Text(row.id.clone()));
                let refs: Vec<&dyn rusqlite::ToSql> =
                    vals.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
                tx.execute(&sql, refs.as_slice())
                    .map_err(|e| format!("merge update {} {}: {e}", row.table, row.id))?;
                applied += 1;
            }
            Some(_) => {
                // Incoming row is older or the same; last-write-wins keeps the local copy.
            }
        }
    }
    Ok(applied)
}
