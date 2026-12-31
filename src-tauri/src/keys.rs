//! API keys live in the OS keychain, never in SQLite or the repo.
//!
//! Desktop uses the `keyring` crate's default platform store (macOS Keychain,
//! Windows Credential Manager, Secret Service on Linux). keyring v4's default
//! `v1` mode has no Android support, so Android uses the Android Keystore and
//! SharedPreferences via `android-native-keyring-store` (whose default store
//! is initialized once through `keyring-core`).

const SERVICE: &str = "rciv";

pub const PROVIDERS: &[(&str, &str, &str)] = &[
    ("tmdb", "TMDB", "Movies and TV"),
    ("rawg", "RAWG", "Games"),
];

#[cfg(target_os = "android")]
fn android_store() -> Result<(), String> {
    use std::sync::OnceLock;
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    match INIT.get_or_init(|| {
        let store = android_native_keyring_store::Store::new()
            .map_err(|e| format!("Could not open the Android keystore: {e}"))?;
        keyring_core::set_default_store(store);
        Ok(())
    }) {
        Ok(()) => Ok(()),
        Err(e) => Err(e.clone()),
    }
}

/// Report whether the platform credential store can be opened at all.
pub fn backend_status() -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        android_store()
    }
    #[cfg(not(target_os = "android"))]
    {
        keyring::Entry::store_status()
            .as_ref()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

pub fn get_key(provider: &str) -> Option<String> {
    #[cfg(target_os = "android")]
    let entry = {
        android_store().ok()?;
        keyring_core::Entry::new(SERVICE, provider).ok()?
    };
    #[cfg(not(target_os = "android"))]
    let entry = keyring::Entry::new(SERVICE, provider).ok()?;

    entry
        .get_password()
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn set_key(provider: &str, value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("The API key is empty.".into());
    }

    #[cfg(target_os = "android")]
    let entry = {
        android_store()?;
        keyring_core::Entry::new(SERVICE, provider)
            .map_err(|e| format!("Could not open the Android keystore: {e}"))?
    };
    #[cfg(not(target_os = "android"))]
    let entry = keyring::Entry::new(SERVICE, provider)
        .map_err(|e| format!("Could not open the OS keychain: {e}"))?;

    entry
        .set_password(value)
        .map_err(|e| format!("Could not save the key in the OS keychain: {e}"))
}

pub fn delete_key(provider: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    let entry = {
        android_store()?;
        keyring_core::Entry::new(SERVICE, provider)
            .map_err(|e| format!("Could not open the Android keystore: {e}"))?
    };
    #[cfg(not(target_os = "android"))]
    let entry = keyring::Entry::new(SERVICE, provider)
        .map_err(|e| format!("Could not open the OS keychain: {e}"))?;

    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Could not remove the key from the OS keychain: {e}")),
    }
}
