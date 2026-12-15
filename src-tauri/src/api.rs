//! Every request to Andy. The UI asks for a call and gets the reply; it never sees the
//! saved token, and cannot change where it is sent.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use reqwest::header::{ETAG, IF_NONE_MATCH, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::async_runtime::Mutex as AsyncMutex;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use url::Url;

use crate::notes::{self, Kind};
use crate::notes_list;
use crate::pace::{self, Caller, Wait};
use crate::secrets::{self, Connection};

const TIMEOUT: Duration = Duration::from_secs(10);
/// The list of notes, and below it each note by its uid.
const NOTES: &str = "/api/sticky/notes";
/// What Andy calls this computer.
pub const DEVICE: &str = if cfg!(target_os = "macos") {
    "mac"
} else {
    "windows"
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResult {
    /// 0 for a network error or a timeout.
    pub status: u16,
    pub retry_after: Option<u64>,
    /// The `ETag` header exactly as it came: an opaque string, sent back unchanged.
    pub etag: Option<String>,
    /// `None` when the reply is not a JSON object.
    pub body: Option<Map<String, Value>>,
    /// The wait `X-Poll-Seconds` asked for, if the reply had one. Rust's timer only.
    #[serde(skip)]
    pub poll: Option<Duration>,
}

impl ApiResult {
    fn without_sending(status: u16, retry_after: Option<u64>) -> Self {
        ApiResult {
            status,
            retry_after,
            etag: None,
            body: None,
            poll: None,
        }
    }

    /// True when the reply is Andy's list, not only a `200` from something else.
    fn is_list(&self) -> bool {
        self.status == 200
            && self
                .body
                .as_ref()
                .is_some_and(|body| body.get("notes").is_some_and(Value::is_array))
    }

    /// A reply that shows the token works: the server took it and answered.
    fn succeeded(&self) -> bool {
        matches!(self.status, 200..=299 | 304)
    }
}

/// The address as it is saved: an origin, `https` or the local test server.
pub fn check_address(input: &str) -> Result<String, String> {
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
    /// Said with every request.
    caller: Arc<Caller>,
}

impl Server {
    fn new(server_url: &str, token: &str, caller: Arc<Caller>) -> Result<Self, String> {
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
            caller,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.connection.server_url)
    }

    fn note_url(&self, uid: &str) -> String {
        self.url(&format!("{NOTES}/{uid}"))
    }

    async fn get(&self, uid: &str, if_none_match: Option<u64>) -> ApiResult {
        let mut request = self.http.get(self.note_url(uid));
        if let Some(version) = if_none_match {
            request = request.header(IF_NONE_MATCH, format!("\"{version}\""));
        }
        self.send(request).await
    }

    /// `kind` counts only when this save creates the note (Andy spec 13.8).
    async fn put(&self, uid: &str, content: &str, base_version: u64, kind: Kind) -> ApiResult {
        let body = json!({
            "content": content,
            "base_version": base_version,
            "device": DEVICE,
            "kind": kind.name(),
        });
        self.send(self.http.put(self.note_url(uid)).json(&body))
            .await
    }

    /// A soft delete: Andy keeps the note, and it can be restored on the web page.
    async fn delete(&self, uid: &str) -> ApiResult {
        self.send(self.http.delete(self.note_url(uid))).await
    }

    /// The notes not deleted. `if_none_match` is the `ETag` of the last list, as it came.
    async fn list(&self, if_none_match: Option<&str>) -> ApiResult {
        let mut request = self.http.get(self.url(NOTES));
        if let Some(etag) = if_none_match {
            request = request.header(IF_NONE_MATCH, etag);
        }
        self.send(request).await
    }

    /// Sets a note's colour. A colour change is not an edit: Andy keeps the note's version,
    /// time and device, so it needs no base version.
    async fn set_color(&self, uid: &str, color: &str) -> ApiResult {
        self.send(
            self.http
                .patch(self.note_url(uid))
                .json(&json!({ "color": color })),
        )
        .await
    }

    async fn send(&self, request: RequestBuilder) -> ApiResult {
        let mut request = request
            .bearer_auth(&self.connection.token)
            .header("X-Client", self.caller.id());
        let active = self.caller.owed();
        if active.is_some() {
            request = request.header("X-Active", "1");
        }
        let Ok(response) = request.send().await else {
            return ApiResult::without_sending(0, None);
        };
        let status = response.status().as_u16();
        // A rejected token, a lockout or a server that is restarting has not noted it.
        if let Some(told) = active
            && !matches!(status, 401 | 429 | 500..)
        {
            self.caller.heard(told);
        }
        let poll = response
            .headers()
            .get("x-poll-seconds")
            .map(|value| pace::wait_of(value.to_str().unwrap_or_default()));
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
            poll,
        }
    }
}

/// Tries the address and token. The connection is saved only when the reply is Andy's list,
/// so an Andy without several notes is refused.
async fn try_connect(
    server_url: &str,
    token: &str,
    caller: Arc<Caller>,
    save: impl FnOnce(&Connection) -> Result<(), String>,
) -> Result<(Option<Server>, ApiResult), String> {
    let server = Server::new(server_url, token, caller)?;
    let result = server.list(None).await;
    if !result.is_list() {
        return Ok((None, result));
    }
    save(&server.connection)?;
    Ok((Some(server), result))
}

/// What every window shares about the token, because wrong tries lock the API for everyone
/// (technical design 15.4).
#[derive(Default)]
struct Rules {
    /// A `401` came: nothing is sent until a connection is made.
    signed_out: bool,
    /// A `429` came: nothing is sent until then.
    locked_until: Option<Instant>,
    /// A request has succeeded since the start, so the token is known to work.
    proven: bool,
}

impl Rules {
    /// The reply to give without sending anything, if the token must not be tried now.
    fn refuse(&mut self, now: Instant) -> Option<ApiResult> {
        if self.signed_out {
            return Some(ApiResult::without_sending(401, None));
        }
        if let Some(until) = self.locked_until {
            if until > now {
                let left = (until - now).as_secs() + 1;
                return Some(ApiResult::without_sending(429, Some(left)));
            }
            self.locked_until = None;
        }
        None
    }

    fn learn(&mut self, result: &ApiResult, now: Instant) {
        match result.status {
            401 => self.signed_out = true,
            429 => {
                let wait = result.retry_after.unwrap_or(60);
                self.locked_until = Some(now + Duration::from_secs(wait));
            }
            _ if result.succeeded() => self.proven = true,
            _ => {}
        }
    }

    /// A connection was just made: the token works.
    fn connected(&mut self) {
        *self = Rules {
            proven: true,
            ..Rules::default()
        };
    }
}

/// What is known about the saved connection. The keychain is read once and the outcome is
/// kept, a refusal included: on macOS each read can raise a prompt, and a refused one would
/// otherwise come back at every poll of every window.
#[derive(Default)]
enum Saved {
    #[default]
    Unread,
    /// The keychain holds no connection.
    Nothing,
    Server(Arc<Server>),
    /// The keychain could not be read, or what it holds is not usable. Kept until a
    /// successful `connect` or the next start.
    Unusable(String),
}

/// The connection in use, read from the keychain once.
#[derive(Default)]
pub struct Api {
    current: Mutex<Saved>,
    rules: Mutex<Rules>,
    /// Held while the token is still unproven, so that a revoked one is tried once.
    one_at_a_time: AsyncMutex<()>,
    /// This computer, as Andy is told of it.
    caller: Arc<Caller>,
    /// How long until the list is asked again.
    wait: Wait,
}

impl Api {
    /// `client` is this computer's id, made once and kept in the settings.
    pub fn new(client: String) -> Self {
        Api {
            caller: Arc::new(Caller::new(client)),
            ..Api::default()
        }
    }

    pub fn caller(&self) -> &Caller {
        &self.caller
    }

    pub fn wait(&self) -> &Wait {
        &self.wait
    }

    fn lock(&self) -> MutexGuard<'_, Saved> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rules(&self) -> MutexGuard<'_, Rules> {
        self.rules.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn server(&self) -> Result<Option<Arc<Server>>, String> {
        self.server_from(|| secrets::load(&secrets::service()))
    }

    /// `load` runs at most once, however many windows ask at the same time: the lock is held
    /// while it runs, so the others wait for its outcome instead of asking the keychain too.
    fn server_from(
        &self,
        load: impl FnOnce() -> Result<Option<Connection>, String>,
    ) -> Result<Option<Arc<Server>>, String> {
        let mut current = self.lock();
        if matches!(*current, Saved::Unread) {
            *current = match load().and_then(|saved| {
                saved
                    .map(|saved| {
                        let caller = self.caller.clone();
                        Server::new(&saved.server_url, &saved.token, caller).map(Arc::new)
                    })
                    .transpose()
            }) {
                Ok(Some(server)) => Saved::Server(server),
                Ok(None) => Saved::Nothing,
                Err(error) => Saved::Unusable(error),
            };
        }
        match &*current {
            Saved::Server(server) => Ok(Some(server.clone())),
            Saved::Unusable(error) => Err(error.clone()),
            Saved::Unread | Saved::Nothing => Ok(None),
        }
    }

    fn connected(&self) -> Result<Arc<Server>, String> {
        self.server()?.ok_or_else(|| "not connected".to_string())
    }

    /// The saved address, never the token.
    pub fn server_url(&self) -> Result<String, String> {
        Ok(self.connected()?.connection.server_url.clone())
    }

    /// Sends one request under the shared rules: after a `401` or `429` it answers the same
    /// without sending, and until one request has succeeded it sends one at a time.
    async fn call<'a, F, Fut>(&'a self, request: F) -> Result<ApiResult, String>
    where
        F: FnOnce(Arc<Server>) -> Fut,
        Fut: std::future::Future<Output = ApiResult> + 'a,
    {
        let server = self.connected()?;
        let unproven = !self.rules().proven;
        let _turn = if unproven {
            Some(self.one_at_a_time.lock().await)
        } else {
            None
        };
        if let Some(refused) = self.rules().refuse(Instant::now()) {
            return Ok(refused);
        }
        let result = request(server).await;
        self.rules().learn(&result, Instant::now());
        // After trouble the next round is no further off than it used to be, so that what
        // waits for one (a colour, an X-Active that was not answered) is soon tried again. A
        // note that is gone is not trouble, and Andy says no wait with it.
        if !result.succeeded() && !matches!(result.status, 404 | 410) {
            self.wait.shorten(pace::DEFAULT);
        }
        Ok(result)
    }

    pub async fn get(&self, uid: &str, if_none_match: Option<u64>) -> Result<ApiResult, String> {
        let result = self
            .call(|server| async move { server.get(uid, if_none_match).await })
            .await?;
        // A note's reply can cut the wait, and never lengthens it.
        if result.succeeded() {
            self.wait.shorten(result.poll.unwrap_or(pace::DEFAULT));
        }
        Ok(result)
    }

    pub async fn put(
        &self,
        uid: &str,
        content: &str,
        base: u64,
        kind: Kind,
    ) -> Result<ApiResult, String> {
        self.call(|server| async move { server.put(uid, content, base, kind).await })
            .await
    }

    pub async fn delete(&self, uid: &str) -> Result<ApiResult, String> {
        self.call(|server| async move { server.delete(uid).await })
            .await
    }

    pub async fn list(&self, if_none_match: Option<&str>) -> Result<ApiResult, String> {
        let result = self
            .call(|server| async move { server.list(if_none_match).await })
            .await;
        // The next wait runs from this reply. With no wait in it, the old 30 seconds.
        let asked = result.as_ref().ok().and_then(|result| result.poll);
        self.wait.set(asked.unwrap_or(pace::DEFAULT));
        result
    }

    pub async fn set_color(&self, uid: &str, color: &str) -> Result<ApiResult, String> {
        let color = check_color(color)?;
        self.call(|server| async move { server.set_color(uid, color).await })
            .await
    }
}

/// The uid of the note this window shows. A window never names its note.
fn uid_of(window: &WebviewWindow) -> Result<&str, String> {
    notes::uid_of(window.label()).ok_or_else(|| "this window has no note".to_string())
}

/// Tries an address and token, saves them when Andy's list comes back, and tells the app that
/// the connection changed. Returns the list's reply.
#[tauri::command]
pub async fn connect(
    app: AppHandle,
    api: State<'_, Api>,
    server_url: String,
    token: String,
) -> Result<ApiResult, String> {
    let before = api
        .server()
        .ok()
        .flatten()
        .map(|s| s.connection.server_url.clone());
    let caller = api.caller.clone();
    let (server, result) = try_connect(&server_url, &token, caller, |connection| {
        secrets::save(&secrets::service(), connection)
    })
    .await?;
    if let Some(server) = server {
        let after = server.connection.server_url.clone();
        *api.lock() = Saved::Server(Arc::new(server));
        api.rules().connected();
        crate::notes_list::connection_changed(&app, before.as_deref(), &after);
    }
    Ok(result)
}

/// The saved address, never the token.
#[tauri::command]
pub async fn connection(api: State<'_, Api>) -> Result<Option<String>, String> {
    Ok(api
        .server()?
        .map(|server| server.connection.server_url.clone()))
}

#[tauri::command]
pub async fn sticky_get(
    window: WebviewWindow,
    api: State<'_, Api>,
    if_none_match: Option<u64>,
) -> Result<ApiResult, String> {
    api.get(uid_of(&window)?, if_none_match).await
}

#[tauri::command]
pub async fn sticky_put(
    window: WebviewWindow,
    api: State<'_, Api>,
    content: String,
    base_version: u64,
) -> Result<ApiResult, String> {
    let uid = uid_of(&window)?;
    let app = window.app_handle();
    let kind = notes_list::kind_of(app, uid);
    let result = api.put(uid, &content, base_version, kind).await?;
    notes_list::saved(app, uid, &content, kind, &result);
    Ok(result)
}

/// Deletes the window's own note, except the main one.
#[tauri::command]
pub async fn sticky_delete(
    window: WebviewWindow,
    api: State<'_, Api>,
) -> Result<ApiResult, String> {
    let uid = uid_of(&window)?;
    if uid == notes::MAIN {
        return Err("the main note cannot be deleted".to_string());
    }
    api.delete(uid).await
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
        let (address, received) = answers(vec![reply]);
        let one = thread::spawn(move || received.join().unwrap().remove(0));
        (address, one)
    }

    /// As `answer`, for one request after another. An empty reply hangs up without one.
    fn answers(replies: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let received = thread::spawn(move || {
            let mut requests = Vec::new();
            for reply in replies {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut request = String::new();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let lower = line.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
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
                requests.push(request);
            }
            requests
        });
        (address, received)
    }

    fn server_at(address: &str) -> Server {
        Server::new(address, TOKEN, Arc::default()).unwrap()
    }

    /// An `Api` that is connected to `address`, as the client `client-1`.
    fn connected(address: &str) -> Api {
        let api = Api::new("client-1".to_owned());
        let server = Server::new(address, TOKEN, api.caller.clone()).unwrap();
        *api.lock() = Saved::Server(Arc::new(server));
        api
    }

    fn says_active(request: &str) -> bool {
        request.to_ascii_lowercase().contains("x-active: 1\r\n")
    }

    /// Whole seconds until the list is due, rounded up.
    fn due_in(api: &Api) -> u64 {
        let left = api.wait.due().saturating_duration_since(Instant::now());
        left.as_secs_f64().ceil() as u64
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
        let caller = Arc::new(Caller::new("client-1".to_owned()));
        let (server, result) = block_on(try_connect(&address, TOKEN, caller, |connection| {
            saved = Some(connection.server_url.clone());
            Ok(())
        }))
        .unwrap();
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.contains("x-client: client-1\r\n"), "{request}");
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
    fn the_list_is_saved_as_the_connection() {
        let list = r#"{"notes":[{"uid":"main","title":"hi","version":7}]}"#;
        let (saved, status) = connect_to(reply("200 OK", "", list));
        assert!(saved.is_some_and(|url| url.starts_with("http://127.0.0.1:")));
        assert_eq!(status, 200);
    }

    #[test]
    fn nothing_is_saved_unless_the_reply_is_the_list() {
        for (status_line, body, status) in [
            ("401 Unauthorized", r#"{"error":"unauthorized"}"#, 401),
            ("200 OK", "<html>Sign in to this network</html>", 200),
            // The one-note reply of an Andy without several notes.
            ("200 OK", r#"{"content":"hello","version":7}"#, 200),
            ("200 OK", r#"{"notes":"none"}"#, 200),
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
        let server = server_at(&address);
        let result = block_on(server.get("main", Some(7)));
        assert_eq!(result.status, 304);
        assert!(result.body.is_none());
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.starts_with("get /api/sticky/notes/main http/1.1"));
        assert!(request.contains(&format!("authorization: bearer {TOKEN}")));
        assert!(request.contains("if-none-match: \"7\""));
    }

    #[test]
    fn a_save_sends_the_text_its_base_and_the_device() {
        let (address, received) = answer(reply("429 Too Many Requests", "Retry-After: 90\r\n", ""));
        let server = server_at(&address);
        let result = block_on(server.put("abc-1", "Tiếng Việt\nline 2", 3, Kind::Focus));
        assert_eq!((result.status, result.retry_after), (429, Some(90)));
        let request = received.join().unwrap();
        assert!(request.starts_with("PUT /api/sticky/notes/abc-1 HTTP/1.1"));
        let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["content"], "Tiếng Việt\nline 2");
        assert_eq!(body["base_version"], 3);
        assert!(body["device"] == "windows" || body["device"] == "mac");
        assert_eq!(body["kind"], "focus");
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
    fn the_list_is_asked_with_the_etag_it_gave() {
        let body = r#"{"notes":[{"uid":"main","color":null}]}"#;
        let (address, received) = answer(reply("200 OK", "ETag: \"3f9a\"\r\n", body));
        let server = server_at(&address);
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
        let server = server_at(&address);
        assert_eq!(block_on(server.list(Some("\"3f9a\""))).status, 304);
        let request = received.join().unwrap().to_ascii_lowercase();
        assert!(request.contains("if-none-match: \"3f9a\""));
    }

    #[test]
    fn a_color_is_patched_onto_one_note() {
        let (address, received) = answer(reply("200 OK", "", r#"{"color":"pink"}"#));
        let server = server_at(&address);
        let result = block_on(server.set_color("main", "pink"));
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
        let server = server_at(&address);
        assert_eq!(block_on(server.get("main", None)).status, 0);
    }

    /// Needs a local Andy (technical design, section 9), never the real one: it saves.
    #[test]
    #[ignore = "needs a local Andy: set STICKY_TEST_URL and STICKY_TEST_TOKEN"]
    fn against_a_local_andy() {
        let address = std::env::var("STICKY_TEST_URL").unwrap();
        let token = std::env::var("STICKY_TEST_TOKEN").unwrap();
        assert!(address.starts_with("http://127.0.0.1:"), "local only");
        let nothing = |_: &Connection| Ok(());

        let caller = |id: &str| Arc::new(Caller::new(id.to_owned()));
        let here = caller("desk-notes-test-here");
        let (none, refused) =
            block_on(try_connect(&address, TOKEN, here.clone(), nothing)).unwrap();
        assert!(none.is_none());
        assert_eq!(refused.status, 401);

        let (server, listed) =
            block_on(try_connect(&address, &token, here.clone(), nothing)).unwrap();
        let server = server.expect("the token is accepted");
        assert!(listed.is_list());
        // Andy heard that a window here became active, and no other device is in use.
        assert_eq!(here.owed(), None);
        let quiet = Some(Duration::from_secs(300));
        assert_eq!(listed.poll, quiet, "Andy v1.5 or newer, freshly started");
        let found = block_on(server.get("main", None));
        let version = found.body.unwrap()["version"].as_u64().unwrap();
        assert_eq!(block_on(server.get("main", Some(version))).status, 304);

        let text = format!("from the desktop app, after version {version}\r\nTiếng Việt 📝");
        let saved = block_on(server.put("main", &text, version, Kind::Note))
            .body
            .unwrap();
        assert_eq!(saved["conflict"], false);
        let note = block_on(server.get("main", Some(version))).body.unwrap();
        assert_eq!(note["content"], text.replace("\r\n", "\n"));
        assert_eq!(note["version"], version + 1);

        // The same base again is now out of date.
        let stale = block_on(server.put("main", "written over it", version, Kind::Note))
            .body
            .unwrap();
        assert_eq!(stale["conflict"], true);
        assert!(stale["backup_id"].is_u64());

        // The colour of the main note: in the list, set by PATCH, and not an edit.
        let before = block_on(server.get("main", None)).body.unwrap();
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
        let set = block_on(server.set_color("main", other));
        assert_eq!(
            (set.status, set.body.unwrap()["color"].clone()),
            (200, other.into())
        );
        let after = block_on(server.list(Some(&etag)));
        assert_eq!(after.status, 200, "a new color is a new ETag");
        assert_eq!(main(&after)["color"], other);
        let note = block_on(server.get("main", None)).body.unwrap();
        assert_eq!(note["version"], before["version"], "not an edit");
        assert_eq!(note["updated_at"], before["updated_at"]);

        // Another note: made by its first save, deleted, and then gone.
        let uid = "desknotes-test-note";
        let made = block_on(server.put(uid, "a second note", 0, Kind::Note))
            .body
            .unwrap();
        assert_eq!(made["version"], 1);
        assert_eq!(block_on(server.set_color(uid, "green")).status, 200);
        assert_eq!(block_on(server.delete(uid)).status, 200);
        let gone = block_on(server.get(uid, None));
        assert_eq!(gone.status, 410);
        assert_eq!(gone.body.unwrap()["error"], "note deleted");
        assert_eq!(
            block_on(server.get("desknotes-never-saved", None)).status,
            404
        );
        assert_eq!(gone.poll, None, "a 410 says no wait");

        // All those writes were this computer's own, so it may still wait.
        assert_eq!(block_on(server.list(None)).poll, quiet);
        assert_eq!(block_on(server.get("main", None)).poll, quiet);
        // Another computer's window becomes active: both are told to check often.
        let there = caller("desk-notes-test-there");
        let other = Server::new(&address, &token, there.clone()).unwrap();
        let busy = Some(Duration::from_secs(30));
        assert_eq!(block_on(other.list(None)).poll, busy, "we wrote");
        assert_eq!(there.owed(), None);
        assert_eq!(block_on(server.list(None)).poll, busy);
        let unchanged = block_on(server.get("main", Some(version + 2)));
        assert_eq!((unchanged.status, unchanged.poll), (304, busy));
    }

    #[test]
    fn a_rejected_token_is_tried_once() {
        let mut rules = Rules::default();
        let now = Instant::now();
        assert!(rules.refuse(now).is_none());
        rules.learn(&ApiResult::without_sending(401, None), now);
        for _ in 0..3 {
            assert_eq!(rules.refuse(now).map(|result| result.status), Some(401));
        }
        // A new connection makes the token worth trying again.
        rules.connected();
        assert!(rules.refuse(now).is_none());
        assert!(rules.proven);
    }

    #[test]
    fn a_lockout_is_waited_out_by_every_window() {
        let mut rules = Rules::default();
        let now = Instant::now();
        rules.learn(&ApiResult::without_sending(429, Some(90)), now);
        let wait = rules.refuse(now + Duration::from_secs(30)).unwrap();
        assert_eq!((wait.status, wait.retry_after), (429, Some(61)));
        assert!(rules.refuse(now + Duration::from_secs(91)).is_none());
    }

    #[test]
    fn the_token_counts_as_proven_after_one_good_reply_only() {
        let mut rules = Rules::default();
        let now = Instant::now();
        for status in [0, 500, 502, 404] {
            rules.learn(&ApiResult::without_sending(status, None), now);
            assert!(!rules.proven, "{status}");
        }
        rules.learn(&ApiResult::without_sending(304, None), now);
        assert!(rules.proven);
    }

    #[test]
    fn every_request_says_who_is_calling() {
        let ok = reply("200 OK", "", r#"{"version":1,"notes":[]}"#);
        let (address, received) = answers(vec![ok; 5]);
        let api = connected(&address);
        block_on(async {
            api.list(None).await.unwrap();
            api.get("main", None).await.unwrap();
            api.put("a-1", "text", 0, Kind::Note).await.unwrap();
            api.set_color("a-1", "pink").await.unwrap();
            api.delete("a-1").await.unwrap();
        });
        let requests = received.join().unwrap();
        for (request, method) in requests
            .iter()
            .zip(["GET", "GET", "PUT", "PATCH", "DELETE"])
        {
            assert!(request.starts_with(method), "{request}");
            let lower = request.to_ascii_lowercase();
            assert!(lower.contains("x-client: client-1\r\n"), "{request}");
        }
    }

    #[test]
    fn x_active_is_said_until_a_request_with_it_is_answered() {
        let replies = vec![
            String::new(),
            reply("502 Bad Gateway", "", ""),
            reply("429 Too Many Requests", "", ""),
            reply("401 Unauthorized", "", ""),
            reply("200 OK", "", "{}"),
            reply("304 Not Modified", "", ""),
            reply("404 Not Found", "", ""),
            reply("304 Not Modified", "", ""),
        ];
        let (address, received) = answers(replies);
        let server = server_at(&address);
        for status in [0, 502, 429, 401, 200, 304] {
            assert_eq!(block_on(server.get("main", None)).status, status);
        }
        // A window becomes active again. A `404` is an answer too.
        server.caller.activated();
        for status in [404, 304] {
            assert_eq!(block_on(server.get("main", None)).status, status);
        }
        let said: Vec<_> = received
            .join()
            .unwrap()
            .iter()
            .map(|r| says_active(r))
            .collect();
        assert_eq!(said, [true, true, true, true, true, false, true, false]);
    }

    #[test]
    fn the_list_is_due_when_its_reply_says() {
        let replies = vec![
            reply("200 OK", "X-Poll-Seconds: 300\r\n", r#"{"notes":[]}"#),
            reply("304 Not Modified", "X-Poll-Seconds: 30\r\n", ""),
            // An Andy from before 13.9.
            reply("304 Not Modified", "", ""),
            reply("304 Not Modified", "X-Poll-Seconds: 5\r\n", ""),
            String::new(),
        ];
        let (address, received) = answers(replies);
        let api = connected(&address);
        for seconds in [300, 30, 30, 15, 30] {
            block_on(api.list(None)).unwrap();
            assert_eq!(due_in(&api), seconds);
        }
        received.join().unwrap();
    }

    #[test]
    fn a_shorter_wait_in_a_note_reply_cuts_the_running_one() {
        let replies = vec![
            reply(
                "200 OK",
                "X-Poll-Seconds: 30\r\n",
                r#"{"content":"","version":1}"#,
            ),
            reply("304 Not Modified", "X-Poll-Seconds: 300\r\n", ""),
            // Gone, which says nothing about how often to check.
            reply("404 Not Found", "", r#"{"error":"no such note"}"#),
            reply("410 Gone", "", r#"{"error":"note deleted"}"#),
            // An Andy from before 13.9.
            reply("304 Not Modified", "", ""),
            // Trouble with a save.
            reply("502 Bad Gateway", "", ""),
        ];
        let (address, received) = answers(replies);
        let api = connected(&address);
        let quiet = || api.wait.set(Duration::from_secs(300));
        let read = || block_on(api.get("main", None)).unwrap();

        quiet();
        read();
        assert_eq!(due_in(&api), 30);
        read();
        assert_eq!(due_in(&api), 30, "a longer wait waits for the list's reply");
        quiet();
        read();
        read();
        assert_eq!(due_in(&api), 300);
        read();
        assert_eq!(due_in(&api), 30);
        quiet();
        block_on(api.put("main", "text", 1, Kind::Note)).unwrap();
        assert_eq!(due_in(&api), 30);
        received.join().unwrap();
    }

    fn saved() -> Connection {
        Connection {
            server_url: "http://127.0.0.1:8099".into(),
            token: TOKEN.into(),
        }
    }

    #[test]
    fn the_keychain_is_read_once() {
        let api = Api::default();
        let reads = std::cell::Cell::new(0);
        let load = || {
            reads.set(reads.get() + 1);
            Ok(Some(saved()))
        };
        for _ in 0..3 {
            let server = api.server_from(load).unwrap().expect("a connection");
            assert_eq!(server.connection.server_url, "http://127.0.0.1:8099");
        }
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn a_refused_keychain_is_not_asked_again() {
        let api = Api::default();
        let reads = std::cell::Cell::new(0);
        for _ in 0..3 {
            let outcome = api.server_from(|| {
                reads.set(reads.get() + 1);
                Err("keychain: access denied".to_string())
            });
            assert_eq!(outcome.err().as_deref(), Some("keychain: access denied"));
        }
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn no_saved_connection_is_remembered_too() {
        let api = Api::default();
        let reads = std::cell::Cell::new(0);
        for _ in 0..3 {
            let outcome = api.server_from(|| {
                reads.set(reads.get() + 1);
                Ok(None)
            });
            assert!(outcome.unwrap().is_none());
        }
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn a_saved_address_that_fails_the_rules_is_unusable_not_retried() {
        let api = Api::default();
        let reads = std::cell::Cell::new(0);
        for _ in 0..2 {
            let outcome = api.server_from(|| {
                reads.set(reads.get() + 1);
                Ok(Some(Connection {
                    server_url: "http://example.com".into(),
                    token: TOKEN.into(),
                }))
            });
            assert!(outcome.is_err());
        }
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn a_connection_made_after_a_refusal_replaces_it() {
        let api = Api::default();
        assert!(api.server_from(|| Err("keychain: denied".into())).is_err());
        // What `connect` does once the new address and token are accepted.
        let server = server_at("http://127.0.0.1:8099");
        *api.lock() = Saved::Server(Arc::new(server));
        let found = api.server_from(|| panic!("must not read")).unwrap();
        assert!(found.is_some());
    }
}
