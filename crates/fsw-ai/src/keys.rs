//! API keys live in the operating system's keychain (Windows Credential
//! Manager, macOS Keychain, the Secret Service on Linux), never in saves or
//! settings files.

const SERVICE: &str = "football-simworld";

fn entry(provider: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, provider).map_err(|e| format!("The system keychain is not available: {e}"))
}

pub fn set(provider: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("The key is empty.".into());
    }
    entry(provider)?.set_password(key).map_err(|e| format!("Could not save the key to the system keychain: {e}"))
}

pub fn get(provider: &str) -> Option<String> {
    entry(provider).ok()?.get_password().ok()
}

pub fn clear(provider: &str) -> Result<(), String> {
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Could not remove the key: {e}")),
    }
}

/// "sk-a…9f2c" for showing that a key is stored.
pub fn masked(provider: &str) -> Option<String> {
    let k = get(provider)?;
    let n = k.chars().count();
    if n <= 8 {
        return Some("••••".into());
    }
    let head: String = k.chars().take(4).collect();
    let tail: String = k.chars().skip(n - 4).collect();
    Some(format!("{head}…{tail}"))
}
