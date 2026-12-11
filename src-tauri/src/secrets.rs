//! The saved connection. The OS keychain is the only place the token is stored.

use keyring::{Entry, Error};
use serde::{Deserialize, Serialize};

/// The keychain entry the app uses.
const SERVICE: &str = "desk-notes";

/// The keychain entry in use. A debug build started with `DESKNOTES_PROFILE=<name>` uses its
/// own entry, so a test run never reads or replaces the real connection. A release build
/// ignores the variable.
pub fn service() -> String {
    #[cfg(debug_assertions)]
    if let Ok(profile) = std::env::var("DESKNOTES_PROFILE")
        && !profile.is_empty()
        && profile
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    {
        return format!("{SERVICE}-{profile}");
    }
    SERVICE.to_string()
}
const USER: &str = "andy";

/// Address and token are one value, so the token only goes where it was saved for.
/// No `Debug`, so that it cannot be printed by accident.
#[derive(Serialize, Deserialize)]
pub struct Connection {
    pub server_url: String,
    pub token: String,
}

fn entry(service: &str) -> Result<Entry, String> {
    Entry::new(service, USER).map_err(|error| format!("keychain: {error}"))
}

pub fn load(service: &str) -> Result<Option<Connection>, String> {
    match entry(service)?.get_password() {
        // The reason is left out: it could quote the stored value.
        Ok(json) => serde_json::from_str(&json)
            .map(Some)
            .map_err(|_| "keychain: the saved connection is damaged".to_string()),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(format!("keychain: {error}")),
    }
}

pub fn save(service: &str, connection: &Connection) -> Result<(), String> {
    let json = serde_json::to_string(connection).map_err(|error| error.to_string())?;
    entry(service)?
        .set_password(&json)
        .map_err(|error| format!("keychain: {error}"))
}

/// Only the keychain test removes an entry: the app replaces it on a new connection.
#[cfg(test)]
pub fn delete(service: &str) -> Result<(), String> {
    match entry(service)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("keychain: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to the real keychain, under a test name"]
    fn a_connection_can_be_saved_read_and_deleted() {
        let service = "desk-notes-test";
        let saved = Connection {
            server_url: "http://127.0.0.1:8099".into(),
            token: "throwaway-test-value".into(),
        };
        save(service, &saved).unwrap();
        let read = load(service).unwrap().expect("just saved");
        assert_eq!(read.server_url, saved.server_url);
        assert_eq!(read.token, saved.token);
        delete(service).unwrap();
        assert!(load(service).unwrap().is_none());
        // Deleting what is not there is not an error.
        delete(service).unwrap();
    }
}
