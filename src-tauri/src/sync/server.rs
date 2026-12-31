//! Desktop-only sync server: `POST /sync` with a bearer token, listening on the LAN
//! while the desktop app is open.

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use super::merge::{collect_rows, merge_rows};
use super::{
    SyncRequest, SyncResponse, LAST_PEER_ID_KEY, LAST_PEER_NAME_KEY, LAST_PEER_SEEN_KEY,
    LAST_SERVER_MERGE_KEY, TOKEN_KEY,
};
use crate::db::{now_ms, schema_version, set_meta, Db};
use crate::models::SyncMerged;

/// Generous body limit so a first sync of the whole library fits.
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

#[derive(Serialize)]
struct ApiError {
    error: String,
}

type ApiResult<T> = Result<Json<T>, (StatusCode, Json<ApiError>)>;

fn api_err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ApiError>) {
    (status, Json(ApiError { error: msg.into() }))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn authorized(headers: &HeaderMap, expected: &str) -> bool {
    let Some(raw) = headers.get(axum::http::header::AUTHORIZATION) else {
        return false;
    };
    let Ok(value) = raw.to_str() else {
        return false;
    };
    let Some(token) = value.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(token.trim().as_bytes(), expected.as_bytes())
}

async fn sync_handler(
    State(app): State<AppHandle>,
    headers: HeaderMap,
    Json(req): Json<SyncRequest>,
) -> ApiResult<SyncResponse> {
    let expected_token = crate::keys::get_key(TOKEN_KEY)
        .ok_or_else(|| api_err(StatusCode::SERVICE_UNAVAILABLE, "No sync token is set on this PC."))?;
    if !authorized(&headers, &expected_token) {
        return Err(api_err(StatusCode::UNAUTHORIZED, "Invalid pairing token."));
    }
    if req.schema_version != schema_version() {
        return Err(api_err(
            StatusCode::CONFLICT,
            format!(
                "Schema mismatch: this PC has v{}, the phone sent v{}. Update both apps.",
                schema_version(),
                req.schema_version
            ),
        ));
    }

    let peer_id = req.device_id.trim().to_string();
    let peer_name = {
        let n = req.device_name.trim().to_string();
        if n.is_empty() { "Android phone".to_string() } else { n.chars().take(80).collect() }
    };
    let emit_handle = app.clone();
    let work = tauri::async_runtime::spawn_blocking(move || -> Result<(usize, i64, Vec<_>), String> {
        let db = app.state::<Db>();
        let conn = db
            .conn
            .lock()
            .map_err(|_| "The local database is busy. Try again.".to_string())?;
        // Record the cutoff, collect the rows the phone still needs, then merge.
        // The single DB lock keeps local writes from landing in between.
        let server_time = now_ms();
        let rows = collect_rows(&conn, req.since_peer)?;
        let merged = merge_rows(&conn, &req.rows)?;
        if merged > 0 {
            set_meta(&conn, LAST_SERVER_MERGE_KEY, &now_ms().to_string()).map_err(|e| e.to_string())?;
        }
        // Remember which phone last reached this PC, so Settings can show it.
        set_meta(&conn, LAST_PEER_ID_KEY, &peer_id).map_err(|e| e.to_string())?;
        set_meta(&conn, LAST_PEER_NAME_KEY, &peer_name).map_err(|e| e.to_string())?;
        set_meta(&conn, LAST_PEER_SEEN_KEY, &now_ms().to_string()).map_err(|e| e.to_string())?;
        Ok((merged, server_time, rows))
    })
    .await
    .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("Sync worker failed: {e}")))?;

    let (merged, server_time, rows) = work.map_err(|e| api_err(StatusCode::BAD_REQUEST, e))?;
    // Emit on every successful sync, including zero-change checks, so the PC shows
    // the connected phone and open screens refresh.
    let _ = SyncMerged {
        merged: merged as i64,
        at: now_ms(),
    }
    .emit(&emit_handle);
    Ok(Json(SyncResponse {
        schema_version: schema_version(),
        server_time,
        rows,
    }))
}

/// Start the LAN sync server in the background. The task lives until the app exits.
pub fn start(app: AppHandle) {
    let port = app
        .state::<Db>()
        .conn
        .lock()
        .ok()
        .and_then(|c| crate::db::get_meta(&c, super::PEER_PORT_KEY))
        .and_then(|p| p.trim().parse::<u16>().ok())
        .unwrap_or(super::DEFAULT_PORT);
    let router = Router::new()
        .route("/sync", post(sync_handler))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(app);
    tauri::async_runtime::spawn(async move {
        let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                if let Err(e) = axum::serve(listener, router).await {
                    eprintln!("sync server stopped: {e}");
                }
            }
            Err(e) => eprintln!("sync server could not bind {addr}: {e}"),
        }
    });
}
