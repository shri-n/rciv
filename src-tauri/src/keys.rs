//! API keys live in the OS keychain (keyring crate), never in SQLite or the repo.

const SERVICE: &str = "rciv";

pub const PROVIDERS: &[(&str, &str, &str)] = &[
    ("tmdb", "TMDB", "Movies and TV"),
    ("rawg", "RAWG", "Games"),
];

pub fn get_key(provider: &str) -> Option<String> {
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
    let entry = keyring::Entry::new(SERVICE, provider)
        .map_err(|e| format!("Could not open the OS keychain: {e}"))?;
    entry
        .set_password(value)
        .map_err(|e| format!("Could not save the key in the OS keychain: {e}"))
}

pub fn delete_key(provider: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, provider)
        .map_err(|e| format!("Could not open the OS keychain: {e}"))?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Could not remove the key from the OS keychain: {e}")),
    }
}
