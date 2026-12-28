//! Whether a newer release is out, asked of GitHub at start and then a day after the last
//! answer (functional spec 20). Nothing is downloaded or installed: My desk shows one line, and
//! its link opens the release's page. No token, and nothing about this computer is sent.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use reqwest::Client;
use reqwest::header::ACCEPT;
use reqwest::redirect::Policy;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::settings;
use crate::windows::NOTES;

const LATEST: &str = "https://api.github.com/repos/tuangatech/desk-notes/releases/latest";
/// The page of one release, built here from numbers: no address is taken from the reply.
const RELEASE: &str = "https://github.com/tuangatech/desk-notes/releases/tag/v";
/// What My desk is told, with the version, when there is something to offer.
const EVENT: &str = "update-available";
const TIMEOUT: Duration = Duration::from_secs(15);
/// How long after an answer GitHub is asked again.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How often the clock is looked at. One long sleep would not count the time the computer slept.
const LOOK: Duration = Duration::from_secs(60 * 60);

/// The end of the installer's name for this system. A release counts only once it is there: the
/// Mac's can arrive hours after the Windows one.
const INSTALLER: &str = if cfg!(target_os = "macos") {
    ".dmg"
} else {
    "-setup.exe"
};

type Version = (u64, u64, u64);

/// `1.2.3` or `v1.2.3`, and nothing else.
fn version_of(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut number = || parts.next()?.parse::<u64>().ok();
    let version = (number()?, number()?, number()?);
    parts.next().is_none().then_some(version)
}

fn written((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

/// The release of a reply, when it is newer than `current` and has this system's installer.
fn newer(release: &Value, current: Version) -> Option<Version> {
    let version = version_of(release["tag_name"].as_str()?)?;
    let has_installer = release["assets"].as_array()?.iter().any(|asset| {
        asset["name"]
            .as_str()
            .is_some_and(|name| name.ends_with(INSTALLER))
    });
    (version > current && has_installer).then_some(version)
}

/// Whether a version is shown: not once it, or a later one, was closed.
fn offered(found: Option<Version>, dismissed: Option<&str>) -> Option<Version> {
    let dismissed = dismissed.and_then(version_of);
    found.filter(|version| dismissed.is_none_or(|closed| *version > closed))
}

/// Whether it is time to ask: never answered, a day ago, or the clock was set back.
fn due(answered: Option<SystemTime>, now: SystemTime) -> bool {
    answered.is_none_or(|then| {
        now.duration_since(then)
            .map_or(true, |since| since >= EVERY)
    })
}

/// The newer version GitHub last told of.
#[derive(Default)]
pub struct Update {
    found: Mutex<Option<Version>>,
}

impl Update {
    fn found(&self) -> MutexGuard<'_, Option<Version>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn to_offer(app: &AppHandle) -> Option<Version> {
    let found = *app.state::<Update>().found();
    let dismissed = settings::store(app).get().update_dismissed;
    offered(found, dismissed.as_deref())
}

/// The latest release, or nothing when GitHub gave no answer (offline, or asked too often).
async fn latest(client: &Client) -> Option<Value> {
    let reply = client
        .get(LATEST)
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    reply.json().await.ok()
}

/// Asks at start, then looks at the clock every hour. A failure is tried again at the next look.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let version = &app.package_info().version;
        let current = (version.major, version.minor, version.patch);
        let client = Client::builder()
            .timeout(TIMEOUT)
            .redirect(Policy::none())
            // GitHub refuses a request with no name. No version: it would say what runs here.
            .user_agent("desk-notes")
            .build();
        let Ok(client) = client else {
            return;
        };
        let mut answered = None;
        loop {
            if due(answered, SystemTime::now())
                && let Some(release) = latest(&client).await
            {
                answered = Some(SystemTime::now());
                *app.state::<Update>().found() = newer(&release, current);
                if let Some(version) = to_offer(&app) {
                    let _ = app.emit_to(NOTES, EVENT, written(version));
                }
            }
            tokio::time::sleep(LOOK).await;
        }
    });
}

/// The version to show on My desk, when there is one.
#[tauri::command]
pub async fn update_offer(app: AppHandle) -> Option<String> {
    to_offer(&app).map(written)
}

/// Opens the page of the offered release in the browser.
#[tauri::command]
pub async fn update_open(app: AppHandle) -> Result<(), String> {
    let version = to_offer(&app).ok_or_else(|| "There is no new version.".to_owned())?;
    app.opener()
        .open_url(format!("{RELEASE}{}", written(version)), None::<&str>)
        .map_err(|error| error.to_string())
}

/// The line was closed: this version is not offered again.
#[tauri::command]
pub async fn update_dismiss(app: AppHandle) {
    if let Some(version) = to_offer(&app) {
        settings::store(&app).dismiss_update(&app, written(version));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, assets: &[&str]) -> Value {
        let assets: Vec<Value> = assets.iter().map(|name| json!({ "name": name })).collect();
        json!({ "tag_name": tag, "assets": assets })
    }

    fn mine(version: &str) -> String {
        format!("Desktop.Toolkit_{version}{INSTALLER}")
    }

    #[test]
    fn reads_three_numbers_and_nothing_else() {
        assert_eq!(version_of("v0.7.10"), Some((0, 7, 10)));
        assert_eq!(version_of("1.2.3"), Some((1, 2, 3)));
        for bad in ["", "v1.2", "1.2.3.4", "1.2.x", "v1.2.3-beta", "1.2.3/.."] {
            assert_eq!(version_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_newer_release_with_this_systems_installer_counts() {
        let reply = release("v0.7.10", &[&mine("0.7.10")]);
        assert_eq!(newer(&reply, (0, 7, 9)), Some((0, 7, 10)));
        assert_eq!(newer(&reply, (0, 7, 10)), None);
        assert_eq!(newer(&reply, (0, 8, 0)), None);
    }

    #[test]
    fn a_release_still_without_the_installer_does_not() {
        let other = if INSTALLER == ".dmg" {
            "Desktop.Toolkit_0.8.0_x64-setup.exe"
        } else {
            "Desktop.Toolkit_0.8.0_universal.dmg"
        };
        assert_eq!(newer(&release("v0.8.0", &[other]), (0, 7, 3)), None);
        assert_eq!(newer(&release("v0.8.0", &[]), (0, 7, 3)), None);
        assert_eq!(newer(&json!({ "message": "rate limit" }), (0, 7, 3)), None);
    }

    #[test]
    fn a_closed_version_is_not_shown_again_but_a_later_one_is() {
        assert_eq!(offered(Some((0, 8, 0)), None), Some((0, 8, 0)));
        assert_eq!(offered(Some((0, 8, 0)), Some("0.8.0")), None);
        assert_eq!(offered(Some((0, 8, 0)), Some("0.9.0")), None);
        assert_eq!(offered(Some((0, 8, 1)), Some("0.8.0")), Some((0, 8, 1)));
        assert_eq!(offered(None, Some("0.8.0")), None);
    }

    #[test]
    fn asks_again_a_day_after_an_answer() {
        let then = SystemTime::UNIX_EPOCH + EVERY * 10;
        assert!(due(None, then));
        assert!(!due(Some(then), then + EVERY - Duration::from_secs(1)));
        assert!(due(Some(then), then + EVERY));
        assert!(due(Some(then), then - Duration::from_secs(60)));
    }
}
