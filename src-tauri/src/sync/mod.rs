//! Device-to-device sync over the local network: plain HTTP POST /sync with a
//! bearer token, deterministic IDs for independently created rows, and
//! last-write-wins merge by `updated_at`.

pub mod client;
pub mod merge;
#[cfg(not(target_os = "android"))]
pub mod server;

use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 47800;
pub const TOKEN_KEY: &str = "sync_token";
pub const PEER_HOST_KEY: &str = "sync_peer_host";
pub const PEER_PORT_KEY: &str = "sync_peer_port";
pub const LAST_LOCAL_KEY: &str = "sync_last_local_at";
pub const LAST_PEER_KEY: &str = "sync_last_peer_at";
#[cfg(not(target_os = "android"))]
#[cfg(not(target_os = "android"))]
pub const LAST_SERVER_MERGE_KEY: &str = "sync_last_server_merge_at";
pub const LAST_PEER_ID_KEY: &str = "sync_last_peer_device_id";
pub const LAST_PEER_NAME_KEY: &str = "sync_last_peer_device_name";
pub const LAST_PEER_SEEN_KEY: &str = "sync_last_peer_seen_at";

/// One row sent over the wire: full table row plus its table name.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRow {
    pub table: String,
    pub id: String,
    pub fields: serde_json::Map<String, serde_json::Value>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequest {
    pub schema_version: i64,
    /// Timestamp of the last successful sync with this peer's rows (0 the first time).
    pub since_peer: i64,
    /// The sending phone's device id and human-readable name (shown on the PC).
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    /// Local rows with `updated_at >= last local sync time`.
    pub rows: Vec<SyncRow>,
}

/// Normalize whatever the user typed for the PC address: strips `http://`,
/// paths and an inline `:port`, and returns the parsed host and port.
pub fn parse_peer_address(raw_host: &str, raw_port: u16) -> Result<(String, u16), String> {
    let mut s = raw_host.trim();
    if let Some(rest) = s.strip_prefix("http://").or_else(|| s.strip_prefix("https://")) {
        s = rest;
    }
    let s = s.split('/').next().unwrap_or("");
    let s = s.trim();
    if s.is_empty() {
        return Err("Enter the PC's address.".into());
    }
    if s.chars().any(|c| c.is_whitespace()) {
        return Err("The PC address cannot contain spaces.".into());
    }
    let (host, inline_port) = match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') && p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => {
            let port = p
                .parse::<u16>()
                .map_err(|_| "The port in the PC address is invalid.".to_string())?;
            (h.trim_matches(|c| c == '[' || c == ']'), Some(port))
        }
        _ => (s.trim_matches(|c| c == '[' || c == ']'), None),
    };
    if host.is_empty() {
        return Err("Enter the PC's address.".into());
    }
    let port = inline_port.unwrap_or(raw_port);
    if port == 0 {
        return Err("Enter a valid port.".into());
    }
    Ok((host.to_string(), port))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResponse {
    pub schema_version: i64,
    /// Server clock recorded before the merge; the client stores this as its next `since_peer`.
    pub server_time: i64,
    /// Server rows with `updated_at >= request.since_peer` (collected before merging the request).
    pub rows: Vec<SyncRow>,
}

/// A random pairing token (64 hex chars).
pub fn generate_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// Best-effort LAN IPv4 address of this machine.
pub fn local_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    // Does not send any packets; just asks the OS which local interface routes out.
    socket.connect(("8.8.8.8", 80)).ok()?;
    let addr = socket.local_addr().ok()?;
    if addr.ip().is_loopback() {
        None
    } else {
        Some(addr.ip().to_string())
    }
}

/// Human-readable name of this device, sent to the PC for the sync status.
#[cfg(target_os = "android")]
pub fn device_name() -> String {
    fn model_from_android() -> Option<String> {
        use jni::objects::JString;
        use jni::JavaVM;

        let ctx = ndk_context::android_context();
        // SAFETY: ndk-context owns the process JavaVM while the Android runtime is alive.
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let model = env
            .get_static_field("android/os/Build", "MODEL", "Ljava/lang/String;")
            .and_then(|v| v.l())
            .ok()?;
        let text: String = env.get_string(&JString::from(model)).ok()?.into();
        let text = text.trim().to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
    model_from_android().unwrap_or_else(|| "Android phone".to_string())
}

#[cfg(not(target_os = "android"))]
pub fn device_name() -> String {
    std::env::var("HOSTNAME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| "Phone".to_string())
}
