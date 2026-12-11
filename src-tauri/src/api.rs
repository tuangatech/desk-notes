//! Every request to Andy. The UI asks for a call and gets the reply; it never sees the
//! saved token, and cannot change where it is sent.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use reqwest::header::{ETAG, IF_NONE_MATCH, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, State};
use url::Url;

use crate::secrets::{self, Connection};
use crate::tray;

const TIMEOUT: Duration = Duration::from_secs(10);
const PATH: &str = "/api/sticky";
/// The list of notes, and below it each note by its uid.
const NOTES: &str = "/api/sticky/notes";
/// The only note this version has a window for.
const MAIN: &str = "main";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResult {
    /// 0 for a network error or a timeout.
    status: u16,
    retry_after: Option<u64>,
    /// The `ETag` header exactly as it came: an opaque string, sent back unchanged.
    etag: Option<String>,
    /// `None` when the reply is not a JSON object.
    body: Option<Map<String, Value>>,
}

impl ApiResult {
    /// True when the reply is the note itself, not only a `200` from something else.
    fn is_note(&self) -> bool {
        self.status == 200
            && self.body.as_ref().is_some_and(|body| {
                body.get("content").is_some_and(Value::is_string)
                    && body.get("version").is_some_and(Value::is_u64)
            })
    }
}

/// The address as it is saved: an origin, `https` or the local test server.
fn check_address(input: &str) -> Result<String, String> {
    let wrong = || "Enter an https:// address with nothing after the host name".to_string();
    let url = Url::parse(input.trim()).map_err(|_| wrong())?;
    let allowed =
        url.scheme() == "https" || (url.scheme() == "http" && url.host_str() == Some("127.0.0.1"));
    let origin_only = url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    if allowed && origin_only && url.host_str().is_some() {
        Ok(url.origin().ascii_serialization())
    } else {
        Err(wrong())
    }
}

/// A colour name as Andy takes it: 1 to 20 lowercase letters (Andy spec 13.7). No digits,
/// dashes or capitals, so a new colour is `darkblue`, not `dark-blue`.
fn check_color(input: &str) -> Result<&str, String> {
    let letters = input.bytes().all(|byte| byte.is_ascii_lowercase());
    if letters && (1..=20).contains(&input.len()) {
        Ok(input)
    } else {
        Err("A color name is 1 to 20 lowercase letters".to_string())
    }
}

/// An `ETag` the server gave, sent back as it came. It is checked only so that it can be a header.
fn check_etag(input: &str) -> Result<&str, String> {
    let printable = input.bytes().all(|byte| byte.is_ascii_graphic());
    if printable && (1..=200).contains(&input.len()) {
        Ok(input)
    } else {
        Err("That is not an ETag".to_string())
    }
}

fn check_token(input: &str) -> Result<String, String> {
    let token = input.trim();
    if !token.is_empty() && token.chars().all(|c| c.is_ascii_graphic()) {
        Ok(token.to_string())
    } else {
        Err("That is not a token: it has no spaces or special characters".to_string())
    }
}

struct Server {
    connection: Connection,
    http: Client,
}

impl Server {
    fn new(server_url: &str, token: &str) -> Result<Self, String> {
        // Checked here too, so an address changed in the keychain is held to the same rules.
        let server_url = check_address(server_url)?;
        let token = check_token(token)?;
        let mut builder = Client::builder().timeout(TIMEOUT).redirect(Policy::none());
        if server_url.starts_with("http://") {
            // A proxy would see the token in clear.
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|error| error.to_string())?;
        Ok(Server {
            connection: Connection { server_url, token },
            http,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.connection.server_url)
    }

    async fn get(&self, if_none_match: Option<u64>) -> ApiResult {
        let mut request = self.http.get(self.url(PATH));
        if let Some(version) = if_none_match {
            request = request.header(IF_NONE_MATCH, format!("\"{version}\""));
        }
        self.send(request).await
    }

    async fn put(&self, content: &str, base_version: u64) -> ApiResult {
        let device = if cfg!(target_os = "macos") {
            "mac"
        } else {
            "windows"
        };
        let body = json!({ "content": content, "base_version": base_version, "device": device });
        self.send(self.http.put(self.url(PATH)).json(&body)).await
    }

    /// The notes not deleted. `if_none_match` is the `ETag` of the last list, as it came.
    async fn list(&self, if_none_match: Option<&str>) -> ApiResult {
        let mut request = self.http.get(self.url(NOTES));
        if let Some(etag) = if_none_match {
            request = request.header(IF_NONE_MATCH, etag);
        }
        self.send(request).await
    }

    /// Sets the colour of the main note. A colour change is not an edit: Andy keeps the
    /// note's version, time and device, so it needs no base version.
    async fn set_color(&self, color: &str) -> ApiResult {
        let url = self.url(&format!("{NOTES}/{MAIN}"));
        self.send(self.http.patch(url).json(&json!({ "color": color })))
            .await
    }

    async fn send(&self, request: RequestBuilder) -> ApiResult {
        let Ok(response) = request.bearer_auth(&self.connection.token).send().await else {
            return ApiResult {
                status: 0,
                retry_after: None,
                etag: None,
                body: None,
            };
        };
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.parse().ok());
        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = match response.bytes().await {
            Ok(bytes) => serde_json::from_slice(&bytes).ok(),
            Err(_) => None,
        };
        ApiResult {
            status,
            retry_after,
            etag,
            body,
        }
    }
}

/// Tries the address and token. The connection is saved only when the reply is the note.
async fn try_connect(
    server_url: &str,
    token: &str,
    save: impl FnOnce(&Connection) -> Result<(), String>,
) -> Result<(Option<Server>, ApiResult), String> {
    let server = Server::new(server_url, token)?;
    let result = server.get(None).await;
    if !result.is_note() {
        return Ok((None, result));
    }
    save(&server.connection)?;
    Ok((Some(server), result))
}

/// The connection in use, read from the keychain once.
#[derive(Default)]
pub struct Api {
    current: Mutex<Option<Arc<Server>>>,
}

impl Api {
    fn lock(&self) -> MutexGuard<'_, Option<Arc<Server>>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn server(&self) -> Result<Option<Arc<Server>>, String> {
        let mut current = self.lock();
        if current.is_none()
            && let Some(saved) = secrets::load(secrets::SERVICE)?
        {
            *current = Some(Arc::new(Server::new(&saved.server_url, &saved.token)?));
        }
        Ok(current.clone())
    }

    fn connected(&self) -> Result<Arc<Server>, String> {
        self.server()?.ok_or_else(|| "not connected".to_string())
    }

    /// The saved address, never the token.
    pub fn server_url(&self) -> Result<String, String> {
        Ok(self.connected()?.connection.server_url.clone())
    }
}

#[tauri::command]
pub async fn connect(
    app: AppHandle,
    api: State<'_, Api>,
    server_url: String,
    token: String,
) -> Result<ApiResult, String> {
    let (server, result) = try_connect(&server_url, &token, |connection| {
        secrets::save(secrets::SERVICE, connection)
    })
    .await?;
    if let Some(server) = server {
        *api.lock() = Some(Arc::new(server));
        tray::set_connected(&app, true);
    }
    Ok(result)
}

/// The saved address, never the token.
#[tauri::command]
pub async fn connection(app: AppHandle, api: State<'_, Api>) -> Result<Option<String>, String> {
    let saved = api
        .server()?
        .map(|server| server.connection.server_url.clone());
    tray::set_connected(&app, saved.is_some());
    Ok(saved)
}

#[tauri::command]
pub async fn sticky_get(
    api: State<'_, Api>,
    if_none_match: Option<u64>,
) -> Result<ApiResult, String> {
    Ok(api.connected()?.get(if_none_match).await)
}

#[tauri::command]
pub async fn sticky_put(
    api: State<'_, Api>,
    content: String,
    base_version: u64,
) -> Result<ApiResult, String> {
    Ok(api.connected()?.put(&content, base_version).await)
}

/// The list of notes, for the colour of the main note.
#[tauri::command]
pub async fn sticky_list(
    api: State<'_, Api>,
    if_none_match: Option<String>,
) -> Result<ApiResult, String> {
    let etag = if_none_match.as_deref().map(check_etag).transpose()?;
    Ok(api.connected()?.list(etag).await)
}

/// Sets the colour of the main note (Andy spec 13.7).
#[tauri::command]
pub async fn sticky_color(api: State<'_, Api>, color: String) -> Result<ApiResult, String> {
    let color = check_color(&color)?;
    Ok(api.connected()?.set_color(color).await)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use tauri::async_runtime::block_on;

    use super::*;

    const TOKEN: &str = "test-token-0123456789abcdefghij-0123";

    /// A server that answers one request with `reply` and hands back what it was sent.
    fn answer(reply: String) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let received = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut request = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                let end = line == "\r\n";
                request.push_str(&line);
                if end {
                    break;
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            request.push_str(&String::from_utf8(body).unwrap());
            reader.into_inner().write_all(reply.as_bytes()).unwrap();
            request
        });
        (address, received)
    }

    fn reply(status: &str, headers: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// What `try_connect` saved, and the status it reported.
    fn connect_to(reply: String) -> (Option<String>, u16) {
        let (address, received) = answer(reply);
        let mut saved = None;
        let (server, result) = block_on(try_connect(&address, TOKEN, |connection| {
            saved = Some(connection.server_url.clone());
            Ok(())
        }))
        .unwrap();
        received.join().unwrap();
        assert_eq!(server.is_some(), saved.is_some());
        (saved, result.status)
    }

    #[test]
    fn only_an_origin_with_https_or_the_local_server_is_accepted() {
        for (input, saved) in [
            ("https://example.org", "https://example.org"),
            ("  https://Example.org/  ", "https://example.org"),
            ("https://example.org:8443", "https://example.org:8443"),
            ("http://127.0.0.1:8099", "http://127.0.0.1:8099"),
        ] {
            assert_eq!(check_address(input).as_deref(), Ok(saved), "{input}");
        }
        for input in [
            "",
            "example.org",
            "http://example.org",
            "http://localhost:8099",
            "http://127.0.0.1.example.org",
            "ftp://example.org",
            "file:///c:/note",
            "https://user@example.org",
            "https://user:pw@example.org",
            "https://example.org/sticky",
            "https://example.org/?a=1",
            "https://example.org/#x",
        ] {
            assert!(check_address(input).is_err(), "{input}");
        }
    }

    #[test]
    fn a_token_is_trimmed_and_has_no_spaces() {
        assert_eq!(check_token(" abc-_123\n").as_deref(), Ok("abc-_123"));
        for input in ["", "   ", "two words", "line\nbreak", "tiếng"] {
            assert!(check_token(input).is_err(), "{input:?}");
        }
    }

    #[test]
    fn a_note_is_saved_as_the_connection() {
        let note = r#"{"content":"hello","version":7}"#;
        let (saved, status) = connect_to(reply("200 OK", "", note));
        assert!(saved.is_some_and(|url| url.starts_with("http://127.0.0.1:")));
        assert_eq!(status, 200);
    }

    #[test]
    fn nothing_is_saved_unless_the_reply_is_the_note() {
        for (status_line, body, status) in [
            ("401 Unauthorized", r#"{"error":"unauthorized"}"#, 401),
            ("200 OK", "<html>Sign in to this network</html>", 200),
            ("200 OK", r#"{"content":"hello"}"#, 200),
            ("502 Bad Gateway", "<html></html>", 502),
        ] {
            assert_eq!(
                connect_to(reply(status_line, "", body)),
                (None, status),
                "{body}"
            );
        }
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let moved = reply("302 Found", "Location: http://127.0.0.1:9/\r\n", "");
        assert_eq!(connect_to(moved), (None, 302));
    }

    #[test]
    fn a_request_carries_the_token_and_the_version_seen() {
        let (address, received) = answer(reply("304 Not Modified", "", ""));
        let server = Server::new(&address, TOKEN).unwrap();
        let result = block_on(server.get(Some(7)));
        assert_eq!(result.status, 304);
        assert!(result.body.is_none());
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.starts_with("get /api/sticky http/1.1"));
        assert!(request.contains(&format!("authorization: bearer {TOKEN}")));
        assert!(request.contains("if-none-match: \"7\""));
    }

    #[test]
    fn a_save_sends_the_text_its_base_and_the_device() {
        let (address, received) = answer(reply("429 Too Many Requests", "Retry-After: 90\r\n", ""));
        let server = Server::new(&address, TOKEN).unwrap();
        let result = block_on(server.put("Tiếng Việt\nline 2", 3));
        assert_eq!((result.status, result.retry_after), (429, Some(90)));
        let request = received.join().unwrap();
        assert!(request.starts_with("PUT /api/sticky HTTP/1.1"));
        let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["content"], "Tiếng Việt\nline 2");
        assert_eq!(body["base_version"], 3);
        assert!(body["device"] == "windows" || body["device"] == "mac");
    }

    #[test]
    fn a_color_is_one_to_twenty_lowercase_letters() {
        for name in ["blue", "darkblue", "a", "abcdefghijklmnopqrst"] {
            assert_eq!(check_color(name), Ok(name));
        }
        for name in [
            "",
            "Blue",
            "dark-blue",
            "blue2",
            "dark blue",
            "blue\n",
            "abcdefghijklmnopqrstu",
            "bleu\u{e9}",
        ] {
            assert!(check_color(name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn an_etag_is_sent_back_as_it_came() {
        for etag in ["\"3f9a\"", "W/\"3f9a\"", "abc"] {
            assert_eq!(check_etag(etag), Ok(etag));
        }
        for etag in ["", "two words", "line\nbreak", &"x".repeat(201)] {
            assert!(check_etag(etag).is_err(), "{etag:?}");
        }
    }

    #[test]
    fn the_list_is_asked_with_the_etag_it_gave() {
        let body = r#"{"notes":[{"uid":"main","color":null}]}"#;
        let (address, received) = answer(reply("200 OK", "ETag: \"3f9a\"\r\n", body));
        let server = Server::new(&address, TOKEN).unwrap();
        let first = block_on(server.list(None));
        assert_eq!(
            (first.status, first.etag.as_deref()),
            (200, Some("\"3f9a\""))
        );
        assert!(first.body.is_some_and(|body| body["notes"].is_array()));
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.starts_with("get /api/sticky/notes http/1.1"));
        assert!(request.contains(&format!("authorization: bearer {TOKEN}")));
        assert!(!request.contains("if-none-match"));

        let (address, received) = answer(reply("304 Not Modified", "", ""));
        let server = Server::new(&address, TOKEN).unwrap();
        assert_eq!(block_on(server.list(Some("\"3f9a\""))).status, 304);
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.contains("if-none-match: \"3f9a\""));
    }

    #[test]
    fn a_color_is_patched_onto_the_main_note_only() {
        let (address, received) = answer(reply("200 OK", "", r#"{"color":"pink"}"#));
        let server = Server::new(&address, TOKEN).unwrap();
        let result = block_on(server.set_color("pink"));
        assert_eq!(result.status, 200);
        let request = received.join().unwrap();
        assert!(request.starts_with("PATCH /api/sticky/notes/main HTTP/1.1"));
        assert!(request.to_ascii_lowercase().contains(&format!(
            "authorization: bearer {}",
            TOKEN.to_ascii_lowercase()
        )));
        let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body, json!({ "color": "pink" }));
    }

    #[test]
    fn no_answer_is_status_zero() {
        // Bound and dropped at once, so that nothing is listening there.
        let address = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let server = Server::new(&address, TOKEN).unwrap();
        assert_eq!(block_on(server.get(None)).status, 0);
    }

    /// Needs a local Andy (technical design, section 9), never the real one: it saves.
    #[test]
    #[ignore = "needs a local Andy: set STICKY_TEST_URL and STICKY_TEST_TOKEN"]
    fn against_a_local_andy() {
        let address = std::env::var("STICKY_TEST_URL").unwrap();
        let token = std::env::var("STICKY_TEST_TOKEN").unwrap();
        assert!(address.starts_with("http://127.0.0.1:"), "local only");
        let nothing = |_: &Connection| Ok(());

        let (none, refused) = block_on(try_connect(&address, TOKEN, nothing)).unwrap();
        assert!(none.is_none());
        assert_eq!(refused.status, 401);

        let (server, found) = block_on(try_connect(&address, &token, nothing)).unwrap();
        let server = server.expect("the token is accepted");
        let version = found.body.unwrap()["version"].as_u64().unwrap();
        assert_eq!(block_on(server.get(Some(version))).status, 304);

        let text = format!("from the desktop app, after version {version}\r\nTiếng Việt 📝");
        let saved = block_on(server.put(&text, version)).body.unwrap();
        assert_eq!(saved["conflict"], false);
        let note = block_on(server.get(Some(version))).body.unwrap();
        assert_eq!(note["content"], text.replace("\r\n", "\n"));
        assert_eq!(note["version"], version + 1);

        // The same base again is now out of date.
        let stale = block_on(server.put("written over it", version))
            .body
            .unwrap();
        assert_eq!(stale["conflict"], true);
        assert!(stale["backup_id"].is_u64());

        // The colour of the main note: in the list, set by PATCH, and not an edit.
        let before = block_on(server.get(None)).body.unwrap();
        let listed = block_on(server.list(None));
        let etag = listed.etag.clone().expect("the list has an ETag");
        let main = |result: &ApiResult| {
            let notes = result.body.as_ref().unwrap()["notes"].as_array().unwrap();
            notes
                .iter()
                .find(|note| note["uid"] == "main")
                .unwrap()
                .clone()
        };
        assert!(main(&listed).get("color").is_some(), "Andy v1.3 or newer");
        assert_eq!(block_on(server.list(Some(&etag))).status, 304);
        let other = if main(&listed)["color"] == "pink" {
            "green"
        } else {
            "pink"
        };
        let set = block_on(server.set_color(other));
        assert_eq!(
            (set.status, set.body.unwrap()["color"].clone()),
            (200, other.into())
        );
        let after = block_on(server.list(Some(&etag)));
        assert_eq!(after.status, 200, "a new color is a new ETag");
        assert_eq!(main(&after)["color"], other);
        let note = block_on(server.get(None)).body.unwrap();
        assert_eq!(note["version"], before["version"], "not an edit");
        assert_eq!(note["updated_at"], before["updated_at"]);
    }
}
