//! Phone-side client: collect local rows, POST to the PC, merge the reply and
//! only then persist both sync cursors. Never holds the DB lock across `.await`.

use std::time::Duration;

use rusqlite::Connection;

use super::merge::{collect_rows, merge_rows_in_tx};
use super::{
    parse_peer_address, SyncRequest, SyncResponse, LAST_LOCAL_KEY, LAST_PEER_KEY, PEER_HOST_KEY,
    PEER_PORT_KEY, TOKEN_KEY,
};
use crate::db::{get_meta, now_ms, schema_version, set_meta, Db};

#[derive(Debug, Clone)]
pub struct SyncOutcome {
    pub sent: usize,
    pub merged: usize,
    pub last_local_at: i64,
    pub last_peer_at: i64,
}

fn parse_i64(v: Option<String>) -> i64 {
    v.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0)
}

pub async fn sync_once(db: &Db) -> Result<SyncOutcome, String> {
    let token = crate::keys::get_key(TOKEN_KEY)
        .ok_or_else(|| "No pairing token saved. Configure the PC connection in Settings first.".to_string())?;

    // 1. Read settings and snapshot local rows, then release the lock before any network I/O.
    let (host, port, since_peer, device_id, t_local, rows) = {
        let conn = db
            .conn
            .lock()
            .map_err(|_| "The local database is busy. Try again.".to_string())?;
        let host = get_meta(&conn, PEER_HOST_KEY)
            .filter(|h| !h.trim().is_empty())
            .ok_or_else(|| "Enter the PC's address in Settings first.".to_string())?;
        let port: u16 = get_meta(&conn, PEER_PORT_KEY)
            .and_then(|p| p.trim().parse().ok())
            .unwrap_or(super::DEFAULT_PORT);
        let (host, port) = parse_peer_address(&host, port)?;
        let last_local = parse_i64(get_meta(&conn, LAST_LOCAL_KEY));
        let last_peer = parse_i64(get_meta(&conn, LAST_PEER_KEY));
        let device_id = get_meta(&conn, "device_id").unwrap_or_default();
        let t_local = now_ms();
        let rows = collect_rows(&conn, last_local)?;
        (host, port, last_peer, device_id, t_local, rows)
    };
    let sent = rows.len();

    let url = format!("http://{}:{}/sync", host, port);
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("Could not start the HTTP client: {e}"))?;
    let request = SyncRequest {
        schema_version: schema_version(),
        since_peer,
        device_id,
        device_name: super::device_name(),
        rows,
    };
    let resp = http
        .post(&url)
        .bearer_auth(&token)
        .json(&request)
        .send()
        .await
        .map_err(|e| {
            format!(
                "Could not reach the PC at {url} ({e}). Check that the PC app is open, both devices are on the same Wi-Fi network, and port {port} is allowed through the PC firewall."
            )
        })?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| body.trim().to_string());
        return Err(if msg.is_empty() {
            format!("PC rejected the sync ({status})")
        } else {
            format!("PC rejected the sync ({status}): {msg}")
        });
    }
    let reply: SyncResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid sync reply from the PC: {e}"))?;
    if reply.schema_version != schema_version() {
        return Err(format!(
            "Schema mismatch: this device has v{}, the PC replied with v{}. Update both apps.",
            schema_version(),
            reply.schema_version
        ));
    }

    // 2. Merge and save both cursors atomically. On failure neither is saved.
    let merged = {
        let conn = db
            .conn
            .lock()
            .map_err(|_| "The local database is busy. Try again.".to_string())?;
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let merged = merge_rows_in_tx(&tx, &reply.rows)?;
        set_meta(&tx, LAST_LOCAL_KEY, &t_local.to_string()).map_err(|e| e.to_string())?;
        set_meta(&tx, LAST_PEER_KEY, &reply.server_time.to_string()).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        merged
    };

    Ok(SyncOutcome {
        sent,
        merged,
        last_local_at: t_local,
        last_peer_at: reply.server_time,
    })
}

/// Consume a prepared snapshot (used by tests to drive the protocol without HTTP).
#[allow(dead_code)]
pub fn merge_reply_and_save(
    conn: &Connection,
    reply: &SyncResponse,
    t_local: i64,
) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let merged = merge_rows_in_tx(&tx, &reply.rows)?;
    set_meta(&tx, LAST_LOCAL_KEY, &t_local.to_string()).map_err(|e| e.to_string())?;
    set_meta(&tx, LAST_PEER_KEY, &reply.server_time.to_string()).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(merged)
}
