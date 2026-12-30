# Desktop Toolkit: Technical Design

**Status:** build steps 1 to 7 done, v0.8.0 released on 2026-12-28; v0.3.0 installed and tried on a Mac (a few Mac checks are open, section 13); several notes and snapping built (section 15); Focus: built (section 16); screen capture (section 17) built, released in 0.6.0; a third kind of note, Reminder (section 19), built, released in 0.7.0; screen recording (section 21) built, released in 0.7.0 · **Last updated:** 2026-12-27

Related: [functional spec](01-functional-spec.md) · [Andy sticky spec](03-andy-spec.md)

**Which document wins:** for the server and its API, the Andy spec (sections 4 and 5, and 13 for multiple notes). For the desktop app, this document, where it differs from section 12 of the Andy spec (the differences are listed in section 12 below).

---

## 1. Stack

**Tauri 2** with a web UI in TypeScript (plain Vite, no framework) and a small Rust side.

| Alternative | Why not |
|---|---|
| Electron | Much heavier for a window that stays open all day |
| Flutter, or separate native apps | Rewrites the typing helpers, or means two codebases |
| The web page in a browser window | No dependable always-on-top, 7-day sign-in, no offline start |

Versions, latest stable on 2026-12-10:

| Part | Version | Notes |
|---|---|---|
| Node (build only) | 26 LTS; 24 LTS also works | Node 20 reached end of life in April 2026 |
| Rust (build only) | current stable, at least 1.94 | the minimum set in `Cargo.toml` |
| `@codemirror/view`, `state`, `commands` | 6.44, 6.7, 6.11 | the typing box of a Note |
| `tauri`, `tauri-build` | 2.13, 2.8 | Stay on 2: 3.0 is still alpha |
| `tauri-plugin-window-state` | 2.5 | |
| `tauri-plugin-autostart` | 2.7 | and `@tauri-apps/plugin-autostart` 2.7 |
| `tauri-plugin-single-instance` | 2.5 | |
| `tauri-plugin-opener` | 2.7 | used from Rust only, for `open_web` and `open_releases` |
| `keyring` | 4.2 | default features cover Windows and macOS |
| `reqwest` | 0.13 | with `json`; TLS is on by default |
| `serde`, `serde_json`, `url` | 1, 1, 2 | |
| `@tauri-apps/cli`, `@tauri-apps/api` | 2.13 | |
| `vite`, `vitest`, `typescript` | 8.4, 5.1, 7.0 | |

These resolved together, and the Rust set passed `cargo check` on Windows with Rust 1.94.1. The code also builds on macOS in CI. The keychain works on Windows, and on macOS a token was saved to it (2026-12-12). A Mac with no login keychain cannot save it ("A default keychain could not be found") until one is created and made the default.

Memory, measured on Windows at step 1 (empty window): about 150 MB private memory over seven processes. The app's own process is 6 MB; the rest is the WebView2 system web view.

Keeping them current:
- Commit `Cargo.lock` and `package-lock.json`.
- `package.json` declares `"engines": { "node": "^24 || >=26" }`, and `.nvmrc` says `26`.
- CI runs `npm audit` on every check; `cargo audit` is not run yet.

## 2. Architecture

```mermaid
flowchart LR
  subgraph app["Desktop app (one process, one window)"]
    ui["Web UI (TypeScript)<br/>editor, list helpers,<br/>sync engine"]
    rust["Rust side<br/>HTTP, keychain, files,<br/>tray, window"]
    ui <-->|invoke / events| rust
  end
  rust -->|"HTTPS, Bearer token"| andy["Andy /api/sticky"]
  rust --- kc["OS keychain"]
  rust --- files["buffer.json<br/>settings.json"]
  phone["iPhone Safari /sticky"] -->|session cookie| andy
```

HTTP lives in Rust because Andy sends no CORS headers, and because one place then owns the token, the timeout and the address check.

## 3. Repo layout

```
desk-notes/
├── README.md · CHANGELOG.md
├── docs/
├── design/                app icon source (app-icon.svg), rendered PNGs, samples
├── package.json · vite.config.ts · tsconfig.json · index.html
├── src/
│   ├── main.ts            wiring: editor events, timers, status line
│   ├── sync.ts            sync engine; no DOM, no Tauri imports
│   ├── reply.ts           reads the commands' replies; where the cursor goes
│   ├── api.ts             wraps the Rust commands
│   ├── buffer.ts          local copy, one write at a time
│   ├── session.ts         which copy is on screen and whether it can be edited
│   ├── notes.ts           the All notes window: cards, delete, Settings page (the connection, Focus)
│   ├── when.ts            the time or date on a card in All notes
│   ├── restore.ts         a double-click on the header asks for the normal size back
│   ├── options.ts         pin, text size, start at login
│   ├── preferences.ts     settings.json
│   ├── focus-card.ts      what a Focus's card in All notes says
│   ├── color.ts           the palette button, its menu and the note colours
│   ├── dom.ts             finds the page's elements
│   ├── editor.ts          keydown handling for the list helpers, and ticking a checkbox
│   ├── note-editor.ts     the typing box of a Note (CodeMirror), with the heading
│   ├── checkbox.ts        a click on a checkbox; finds it in a textarea
│   ├── sticky-list.d.ts   types for public/sticky-list.js
│   ├── sticky-focus.d.ts  types for public/sticky-focus.js
│   ├── focus.ts           the showing and editing views of a Focus
│   ├── task-form.ts       the one-line box of + Focus
│   ├── tasks.ts           the tasks of a Focus, one for each card; no DOM
│   ├── cards.ts           draws the task with the clock and the list of the others
│   ├── chime.ts           the sounds for a done task and for a reminder, computed and played (Web Audio); no DOM
│   ├── reminder.ts        a task that starts with a time: when it is due and whether to ring; no DOM
│   ├── clock.ts           starting, pausing and finding a clock's task again; no DOM
│   ├── limits.ts          the limits of a Focus while it is typed in
│   └── styles.css
├── public/
│   ├── color.js           applies the saved colour before the first paint
│   ├── sticky-list.js     copied unchanged from Andy
│   └── sticky-focus.js    copied unchanged from Andy
├── scripts/               stand-in-server.mjs, a server that fails on request
├── src-tauri/
│   ├── Cargo.toml · build.rs · tauri.conf.json · capabilities/note.json, all-notes.json
│   ├── src/               main.rs, lib.rs, windows.rs, tray.rs, api.rs, secrets.rs, state.rs, web.rs, color.rs, clocks.rs, pace.rs, restore.rs, settings.rs, notes.rs, notes_list.rs, snap.rs, snapping.rs, drag.rs, old_name.rs
│   ├── windows/           installer-hooks.nsh: what the Windows installer does beyond Tauri's own
│   └── icons/
├── tests/                 sync, session, buffer, preferences and andy tests; sticky-list.test.ts, focus.test.ts, clock.test.ts
└── .github/workflows/     check.yml (pushes, pull requests), release.yml (tags)
```

## 4. Rust side

### 4.1 Commands

| Command | Does |
|---|---|
| `connect(server_url, token)` | Checks the address, sends a test `GET`; only on `200` with a note in the reply saves both in the keychain. Returns that reply, which the UI makes its local copy from |
| `connection()` | The saved server address, or none. Never the token |
| `set_pinned(pinned)` | Sets always-on-top and tells the UI |
| `paint_window(color)` | Sets the window's background to the note colour of that name, blue for an unknown one |
| `sticky_get(if_none_match?)` | `GET /api/sticky` |
| `sticky_put(content, base_version)` | `PUT /api/sticky`; adds `device`: `mac` or `windows`, and the note's `kind` |
| `sticky_list(if_none_match?)` | `GET /api/sticky/notes`; the `ETag` is sent back as it came (a string) and returned in `etag`. Used for the note's colour |
| `sticky_color(color)` | `PATCH /api/sticky/notes/main` with `{"color"}`. The name must be 1 to 20 lowercase letters, or the call is refused before it is sent |
| `read_state(name)`, `write_state(name, text)` | Only `buffer.json` and `settings.json` in the app data folder. Reading gives none when there is no file, and empty text when the file is not UTF-8 |
| `set_aside_state(name)` | Renames a damaged or outdated file, adding the time in milliseconds (`buffer-<time>.json`) |
| `open_web(backup_id?)` | Opens `/sticky` or `/sticky/backups/<id>` on the saved server in the default browser |
| `quit_app()` | Exits after the UI has flushed |
| `open_releases()` | Opens this repository's releases page in the default browser; the address is fixed in Rust |

`sticky_get` and `sticky_put` return:

```ts
type ApiResult = { status: number; retryAfter: number | null; body: Record<string, unknown> | null };
// status 0: network error or timeout. body is null when the reply is not JSON (Railway error pages are HTML).
```

### 4.2 Token and address rules

- One keychain entry (service `desk-notes`, user `andy`) holding `{server_url, token}` together. The UI cannot change the address on its own, so the token only goes where it was saved for.
- The address must be an origin only (no user name, path or query), with scheme `https`, or `http` when the host is exactly `127.0.0.1`.
- Redirects are not followed. The API never redirects.
- No command returns the token. The UI holds it only while it is being typed into the Settings page, and clears the field afterwards.
- The `Authorization` header is never logged, and neither is the note.
- Timeout 10 seconds; certificate checks always on. A request to `127.0.0.1` never goes through a system proxy, which would see the token in clear.
- The token is trimmed and must be printable ASCII without spaces.
- Rust keeps the connection in memory after reading it once, so the keychain is not opened at every poll (on macOS that can prompt). A refused or unreadable keychain, and an empty one, are remembered too (`Saved` in `api.rs`): the editor stays read only with "Not connected" until a successful `connect` or the next start, instead of asking again at every poll of every window. Windows asking together wait for the one read.
- That read can last as long as the owner takes: macOS asks first, and after an update of the unsigned app asks again. So it never runs on the main thread, where no window would be drawn until the answer. At the start, All notes opens, then `windows::start` reads on another thread and opens the notes after it; the list's rounds start then too. A command that may read it is `async`.

### 4.3 Files

`write_state` writes a temporary file (`buffer.json.tmp`), flushes it to disk, then renames it over the old one. App data folder, with the identifier `com.andy.desknotes`:

- Windows: `%APPDATA%\com.andy.desknotes\`
- macOS: `~/Library/Application Support/com.andy.desknotes/`

### 4.4 Window, tray, plugins

- Window: 320 × 360, minimum 240 × 200, `decorations: false`, `alwaysOnTop: true`, `maximizable: false`, `visibleOnAllWorkspaces: true` (macOS only; unsupported on Windows), `acceptFirstMouse: true` (macOS: the first click on an unfocused window already acts). On Windows it has a taskbar button while shown.
- Created hidden, its position restored, then shown from Rust. Before showing it, Rust sets the window background to the saved note colour, so no other colour flashes.
- Drag region in the header (`data-tauri-drag-region`). No transparency.
- **One way to hide.** The header's hide button and `Alt+F4` / `Cmd+W` all close the window; Rust cancels the close, saves the position and hides.
- **Position and size** are kept by `window-state` in `.window-state.json`. The plugin writes that file only on a clean exit, so the app also saves on hide and whenever the window loses focus. A crash, a kill or a Windows shutdown then keeps the last place. A place on a monitor that is gone is ignored and the window opens centred. The plugin sets the position and then the size, and macOS keeps the bottom edge during a size change, so on a Mac `keep_top_edge` (`windows.rs`) puts the top edge back right after a window is built.
- Tray icon: a left click hides the window when it is visible and pinned, and otherwise shows and focuses it (an unpinned window may be covered, so a click must bring it forward). A right click opens the menu. Same on both systems.
- A second start shows the running window (`single-instance`); this also stops two copies writing the same files. On macOS a click on the Dock icon shows it too.
- Plugins: `window-state` (position and size only), `single-instance`, `autostart` and `opener`.
- Tray menu: Show all (every open note and My desk), My desk, a separator, Quit (13.4). Show all also opens again what was put away with **Hide** (2026-12-23): `put_away` sets `hidden` in the note's settings, and `show_all_with_hidden` opens those with `open` false that are on Andy's list or have text here. The tray click and a second start (`show_all`) leave them closed. **Open backups** is a button in Settings (disabled without a connection).
- At start the UI reads `settings.json` and applies the pin, the text size and the colour; until then the window is pinned, as in `tauri.conf.json`.
- The colours are CSS variables in `styles.css`, chosen by `data-color` on the root element. `public/color.js` applies the last one before the first paint, from a copy in `localStorage`; `settings.json` is the record. `color.rs` repeats the seven note colours for the window background, and a test keeps the two the same.
- **Colour names are letters only.** The name is also what Andy stores, and Andy refuses anything but 1 to 20 lowercase letters with `422` ([spec 13.7](03-andy-spec.md#137-colour-per-note-v13)), after which the pick would never be shared. A new colour is `darkblue`, not `dark-blue`. To add one: the name in `COLORS` (`preferences.ts`), a `:root[data-color]` block and a swatch in `styles.css`, and a line in `PAPERS` (`color.rs`). Tests check the name's shape in both lists and that `PAPERS` and `styles.css` agree; `api.rs` also refuses a bad name before sending. An older app shows a colour it does not know as blue and never sends it back.
- **The colour is shared:** Rust keeps `color_pending` (not yet stored in Andy) for each note in `settings.json` (`notes_list.rs`) and follows the rules of 15.5. (0.3.0 first had these rules in TypeScript, `colorsync.ts`, for the main note; N2 moved them to Rust.)
- Always on top has one owner: the header pin calls `set_pinned`, and Rust saves the value in `settings.json`.
- Start at login is read from and written to the `autostart` plugin, not stored in `settings.json`.
- Icons in `src-tauri/icons/` come from `tauri icon`: `design/app-icon.png` for everything, except `icon.icns`, which comes from `design/app-icon-mac.png` (padded to the macOS grid). The tray uses the app icon.

### 4.5 Locking down the UI

- Bundled assets only. Content Security Policy: `default-src 'self'`, with `connect-src` limited to Tauri's internal channel.
- Capabilities: only the commands above, plus window drag and close (which Rust turns into hide), listening for events, setting the window title (note windows), reading the app's version, and the autostart enable, disable and is-enabled calls (All notes). `build.rs` lists every command (`AppManifest`), so each needs an `allow-…` permission in a capability file; without the list Tauri lets every window call every command. `tests/capabilities.test.ts` keeps `build.rs`, `generate_handler!` and the capability files equal. A new command is added in all three. The build writes those permissions to `src-tauri/permissions/autogenerated/`; delete that folder before building a commit from before this list, or every command is refused.
- The note is only ever placed in a `<textarea>`, CodeMirror (which writes it as text nodes) or `textContent`.
- CodeMirror adds its styles in a `<style>` element, which `default-src 'self'` refuses without a number (nonce). `index.html` has an empty `<style id="editor-style">`; Tauri numbers it and allows that number in the policy, and the editor puts the same number on its own.

### 4.6 Quit

Tray **Quit** sends `flush-and-quit` to the UI. The UI finishes the local write, tries one push (2 seconds at most), then calls `quit_app()`. If the UI does not answer within 3 seconds, Rust exits anyway.

Other ways of ending the app (`Cmd+Q`, signing out, shutting down) skip this step. Each change is already on disk by then, so only a write still running can be lost.

## 5. Local data

`buffer.json`

```json
{ "schema": 1, "server_url": "https://…", "text": "…", "base_version": 10, "synced_text": "…", "dirty": false }
```

`server_url` is `null` until a connection exists. `base_version` is `0` until the server's note has arrived; its versions start at 1.

`settings.json`

```json
{ "schema": 1, "pinned": true, "font_size": 14, "color": "blue", "color_set": false, "color_pending": false }
```

`color_set` and `color_pending` came with 0.3.0 and are optional, so `schema` stays 1. A file without `color_set` counts as set when it holds a valid `color`.

Rules:
- `buffer.ts` allows **one write in flight**. While it runs, only the newest pending text is kept and written next. Overlapping writes could leave older text on disk.
- A failed write is retried every second, with the newest text, and the status line says so.
- A file that cannot be parsed is set aside, never overwritten. If it cannot be read or set aside, the editor stays read only, so typing cannot replace it.
- If the saved `server_url` differs from a newly accepted one (`null` counts as different), the buffer is set aside and the new server's note is loaded. Text typed before the first connection is therefore never sent. A failed `connect` changes nothing.
- The editor can be edited only when `connection()` returns an address, the local copy has that same `server_url` **and** its `base_version` is above 0. So it is read only before the first connection, when the keychain cannot be read, and until the note of a new server has arrived. A rejected token, being offline or a server error leave it editable.
- With no connection yet, the app opens the Settings page. When the copy belongs to another server (the app stopped between saving the connection and writing the copy), the same set-aside rule applies at the next start.

## 6. Sync engine (`sync.ts`)

Takes the note, `api`, a save function and the editor as parameters, so every rule is testable with fakes (timers and the clock are the platform's, faked in tests). `session.ts` makes one engine for each connection and stops it on reconnect: a reply that arrives afterwards is ignored, and the in-memory state starts fresh. All requests after `connect` go through the engine.

**State.** Saved: `text`, `base_version`, `synced_text`, `dirty`. In memory: `seen_version`, `inflight`, `again`, `save_seq`, `auth_lost`, `wait_until`, `locked_until`, `retry_index`, `refused_text`.

Line endings are turned into LF before comparing or sending. A copy with `base_version` 0 starts with `seen_version` 0, so its first poll brings the note.

```
start:
  load buffer; show text; seen_version = base_version
  if dirty: push() else poll()

on edit:
  dirty = true; buffer.save()
  restart the 1 s idle timer; start the 10 s max-wait timer if none runs

push():                      # timers, blur, hide, quit, retry
  if not connected or auth_lost: return
  if now < wait_until or now < locked_until: return      # the retry timer comes back
  if inflight: again = true; return
  if text == synced_text:
      dirty = false; buffer.save()
      if seen_version != base_version:                    # a newer text was skipped earlier
          seen_version = base_version; poll()
      return
  if text == refused_text or text is too long: show why; return
  inflight = true; save_seq += 1; sent = text
  r = api.put(sent, base_version)
  handle r (table below)
  inflight = false; buffer.save()
  if again: again = false; push()

poll():                      # when the list says (15.5), on focus, on show
  if not connected or auth_lost or inflight or now < locked_until: return
  seq = save_seq
  r = api.get(seen_version)
  if inflight or save_seq != seq: return                  # a save overtook this reply
  if r is 304: return
  if r is 200 with a note:
      if an input method is composing: return             # try again next poll
      seen_version = r.version
      if not dirty and text == synced_text:
          show r.content, keeping the cursor
          base_version = r.version; synced_text = r.content; buffer.save()
  else handle r (table below)
```

Character count for the length limit is by code point (`[...text].length`), as the server counts it, not `text.length`.

### Reply handling

| Reply | Action |
|---|---|
| `200` with the expected fields (push) | `base_version = seen_version = r.version`, `synced_text = sent`, `dirty = (text != sent)`, reset backoff; if `conflict`, show the backup notice |
| `304` (poll) | nothing |
| `401` | `auth_lost = true`; stop until a successful `connect` |
| `429` | `locked_until = now + retryAfter` (60 s if absent); schedule a push |
| `0`, `404` (nothing deployed at the host), `408`, `5xx`, or `200` without the expected fields (such as a captive portal page) | `wait_until` = now + 5, 10, 30, then 60 s; schedule a push |
| `413`, `415`, `422`, any other status (push) | `refused_text = sent`; do not retry until the text changes |
| any other status (poll) | ignore; the next poll tries again |

Focus, show and the `online` event clear `wait_until`, but never `locked_until`. They then push, and poll if there is nothing to push. Leaving the window or hiding it pushes at once.

A poll that fails only marks the server unreachable; waits and retries belong to saves. A poll that finds the server again sends unsent text at once.

**Newer text on screen.** The cursor stays with the text around it: it moves along when text was added or removed before it.

**Status line,** first match wins: not saved on this computer; signed out; locked; too long or refused; server unreachable ("Not saved, retrying…", or "Can't reach the server" with nothing to send); conflict notice; unsaved changes; updated (a newer text arrived); saved ("just now" for the first minute). The conflict notice stays until clicked, and the click opens its backup. A click while something more urgent is shown does nothing.

## 7. Editor

- `public/sticky-list.js` is loaded by a script tag in `index.html`, as on Andy's page, and sets `window.StickyList`. Keeping it identical to Andy's copy keeps the two behaving alike. It must not be imported: the production build would treat it as a Node module and never set `window.StickyList`, while the dev server would still work.
- A Note is typed in CodeMirror (`note-editor.ts`), a Focus in a `<textarea>`. A textarea draws all its text in one size; CodeMirror can give the first line a class (`.cm-heading`) while the note stays one plain string. `note-editor.ts` offers what the app uses of a textarea (`TextBox` in `editor.ts`), so sync, the list helpers and ticking are shared. It has its own undo, so text the app puts there is kept out of the history: undo never takes back what arrived from Andy, or empties the note. Enter is `insertNewline`, guarded against a read-only note, which that command does not check.
- `editor.ts` ports the `keydown` handler from Andy's page: `execCommand('insertText')` so undo works, `setRangeText` as the fallback, and no action during IME composition or while the note is read only (`setRangeText` would change it). As on the web page, undoing a Tab leaves the line selected.
- Checkboxes: the rules (`boxes`, `toggleAction`) are in `sticky-list.js`. A tick replaces the one character between the brackets through `execCommand`, so undo works, then puts the cursor and scroll position back. `Ctrl`/`Cmd`+`Enter` ticks the cursor's line.
- In a Note, CodeMirror says where each box is drawn (`coordsAtPos`). A textarea cannot say which characters are under the pointer, so for one (a Focus) `checkbox.ts` lays the text out in a hidden copy (`.note-copy`, styled with the textarea's rules) and measures where each box is drawn. It measures again only when the text, width or text size changes. A click ticks; a press that moves more than 4 px is left to the browser as a selection.
- Text size: `Ctrl`/`Cmd` with `+`, `-` or `0` sets a CSS variable (10 to 28 px), saved in `settings.json`.
- **The new-note button** (`#new-note`) is not in the header: it is the last element of `index.html`, `position: fixed` at the bottom left (26 px, 8 px from the left, 5 px from the bottom). While it is shown, `main` has 32 px of bottom padding (`body:has(#new-note:not([hidden]), .add-item:not([hidden])) main`), so the editor, a list's sheet and the status line all end above it and nothing is covered or scrolls under it. A Focus or Reminder window has **+ Focus** or **+ Reminder** there instead (`.add-item`, section 20.2); a list being edited has neither and gets the room back. It is at half opacity while `body.focused` (or `body.always`), solid on `:hover` and `:focus-visible`, and at 0 otherwise, as the buttons of the header are. Tab from the note reaches it because it comes after `main`; Ctrl/Cmd+N is the other way. The smallest window is 240 x 200 (`SMALLEST` in `windows.rs`).

## 8. API in brief

| Call | Success |
|---|---|
| `GET /api/sticky`, optional `If-None-Match: "<version>"` | `200 {content, version, updated_at, device}`, or `304` |
| `PUT /api/sticky` `{content, base_version, device}` | `200 {version, updated_at, conflict, backup_id}` |

Every call also carries `X-Client`, and `X-Active: 1` after a window became active; the reads under `/api/sticky/notes` answer with `X-Poll-Seconds` (15.5).

Full rules are in the [Andy spec, sections 4, 5 and 11](03-andy-spec.md). No server change is needed for one note. Several notes use the calls of section 13 of the Andy spec (section 15 below).

## 9. Testing

- **`sync.ts` (vitest, fake api and clock):** every row of the reply table; one request in flight; max-wait and idle timers; a late poll reply after a save is dropped; undoing local typing after a skipped poll still fetches the newer text; `429` blocks pushes from edits and focus.
- **`session.ts` (fake server and files):** when the editor can be edited; what connecting and a restart do to the local copy.
- **`buffer.ts`:** overlapping saves leave the newest text; a failed write is retried; a damaged file is set aside; a file that cannot be read is left alone.
- **`sticky-list`:** port the cases from `test_sticky_bullets` in Andy's `tests/test_features.py`. The tests read the script as text and run it with a stand-in `window`, and drive the `keydown` handler with a stand-in textarea.
- **Rust:** address rules, atomic write, and requests against a stand-in server on `127.0.0.1` (status mapping, no redirects, nothing saved after a refusal; the headers of 15.5 on every call, when `X-Active` stops and what each reply does to the wait). Two tests are skipped by default: one against a local Andy and one that writes to the real keychain under a test name (`cargo test -- --ignored`).
- **Failing server, by hand:** `node scripts/stand-in-server.mjs` is a pretend Andy on `127.0.0.1:8098` that answers with any error code typed into it. Connecting the app to it replaces the saved connection, so connect to Andy again afterwards.
- **Editing rule:** read only without a connection; editable when offline or after `401`.
- **Upgrades:** once on each system, install a newer version over an older one and check that the note, the token and the settings are still there.
- **By hand:** the [acceptance checklist](01-functional-spec.md#11-acceptance-checklist).

### Local Andy for development

Create the throwaway database as in [section 12.6 of the Andy spec](03-andy-spec.md), then in the Andy repo (PowerShell; these lines have not been run as written):

```powershell
$env:HERMES_DATA_DIR="devdata"; $env:WEB_APP_PASSWORD="pw"; $env:WEB_SESSION_SECRET="s"; $env:ENVIRONMENT="development"; $env:STICKY_API_TOKEN="dev-sticky-token-0123456789abcdefghij"; python -m uvicorn webapp.main:app --port 8099
```

Connect the app to `http://127.0.0.1:8099` with that token. Development never writes to the real note.

Starting `uvicorn` does not run Andy's migrations. A throwaway database made before a newer one needs it run by hand, for Focus `scripts/migrations/024_sticky_note_kind.sql`.

The Rust test against that server (it saves, so it refuses any other host): set `STICKY_TEST_URL` and `STICKY_TEST_TOKEN`, then `cargo test against_a_local_andy -- --ignored` in `src-tauri/`. It needs an Andy just started on that throwaway database: it expects no other device to be in use. With the same two variables, `npm test` also runs `tests/andy.test.ts`: two copies of the sync engine sharing one note, with a clash.

## 10. Versions, build and release

### 10.1 Version number

`MAJOR.MINOR.PATCH` (semantic versioning), with no suffixes such as `-beta`.

| Part | Raise it when |
|---|---|
| PATCH (0.1.**1**) | Fixes only |
| MINOR (0.**2**.0) | New features |
| MAJOR (**2**.0.0) | A change that needs action by hand, such as reconnecting or reinstalling |

- Development starts at `0.1.0`. `1.0.0` is the first version that passes the acceptance checklist on Windows and Mac.
- **One source:** `version` in `package.json`. `tauri.conf.json` has `"version": "../package.json"`, so the app and the installers take it from there. The version in `Cargo.toml` stays `0.0.0` and is not used.
- A git tag `vX.Y.Z` marks each release. CI fails if the tag and `package.json` differ.
- The `schema` number inside `buffer.json` and `settings.json` is separate. It changes only when a file's layout does, and the new version must read the old layout.
- To undo a bad release, publish a higher PATCH.

### 10.2 Release steps

1. Add the changes to `CHANGELOG.md` and commit.
2. `npm version patch` (or `minor`, `major`): bumps the number, commits and tags.
3. `git push --follow-tags`.
4. CI builds both installers and publishes them as a release in this repository. It stops at once if the tag differs from `package.json`.

The first release, v0.1.0, had nothing to bump and was tagged by hand. v0.2.0 (the rename) followed these steps. Nothing has to be set up for a release: the workflow writes it with GitHub's own token for the run.

### 10.3 Build

- Source in the public repo `tuangatech/desk-notes`.
- `check.yml` runs on each push to `main` and on pull requests (and by hand, `workflow_dispatch`), on a Windows and a macOS runner: UI type check and build, `rustfmt`, `clippy` and the tests. It makes no installers and uses no secrets. Changes to text and design files, to `release.yml` and to `.claude/` alone are skipped. Standard runners cost nothing on a public repo. To keep the runs short (2026-12-24, when the repository's caches had reached 10.4 GB of the 10 GB allowed and runs went cold): only runs on `main` save the Rust cache (`save-if`), and pull requests read it, so there is one cache per system and not one per pull request; a run on `main` is not cancelled by a newer one (a cancelled run saves no cache), a pull request's is; `CARGO_PROFILE_DEV_DEBUG: 0` leaves the debug symbols out of the test build. A warm run took about 1.3 minutes on macOS and 2 on Windows before this; the wait for a macOS runner (5 to 15 minutes) is GitHub's and is not changed.
- `release.yml` (`tauri-apps/tauri-action`) runs on `v*` tags, with two runners, one after the other so that both add to the same release:
  - Windows: NSIS `-setup.exe`, installed per user (no administrator rights needed).
  - macOS: a universal `.dmg` (Apple Silicon and Intel), ad-hoc signed (`bundle.macOS.signingIdentity: "-"`).
    - **A rule that lasts (2026-12-25):** an ad-hoc signature's rule is the exact code hashes, which change with every build, and macOS ties the Screen Recording permission to the rule: after each update Capture and Record failed until the owner ran `tccutil reset ScreenCapture com.andy.desknotes` and allowed the app again (found with 0.7.2). After `tauri-action` has uploaded the `.dmg`, a step of the macOS job runs `.github/scripts/mac-stable-signature.sh`: it copies the image to a writable one, gives it 200 MB of room (an image made to fit its files left `codesign` none, and 0.8.0 failed with "internal error in Code Signing subsystem"), signs the app again with `codesign --force --deep --options runtime --sign - -r='designated => identifier "com.andy.desknotes"'` (the identifier is read from `tauri.conf.json`), checks the signature and the rule, packs the image again and `gh release upload --clobber` puts it in place of the first one (same name). The same rule signs the test app (`com.andy.desknotes.spike`), whose permission has held across rebuilds. Weaker than a certificate: any ad-hoc app that claims this identifier meets the rule; for an app the owner installs by hand that is accepted. The rule also decides who may read the token's keychain item without a prompt (the item trusts the app that saved it, by this rule): with the hashes the Keychain asked again after each update (**Always Allow**), with the identifier it does not, and an ad-hoc app claiming the identifier would read the token silently; that needs another program already running on the owner's Mac, and it is accepted too (Win raised it, 2026-12-27; not tried). **The hardened runtime (2026-12-27):** `codesign --force` drops the `runtime` flag that Tauri signs with, and 0.7.3 shipped without it (`flags=0x2(adhoc)`, 0.7.2 had `0x10002(adhoc,runtime)`); the script now signs with `--options runtime` and stops if the flag is missing. The app has no entitlements, so nothing else changes. 0.7.3, the first release signed with this rule, changed it once, so the permission is reset once more; after that it stays. A Developer ID certificate ($99 a year, with notarization and secrets in the workflow) would do the same and also remove the Gatekeeper warning; not done. **Tried:** the script on the released 0.7.2 `.dmg` on a Mac (the rule changed, `codesign --verify --deep --strict` passed, both processors, version 0.7.2, the image verifies). **Not tried:** the workflow step itself (it runs only on a tag), and the permission across two releases.
- The releases are in the source repository, so anyone can download them. The workflow needs no secrets of its own, and its third-party actions are pinned to a commit, as it can write to the repository.
- Users install neither Node nor Rust: the app is a compiled program. It uses the system web view (WebView2 on Windows, which Windows 11 includes and the installer fetches if missing; WebKit on macOS).
- No paid certificates. Each system warns on first open; the steps are in the [README](../README.md).

### 10.4 Upgrading

The app does not update itself; it only says that a newer version is out (section 23). **Releases** in Settings opens the releases page; the owner downloads the installer, quits the app and runs it. The data folder and the keychain entry are found by the app's identifier, so they carry over. As the installers are not signed with a paid certificate, each downloaded one is warned about like the first.

## 11. Build order

| Step | Content | Done when |
|---|---|---|
| 1 | Project scaffold, window, tray, remembered position, app icon, single instance | Stays on top; survives restart on Windows |
| 2 | Editor, local buffer, flush on quit. Editable without a connection until step 3 | Killing the app mid-typing loses nothing |
| 3 | Rust commands, Settings page (address and token), keychain. The note is read at connect and at start; nothing is sent until step 4 | Token only in the keychain; a wrong one is rejected |
| 4 | Sync engine and its tests. The conflict notice has no link until step 6 | Reply table and race tests pass; works against local Andy |
| 5 | List helpers | Ported cases pass |
| 6 | Pin, autostart, text size, Open backups | Checklist items pass on Windows |
| 7 | Release workflow and the **Releases** link | Both installers run; installing a newer version keeps the note, token and settings |

The check workflow was added early, after step 1, so macOS compile errors show up as they are written.

The steps for multiple notes, which come after step 7, are in section 15.9.

## 12. Differences from section 12 of the Andy spec

| Change | Reason |
|---|---|
| Server address saved with the token in the keychain, not in `settings.json` | A UI bug could otherwise redirect the token |
| Sync engine written to the rules, not copied from the web page | The page has two timing bugs and retries errors that must not be retried |
| One buffer write at a time | Overlapping writes could leave older text on disk |
| `sticky-list.js` copied unchanged, not converted to TypeScript | Avoids the two copies drifting |
| `connect` tests before saving; separate `sticky_get` / `sticky_put` | A bad token is never stored; simpler checks |
| Text size in version 1 | Wanted by the owner |
| No updater in the app | One user and rare releases: the owner runs the new installer by hand |
| Windows virtual desktops not covered | Tauri does not support it there |
| macOS first open uses **Open Anyway** in System Settings | Apple's current instructions; the older right-click method is not listed |

## 13. Not yet verified

On Windows the owner has confirmed in the real app (2026-12-10 and 11): the window and tray, the local copy, connecting, syncing both ways with the phone, the list keys with undo and Vietnamese Telex, pin, text size, start at login, **Open backups**, and the installed v0.1.0. Still open:

- **Parts of macOS.** On a Mac (2026-12-12) the owner has confirmed: the 0.3.0 `.dmg` installs (**Open Anyway** on first open), connecting and saving the token, snapping, window places after Quit, All notes placed above the Dock, and in the editor the heading, ticking with Cmd+Enter, undo and typing with an input method; in a Focus, opening it from the tray, the dial and the list, and play and pause. On 2026-12-13 (`main` at `26f5646`) the owner also confirmed: the keychain read no longer blocks (with a new signature macOS asked again; All notes showed with its cards, a note could be made, the tray answered, and after **Allow** the notes could be edited; `sample` showed the wait on a tokio thread, not the main one), the Focus chime (at zero and on a click), the three Focus settings, a done task asking "Run this again?", the Andy connection folding, and the All notes cards. Still open: a **Deny** at the keychain prompt (All notes should turn to Settings, "Not connected"); why regular notes were already on screen, read only, before the dialog was answered (by design they open after the read); how often the app asks for the keychain again after an update; and, since 0.4.0, the delete of an empty note without asking, the Focus card naming the task, the new-note button at the bottom left, how often the list is asked (15.5) and the reminders of a Focus (16.8: the ring may be kept quiet by WKWebView until a key or click in that window).
- **How often the list is asked (15.5)** on a Mac; on Windows, a real click and Alt+Tab (a trial on 2026-12-14 against a local Andy, with focus messages sent to the window, saw the focus, the cut wait, the 5 s rule, writes and a restart), a locked or sleeping computer, and the live Andy.
- **Screen capture (17.7):** on a Mac, a capture with the permission works in the real app (17.1a); the picker over the menu bar and over full-screen apps, **Don't allow**, an update of the unsigned app, and everything on Windows are not tried.
- **In the real app on Windows:** going offline, a clash between two devices, and a wrong token. Each has tests.
- **The 0.2.0 installer on Windows:** the first one named DeskNotes, with a new identifier, so it installs beside Sticky Note and starts with no saved note or token.
- **Upgrading:** installing a newer version over an older one with the same name, and whether Windows or macOS warns again.
- **Window place:** after a Windows restart, and on a monitor that is gone.
- **Virtual desktops:** whether Windows Task View can pin the window to all of them.

## 14. Security review

Done 2026-12-10 by reading Andy's `webapp/auth.py`, `webapp/main.py` and `webapp/routers/sticky.py`, and by calling the live server without signing in.

**In place**

- **In transit:** HTTPS with a valid certificate. Plain `http` gets a redirect to `https`, and the server sends HSTS. The app accepts only `https` (section 4.2).
- **Token:** ignored if shorter than 32 characters, compared in constant time, and accepted on `/api/sticky` only, so it opens nothing else in Andy (Andy v1.2 adds `/api/sticky/notes` and `/api/sticky/notes/{uid}`, section 15.8). Wrong tries lock out the caller's address, not everyone (not tested behind Railway's proxy).
- **Web page:** the sign-in cookie is `HttpOnly`, `Secure` and `SameSite=Strict`; saving needs a JSON body; the note is escaped.

**Not protected**

- **No end-to-end encryption.** Andy and Railway see the text. It is stored unencrypted on the server, in the weekly backups to Cloudflare R2 and on each laptop.
- **History is partial.** Andy's spec v1.1 keeps replaced text after a large removal and about hourly while text changes; a small change soon after a backup is not kept. This review was done before v1.1; the live server now runs v1.2, which includes it (seen 2026-12-11).
- **The web page loads Tailwind from a public CDN** with no integrity check, so a tampered script could read the note there. The desktop app loads no remote code.
- **A program running as you** can read the token from Windows Credential Manager, and the local copy from disk.
- **The GitHub account** can replace the installers that get downloaded.

**To do**

| Where | Action |
|---|---|
| Owner | Long, unique web password; two-factor sign-in on Railway and GitHub; BitLocker and FileVault on |

## 15. Multiple notes

What it does: [functional spec, section 13](01-functional-spec.md#13-multiple-notes). Server: [Andy spec, section 13](03-andy-spec.md#13-multiple-notes-v12), built in Andy (v1.2). Sections 1 to 14 describe the app with one note.

**Deploy Andy first.** Andy with section 13 must be running on Railway before a desktop build that makes these calls is installed. It is: on 2026-12-11 the live server answered an unsigned `GET /api/sticky/notes` with a JSON `401`, as only v1.2 does (the calls were not tried with the token). The colour change (v1.3, `color` in the list and `PATCH`) was deployed the same day; Andy's Railway deployment of its commit succeeded, and the calls were tried against a local copy only. An older Andy does not accept the token on `/api/sticky/notes…` and redirects to `/login`. `connect` then refuses it, but an app already connected does not run `connect` again after an upgrade: it would neither save nor receive anything.

### 15.1 Windows

All created from Rust.

| Label | Page | Exists |
|---|---|---|
| `main` | `index.html` | The main note, while open or with unsent text |
| `note-<uid>` | `index.html` | Any other note, the same |
| `notes` | `notes.html` | **All notes** and Settings, created at the start and kept |

- Keeping the label `main` keeps that window's saved place.
- Closing a note hides its window and destroys it once nothing is unsent. Hiding from the tray only hides.
- At start: **All notes**, then a window for each open note, and a hidden one for each local copy with unsent text.
- The first time **All notes** is made on a computer it is put in the bottom right of the main screen's work area, and `list_placed` in `settings.json` records it. From then on the window-state plugin keeps its place.
- Opening, making, putting away and deleting a note send `list-changed-locally` to **All notes**, which marks the open ones.
- Rust gives a window its colour before the first paint. `color.js` can no longer use `localStorage`, which all windows share.

#### Snapping

All in Rust, applied when a drag ends (spec 13.2).

- **Where to:** a function with no window calls, `snap(moved, others, screen, threshold)`, returns how far to move, taking the nearest match across and the nearest down. It has unit tests.
- **What size:** `snap_size(before, after, others, screen, limits)` returns the rectangle a resized note should have. `before` against `after` tells which edges were dragged; only those move. On each axis it takes the nearest, within the threshold, of the widths (or heights) of the notes nearby (no more than 48 px away across and down), their edges, and the screen edges, and never goes under the smallest window. A change of both edges on an axis is not a resize and is left alone. Other notes' sizes are converted to the resized note's scaling, so that they match to the eye.
- **Visible edges:** on Windows the frameless window has an invisible border (left, right and bottom, about 8 px at 100 %, from Tauri's window library), so the window's outer rectangle would leave a gap. Use the visible bounds and shift the position to match; measure whether the client area or `DWMWA_EXTENDED_FRAME_BOUNDS` gives them.
- **End of a drag, Windows:** `WM_EXITSIZEMOVE`, through a window subclass. It follows moves and resizes alike: the same size at another place is a move, another size is a resize.
- **End of a drag, macOS:** the system runs the drag and only reports `Moved`. A move or a change of size with the left button down starts a watch of the button every 40 ms; when it is up, the note snaps its place, or its size if the size changed meanwhile. A change with the button up (the app's own `set_position`, a restore, the system) starts nothing. The rules are in `drag.rs`, with no windows, so they are unit-tested everywhere.
- The Windows call needs a direct dependency on a crate that Tauri already builds (the Windows API crate). The button state on macOS is one function from CoreGraphics (`CGEventSourceButtonState`), declared by hand: no new crate, and reading it needs no permission.
- Screens with different scaling: the threshold follows the dragged note's screen. Compare in physical pixels on Windows and in points on macOS.

**Normal size back (`restore.rs`).** The system can make a frameless window fill the screen (macOS 15 and later: a drag to the top edge) and gives no title bar to undo it; Tauri's own double-click on a drag region is `internal_toggle_maximize`, which no capability allows and which does nothing for a window that is not `maximizable`. So `restore_size`, called from a `dblclick` on the header that is not on a button (`restore.ts`, both pages, in `note.json` and `all-notes.json`), does it. The system's change is not a drag with the button down, so nothing here looks at the button: `handle_event` notes each window's size and place (in points, with the screen's free area) at every `Moved` and `Resized`. `Normal` keeps the last frame that stood unchanged for 400 ms and was not filling the screen (90 % of the free width or height); what a drag or the system's animation passes through never counts. A frame that fills is not kept. `restore_size` does nothing unless the window fills; then it sets that frame, or without one 320 × 360 (340 × 420 for All notes) from the window's corner, kept inside the free area, size first, because on macOS a change of size keeps the bottom edge. `Normal` is pure and has the tests. Tried on a Mac (2026-12-16, `tauri dev`): after a drag to the top edge a double-click restores the size. Not covered: quarters of the screen, and a window that was already filling when the app started has no frame on record, so it gets the default size.

Moving notes into place while still dragging is left out. Windows allows it (`WM_MOVING`), but on macOS it would mean replacing the system's dragging.

### 15.2 Local data

One writer for each file.

| Data | File | Written by |
|---|---|---|
| Main note | `buffer.json`, unchanged | its window |
| Another note | `note-<uid>.json` | its window |
| Colour (a copy of Andy's), pin, open or closed for each note; text size; the settings of Focus | `settings.json` | Rust only |
| Last list of notes and its `ETag` (an opaque string) | `notes.json` | Rust only |

- `settings.json` becomes `schema: 2`: `{ schema, font_size, list_placed, client, notes: { <uid>: { color, color_pending, pinned, open } } }`. `client` is the id Andy knows this computer by (15.5), made at the first start of a version that needs it and then kept. `color_pending` is true until Andy has the colour. `open` is set only by opening or making the note here: an entry made to remember a listed note's colour gets no window. The colour and pin of schema 1 become those of `main`.
- Set-aside files get a name starting with `old-`, so they are never read as notes.
- **`settings.json` is written off the main thread.** Each write waits for the disk (a full sync, which can take tens of milliseconds on a Mac), and on the main thread that would freeze every window. `Store` changes the settings in memory on the calling thread and hands the write to a worker thread. The settings are never locked while the file is written, and writes go one at a time, each saving the settings as they are by then. On the way out (`RunEvent::Exit`) they are written once more before the app ends, so a write still waiting is not lost. `set_pinned`, `set_color` and `set_font_size` stay plain commands: Tauri runs them on the main thread in the order they were sent. As `async` commands they did not keep that order, even with a lock around each: with a 40 ms write, the last text size was lost in 11 of 200 bursts of 8 calls.
- A note's copy gains `created_here` (absent means false; `schema` stays 1). It is true from **+** until the server first stores the note, that is, answers a save with a `version` above 0. The note is editable when connected, `server_url` matches, and `base_version > 0` **or** `created_here`. Without this, a new note (`base_version` 0) would be read only and never sent. A `created_here` note is not fetched.
- A save of blank text (only spaces or line breaks) for a note the server does not have yet answers `200` with `version: 0` and `updated_at: null`, and stores nothing. The text counts as sent, but `base_version` stays 0 and **`created_here` stays true**; otherwise the note would turn read only.

### 15.3 Rust commands

**A note window never names its note.** Rust takes the uid from the calling window's label for every read, write and request, so a window cannot save into another note.

| Command | Does |
|---|---|
| `sticky_get`, `sticky_put` | As today, on `/api/sticky/notes/{uid}` |
| `read_note`, `write_note`, `set_aside_note` | The window's own file (replace `read_state` and `write_state` for the note) |
| `list_notes()` | The last list, plus local notes with unsent text that are not on it |
| `new_note()`, `open_note(uid)` | Creates or focuses a window; `new_note` makes a Note |
| `open_list(kind)` | The Focus or the Reminders, from **My desk** and the tray (20.1) |
| `delete_note(uid?)` | A note window deletes its own; only `notes` may name one |
| `delete_offered()` | Whether this window's menu has **Delete…**: not for `main`, the two fixed ids, or the note in the row of its kind (20.1). Asked each time the menu opens |
| `set_pinned`, `set_color`, `set_font_size` | Rust writes `settings.json` and tells the windows. `set_color` also sends the colour (15.5) |
| `open_web(backup_id?)` | `/sticky`, or one backup |
| `quit_ready()` | Replaces `quit_app` |

- A uid is `[a-z0-9-]{1,36}`, **lowercase only**: Windows and macOS do not tell `Main` from `main` in file names, and Andy answers `422` to anything else. A new note gets a lowercase hyphenated UUID (36 characters). The uid is checked before it is used in a file name or an address.
- `connect` tests `GET /api/sticky/notes` and saves only on a `200` whose body has a `notes` array, so an Andy without section 13 is refused. The reply is an object, `{"notes": [...]}`, so `ApiResult` can keep reading objects only.
- The list's `ETag` is an opaque hex string, not a version number. `api.rs` takes `if_none_match: Option<u64>` and keeps no response header but `Retry-After`: the list call has to read the `ETag` header, keep it as a string and send it back as it came.
- Two capability files: `note.json` for `main` and `note-*` (its own note's files, `note_state`, `delete_offered`, `set_*`, `sticky_*`, `connection`, `new_note_command`, `open_all_notes`, `open_web`, `release_note`, `note_deleted`, `flushed`), and `all-notes.json` for `notes` (`list_notes`, `refresh_list`, `would_set_aside`, `open_note_command`, `open_list_command`, `new_note_command`, `delete_note`, `connect`, `connection`, `open_releases`, the autostart calls and the version). A note window cannot connect, list or delete other notes, and All notes cannot read or save a note's text.

Replies for several notes that differ from the one-note table in section 6 ([Andy spec 13.3](03-andy-spec.md#133-api)):

| Call and reply | Meaning for the app |
|---|---|
| `GET /api/sticky/notes`: `200 {"notes": [{uid, title, version, updated_at, device, color}]}` or `304` | The notes not deleted, newest change first |
| `GET` one note: `410 {"error": "note deleted"}` | Gone |
| `GET` one note, or a blank save with `base_version` above 0: `404 {"error": "no such note"}` | Gone too (never saved, or deleted forever). A `404` without that body is still "not now" |
| `PUT` blank text, `base_version` 0, no such note: `200`, `version: 0`, `updated_at: null` | Nothing stored (15.2) |
| `PUT`: `409 {"error": "20 notes already"}` | Keep the text and say why |
| `DELETE`: `200 {"deleted": true}`, also when repeated or for an unknown uid | Deleted |
| `DELETE` of `main`: `403` | Never sent: no delete is offered for the main note |
| `PATCH {"color"}`: `200 {"color"}` | The colour is stored ([Andy spec 13.7](03-andy-spec.md#137-colour-per-note-v13)); `null` is `422`, so a colour is never cleared |

### 15.4 Rules shared by all notes

Each window has its own sync engine, but the token is one, and wrong tries lock the API. `api.rs` therefore:

- after a `401`, answers `401` without sending, until a successful `connect`;
- after a `429`, answers `429` with the time left, without sending;
- until one request has succeeded since the start, sends one at a time, so a revoked token is tried once.

The backoff for an unreachable server stays in each engine.

### 15.5 The list and sync

Rust polls `GET /api/sticky/notes` as often as Andy says (below) and when a window gets the focus, sends the `ETag` back as it came (a string), and tells every window the outcome. Rust's timer is not slowed in a hidden window.

A save that Andy answers with a version above 0 puts the note at the head of the cached list at once; else a new note would be on no list until the next round, its copy being no longer unsent. The `ETag` is then dropped, so the next round gets the whole list: a note deleted elsewhere in between can leave Andy's list as the old `ETag` has it. A list asked for before the save is not taken in. **All notes** is also told when a write of the copy of a note made here changes its card.

**How often** ([spec 13.9](03-andy-spec.md#139-how-often-to-check-v15), built 2026-12-14). Andy sees every device and says how long to wait; `pace.rs` holds the app's side.

- Every request carries `X-Client`, the id in `settings.json`. It is added where the request is sent, so no call can go without it; a write without it would count as another device and keep this computer at 30 s.
- `X-Active: 1` goes with every request from the start of the app, or a window getting the focus, until one of those requests is answered: any status but `401`, `429` and `5xx`, and no answer leaves it too. It is counted, not flagged, so a window that becomes active while a request is on its way is still owed. A click in a window that already has the focus is not a new activation, as on the web page.
- The list's reply sets the wait until the next round: `X-Poll-Seconds` held between 15 and 3600, or 30 when it is missing or not a number, or nobody answered.
- A note's reply (`200` or `304`) can only shorten that wait, which then starts again from the reply. `404` and `410` carry no wait and change nothing.
- Any other failed request also shortens it to 30 s, so a colour or an `X-Active` that did not arrive is not left for five minutes.
- A list question skipped by the 5 s rule, or because one is under way, is asked when the 5 s end if no request has told Andy of the activation by then. Otherwise a window with nothing to read (a new, empty note) would leave the others unaware of this computer until the next round.

Whatever else waits for a round, such as trying again a save refused at 20 notes, can now wait five minutes; a click on a window asks at once.

Changes to `sync.ts`:

- No 30 s poll of its own. A listed version that differs from `seen_version` starts today's `poll()`, with its rules unchanged.
- A list that arrives after the server was unreachable sends unsent text, as a good poll does today.
- A `409` on a new note shows "Not saved: 20 notes already" and is retried once the list has fewer than 20.
- **A note missing from the list is not closed on that alone.** Its window asks for its own note, and only `410`, or `404` with `{"error": "no such note"}`, closes it, and only with nothing unsent. A stale or wrong list, or a note created a moment ago, therefore closes nothing. The main note is never closed this way. The local file is set aside.
- With unsent text, the next push brings the note back: a soft-deleted note is revived by changed text (even above 20), and a note deleted forever is created again by text that is not blank. Two cases end with the window closing instead. Text equal to what Andy already holds changes nothing, so the next check finds the note still deleted, now with nothing unsent. A blank save for a note deleted forever answers `404 no such note`, and there is no text to keep.
- A `created_here` note is the exception to "gone": it was never on the server, so it is not asked for.

**Colour.** Rust owns it (`notes_list.rs`); `sync.ts` does not change. Andy side: [spec 13.7](03-andy-spec.md#137-colour-per-note-v13) (built). Colour names are letters only (`darkblue`, not `dark-blue`).

- A pick is written to `settings.json` with `color_pending`, shown at once, then sent with `PATCH`.
- It is sent only when the list's entries have a `color` field, which shows that this Andy can store it, and only for a note on the list. A new note's colour therefore waits for its first save.
- While pending, the listed colour is ignored. Otherwise the listed colour replaces the stored one.
- A listed `null` means no colour was ever picked. A colour stored here is then sent; with none, the note is blue.
- A list reply requested before a colour was sent does not change that note's colour, as for polls and saves.
- A colour picked while another is being sent stays pending.
- `410` or `404 no such note` drops the pending colour, and so does `422`. Any other failure keeps it for the next successful list.

### 15.6 Delete, quit, another server

- **Delete:** a note with a window sends its unsent text first; if that fails, nothing is deleted. After the server accepts the delete, the file is set aside and the window destroyed. A never-sent note is removed locally.
- **Quit:** `flush-and-quit` goes to every note window. Rust exits when all have answered `quit_ready`, or after 3 s.
- **Another address:** Rust has the note windows write and close, sets aside every note file and opens `main`. If the app stops partway, today's rule covers it: a copy with another `server_url` is set aside when next loaded.
- **Same address, new token:** each window restarts its engine.
- **A first connection while windows are open (2026-12-23):** the app can have a window with no connection: the Reminders windows kept from the saved list at the start (`keep_reminders`) are made even when the keychain could not be read or holds nothing. A window like that shows **Not connected** and, with no copy on this computer, an empty list. `connection_changed` now sends `connection-changed` for a first connection too (before the main note's window is made, which starts with the connection), and `Session.reconnected` gives a note that has no server yet (`server_url` null) the note of this server, as `start` does (`replaceNote`), then starts the engine. Before, only the main note's window was opened and the others stayed as they were, until the app was started again. Test: `a connection saved after the window started` in `tests/session.test.ts`.

### 15.7 To try first

Whether a hidden web view keeps its timers and receives events on time, above all on macOS. It matters for a closed note that is still retrying. If it does not hold, the engines move into one hidden window and the note windows only show text; that is a different build, so it is settled before any other step. Memory for each extra window is not measured either.

**Result on Windows (2026-12-11, N1).** A throwaway Tauri 2 app (WebView2) with a visible window and a second one created hidden, both hidden from minute 1 to minute 8: a 1 s `setInterval` and a chain of `setTimeout`s ran every 1000 ms (largest gap 1039 ms) for more than 6 minutes, with no throttling after 5 minutes, and `document.visibilityState` stayed `visible`. Events sent from Rust arrived within 38 ms. So every note window keeps its own engine, as designed.

**Result on macOS (2026-12-11, N1).** The same kind of throwaway Tauri 2 app (WKWebView, macOS 27), run for 12 minutes with a 1 s `setInterval`, a chain of 1 s `setTimeout`s and a Rust event every second in each of two windows (`a` visible, `b` created hidden). Phases: `b` hidden (1 min), both hidden (7 min), `a` minimized (1.5 min), the whole app hidden with `app.hide()` (2 min), shown again (30 s). The Mac was kept awake with `caffeinate -d -i`.

- **Timers in a hidden window run every 2 s, not every 1 s.** The median gap was 2000 ms and the largest 2107 ms, in every hidden phase. The clamp is flat: no further slowing after 5 minutes hidden, minimized, or with the app hidden, and no stall. A visible window kept 1004 ms. A timer set for `n` seconds therefore fires up to about 2 s late in a hidden window; none was lost or skipped.
- **Events sent from Rust arrive on time.** Median 1 ms, largest 7 ms in every phase except one 296 ms outlier when the app was hidden; the gap between two events never passed 1.1 s.
- `document.visibilityState` was `hidden` in all of these windows.

So the design holds on macOS: every note window keeps its own engine, and no code changes. What changes is only timing for a hidden window: the 1 s idle save, the 10 s longest wait and the 5 to 60 s retries each run up to about 2 s later, and Rust's own list rounds (15.5) and the quit flush (events) are not affected. A closed note still sends its unsent text. The one-hidden-engine-window fallback is not needed, and neither is an App Nap opt-out.

Not shown by this run: after `a.show()` in the last phase `a` still reported `hidden` (the window was shown by code but the probe could not see whether it was on screen, and `screencapture` is not permitted in this session), so the probe says nothing about a window that is back on screen; the first phase shows a visible one at 1 s. A Mac without `caffeinate`, with the lid closed, or with the display asleep was not tried either.

### 15.8 Security

- The token can now create and soft delete notes, and, with the colour change, recolour them. It cannot delete forever. Andy accepts it on `/api/sticky`, `/api/sticky/notes` and `/api/sticky/notes/{uid}` only.
- A window's name holds the note's first line, which other programs can read.

### 15.9 Build order

After step 7.

| Step | Content | Done when |
|---|---|---|
| N1 (done) | Try a second and a hidden window (15.7) | Timers and events measured on Windows and on a Mac (macOS: hidden timers run every 2 s, events on time) |
| N2 (done) | Rust: files for each note, new calls, list poll, shared rules, shared colour. The list's `if_none_match` is a string (today `Option<u64>` in `api.rs`) and its `ETag` header is read | `cargo test`, with cases for the shared rules, uid check, file per window, a hex `ETag` sent back unchanged and the colour rules of 15.5 |
| N3 (done) | Sync engine changes. `notNow` in `sync.ts` treats every `404` as retry: `404 no such note` must count as gone, like `410`, in polls and pushes. A `created_here` note has to be sent although its `base_version` is 0 (`pushOnce` returns early on that today) | vitest: listed versions, `410`, both kinds of `404`, `409`, `created_here` including a `version: 0` reply |
| N4 (done) | Note windows, header, tray, start and quit, move from one note | The existing note keeps its text, place and colour |
| N5 (done) | **All notes**, Settings moved, delete | Works against the stand-in server |
| N6 (partly) | Against a local Andy with section 13 | [Checklist 13.11](01-functional-spec.md#1311-acceptance-checklist) passes |
| N7 (done) | Snapping (15.1) | Unit tests pass; checked by hand on Windows at 150 % and on a Mac (2026-12-12); at 100 % and on a second screen still open |

The stand-in server needs the new routes for N5. N6 needs a local Andy at v1.3 (colour change). N7 needs only N4, so it need not wait for N6; its checklist items are then run on their own.

**Status (2026-12-11).** N1 to N5 and N7 (Windows) are built; vitest, `cargo test`, clippy and `npm run build` pass. N6 was run by hand against a local Andy, in a debug build with its own keychain entry and data folder (`DESKNOTES_PROFILE=<name>` and `tauri dev --config '{"identifier":"com.andy.desknotes.<name>"}'`): connect, a second note made, saved and coloured, delete from All notes, a note deleted on the server closing its window within a poll, a colour set elsewhere arriving, restart with the notes restored. Not yet checked: the rest of checklist 13.11 (pin and place per note, text size across windows, Quit with unsent text, offline start), anything on a Mac but snapping (tried 2026-12-12, below), two real computers, and the live Andy.

**Lesson from the run.** A Tauri command that makes a window must be `async`: a synchronous one waits on the thread that has to make the window, and the new window never loads on Windows.

**Snapping as built (Windows).** `src-tauri/src/snap.rs` is the pure function (10 unit tests); `snapping.rs` subclasses each note window (`SetWindowSubclass`, the `windows` crate as a Windows-only dependency; it has to run on the main thread, which owns the windows, and is refused from the thread of the command that made the note) and notes the window's outer rectangle at `WM_ENTERSIZEMOVE`. At `WM_EXITSIZEMOVE`, if the size is the same and the place is not, it spawns a task that reads the visible bounds (`DWMWA_EXTENDED_FRAME_BOUNDS`), the visible, unminimised notes and the monitor's work area, and calls `set_position`. Measured at 150 %: the invisible border is 9 px physical on the left, right and bottom and 0 on top, so the visible bounds are what is compared. The threshold is 12 px times the window's scale factor. Checked with real mouse drags: side by side with tops lined up, stacked, and the screen edge. Not done: macOS (see below), 100 % scaling, and a second screen with another scaling.

Size snapping: if the size changed, the movement of each outer edge goes to the task, which takes it back from the visible bounds to get the rectangle before the resize, calls `snap_size`, and applies the result with `set_size` (less the few pixels the visible bounds have over the inner size) and, for a dragged left or top side, `set_position`. 9 unit tests; checked with pretend drags (the size/move messages sent to the window), not yet with a real mouse.

**Snapping as built (macOS).** Tried on a Mac on 2026-12-12 with a real mouse: moving and resizing both snap well, and a frameless note can be resized. Not reported: a second screen, a Retina screen next to another, the menu bar and Dock edges, and places and sizes after Quit. `drag.rs` holds the rules (7 tests); `snapping.rs` listens to each note's `Moved` and `Resized` events and, when one comes with the left button down, keeps the frame from before it and spawns a task that looks at the button every 40 ms (`CGEventSourceButtonState`, declared by hand against CoreGraphics). When it is up, it waits 60 ms for the last event, then does the same as Windows (place after a move, size after a resize, from the frames the events gave) but in points: each window's outer rectangle is its physical size divided by its own scale factor, the screen's free area is `work_area()` (menu bar and Dock left out) divided by the monitor's scale, the threshold is 12 points, and the move is `set_position` with a `LogicalPosition`. The type-checking was done by compiling the same module on Windows with a stub for the button call; the macOS build itself is only checked by CI. To check on a Mac: two notes side by side and stacked, a screen edge below the menu bar and above the Dock, a drag that is let go far away (nothing moves), a resize by each side and by a corner next to another note (the dragged side snaps, the opposite one stays), a resize far from any note (nothing changes), a second screen, and that nothing snaps while the button is held.

### 15.10 Resizing by the edges on a Mac

Asked for on 2026-12-21 after the Mac was tried by hand: a note and My desk were hard to resize, and the resize pointer was missing in many places though a drag still resized. A frameless window on a Mac is resized by the system only from a hair-thin strip at its very edge, and the page over it changes the pointer back to an arrow, so the pointer shows only now and then and the strip is hard to hit (Windows has its own border and was not reported).

- **Grips on the page, Mac only.** `src/edge-grips.ts` (called from `main.ts` and `notes.ts`, does nothing unless the user agent says Mac) puts eight `div`s over the page: a strip 5 px wide along each edge and a square of 10 px at each corner, `position: fixed`, `z-index: 100`, each with its resize pointer in `styles.css` (`ns-resize`, `ew-resize`, `nwse-resize`, `nesw-resize`). The system's own strip lies under them, so a press at the very edge still resizes as before.
- **The window is sized in Rust.** `edge_begin` (the mouse went down) notes the window's place and size; `edge_resize(edge, dx, dy, last)` adds the distance moved and sets the window from the noted rectangle (`edge::dragged`, pure, tested): the dragged sides move by the sum, never past `SMALLEST` (240 × 200), the far sides stay. The sum, not each step, is applied, so a window held at its smallest size does not lose the mouse: moving back resizes it at once. The size is set first and then the place, because a size change on a Mac keeps the bottom edge (see `keep_top_edge`). The page sends the distance as `screenX` and `screenY` differences (the same `Coalescer` as the frame, one call at a time), which do not change when the window follows late.
- **Snapping and the saved size are unchanged.** The size and place changes arrive as the same window events, with the mouse button down, so a note let go is snapped to a neighbour as after a system resize; the window-state plugin saves the size as before.
- **Not done:** the grips are not drawn on the capture editor (`shot-*`), whose size is its picture's.

**The frame.** Tried by hand on 2026-12-21: the pointer showed on notes and My desk after the grips, but not on the frame. Its four windows take no focus (21.12), so none is ever the key window, and a web page in a window that is not key is not told that the mouse is over it: the `cursor` rules of `rec.css` do nothing. So on a Mac `src-tauri/src/rec_pointer.rs` sets the pointer itself:
- **A thread looks at the mouse every 25 ms** from `rec_open` until the frame is closed (`CGEventCreate` and `CGEventGetLocation`, which need no permission; in points from the top left of the main screen, which is the frame's own unit on a Mac). `grip_at` (pure, tested) finds the grip under it from the frame: the 6 px strips (`w`, `e`), the top 8 px of the header and the bottom 8 px of the bar (`n`, `s`), and a 16 px square at each corner, the same places as the grips in `rec.css`. Over a grip the pointer is set on the main thread, again at each look (in case something set the arrow); on leaving, to the arrow, once. While recording, paused or saving nothing is set (the frame cannot be resized then).
- **The pointers** are AppKit's `resizeUpDownCursor` and `resizeLeftRightCursor`, and for the corners the system's own `_windowResizeNorthWestSouthEastCursor` and `_windowResizeNorthEastSouthWestCursor`, asked for by name and replaced by the crosshair where the system does not have them.
- **One call the system does not document.** The frame lies over the app being recorded, which is the app in front, so the pointer must be settable by an app that is not in front: `CGSSetConnectionProperty("SetsCursorInBackground", true)`, looked up with `dlsym` (a system without it only loses the pointer). It is the only private call in the app; the app's other windows do not use it.
- The strips are now **6 px** (a 1 px grey line and a 5 px blue, amber or red line; `SIDE` in `rec.rs`, `--side` in `rec.css`), the grips on the header and the bar 8 px, the corners 16 px, which also makes them easier to hit. The clear area is as before, so the recording is the same. Windows is not changed: its windows are not activated either, but it shows the pointers of the pages (no report to the contrary).

## 16. Focus

Section 20 changes this: one Focus, no limit on the number of tasks, and adding a task from the showing view. Not built.

**Built: F0 to F5 (16.7).** The behaviour is in [functional spec section 14](01-functional-spec.md#14-focus); the server is [Andy spec 13.8](03-andy-spec.md#138-focus-notes-v14), built and deployed (tried against a local copy only). The sync rules and `sticky-list.js` do not change.

### 16.1 The kind of a note

- Andy keeps `kind` (`note` or `focus`) for each note. It is set by the save that creates the note (also one that brings back a note deleted forever) and is ignored after that. Any other value, `null` included, is `422` and nothing is saved. The main note is always a `note`. Delete, restore and backups keep the kind.
- The app sends `kind` with every save, so a note made offline arrives with the right kind. It reads `kind` from the list and from a note; a missing one means `note`.
- The kind is also kept in `settings.json`, so a window knows it before Andy has answered, and offline. Rust adds it to each save from there; the page never names it. A round of the list corrects the kind of a note that has settings here, and makes no settings for one that has none.
- The window's `__DESKNOTES__` and `note_state` carry the kind.

### 16.2 Showing view

- The textarea stays the source of the text. In the showing view it is hidden, and `focus.ts` draws each task from its value, with `textContent` only: the one whose clock runs or is paused as `.hero`, the others as rows of `.tasks` (`cards.ts`). The status line of every note is hidden while `sync.ts` calls it routine (`isRoutine`). `tasks.ts` asks `sticky-focus.js` which lines are tasks, so the cards and the limits cannot disagree.
- Marking a task done or not writes the box into the textarea and goes through the same `input` path as typing, so the local copy and sync need nothing new. Boxes follow `sticky-list.js` (`boxes`, `toggleAction`).
- A change from another device draws the cards again. Until the note has arrived, nothing can be started or ticked.

A Focus takes its note's colour (`data-color`), with its own paper for each (the Reminders use the same papers). There is no pattern: the dots of a Focus (`public/focus-dots.svg`, used as a mask) and the ruled lines of a Reminders were taken away on 2026-12-19 (20.7):

| Colour | Paper |
|---|---|
| blue (default) | `#e8f5ff` |
| yellow | `#fffbe0` |
| green | `#eefaea` |
| pink | `#fff0f7` |
| purple | `#f7f1ff` |
| gray | `#f7f7f7` |
| charcoal | `#4a4a4a` |

A Focus window has no bar colour: the paper is on the whole page, header included, and each colour sets a deep `--accent` for the clock and the marks. The window's colour before the page paints (`color.js`) is the Focus paper's, so it needs the kind from `settings.json` (16.1).

### 16.3 Limits

- Counting and limiting come from `public/sticky-focus.js`, copied unchanged from Andy, so the app and the iPhone page count the same. Like `sticky-list.js` it is loaded by a script tag, not imported. It sets `window.StickyFocus`; fix a rule in Andy, then copy again.
- A task is a line with something left after its indentation, bullet or number (which needs a space after it) and checkbox (which needs a space or the end of the line). Length is what is left, normalised to NFC and counted by code point, trailing spaces included.
- `allowed(before, after, limits)` and `limit(before, after, caret, limits)` take this computer's limits as `{tasks, chars}`; without them they use 3 and 30.
- After each edit the editor (`limits.ts`, which listens before the listener that saves) calls `limit`, which undoes typing past a limit and cuts a paste there. It does not during an IME composition (Vietnamese Telex), where the check runs when the composition ends, nor for undo and redo.
- Text from disk or from Andy is never cut. Text already over a limit can be shortened or ticked; a long line cannot grow and no task can be added.

### 16.4 Local data

- `settings.json`: each note gets `kind`; the computer gets `focus_minutes`, `focus_chars` and `focus_tasks`.
- Clocks: Rust holds them (`clocks.rs`), because only one may run across all windows, and writes them to `focus.json` whenever they change. For each: the note, the task's text and line, the whole time, the time left, the end time while running, and `running`, `paused` (still drawn as a clock) or `stopped` (another task was started).
- The page works out what a click or an edit does to its own clocks (`clock.ts`) and hands Rust the result. Rust stops the other notes' clocks when one runs and tells their windows (`clocks` event). Closing a note, Quit and a shutdown pause; a clock still running in the file after a crash is paused with what is left of it.
- The time left is worked out from the end time, not by counting ticks: a hidden window's timers run late (15.7), and the computer may sleep.
- Lines have no id. A clock is matched to its task by text (its own line first), then by line, so it stays with its task when lines are added above it or its text is edited. The match by line is made only while there are as many tasks as before, so that a deleted task's clock does not move to the task below it. A done or deleted task has no clock.
- A clock at zero ticks its task with the same `input` path as typing. While the window cannot be edited it waits.
- **Running a done task again:** its checkmark asks "Run this again?" on the card. OK takes the ticked box out of the line, by the same path, and starts a new clock. Cancel, Esc or the pencil leaves it done.

### 16.5 Rust

- Making a Focus needs no new command: `new_note_command` takes `focus` from the All notes window, and a note window makes a note of its own kind.
- `read_clocks` and `write_clocks`, for note windows and their own note only.
- The three settings are in `settings.json` (`focus: { minutes, chars, tasks }`; absent or not offered means the default). `focus_settings` reads them; `set_focus_settings`, from All notes only, keeps them and sends the `focus-settings` event to every window.
- A window is on top when its note is pinned or its clock is running. Only the pin is saved.
- `tray.rs` has **New focus** (functional spec 14.7).

### 16.6 Testing

- vitest: lines to tasks (the same lines `taskLengths` counts), done and not done, the limits with each setting, matching a clock to an edited text, the time left.
- `cargo test`: `settings.json` with and without the new fields, `kind` in the list and in a save, one running clock, a clock that ended while the app was closed.
- A local Andy that stores `kind` (section 9).

### 16.7 Build order

Each step is its own pull request.

| Step | What | Done when |
|---|---|---|
| F0 (done) | The shorter tray menu, **Open backups** in Settings. Needs no Andy change | Show all, New note, All notes and Quit work |
| F1 (done) | Andy stores `kind`, and its web page applies the limits (Andy repo) | The list returns it |
| F2 (done) | **New note** / **New focus** (tray too), editing with limits, showing view | A Focus can be made, typed and shown as cards on both computers |
| F3 (done) | Clock: start, pause, one at a time, on top while running, done at zero | The clock items of checklist 14.8 |
| F4 (done) | Run a done task again | Ticks reach the iPhone and come back |
| F5 (done) | The three settings | New values apply |
| F6 (done) | Reminders in an open Focus (16.8) | The reminder items of checklist 14.8 |

### 16.8 Reminders

Functional spec 14.9. Built as F6, in the Focus window only: no Andy change, no new command to fetch text. Section 19 moves it to a window of its own kind.

- **Parsing** (`reminder.ts`, no DOM): `reminderOf(text)` reads `[H:MM] words` from a task's text (what `tasksOf` leaves of a line, after bullet and box). One case-insensitive pattern, `^\[ *(\d{1,2}) *[:.] *(\d{2}) *(?:([ap])\.?m\.?)? *\] *(.*)$`, takes spaces in the brackets, a dot for the colon, an optional am or pm and no space before the words; with am or pm the hour must be 1 to 12 and becomes `hour % 12` plus 12 for pm. The text is never rewritten. `lastTime(now, reminder)` is the latest time up to now that the hour and minute fell on, built with local `Date` parts, so that it is this computer's clock and follows the daylight-saving change.
- **Judging** (`judge`, pure): a reminder whose last time is at most 10 minutes (`CATCH_UP_MS`) before now, and that this computer has not rung for, rings. Ringing records the time in the store, by the key `uid|HH:MM|words`, and names the key in `fresh`. A done task is skipped and its record is kept, so that taking the tick off ("Remind again?") does not ring at once. Records older than 3 days are dropped. `standings` reads the same store without ringing, for drawing: "rang" when the record equals the last time, else "waiting".
- **No clock.** A reminder is never timed: `matched` in `clock.ts` skips a task that `reminderOf` reads, so no clock is ever matched to one and `followed` drops a clock whose task became a reminder. `rowOf` gives a reminder no play button, `start` and `again` in `focus.ts` do nothing for one, and the question on a ticked one says "Remind again?".
- **The store** is `localStorage` (`desknotes-rung`, a JSON object of numbers) of the app's origin: it is shared by the windows of this computer and kept between starts, and it is not synced. It holds what this computer has done, never the token or text.
- **When the clock is looked at** (`focus.ts`, `look`): at each whole minute while the note has an open reminder (`wake`: one `setTimeout` to the next minute, `untilNextMinute`, and none at all when there is no open reminder, so an idle Focus wakes nothing), and when the window gets the focus, is shown, receives text from the app (`textSet`, `loaded`) or leaves the editing view. Not while editing and not at each key, so text being typed never rings. A timer that ran late (a hidden window, 15.7) or paused (sleep) is caught by the ten minutes.
- **Ringing:** `ring()` in `chime.ts` (below) and `bring_forward` (`windows.rs`), which un-minimises and shows the window and sets it on top, then after 1.5 s sets the on-top state back by `keep_on_top` (pinned or its clock running). It does not call `set_focus`. A window that comes out of a minimise is still made the foreground window by Windows (seen in the test copy), so the keyboard may go to it; a window that was only behind others was not tried with the keyboard elsewhere. Listed in `build.rs` and `capabilities/note.json` (`allow-bring-forward`).
- **The sound** is computed as the chime is (`render` in `chime.ts`): six notes, E5, G5, C6 and again at 1.7 s at 0.6 of the level, each with the overtones of a music box (1, 2, 3.01 and 5.4 times the pitch) and a ring of 0.3 to 0.6 s, normalised to the chime's peak. About 4.2 s. `readyChime()` is called by the first click or key in a Focus window, because a web view may keep a sound quiet until one has asked for it.
- **Drawing:** `cards.ts` shows the words (`nameOf`) and a chip with a bell and the time (`.at`); a row that has rung has `.rang` (filled chip) and, for `GLOW_MS` (10 s) after it rang on this computer, `.glow` (five slow breaths, drawn inside the row so that two neighbours stay apart; `prefers-reduced-motion`: none). `focus.ts` keeps the glowing keys in a map and redraws when the 10 s end. `focus-card.ts` names the words on the card in All notes.
- **Testing:** vitest `reminder.test.ts` (parsing, the last time over midnight and a month's end, ringing once, the ten minutes, the next day, ticking and taking the tick off, two Focus notes, same-time reminders), `clock.test.ts` (no clock for a reminder), `chime.test.ts` (level, silence at both ends, length, the second phrase softer) and `focus-card.test.ts`. The ring and the glow were looked at in a Windows test copy with a reminder two minutes ahead; nothing was tried on a Mac.

## 17. Screen capture

What it does: [functional spec, section 15](01-functional-spec.md#15-screen-capture). **Designed on 2026-12-17, not built.** The one thing tried so far is the Mac spike of 17.1.

### 17.1 Spike on a Mac (2026-12-17)

A throwaway Rust program (not in the repo) with `xcap` 0.10.1, run on macOS 27.2.1 with Rust 1.100 from a session whose host app has **no** Screen Recording permission:

- `Monitor::all()` found three screens: the built-in Retina one (1512 × 982 points, scale 2, captured as 3024 × 1964 px) and two 1920 × 1080 screens at scale 1, at x 1512 and x −1920, both with y −98. Coordinates are in points and can be negative.
- `capture_image()`: 53 ms for the first (Retina) capture, about 6 ms for each of the others. `capture_region(100, 100, 400, 300)` gave 800 × 600 px on the Retina screen and 400 × 300 on the others: the area is in **points**, relative to the monitor, and the result is in **pixels**.
- **Without the permission there is no error.** The capture succeeds and returns an image of one colour (a sample of every 40th pixel found one colour on all three). `CGPreflightScreenCaptureAccess()` returned `false` at the same time. So the app must ask first and never trust a successful capture on its own.
- `Window::all()` listed only 3 windows, again because of the missing permission.
- The throwaway program's `rust-objcopy` printed a warning (`libLLVM.dylib` not found) when stripping debug info. It is harmless and unrelated.

**Not tried:** anything on Windows (DXGI, scaling, two screens). The spike with the permission granted is 17.1a.

### 17.1a Spike C0 in the real app (2026-12-17)

The same capture inside a debug build of the app (`DeskNotes.app`, ad-hoc signed like the release, with its own identifier `com.andy.desknotes.spike` so the real app's permission and data were not touched), started with `open`, so that macOS counts the permission as the app's own, not Terminal's. The code was a throwaway thread run at start (`DESKNOTES_CAPTURE_SPIKE=1`), kept on a local branch, not merged.

- **No permission:** `CGPreflightScreenCaptureAccess` false; every screen captured as one colour, with no error; `CGRequestScreenCaptureAccess` returned false at once and macOS showed its question for **DeskNotes**.
- **After the owner allowed it** (System Settings, Privacy & Security, Screen & System Audio Recording) macOS offered **Quit & Reopen**, and relaunched the app **by itself**, without the environment the app was started with. The permission therefore takes effect only for a new process. Whether the check turns true in the old process without a restart was **not seen**: that process was gone before it could be read.
- **With the permission, in a new process:** `preflight` true; the three screens gave real pictures (a sample of every 40th pixel found 281, 125 and 171 colours) and 31 windows were listed, 30 with a title. The pictures were not looked at, and were deleted.
- **Time, in a debug build** (a release build is faster): 2.0 s for the Retina screen (3024 × 1964) and 0.7 s for each 1920 × 1080 screen. The first spike, with no permission, took 53 ms and 6 ms for blank pictures, so the real cost is the real pixels. A second capture right after took the same time, so there is no big first-use cost. This is slow enough to be felt: the capture must run off the main thread, and only the one screen needed is taken (17.4).
- **For the design:** the app has to say, after the permission is given, that it must be quit and opened again (spec 15.3 already says so); a capture is a screen at a time, not a frozen picture of all three.

**Not seen:** the macOS question after **Don't allow**; what an update of the unsigned app does to the permission; Windows.

### 17.2 Parts and new dependencies

| Part | Choice | Why |
|---|---|---|
| Taking the picture | `xcap` 0.10 (Apache-2.0; Windows and macOS; DXGI on Windows, with `wgc` as an option), Rust side | A few lines of ours would not do: two capture APIs, scaling and several screens |
| PNG | `image`, used through `xcap::image` (it re-exports it, so there is no second dependency to keep in step) | Crop and encode in Rust, exactly, with no copy through the page |
| Clipboard | `tauri-plugin-clipboard-manager` **2.5** (the Tauri 2 line, not the 3.0 alpha) | Writes an image to the clipboard on both systems |
| Save dialog | `tauri-plugin-dialog` **2.9** (the same) | A native Save dialog |
| Mac permission | `CGPreflightScreenCaptureAccess` and `CGRequestScreenCaptureAccess`, declared by hand as `snapping.rs` does for `CGEventSourceButtonState` | Two functions, no crate. Windows has no such step |
| Editor | TypeScript on a `<canvas>`, no framework | As the rest of the UI |

The two plugins are used **from Rust only** (like `opener`), so no page gets their calls. Versions are rechecked when the work starts (the table of section 1).

### 17.3 Windows

| Label | Page | Exists |
|---|---|---|
| `capture-<n>` | `capture.html` | One for each screen (2026-12-24; it was one, `capture`, on the screen of the calling window): from a click on **Capture** until an area is chosen or the capture is cancelled. One capture at a time |
| `shot-<n>` | `shot.html` | One for each picture being edited, until closed |

- **`capture`**: no frame, no shadow, always on top, not resizable, not in the taskbar, placed and sized to the monitor's whole area (menu bar and taskbar included), on the monitor All notes was on. It is opaque (it shows the frozen picture), so no transparency is needed. On macOS it must also appear above the menu bar and the Dock; the window level that does it is a thing to try (17.7).
- **`shot-<n>`**: a normal note-like frameless window, sized to the picture (at most 80 % of the screen), with its own header for dragging. `shot::frame` makes the size: the picture's pixels divided by the screen's scale (so it looks as big as it did), shrunk in its own shape to fit 80 % of the screen, at least 540 points wide for the tools, 70 points taller for the header and the strip of tools; in the middle of the screen it was taken from, and each further editor 24 points down and right, five steps and back. It is created hidden and shows itself when its page has drawn the picture. The window-state plugin ignores it (`with_filter`: `capture` and `shot-*`), or a saved size would be given to the next picture with the same number. The label has a counter, never a path or a name from the picture.
- A new capability file for each of the two pages. `all-notes.json` gains `start_capture` and `open_capture_settings`; `note.json` (the `main` and `note-*` windows) gains `start_capture` only, for the keys.

### 17.4 Rust

State, managed by the app: `Shots`, a map `id → Shot`, where a `Shot` is the frozen RGBA image of one monitor, the monitor's scale and its place in points, or, after the crop, the PNG of the chosen area. Held in memory only, dropped when its window closes (`Destroyed`) or on cancel.

| Command | Window | Does |
|---|---|---|
| `start_capture(hide)` | All notes, note windows | Checks the permission (below); on a Mac without it, returns `denied` (or asks the first time). Takes the picture of every monitor (one thread each, so three screens take as long as the slowest), stores each, the one the calling window is on first, hides the calling window when `hide` is true (the camera button, or the keys in the My desk list; not the keys in Settings or in a note's window, which are meant to be in the picture), opens one `capture-<n>` over each screen. Returns an error string for the other failures. Async, like every command that makes a window |
| `capture_frame` | `capture-*` | The frozen picture as raw RGBA, for the page to draw: 8 bytes of header (width and height, each a `u32`, little endian), then the pixels. No encoding at all, so it is the quickest way to show it |
| `capture_choose(x, y, w, h)` | `capture-*` | The area of the picture of the calling window's screen as fractions of the picture's width and height (0 to 1, any drag direction). Crops the stored image in pixels (`pixel_area`: rounded, clamped to the picture, at least 8 px on each side, else a cancel), stores the PNG under a new number, drops the full picture, closes every `capture-<n>`, shows All notes again and then opens `shot-<n>` (last, so that it is in front). Returns nothing: the page that asks is gone |
| `capture_cancel` | `capture-*` | Drops the pictures, closes every `capture-<n>`, shows All notes |
| `shot_image` (built, C3) | `shot-*` | The PNG of its own picture, as bytes (raw, through `ipc::Response`) |
| `shot_copy` (built, C4) | `shot-*` | The picture with its marks as raw pixels in the body (`frame_bytes`' layout: width, height, pixels; `parse_frame` checks that the size fits the bytes, with no overflow) written to the clipboard as an image. No PNG is made and decoded again |
| `shot_save` (built, C4) | `shot-*` | The picture with its marks as a PNG in the body, and the name to start with in the `x-file-name` header (`safe_name`: no folder parts or odd characters, at most 80, ends in `.png`; the body must start with the PNG signature). Opens the Save dialog (from `spawn_blocking`, as a sheet of the editor, starting in Pictures), writes the file; returns the file's name (never the folder) or `cancelled` |
| (no `shot_close`) | | The page closes its window with `close()`; the editor's `Destroyed` drops the picture. The page asks first (`onCloseRequested`, so Cmd/Ctrl+W and Alt+F4 too) when there are marks that were not copied or saved since they last changed (`needsAsking`); it needs `core:window:allow-destroy` and `core:event:allow-listen` |

- A window never names its picture: Rust takes it from the calling window's label, as for notes (15.3).
- **Permission** (`capture::allowed`, macOS only; on Windows it is always true): `CGPreflightScreenCaptureAccess()`; if false, `CGRequestScreenCaptureAccess()` (macOS shows its question the first time and does nothing after that, and the answer applies after a restart), and the result is `denied`. Nothing is kept about having asked: asking again is harmless. All notes shows the text of spec 15.3 and a button that opens `x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture` through the opener plugin (C2).
- **Mixed scales:** the picker page shows the picture scaled to the window, and sends its area as a fraction of the picture's width and height; Rust turns that into pixels with the picture's own size. This avoids any dependence on the page's `devicePixelRatio`. The picker's window must still cover its screen: on Windows it is placed first and sized after (`put_in_pixels`, shared with the recorder, 21.16), or a screen of another scale than the one the window was made on is only partly covered (found on 2026-12-29 with screens at 150 % and 100 %: 1280 × 720 of 1920 × 1080).
- **Edge cases:** an area partly outside the picture is clamped; one under 8 × 8 px is a cancel; a monitor that disappears while the picker is open (undocked) cancels; two quick clicks on **Capture** start one capture.
- The bytes go through Tauri's binary `ipc::Response`, not JSON. The picker draws them on a `<canvas>` through `ImageData`, so there is no `blob:` URL and **no CSP change** (built in C2). The editor page (C3) decodes the PNG with `createImageBitmap(new Blob([bytes]))`, which needs no `blob:` URL and so no CSP change either.

#### What C2 taught (macOS)

- **The `capture` window** has the label `capture`, its own capability file (`capture.json`: show, focus and its three commands) and is on the window-state plugin's deny list (`with_denylist`), so its size is never saved. It is created hidden and shows itself once the picture is drawn, so there is no flash of an empty window.
- **AppKit only on the main thread.** The window level (25, one above the menu bar's 24) is set with `objc2` inside `run_on_main_thread`. Called from a command's worker thread, macOS stops the app (`EXC_BREAKPOINT`, "Must only be used from the main thread").
- **Size before place.** On a resize macOS keeps the window's bottom-left corner where it is, so setting the position and then the size pushes the window up off the screen. `cover` sets the size first and the position after on macOS (as `keep_top_edge` does for notes), and there the window is also built at the screen's frame. Windows needs the other order (17.4, Mixed scales).
- **One screen (until 2026-12-24):** the screen All notes is on. The owner tried it with three screens and kept this. Replaced, see "Every screen" below.
- **The permission and rebuilds.** An ad hoc signed build has a requirement of its code hash, so macOS forgets the permission after each rebuild. Signing the test build with `codesign --force --deep --sign - -r='designated => identifier "com.andy.desknotes.spike"'` kept it across a rebuild. It says nothing yet about the released app (17.7, item 1).

#### What C3 taught (macOS)

- **Make the editor before the picker is closed.** Made after `destroy()` of the picker, the new window was dead at once: `build()` said Ok, but every call on it (`is_visible`, `outer_position`) failed with `FailedToReceiveMessage`, it had no window events, and the picker never got its `Destroyed`, so the next capture failed with "a webview with label `capture` already exists" and All notes said "Can't capture the screen". The main thread was alive all the time. The cause was not found; `capture_choose` now builds the editor first and closes the picker after.
- **A window of the normal level stays under All notes**, which is always on top; the editor is `always_on_top` too.
- **`data-tauri-drag-region` needs the mouse press.** A `preventDefault()` on the header's `pointerdown` (to keep a text box's focus) stopped the drag; only the buttons and the strip of tools do it now.
- **The picture goes to the page raw** (like the picker's), not as a PNG: nothing to encode or decode, and no question about the content security policy. The PNG is made only for Copy and Save (C4).
- **Diagnosing a window that does not show up:** log each step to a file (`open -n --stderr FILE`), and check a window's state from Rust a second later (`is_visible`, `outer_position`); an error there means the window is not there at all.

### 17.5 The editor (TypeScript)

| File | Does |
|---|---|
| `marks.ts` | The model, no DOM and no Tauri: a list of marks in **picture pixels** (`Arrow {from, to}`, `Rect {x, y, w, h}`, `Text {x, y, text, size}`, `Badge {x, y, size}` for a numbered circle, each with a colour and an id), hit-testing (`hits`, `markAt` for Select; `grabAt` for the drawing tools: an arrow's line and ends, a rectangle's edge and corners, a text's box, a number's circle), move, resize by a handle, delete, and an undo/redo stack of whole-list snapshots (`Marks`). A size is a name (`small`, `medium`, `large`) and a colour is a name; how big a point is (`unit`, the screen's scale: 2 on a Retina screen) is given with each question, so a mark looks the same on every screen and in the saved file. A drag is one step (`begin`, `live`, `end`). A numbered circle does not store its number: it is its place among the circles of the list (`numberOf`), so a deleted one renumbers the rest and undo restores them |
| `marks-draw.ts` | Draws marks on a 2D context: an arrow is a line and a filled head sized from the line width; a rectangle is a stroke and a fill at 20 %; text is drawn line by line in bold system font. Arrows and rectangle outlines are drawn with a canvas shadow (`shadowOn`: 4 points of blur, 2 points down, 60 % black), switched off after each mark so that it does not carry over. Text has no shadow (it muddied the letters): each line is first `strokeText`ed in `haloOf(colour)` (white, or dark for yellow and white; 1 point beyond the letters, with a round join) and then `fillText`ed. A numbered circle is a disc of `ringOf(colour)` (white, light gray for a white circle) with the shadow, a smaller disc of the colour on it (which leaves the ring) and the number (in `haloOf(colour)`). The same code draws the screen and the export |
| `shot-menu.ts`, `shot-prefs.ts` | The two drop-down lists of the strip (**Line width**, **Dashes**), whose choices are SVG pictures of a line (`<select>` cannot show those); and what is kept for next time: `loadLine` and `saveLine` keep `{width, dash}` as JSON in `localStorage` under `desknotes.capture.line` (the store is given, so the tests use a fake; a missing, full or edited value, or a width that is no longer offered, falls back to the plain line, a half-good one keeps its good half). A mark's line is `width` (`thin` 2, `medium` 3, `thick` 5 points) and `dash` (`solid`, `dash` 4:3, `dashdot` 4:2.5:1:2.5, in line widths); a dashed line has square ends and the arrow head is always solid |
| `shot-hints.ts` | One table of the buttons' hints and tool keys (`HINTS`, `hintText`, `toolOfKey`, no DOM): ⌘ on a Mac, Ctrl elsewhere. A button has `data-hint="<id>"`; the page shows a tooltip of its own after 150 ms, because a `title` appears only after about a second on macOS. A new tool, colour or size is a line here and an attribute there |
| `shot.ts` | The page: loads the picture, the canvas at the view scale, the tools, mouse and key handling, the text box (an absolutely placed `<textarea>` over the canvas while typing, drawn into the canvas when it ends; the text is only ever `value` and canvas text, never HTML), **Copy**, **Save…**, **Close** and its "discard?" question inside the page (no `window.confirm`, which macOS does not show) |
| `capture.ts` | The picker page: the frozen picture, the dim, the red guide lines (two 1 px `div`s that follow the pointer until the drag starts), the drag, the size label, Esc |

- Everything is in picture pixels; the view scale is only for showing. Export draws the picture and marks on an off-screen canvas of the picture's real size and calls `toBlob('image/png')`.
- With a drawing tool a press first asks `grabAt`; if nothing is there it draws. `look()` runs on every move with no button down and lights the mark under the pointer (`drawHover`, light grey, not in the export). Alt (`event.altKey`) skips the grab. Esc, with no text typed and no mark selected, closes the window through the same `onCloseRequested` as the button.
- Mouse input uses pointer events with pointer capture, so a drag that leaves the window still ends.
- Keys follow the Note's rule for read only: while a text box is open, the shortcuts (Delete, Ctrl/Cmd + C) belong to the box.

### 17.5a Opening what was saved (2026-12-25)

The page never learns a folder and never sends a path. `saved.rs` keeps **one** path, the file saved last by a capture or a recording (`Files`), and `tell` does the three things that follow a save: it keeps the path, brings My desk forward (`open_notes_window`, so also from hidden) and emits `file-saved` with the file's name to `notes`. `shot_save` calls it after the write, and the editor's page then closes its own window (`cleanVersion` is set first, so the close asks nothing); the recording's save calls it after `close_all`. Two commands, `saved_open` and `saved_show`, take no argument and ask the opener plugin from Rust (`open_path` with the system's default program, `reveal_item_in_dir`), so no permission of the plugin is given to any page; they are allowed to `notes` only (`all-notes.json`) and are in the list of `build.rs`. **Only `.png`, `.gif` and `.mp4` are opened** (`may_open`): the name is the user's, so a file given another extension in the Save dialog is only shown in its folder, never run. A path that is gone gives `The file is not there any more`. My desk's `#saved-line` (`notes.ts`) shows for 15 s on the list page. Tests: the store keeps the last path and the missing file gives the text; `may_open`. Not tried on Windows; on a Mac a PNG opens in Preview, an MP4 in QuickTime Player, a GIF in Preview. **Where the Save dialogs start (2026-12-25):** `saved::start_folder` gives the system's Desktop folder (`desktop_dir`, so a Desktop kept by OneDrive is the one meant), else Pictures; `shot_save` and `rec::save_dialog` pass it to `set_directory`. The dialog does not remember the last folder, as before. **Not tried:** the first save to the Desktop on a Mac (macOS may ask once whether the app may use the Desktop folder).

### 17.6 Testing

- **vitest:** `marks.ts` (hit-test of a thin arrow, of a rectangle's fill and edge, move and resize, handles, delete, undo and redo through many steps, text with several lines); the drag-to-area maths of the picker (a drag in any direction, clamping, the 8 px rule).
- **`cargo test`:** area in points to pixels at scale 1 and 2 and 1.5 with rounding; clamping; the minimum; cropping a stand-in image; the `Shots` map (insert, take, drop on close). The permission call is macOS only and is not tested.
- **`tests/capabilities.test.ts`:** the new commands in `build.rs`, `lib.rs` and the capability files, each only for its own windows.
- **By hand:** the checklist 15.6, on both systems.
- **No test may capture the real screen** or write a picture outside a temporary folder.

### 17.7 To try first, and risks

1. **In the real app on a Mac** (done for the capture itself, 17.1a: it returns the real screen after a restart): the time to *show* a Retina picture in the page (about 24 MB as RGBA), the macOS question after **Don't allow**, and what an update of the unsigned app does to the permission.
2. **The picker window on macOS**: that it covers the menu bar and the Dock, appears above other apps, and takes the keyboard (Esc); and whether it shows over an app in full screen, in another Space.
3. **Windows**: DXGI against `wgc` for a game or a protected window (the picture may be black), scaling at 150 %, and a screen to the left of the main one.
4. **The Save dialog** on macOS from a worker thread, and the clipboard's image on both systems pasted into a chat, a mail and a document.
5. **Size:** a PNG of a whole Retina screen is a few megabytes and takes about 100 to 300 ms to encode; if that is felt, crop first (already so) and encode off the main thread.

### 17.8 Security

- The picture never leaves the process but through the clipboard and the file the user chose. No network call is added and the token has nothing to do with it.
- Only All notes can start a capture, and only the capture and editor windows can call the commands above, each for its own picture.
- A screen can hold other people's information: only the chosen area is kept (the full picture is dropped at once), nothing is written to disk but by **Save…**, nothing is logged, and a closed or cancelled window drops its picture.
- The permission is the user's: the app asks once, never tries to get round a refusal, and never captures without it.

### 17.9 Build order

Each step is its own pull request.

| Step | What | Done when |
|---|---|---|
| C0 (done, 17.1a) | Spike in the real app on a Mac: a thread that checks the permission and captures each screen to a temporary file (kept on a local branch, not merged) | The capture works with the permission and is blank without |
| C1 (built, `capture.rs`) | Rust: permission, capture, crop and the `Shots` map, with tests; `start_capture` takes and keeps the picture, and nothing shows it yet | `cargo test` passes (9 new). **Not tried:** `start_capture` in the running app (no button until C2), and anything on Windows |
| C2 (built) | The picker window (`capture.html`, `capture.ts`, `picker.ts`) and the **Capture** button; the area is only reported in All notes for now | Area chosen and cancelled, **tried on a Mac only** (one screen of three, Retina); not on Windows, not the 1080p screen, not over a full-screen app |
| C3 (built) | The editor window (`shot.rs`, `shot.html`, `shot.ts`) with the picture, the tools (`marks.ts`, `marks-draw.ts`), undo and redo; the temporary "Area chosen" text of All notes is gone. **Close** only closes: its question is C4 | Arrow, rectangle and text can be made, selected, moved, resized, recoloured, deleted, undone and redone. `cargo test` and `npm test` pass (`marks.ts` 25 tests, `shot::frame` 6). **Tried by hand on a Mac** (arrow, rectangle, text, colours, window in front and dragged); not tried: Select's move and resize by the owner, a 1080p screen, Windows |
| C4 (built) | Copy, Save…, Close with the question; `tauri-plugin-clipboard-manager` 2.5.0 and `tauri-plugin-dialog` 2.9.0 (which bring `arboard`, `rfd` and `tauri-plugin-fs`), used from Rust only | The picture is pasted and saved with its marks. **Tried by hand on a Mac** (Copy and paste, Save…, the question on Close); not on Windows |
| C4a (built) | Hints with the platform's shortcut, tool keys, red guide lines in the picker, pointing at marks with any tool, Esc closes with the question | `npm test` passes (`grabAt` 8 tests, `shot-hints` 7). Not yet tried by hand; not on Windows |
| C5 (written) | README (a section on capture, with the permission), changelog, shortcuts | Docs only. **Checklist 15.6 walked through on a Mac by the owner and on Windows by the Windows session; the items not tried are under the checklist (spec 15.6)** |

---

## 18. Clipboard history

**Favorites: 18.6, built, not yet tried by hand; where it differs from 18.1 to 18.5 (rows, window size, "in memory only"), 18.6 wins.** What it does: [functional spec, section 16](01-functional-spec.md#16-clipboard-history). **Designed on 2026-12-18; built for a Mac and for Windows (not yet tried by hand on Windows).**

### 18.1 Parts and what was left out

- `src-tauri/src/clip.rs`: the list (`History`: pure, tested), the state, the watcher thread, the hotkey, the window and the commands. `src-tauri/src/pasteboard.rs`: the few calls that differ by system (on a Mac, `NSPasteboard` and `NSRunningApplication` through `objc2`, which is already a dependency; elsewhere stubs for now).
- New dependency: `tauri-plugin-global-shortcut` 2.4 (the official plugin, used from Rust only; 3.0 is an alpha). The plugin on a Mac registers a Carbon hotkey, which needs no permission.
- **`tauri-plugin-clipboard-x` was not used.** It wraps `clipboard-rs` 0.2 (0.3.6 is current), exposes reading and writing of images, files and HTML to the page, and does not skip copies marked secret. What the app needs, a change counter and the text, is a few lines of `NSPasteboard`.
- The page is `clip.html` + `src/clip.ts` + `src/clip-keys.ts` (pure: which key does what), with its own capability `capabilities/clipboard.json`.

### 18.2 Rust

- **Watcher:** one thread, started at launch, every 400 ms: when the list is on, it reads the pasteboard's change count (`NSPasteboard.changeCount`); when it differs from the last one seen, and was not made by the app's own pick, it reads the text and adds it. The first look after switching on takes what is on the clipboard then.
- **`History`:** a `VecDeque` of `Item { id, text }`; `add` refuses blank and over-long text, moves a repeated text to the front and cuts to the capacity (12, from section 20; 5 until then). Ids are never reused, so a pick of an old row cannot paste a new text.
- **Skipped copies:** on a Mac the pasteboard's type list is read first; a text with one of the three marker types is not read at all. On Windows the format `ExcludeClipboardContentFromMonitorProcessing` is looked for without opening the clipboard, and `CanIncludeInClipboardHistory` (a DWORD, 0 = no) once it is open; text is `CF_UNICODETEXT`, with CR LF turned into LF. A clipboard another program holds open is tried 5 times, 10 ms apart.
- **The window:** label `clip`, made on first use (hidden, frameless, always on top, not in the Dock, on all spaces, no window-state), then shown and hidden. Its size follows the number of rows (`HEADER`, `ROW`, `PAD` in `clip.rs`, the same numbers as in `clip.css`). **Where:** `find_spot` asks the program that had the focus (a Mac, Accessibility: the caret by `AXBoundsForRange`, else the focused box when it is at most 120 points tall; Windows: the system caret, which many programs do not use; else that program's frontmost window, from `xcap` on a Mac and `GetWindowRect` on Windows). A Mac counts points from the main screen's top left, and the screen is `xcap`'s `Monitor::from_point`, so three screens of any scale agree; Windows counts physical pixels, the screen is Tauri's `monitor_from_point`, and the window is sized in physical pixels (width and height times that screen's scale) so that the screen it was on before does not matter. `place_near` (under the caret, above when there is no room) and `place_middle` are pure and tested; with no answer the pointer is used, in physical pixels. The window takes the focus. **Look:** a rounded card (12 points), a hairline edge, light and dark by the system's setting, a short fade-in; a frameless window is square on a Mac, so `round_corners` makes it clear and cuts its content view to the radius (public AppKit calls, so no private-API feature of Tauri). A lost focus hides it.
- **Focus back and paste:** at the hotkey the frontmost program is kept as a `Target` (a Mac: its process id from `NSWorkspace`; Windows: its window handle from `GetForegroundWindow`, left out when it is one of this app's); a pick or Esc activates that program again. On Windows the same is done with `SetForegroundWindow` and Ctrl+V by `SendInput`, which needs no permission (and does nothing to a window of a program running as administrator). After a pick, once that program is frontmost (polled every 20 ms, up to 0.8 s) and 80 ms have passed, the app posts Cmd+V (`CGEventPost`, V with the Command flag). That needs the Accessibility permission (`AXIsProcessTrusted`); without it the text stays on the clipboard, and macOS is asked once per run (`AXIsProcessTrustedWithOptions`).
- **Commands:** `clip_list` (rows: id and a short preview), `clip_pick(id)`, `clip_close`, `clip_clear`. The page gets the previews only; the text goes to the clipboard in Rust.
- **Hotkey:** `Settings.clipboard_hotkey` (the plugin's text, `Control+Super+KeyV`; none = the default of the system, `default_hotkey`) and `Settings.clipboard_paste` (default true). `parse_hotkey` refuses a text that is not a combination or has no Ctrl, Alt or Cmd; `label` writes it for the owner. `set_hotkey` registers the new one first and puts the old one back when that fails. The Settings page makes the text from a key press (`clip-hotkey.ts`: letters, digits, F1 to F12 only).
- **On/off:** `Settings.clipboard_history` (default false) in `settings.json`; the Settings section (folded until opened, as the Andy connection's is; commands `clip_state`, `clip_switch`, `clip_set_hotkey`, `clip_set_paste`, allowed to All notes only) changes it, registers or releases the hotkey, and a switch off clears the list.

### 18.3 Risks, to try on a Mac first

- The Accessibility permission is tied to the app's signature: a release signed ad hoc may lose it after an update, as the Screen Recording one may (section 17).
- Newer macOS versions may ask the user to allow an app to read the clipboard without a paste ("Paste from Other Apps"). Reading the change count should not, reading the text may. **Not tried before this build.**
- Giving the focus back to the previous program after a plain window hides; if it is not reliable, a non-activating panel (`tauri-nspanel`, third party) is the fallback.
- Whether the hotkey is already used by a program the owner has (now changeable).

### 18.4 Security

- The history is in memory only and is neither written, logged nor sent. The page never gets a full text, and the commands are allowed to the `clip` window only. The hotkey and the watcher start with the app when `clipboard_history` in `settings.json` is true; it is true when the file has no such entry (0.7.2; it was false before) and a saved false is kept, so installing a newer version never changes a choice. A switch off clears the list. **Favorites (18.6) are the exception: saved in plain text, still never logged or sent.**

### 18.5 Build order

| Step | What | Done when |
|---|---|---|
| H1 (built, branch `feature/clipboard-history`) | Everything of 16 on a Mac: list, watcher, hotkey, window next to the caret, paste, the Settings switch | `cargo test`, `npm test` pass; **tried by hand on a Mac** |
| H2 (built, branch `feature/clipboard-windows`, on top of H1) | Windows, a hotkey of one's own, **Paste when picked** as a setting | `cargo test`, `npm test`; the Windows layer was type-checked and linted for `x86_64-pc-windows-msvc` in a scratch crate on the Mac, **never run**. Checklist 16.6 on Windows is the Windows session's |
| H3 (built, branch `feature/clipboard-favorites`) | Favorites (18.6, spec 16.7): star, two tabs, `favorites.json`, the 8-row window with a thin scroll bar | `cargo test` (`Favorites`, 12 new), `npm test` (keys); **by hand on a Mac, then on Windows: not yet** |

### 18.6 Favorites (designed 2026-12-19, built)

What it does: functional spec 16.7.

- **`src-tauri/src/favorites.rs`:** `Favorites`, pure and tested: a `Vec<Fav { id, text }>`, newest star first, at most 12 (`add` refuses a 13th, blank or over 64 KB text, and a text already there), `remove`, `contains(text)`, `to_json` / `parse` (`{ "schema": 1, "items": [text, …] }`, newest first; texts that do not fit and repeats are dropped; a file that is not of that form is set aside as `old-favorites-<time>.json` by `set_aside_file`, and the list starts empty). Ids are given at load and never reused in a run, as in `History`.
- **File:** `favorites.json` in the app data folder (the profile's, like `settings.json`), written through `state::write_file` (the same temporary file, flush and rename as a note's), **after every change**, with the list locked so that writes keep the order of the changes. `favorites.json` is in `FIXED` of `state.rs`, which only Rust reads; no page command can name it. Loaded at launch, whether the history is on or not.
- **Commands** (`clip` window, in `clipboard.json`, `build.rs` and `lib.rs`; `tests/capabilities.test.ts` extended): `clip_list(tab)` rows now carry `star: bool` (the history rows are marked by `Favorites::contains`); `clip_pick(id, tab)`; `clip_star(id, tab, on)` (a star on a history row copies its text into `Favorites`; an unstar removes by id, or by text from a history row) returns that tab's rows; a refused 13th star returns an error text the page shows in a short line at the bottom of the window. For **Settings** (`all-notes.json` only): `clip_state` also returns `favorites` (the count), and `clip_favorites_clear`. A favorite pick goes through the same `put_by` path; the history moves the same text to the front if it holds it, and does nothing if not.
- **Window:** `clip.rs` sizes the window as `HEADER + ROW * min(max(history, favorites), 8) + PAD + EDGE` (at least one row, for the empty message), so it is the same on both tabs; `#rows` scrolls (`overflow-y: auto`, `scrollbar-width: thin`, which both WKWebView and WebView2 follow), the chosen row is kept in view. The star is a `button` at the row's right, absolutely placed over a gradient that fades the text. `src/clip-keys.ts` (pure, tested) gets `Tab`, `ArrowLeft`/`ArrowRight` (switch), `Cmd/Ctrl+D` (star) and the first-choice rule per tab (`firstChoice(count, tab)`: row 2 in History, row 1 in Favorites).
- **Privacy:** the page gets previews only, as before; `favorites.json` is the one file of clipboard text on disk, so the checks "no text in the data folder" (16.6) exclude it, and nothing logs its text.

## 19. Reminder

**Built on 2026-12-19**, tried on Windows against a local Andy; not on a Mac. The behaviour is in [functional spec section 17](01-functional-spec.md#17-reminder).

### 19.1 Andy

Andy takes `reminder` as a third `kind`, with every rule of 16.1. No database change: the column takes any text, items are lines of the note, and Andy does not read the schedules. Its web pages learn to make, label and keep the kind. Andy goes live first; until then a save that creates a Reminder is answered `422`.

### 19.2 The kind in the app

| Where | Change |
|---|---|
| `notes.rs` | `Kind::Reminder`, named `reminder`. An unknown name is still a note |
| `color.rs` | A Reminder's window uses the Focus papers |
| `windows.rs` | The first title is **New reminder** |
| `new_note_command`, `api.ts` `newNote` | Take the kind from All notes in place of the `focus` flag |
| `tray.rs`, `notes.html` | **New reminder** |
| `state.rs`, `notes_list.rs` | The whole text goes to the card for a Reminder, as for a Focus |
| `api.ts` `start()`, `main.ts` | Know `reminder`; its box is the plain textarea, as a Focus's |

`settings.json`, the list and every save carry the kind already (16.1), and `color.js` sets it on the page.

### 19.3 The window

- `list-view.ts` has what both lists share (the two views, header, ticking), `focus.ts` what only a Focus has (clock, dial, limits) and `reminder-view.ts` what only a Reminder has (when to look at the clock, ringing, glow). `kind.ts` names the kinds.
- `chime.ts` and `bring_forward` are kept.
- The special cases for a reminder leave the Focus: `matched` in `clock.ts`, the missing play button and the "Remind again?" question.
- `limits.ts` applies to a Focus only. `public/sticky-focus.js` still says which lines are items, and is not changed.
- `focus-card.ts` gets the card of a Reminder (functional spec 17.8).
- The count of a Reminder, in its header (`tally` in `list-view.ts`) and on its row, is `openCount` and `countWords` in `reminder.ts`: the items not ticked; nothing for none.
- **The done chime after a ring.** When one that rang rings only once (`anyOnce`), `ring()` also plays the chime of a done task, 3 s after the ring starts (`DONE_AFTER`), so that the two are not heard over each other. It does not wait for the tick, which may have to wait for the network.
- **The app ticks a one-time reminder that has rung** (`rungOnce`, and `tickRung` in `reminder-view.ts`, after each `judge`). It writes by itself, so it first calls `Session.latest()` (`Sync.latest`): a check with Andy that must succeed, unless there is unsent text. When it fails, the look of the next minute tries again. It waits while the form or the editing view is open, then judges once more, so that the ticked line is known and **Remind again?** is not ticked straight back. Two computers that tick at once save the same text, which Andy takes without a new version.
- The paper is CSS on `data-kind="reminder"`: the Focus's paper colour, with no lines (20.7).
- **Quieter look (2026-12-25, functional spec 18.12):** one block at the end of `styles.css`, the rows are under `:root[data-kind="reminder"]`, so the rows of a Focus and the cards of My desk are untouched; the variables are on `:root` (the add buttons, in every window). Four variables built from `--ink` (`--quiet-bg` 6 %, `--quiet-ink` 70 %, `--quiet-faint` 38 %, `--quiet-line` 9 %) make the grays, so they follow a dark paper (charcoal) without a second set. `#cards` takes `--line`, `--faint` and `--track` from them. `:root` also has `--add-bg`, `--add-ring` and `--add-ring-hover`, used by `.add-item` (+ Focus, + Reminder), `#add` (+ Note in My desk) and `#new-note` (the + of a Note), so the four buttons are one style and a change is made once. The tag `.at`, `.task.rang .at` (no fill: only its bell's `fill` is `--accent`; the pill, `--quiet-bg`, is drawn on `button.at:hover` only, and the tag's box starts 8 px left of the words, `margin-left: -8px`, so that the bell lines up with them), `.task.done .at`, `.task.done .mark` and `.add-item` are restated there; the selectors are longer than the old ones, so the old rules stay for the Focus. Seen in a browser page of the same markup and styles (light and charcoal, 350 x 290); not yet in the app.

### 19.4 Schedules

A new `schedule.ts`, with no DOM, is the one place that knows the syntax:

| Function | Gives |
|---|---|
| `read(text)` | the schedule and the words, `unreadable`, or none |
| `write(schedule)` | the bracket, as the form and the year-filling write it |
| `last(now, schedule)`, `next(now, schedule)` | the times, built from local `Date` parts, so they follow the computer's clock and daylight saving |
| `describe(schedule)` | the words of the chip |

- `reminder.ts` judges with these in place of its hour and minute. Its key uses `write(schedule)`, so another spelling of the same schedule does not ring again.
- The store of what has rung also keeps when a key was first seen, which the missed rules need (17.6). Records of a dated item are kept as long as the item is in the text, not 3 days.
- The year is written into the textarea by the same `input` path as a tick, when editing ends or text arrives, and only in a window that can be edited. Two computers write the same text, which Andy takes as no change (Andy spec 5).
- The form (`reminder-form.ts`, markup in `index.html`; what it writes is in `reminder-choice.ts`, with no DOM) writes the line by that path too. It uses the web view's own date and time pickers, not yet tried on a Mac.

### 19.5 Ringing with the window closed

No watcher and no second reader of schedules: **a closed Reminder keeps a hidden window**, which syncs and rings as an open one does. The app already makes hidden windows for notes with unsent text (`open_kept_notes`).

- `release_note` does not destroy a Reminder's window.
- At the start, and when a list round brings a Reminder that has no window, Rust makes a hidden one.
- When it rings, `bring_forward` also marks the note open. With the setting off, it shows the window behind the others and does not raise it.
- `windows::keep_reminders` makes the hidden windows, at the start and after each round of the list. The tray click leaves them alone, and so does **Show all** unless the Reminders was put away with **Hide** (13.4).
- **Tried on Windows (2026-12-19):** two windows hidden for 11 and 12 minutes rang at their minute, their one-minute timers a few milliseconds late; the audio engine ran (not listened to); each hidden window took about 35 to 50 MB of private memory.
- **Still to try on a Mac:** the same, App Nap included.

### 19.6 Testing

vitest: reading every form of 17.3 and writing it back; `last` and `next` over midnight, month ends, a 29 February and a daylight-saving change; the missed rules; the card. A Focus task that starts with a time is an ordinary task. `cargo test`: the kind's name, `settings.json`, the list and a save with `reminder`. By hand against a local Andy that takes the kind: a ring, a ring with the window closed, **Remind again?**, the form, the three kinds side by side.

### 19.7 Build order

| Step | What | Done when |
|---|---|---|
| R0 | Andy takes `reminder`, and its web pages (Andy repo) | The list returns it |
| R1 | The kind, the menus, the Reminder window with the ringing of today (a time only); a Focus stops reading times. One pull request, so that reminders always ring somewhere | A Reminder rings on both computers |
| R2 | The paper and the card in All notes | The three kinds are told apart |
| R3 | Schedules: days, dates and repeats, chips, **not read**, the missed rules | The table of 17.3 rings as written |
| R4 | The form | It writes each sort |
| R5 | Ringing with the window closed, and its setting | The items of 17.11 |

## 20. My desk, one Focus, one Reminders

**Designed on 2026-12-19. Steps D0 to D4 are built, released in 0.7.0.** The behaviour is in [functional spec section 18](01-functional-spec.md#18-my-desk-one-focus-one-reminders-desktop-toolkit). The pages, commands and labels keep their names in the code (`notes.html`, `NOTES`).

### 20.1 One of each

- Two fixed ids, `focus` and `reminders`, as the main note has `main`. Andy takes any id of lowercase letters, digits and dashes (Andy spec 13.1), so two computers that make one offline make the same note. No change to the API.
- `notes::home_of` says which note a row stands for, as Andy's page chooses (Andy spec 13.12): the fixed id, listed or with unsent text here; else the note of that kind changed last, listed or with unsent text here; else the fixed id, not made yet. Nothing is remembered.
- The two rows (`open_list_command`) open it; the tray no longer has items for them (2026-12-21). One that is not on the list is made as a new note is (`created_here`), so nothing is sent until something is typed. `new_note` makes Notes only, and only a Note window has **+**.
- `list_notes` answers `{ focus, reminders, notes, full }`: the two rows are taken out of the cards, and are there, empty, when there is nothing.
- **In `sync.ts`, for the two fixed ids only**, with tests:
  - One made here is read all the same, at the start and once it is listed: another computer may have made it. Text typed before that is sent and replaces the other, which Andy keeps as a backup.
  - `410`, or `404 no such note`, with nothing unsent does not close the window: the copy is set aside, the note is emptied (version 0, `created_here`), and the first text typed brings it back.
- `keep_reminders` makes no hidden window for a Reminder with no text here that is not on the list.
- **Delete.** A note window asks `delete_offered` when it starts and each time its menu opens (`notes::is_kept`): no for `main`, for the two fixed ids, and for an older Focus or Reminders that stands in its row now.
- The kind of a note cannot change, so a note that Andy already holds under `focus` or `reminders` with another kind is opened as what it is. Nothing makes one today.

### 20.2 Adding a task

- `index.html` has the box (`#task-form`) and its button (`#write-task`); `task-form.ts` writes the line by the same `input` path as typing (`host.write`), so the local copy and sync need nothing new.
- The box's limit is `limitTyping` of `limits.ts`, the one the textarea has, not `maxlength`, which would count an emoji as 2 or more.
- Words in the box are written by `keepWords` (`list-view.ts`): before the editing view opens, and first thing on `closing` and `flush`, so that a new note with words only in the box is not thrown away as blank.
- `list-view.ts` gives `add` to each kind of list: the box, or the reminder form. Ctrl+N calls it in those two windows; `#new-note` belongs to Note windows only.
- The showing view is drawn anew at each change: the list keeps its scroll position, and an added line is scrolled to.

### 20.3 No limit on tasks

- `settings.json`: `focus.tasks` is no longer read or written; an old value is ignored.
- `limits.ts` passes `{ tasks: Infinity, chars }` to `sticky-focus.js`, which is still copied unchanged. When Andy removes its own task limit, copy the file again.
- The count under the editing view shows the line's length only.
- The progress marks need no change: `list-view.ts` (`MOST_SEGMENTS`) and `notes.ts` (`MOST_MARKS`) already draw none above 8 tasks.

### 20.4 Clipboard history

- `COUNT` in `clip.rs` becomes 12. `clip-keys.ts` already takes 1 to 9.
- The window is 626 points tall with 12 rows (`HEADER + 12 × ROW + PAD`). Its height is cut to the screen's free height less the margin, and the list scrolls, keeping the chosen row in view (`clip.css`, `clip.ts`).
- The history's switch stands on its section's heading in `notes.html`; a click on it is not a click on the heading; switching on opens the section, so that the hotkey is seen, and switching off folds it.

### 20.5 The name

- `productName` and the window titles in `tauri.conf.json` and the code; the README.
- The identifier `com.andy.desknotes` stays: the settings, local copies and keychain entry hang on it.
- The exe stays `desk-notes.exe`, and the repository, package and keychain entry keep `desk-notes`.
- **Windows:** the installer names its folder, uninstall entry and start-at-login entry after `productName`, so this one would install beside the old. `windows/installer-hooks.nsh` first runs the old uninstaller silently, which closes a running DeskNotes and keeps the app data, and writes the start-at-login entry again under the new name (not one switched off in Task Manager). Tried on 2026-12-19 with two throwaway product names and their own identifier, both cases.
- **Mac:** the owner removes the old app. `old_name.rs` turns start at login on again under the new name when `DeskNotes.plist` is there, then removes it. Not tried: no Mac here.

### 20.6 Build order

| Step | What | Done when |
|---|---|---|
| D0 | Andy: no task limit on the web, and its **+ New** opens `focus` and `reminders` (Andy repo) | The web page takes a fourth task and opens the same two |
| D1 | No task limit; 12 clipboard texts | The two items of 18.7 |
| D2 | My desk: the two rows, one of each, the tray | One of each on both computers |
| D3 | **+ Focus** and **+ Reminder** | The items of 18.4 |
| D4 | The name | An update over 0.6.0 keeps everything and leaves one app |
| D5 | **+ Note** footer, plain rows, signs in the windows (20.7) | The items of spec 18.9 |

### 20.7 The footer, plain rows and signs in the windows

Spec 18.9. All in `notes.html`, `index.html`, `src/notes.ts` and `src/styles.css`; no Rust.

- **Footer:** `#add` moves out of the header into `<footer id="desk-bar">` after `<main id="list-page">` (so the status line stays above it). The Settings page hides the whole footer (`deskBar.hidden`) where it hid the button. The button keeps its id, the `desk.full` disabling and the hint.
- **No patterns:** the `::before` rules of the rows and of the windows (`:root[data-kind=…] body::before`, the Reminders textarea's lines), the `--dots` colours and `public/focus-dots.svg` are gone. The `--paper` colours stay.
- **Dividers (Reminders, editing view):** `src/item-lines.ts` lays the text out in a hidden copy (one block for each line, the textarea's own width, font and padding), reads where each non-blank line ends and sets the textarea's `background` to one 1 px gradient for each of those, `local` so that they scroll with the text. It looks again after typing and `follow`/`textSet` of the Reminders behaviour, when the textarea changes size (`ResizeObserver`), and when the text size changes (`--note-size`). Nothing is drawn for a Focus or a Note.
- **Signs:** `index.html` has the two `.chip` signs (the ones of the rows, `chip focus`, `chip reminder`) at the start of the header, with the class `kind-sign`; CSS shows the one that fits `:root[data-kind]` and nothing for a Note. `pointer-events: none`, so the header's drag region still works.

### 20.8 Clear done

Spec 18.10. No Rust.

- `src/clear-done.ts` owns `#clear-bar` in `index.html`; `list-view.ts` calls its `offer(shown, lines)` at each drawing. The lines are the ticked ones, or what the kind's `clearable` says (`finished` in `reminder.ts`: not a repeating reminder).
- Clearing is one edit, written as typing is (`without` in `tasks.ts`), so it is saved and synced like any other. No new request and no `latest()` first: it is the person's own click, on the list they see.
- **Undo** keeps the text before and after in memory and is dropped once the editor holds anything but the text after. It puts the old text back with an `input` event of type `historyUndo`, so that the Focus limit does not cut a long line that came from another computer.
- CSS hides the bar while the **+ Focus** box is open; the reminder form lies over it.


## 21. Screen recording

Spec 19. Designed on 2026-12-20; R1 and R2 are built (21.8, 21.9). Rust, a new set of small windows, and one new encoder dependency for the GIF.

### 21.1 Parts and new dependencies

| Part | Choice | Why |
|---|---|---|
| Taking frames | `xcap` 0.10, already used: `Monitor::video_recorder_with_options` gives a stream of RGBA frames with timestamps, on macOS and Windows. `region` (the area, in monitor units), `fps` (a cap) and `channel_capacity` are used | No new dependency |
| Pointer | macOS: `captures_cursor: true` (drawn by `xcap`). Windows excludes it, so the pointer is **drawn by us** (a small arrow bitmap at `GetCursorPos`) on Windows; the Mac position is not needed | Windows has no pointer in the frames |
| Own windows | Our frame windows lie outside the area, so they are not in the crop; `excludes_own_windows` is left as `xcap`'s default | The frame is never in the picture |
| GIF | `gif` (MIT or Apache-2.0) for writing (per-frame position, size, delay, transparent index and disposal, all of which the compression below needs) and `color_quant` (NeuQuant, MIT) for the palette; **checked first** against `xcap::image`'s own GIF encoder, which is used instead if it can set those same things | Add a dependency only when a few lines would not do |
| Better palette | Not `imagequant` (GPL-3.0-or-later; there is no licence file in the repo). If NeuQuant smudges flat UI colours (21.6, 4), try a median cut of our own, a few dozen lines, on a histogram | The colours of a screen are few and flat |

**The GIF compression** (spec 19.3), in the order the encoder does it, all lossless to the eye and always on:

1. **Equal frames:** a frame equal to the one before, with no channel of any pixel more than 4 (`TOLERANCE`, colour noise) off, is not stored; the delay of the one before grows. A blinking cursor is a change and is kept.
2. **One global palette:** built once from a sample of the frames (about 20 spread over the recording, pixels counted in a histogram, then NeuQuant or a median cut to the quality's number of colours), one index kept for transparent. The same colour is always the same index, so equal pixels stay equal from frame to frame.
3. **Changed rectangle:** the bounding box of the pixels that differ from the frame before (after the palette), written as the frame's own position and size, and, inside it, the unchanged pixels set to the transparent index; disposal "do not dispose", so the frame is drawn on top of the one before. The first frame is whole.
4. **No dither at any quality.** Tried in R1 (21.8): an ordered dither with a fixed pattern keeps the changed box small enough to work, but still made the file 35 to 40 % bigger and put a dotted texture on flat colours. Error diffusion was not tried: its noise is different in each frame and would defeat 3.
5. **LZW** by the `gif` crate, as it is.

The quality (19.3) only chooses the number of colours and the scale; 1 to 5 are not switches.
| Scaling | `xcap::image::imageops` (already in `capture.rs`) | As the picker |
| MP4 | **The system's encoder** (decided in R4, 21.15): AVAssetWriter on a Mac (`objc2-av-foundation`, `objc2-core-media`, `objc2-core-video`, `objc2-foundation`, `block2`), Media Foundation's sink writer on Windows (the `windows` crate, more features). Not `openh264`: built from source it leaves the H.264 patent fees to us, and it writes no MP4 (the `mp4` crate was last released in 2023) | No codec in the installer
| Save dialog | `tauri-plugin-dialog`, as the editor's **Save…** | Already there |
| Sound in an MP4 | The system's capture and AAC encoder (21.17) | No codec in the installer |

### 21.2 Windows

The middle of the frame must let the mouse through, and a window cannot do that in part (`set_ignore_cursor_events` is for the whole window). So the frame is **four small windows around the clear area**, all frameless, transparent where they are not drawn, always on top, not in the taskbar, none taking the focus, neither when it opens nor when it is clicked (`focused(false)` and `focusable(false)`; Windows found the click took it; since 2026-12-28 the header is the exception when the frame opens, see the end of 21), and moved together by Rust:

| Label | Page | Is |
|---|---|---|
| `rec-top` | `rec.html` | The header: title, drag, **x** |
| `rec-bottom` | `rec.html` | The bar: size, FPS, format, quality, **Record** or **Stop** |
| `rec-left`, `rec-right` | `rec.html` | A thin strip each, the resize grip and the side of the border |

- One page, `rec.html`, reads its label to show its part. The frame is a rectangle (x, y, width, height of the clear area, in physical pixels) held in Rust as the one truth; each window is placed from it (header above, bar below, strips at the sides). A drag sends the pointer's movement to Rust (`rec_move`, `rec_resize`) and Rust places the four, so they do not drift apart.
- The window-state plugin ignores `rec-*` (add to `with_filter`). One capability file, `recorder.json`, for `rec-*`; `tests/capabilities.test.ts` gets the new label and the commands.
- Mac: a window level above other apps, as the picker has (`above_menu_bar` in `capture.rs`); Windows: always on top.
- The apps behind the area get the clicks because there is no window over it. A thin border drawn by the four windows (the top, the bottom, and the strips) is outside the area by one pixel.

### 21.3 Rust

New `src-tauri/src/recorder.rs`, state `Recorder` (managed): the frame, the settings, and, while recording, the thread and the temporary file. Settings `rec_fps`, `rec_format`, `rec_quality`, `rec_size` in `settings.json` (`settings.rs`, with defaults 8, `gif`, `medium`).

| Command | Window | Does |
|---|---|---|
| `rec_open` | My desk | Checks the permission (as `start_capture`), refuses while a capture or a recording goes on, hides My desk, opens the four windows around the middle of the screen, with the last size |
| `rec_move(dx, dy, last)`, `rec_resize(edge, dx, dy)` | `rec-*` | Move (also while paused, 21.11) or resize the one frame, above the smallest size, place the four windows; a move may cross screens until `last` drops it on one |
| `rec_settings`, `rec_set(fps, format, quality)` | `rec-bottom` | Read and keep the choices; refused while recording |
| `rec_dismiss` | `rec-bottom` | **OK** under a message of something that went wrong: the message goes, the choices come back |
| `rec_start` | `rec-bottom` | Waits 1 second, then starts the thread; locks the frame |
| `rec_pause`, `rec_resume` | `rec-bottom` | Hold and go on with the recording (21.9) |
| `rec_stop` | `rec-bottom` | Ends it, also while paused; the encoder runs and the page is told its progress |
| `rec_close` | `rec-top` | Closes the four windows and brings My desk back; refused while recording or saving |

- **The thread** reads frames from `xcap` (`region` the clear area), turns each into the working size (the area's own, at most the quality's width of 19.3), draws the pointer on Windows, drops it if it equals the one before (the delay of the one before grows), and appends it with its timestamp to a **temporary file** in the system's temporary folder (one name per recording, deleted at the end, on cancel, on quit, and at the next start if one is left over). At 60 seconds, or on `rec_stop`, it ends.
- **The encoder** reads the file back, makes the palette from a sample (21.1, step 2), compares each frame with the one before to find what changed, and writes the GIF to a second temporary file (steps 1 to 5 of 21.1), reporting progress with a page event (`getCurrentWebviewWindow().listen`, as the other pages); then the Save dialog moves the file to the chosen place. Cancel deletes it.
- Time and size for the bar come from the thread through the same event, twice a second.
- Pure functions with tests, as `capture.rs` has: the frame's clamping and the placing of the four windows; the working size for a quality and a width; the equal-frame test with its threshold; the palette from a histogram and its size for a quality; the bounding box of the changed pixels and the transparent fill; the delay in hundredths of a second from timestamps.
- Errors are returned to the bar as text (disk full, no permission, no picture); nothing panics on a bad value.

### 21.4 TypeScript

`rec.html` and `src/rec.ts` (one page, four parts, by label), `src/rec-bar.ts` (the choices and the states **ready**, **starting**, **recording**, **saving**, with no DOM or Tauri imports, like `sync.ts`, so it is tested), `src/rec.css`. The button and its icon are in `notes.html`, `src/notes.ts` calls `recOpen`; `src/api.ts` gets the commands.

### 21.5 Testing

- `cargo test`: the pure functions above, and the encoder on a few made-up frames (size, loop, delays, equal frames stored once).
- `npm test`: `rec-bar.ts` states (what each state allows), `tests/capabilities.test.ts` (which window gets which command).
- By hand on a Mac and on Windows: the checklist of spec 19.5.

### 21.6 To try first, and risks

1. **Speed.** That `xcap` gives 8 to 15 frames a second of a small area on a Retina Mac and on Windows with DXGI, and what it costs in processor time while a page is also running.
2. **The four windows.** That they move together without a visible lag, never take the focus from the app being recorded, stay above a full-screen app on a Mac, and give a clean one-pixel border at 125 % and 150 %. If they do not, the fallback is one transparent window that lets the mouse through by following the pointer.
3. **The file.** The temporary file for 60 seconds at the largest size (about 1000 × 600, 15 fps, 900 frames is about 2 GB of raw pixels before the equal-frame test): measure, and if it is too big, store each frame as it is made into a palette picture, or lower the size at High.
4. **Quality and size.** The numbers of 19.3 against real recordings: what looks well enough, how large a minute of text on a page and of a video are. **The compression itself:** the same recordings as a plain GIF (a palette for each frame, dithered, whole frames) and as the compressed one, to see what each of steps 1 to 4 of 21.1 gains; and whether NeuQuant keeps flat colours (a window's grey, a button's blue) clean or needs the median cut.
5. **The pointer on Windows.** That the arrow lands on the right pixel at 150 %, and on a second screen.
6. **Own windows on Windows.** That none of ours (a note over the area is meant to be recorded) is wrongly left out.

### 21.7 Build order

Each step is its own pull request; GIF first.

| Step | What | Done when |
|---|---|---|
| R1 (built, `gifenc.rs` and `recorder.rs`; results in 21.8) | `recorder.rs`: frames from `xcap` into the temporary file, working size, pointer on Windows; the GIF encoder **with its compression** (21.1: equal frames, one palette, changed rectangle, no or ordered dither), with tests; a debug command that records 5 seconds of the screen's middle to a file (not in the release build, not in the page). Also 21.6 items 1, 3 and 4 measured, a plain GIF against the compressed one, and the numbers written into 19.3 | `cargo test` passes; a GIF of a real screen is made on a Mac and on Windows and plays right, with no flicker and no leftovers of earlier frames; speed and the size of both kinds noted |
| R2 (built, `rec.rs`, `rec.html`; 21.9) | The frame (21.2): `rec.html`, `rec.ts`, `rec-bar.ts`, the four windows, move and resize, the button in My desk, **Record**, 1 second, **Stop**, 60 seconds, the progress and the Save dialog; one fixed quality (Medium) and 8 FPS | A GIF is recorded and saved from the frame, on both systems; 21.6 items 2 and 5 answered |
| R3 | (The choices FPS and quality, remembered in `settings.json`, came with R2.) The approximate file size in the bar (built after R2, 21.12), **a full disk (built, 21.13)**, the rest of the errors and the clean-up (quit, cancel, leftover files), README and changelog; the checklist of 19.5 walked through | The checklist is ticked on a Mac and on Windows, except what is listed as not tried |
| R4 (built on a Mac and on Windows, 21.15) | **MP4**: a spike for the encoder (21.1), then the format in the bar and the bitrate for each quality; the file saved the same way. **R4a** the shared part and the Mac's AVAssetWriter; **R4b** Windows' Media Foundation (`mp4_win.rs`) | An MP4 is recorded, saved and played on both systems; the choice is remembered |

### 21.8 Results of R1 (2026-12-20, on a Mac)

Built: `gifenc.rs` (quality, working size, equal-frame test, palette, changed box, the GIF; 11 tests), `recorder.rs` (`Spool` in a temporary file, `record` over `xcap`, the pointer's arrow, `debug_from_env`; 4 tests). Added `gif` 0.14 (without its own `color_quant`) and `color_quant` 2.0; nothing else. A debug build started with `DESKNOTES_REC_DEBUG=<path>` records the main screen's middle and writes the GIF (the variables are in the comment on `debug_from_env`); `DESKNOTES_REC_KEEP=1` keeps the frames, and `DESKNOTES_REC_RAW=<path> cargo test measure_a_kept_clip -- --ignored` compares ways to encode them. None of it is in a release build.

Measured on a Mac with a Retina main screen, on a test window that is the worst case for a GIF on purpose (text scrolling every frame, a moving button, a blinking cursor, a smooth strip of colour that moves): 63 frames of 1000 × 563 in 8 seconds. Optimised build; an unoptimised one is about 15 times slower in the scaling.

| | Size | Share of the plain GIF |
|---|---|---|
| Plain: a palette for each whole frame, 256 colours | 6.5 MB | 100 % |
| Whole frames, one palette, 64 / 128 / 256 colours | 4.1 / 5.4 / 6.2 MB | 64 / 84 / 96 % |
| **Changed box only, one palette, 64 / 128 / 256 colours** | **1.0 / 1.4 / 1.7 MB** | **16 / 22 / 26 %** |
| The same with an ordered dither | 1.4 / 2.0 / 2.3 MB | 21 / 30 / 36 % |

- **The changed box is what pays:** about 4 times smaller than whole frames at every palette size, on a clip where text moves all the time. A still screen with one thing changing gains much more. One palette alone gains little against a palette for each frame.
- **The dither is out** (above); with it a flat grey background had a visible dotted texture.
- **`xcap` sends a frame only when the screen changes** (macOS; Windows duplication does the same): a still screen gave 1 frame in 8 seconds. The end of the film is therefore the clock's, not the last frame's (`record` does so), and the last frame is shown until then.
- **Speed:** 63 frames received in 8 s at a cap of 8 (7.9 a second); making a frame ready (scaling, comparing, writing) took 19 ms. Making the GIF from 63 frames of 1000 × 563 took about 0.5 s.
- **The temporary file** was 142 MB for those 8 seconds (about 18 MB a second at High, 1000 × 563, 8 FPS): a full minute at High is about 1 GB, at Medium (750 wide) about 0.6 GB, at Low about 0.3 GB, and 15 FPS nearly twice that. It is deleted when the recording ends. If that proves too much (R3), a frame can be kept as indexes once the palette is made from the first seconds.
- **Not measured:** a screen that is mostly still (the usual demo), where the gain should be far larger; Windows at all; a second screen; the pointer's arrow on Windows (drawn by `draw_pointer`, tested for its shape only); the real quality choice by eye on a page of text (the numbers of 19.3 stand until then).

### 21.9 R2 as built (2026-12-20)

Built: `rec.rs` (the frame, the four windows, the commands, the run), `rec.html`, `src/rec.ts`, `src/rec-bar.ts` and `src/rec-drag.ts` (with `tests/rec-bar.test.ts`), `src/rec.css`, the film button in My desk (`notes.html`, `notes.ts`), `capabilities/recorder.json` for `rec-*`. Changes from 21.2 to 21.3, made while building:

- **The windows are opaque.** A transparent window on a Mac needs `macOSPrivateApi`, which the app does not use. So the two side strips are the border itself, 6 logical pixels wide (4 until 2026-12-21, when the frame was made easier to take hold of): a 1 px grey outer line and a 5 px inner line, blue (red from Record on). The header and the bar are white panels as wide as the area and the two strips together; they have the grey line round their outside and continue the blue or red line under and over the clear area. The clear area is still the one place with no window over it.
- **Units.** The frame is held in `xcap`'s unit (points on a Mac, pixels on Windows); `ui` is how many of them make a logical pixel (1 on a Mac, the screen's scale on Windows). Header 34, bar 48, strip 6, smallest frame 480 × 100 and first size 640 × 360 are logical pixels. The pure functions `fitted`, `centred`, `moved`, `resized`, `placed` and `region_of` are tested; a screen smaller than the smallest frame does not panic.
- **Commands.** `rec_open` (My desk), `rec_status`, `rec_move(dx, dy)`, `rec_resize(edge, dx, dy)`, `rec_start(name)`, `rec_stop`, `rec_close` (the frame). `rec_set(fps, quality)` sets the choices of the bar (only while ready) and keeps them, with the frame's size when the frame closes, in `settings.json` (`rec_fps`, `rec_quality`, `rec_size`; a value that is not one of the choices gets its default); there is no `rec_settings`, `rec_status` carries them. The pages are told with one event, `rec-state`, whose payload is a `View` (phase, size, milliseconds, frames, progress, error). A drag sends the pointer's `screenX` and `screenY` movement, added up while a call is on its way (`Coalescer`), so a fast drag does not queue calls; the window under the pointer moving does not change it.
- **One claim.** A recording and a capture share `Shots::begin` and `end`, so the camera, its keys and the film button do nothing while the other goes on (spec 19.4).
- **The run** (`rec::run`): one second, then `recorder::record` on a blocking thread, with the bar's clock the wall clock (a still screen sends no frames), then `gifenc::encode` to a temporary `.gif` with progress, then the four windows are **hidden** and the system Save dialog opens (no parent window: on a Mac a sheet would hang from a bar 44 px high); **Cancel** or a saved file closes the frame and brings My desk back. An error at any point (no picture, disk, the dialog) shows in the bar and leaves the frame open and ready. The file moves to its place by rename, or copy where the disks differ. All temporary files (`desktop-toolkit-rec-*`) are deleted by a guard, and the ones a quit or a crash left are swept when the app starts.
- **Quitting during a recording** sets the stop flag; the frames are in a temporary file that the start sweep removes.
- **Windows:** the recorded area is one pixel smaller on each side (`region_of` with an inset), so that a rounded edge of the frame cannot leave a line in the picture.
- **Look.** The header and the bar are white with the ink and the soft greys of My desk: the title, a film badge and the size at the right in the header; FPS and quality as two segmented controls (the chosen one raised and white), a GIF chip and a red **Record** in the bar. While recording the bar has a breathing red dot, the time, a progress line of the 60 seconds, the approximate file size and a dark **Stop**; the header says **Recording**. The state of each part is worked out in `src/rec-bar.ts` (tested).
- Not in R2: format other than GIF, the README. (The approximate file size in the bar came after R2: 21.12.)


### 21.10 Pause and Resume (2026-12-21)

Spec 19.2, item 3a. **Nothing is appended to a GIF**: the frames are already written to the raw temporary file as they come, so a pause does not save anything, and the GIF is made once at Stop from the whole file (one palette for the whole recording, each frame against the one before it, which a GIF made piece by piece could not have).

- **The recorder** (`recorder.rs`) takes a `Control` (stop, pause, and the recorded milliseconds it writes) in place of the stop flag. While paused it keeps the `xcap` recorder running (no restart cost, no new failure on Windows) but lets each frame go, keeping only the newest: it is what the screen shows at Resume, and is added then at the moment of the pause on the recorded clock, so that the GIF does not show a stale picture until the next change on a screen that only changes when it changes.
- **The clock** is a `Timeline`: wall time less the time paused. A frame's time is its time since the first frame less the time paused, so the picture before a pause is shown until the next frame after Resume, with no gap. The 60 seconds are `recorded` against `LONGEST`. A pause waits for the first frame (before it the two clocks are not the same).
- **The trim.** A stretch that ends with Pause or Stop gives up its last 400 ms (`TRIM_MS`, at most half of the stretch): `Timeline::pause` moves the end back, and `Spool::truncate_after` drops the frames after it (the file is cut and goes on from there). The one before is compared against nothing after a cut (`last` is cleared), which at worst keeps one frame that equals its neighbour.
- **Rust** (`rec.rs`): a `Paused` phase, `rec_pause` and `rec_resume` (a no-op from any other phase), `rec_stop` also from `Paused`; the bar's clock reads `Control::recorded_ms`, so it stands still. `rec_close` stays refused. The state reaches the pages as `paused`.
- **TypeScript:** `rec-bar.ts` gives the bar a list of buttons for each state (`record`; `pause`, `stop`; `resume`, `stop`), the header says **Paused** with a pause sign, and the frame is amber (`:root.paused`); `rec.css`, `rec.html`, `rec.ts`. Tested: what each state allows, the bar and the header (`tests/rec-bar.test.ts`), and in Rust the timeline (a pause, several, the cap on recorded time, a short stretch, pausing twice) and `truncate_after`.
- **Not tried:** anything on Windows; that holding the recorder through a pause is fine for a long pause (a minute or more) on both systems; a pause on a screen that is still; many pauses in one recording; the cut at the join by eye.

### 21.11 Other screens, moving while paused, the file's name (2026-12-21)

- **The name.** `Record-yymmdd-hhmm`, from the computer's clock (`recordingStem` in `shot-file.ts`), plus `.gif`; letters, digits and hyphens only. A saved picture is `Capture-yymmdd-hhmm.png` (`saveName`).
- **Screens.** `rec_open` lists every screen (`Display`: its place and size in the unit of `xcap`, and its `ui`). `rec_move(dx, dy, last)` moves the frame inside the **union** of the screens, so that it can lie across two; `last` (the page sends it with the last movement, or alone, from `Coalescer::finish` on pointer up) calls `settled`: the screen that holds most of the clear area (the nearest one if it is on none) takes the frame, with its size scaled by the two screens' `ui` so that it stays the same in logical pixels, and `fitted` makes it lie inside. `rec_start` settles too, in case the drop was lost. Pure functions with tests: `union`, `settled`, `moved` over the union. Resizing keeps to the one screen.
- **Moving while paused.** `rec_move` is accepted while `Open` and while `Paused`, `rec_resize` only while `Open`. `rec_pause` notes where the frame was; if it is somewhere else at `rec_resume`, the new monitor point and region go to the thread (`Control::retarget`) before the pause flag is cleared. The thread, at Resume, stops its `xcap` recorder and opens a new one there (`open_capture`), drops the frame it was holding, and starts a new clock at the time the stretch before ended (`Timeline::rebased`: wall time and frame times begin anew, the recorded time goes on). The spool keeps its frame size; a frame of another size (another screen's scale) is resized to it, as every frame is.
- **The trim** never goes before where the stretch that is going on began (`Timeline::stretch_from`), so a short stretch after a Resume cannot cut into the one before.
- **Not tried:** anything on Windows; a second screen at all (this Mac was tried by hand with one active screen only unless noted below); a screen of another scale; many moves across screens; a long pause and then a move.

### 21.12 The approximate file size in the bar

The bar shows "≈ 240 KB" (`fileSizeText` in `src/rec-bar.ts`) in place of the number of frames, which told the owner nothing (FPS is a ceiling, and the screen sends a frame only when it changes: 9 frames in 12 seconds of a calm scene, 119 in 35 of a busy one, both right). The estimate costs nothing in the recorder: when a frame is kept, `add_frame` counts the pixels of its changed box against the frame before (`gifenc::changed_area`, the bounding box of the pixels that differ by more than the tolerance; the first frame counts whole) and the `Spool` keeps that number for each frame. The page's size is `gifenc::estimated_bytes(pixels, quality)`: **0.232, 0.29 and 0.348 bytes a pixel** for Low, Medium and High. First figures were those of 21.8 (0.12, 0.15, 0.18: the 64, 128 and 256 colour results of a noisy test window), but two real recordings of a game on a Mac (a busy screen, 15 and 33 seconds) came out 1.8 and 2.2 times bigger than the bar said (6.9 MB against 3.9 MB, 17.6 MB against 8.0 MB; both at 8 FPS and Medium, so Medium's 0.15 needed 0.27 and 0.33), so they were doubled to 0.30; a third recording, with 0.30, showed 12.2 MB for a 10.4 MB file, and a fourth, with 0.28, showed 17.2 MB for 19.6 MB; the factor is now 1.93 times the first figures (0.29 for Medium: the four recordings are then within 13 %, and no single figure does better, since the ratio follows the content); Low and High keep the same ratio to Medium as in 21.8 and are not measured. Likely reasons: the encoder's box is made after the palette, where noise that the tolerance of 4 ignores still changes an index, so it is bigger than the box counted; and a game's pixels compress worse than text. A Pause trim removes the frames' pixels with them. It is a guess, not a size, with a busy screen the case it was set for: a still screen with text compresses far better than the figure, and the real size is known when the GIF is made. The view carries `bytes` in place of `frames`. **Tried on Windows (2026-12-21, 150 %, Medium):** scrolling black text on white: the bar said 3.9 MB at 9 s, the file was 3.2 MB (the guess about 1.2 to 1.4 times the file, with the factor of that time); flat coloured rectangles on a dark ground: 181 KB against a 25 KB file, about 7 times too high, because flat colours squeeze far better than a game and the changed box is much bigger than what changed in it; a quiet screen is overstated too, as the bar starts at the whole first picture (85 KB there) while a still screen makes a GIF of 1 to 3 KB. So it is right for moving, busy pictures and **high for flat or mostly still ones**, which is the safe side; a better guess would count the pixels that changed and not the box, and is not built.

### 21.13 A full disk (R3, 2026-12-21)

The frames are kept whole in a temporary file until Stop (21.3), so a minute can be a gigabyte, and the GIF is made in the same folder afterwards. A disk that fills in the middle used to end in an error and **lose the recording**. Now (`disk.rs`, `recorder.rs`, `rec.rs`):

- **Free space:** `disk::free_bytes(dir)`: `statvfs` (`f_bavail` times `f_frsize`, the room for this user) on a Mac, `GetDiskFreeSpaceExW` on Windows (feature `Win32_Storage_FileSystem`); none when it cannot be told, and the recording then goes on, as a write that fails is caught below. One new direct dependency, `libc` (Unix only, already in the lock file for Tauri), for the call; Windows has the `windows` crate already.
- **Before Record:** `rec_start` refuses with less than `START_NEEDS` (500 MB) free: the frame goes back to ready with "There is not enough room on the disk to record: 500 MB must be free."
- **While recording:** `record` looks at the free space of the temporary folder once a second (`DISK_CHECK_EVERY`) while it writes (not while paused). Below `KEEP_FREE` (300 MB: room for the GIF, which was 7 to 20 MB for 15 to 33 seconds of a game, and for the system) it ends like Stop, without the trim, and sets `Recording.cut_short`.
- **A write that fails anyway:** `Spool::append` cuts a half-written frame off (`set_len` to where the frame began), and `absorb` turns a disk failure into the same early end when the recording has frames; with none it is the error "The disk is full." (`disk::io_text`, which turns `ErrorKind::StorageFull` into plain words; the GIF's own file and the move to the chosen place use it too).
- **Said to the user:** `View.notice` ("Disk nearly full: stopped at 00:41.") is shown by the bar while the GIF is made (`barOf`, saving) and in the title of the Save dialog, which is what stays when the bar is gone.
- **Not done:** no check of the disk where the GIF is saved (the Save dialog's own errors say it), and no estimate of the room a whole minute will need before Record (the 500 MB is a guess of what makes a recording worth starting).
- **How to try it on a Mac:** a RAM disk of about 600 MB (`diskutil erasevolume HFS+ small $(hdiutil attach -nomount ram://1228800)`), and the app started with `TMPDIR=/Volumes/small`. Record a busy screen: it stops with the notice when 300 MB are left.

### 21.14 Quitting during a recording (R3, 2026-12-21)

A quit (the tray's Quit, a shutdown: `RunEvent::Exit`) throws a recording away (spec 19.2). The frames are in a file of up to a gigabyte, and the process used to end without waiting for the recording thread to drop it, so the file stayed until the next start swept it. Now `Rec::discard` marks the frame closed, sets the stop flag and waits up to 3 seconds (`QUIT_WAITS`) while `Control.running` says the recording still holds its file, then removes every `desktop-toolkit-rec-*` file in the temporary folder (`sweep_leftovers`, also done at start, for a crash). The flag is held by `recorder::Running` from Record until the GIF is made or the recording is thrown away, and not during the Save dialog, which holds no open file (its GIF is a plain file that the sweep removes), so an open dialog does not keep a quit waiting. The wait matters on Windows, which cannot delete an open file; the sweep alone would leave it. **Tried on a Mac:** a recording of 235 MB, the app quit in about a second and nothing was left in the temporary folder. Not tried on Windows, nor a quit during the Save dialog or while the GIF is made (the 3 seconds are the limit there).

### 21.15 MP4 (R4, 2026-12-21)

**Decision.** The system's own H.264 encoder, one small module for each system behind `mp4enc.rs`. Measured on a Mac before building, with a scratch program (a 20-second clip of 160 frames, 1000 × 600, made of a scrolling page and a moving pointer): AVAssetWriter wrote an MP4 that AVFoundation read back at the right size, 8 fps and 20.0 s, and text stayed crisp even at a target of 150 kbit/s; the clip was 286 to 396 KB as MP4 against 746 KB, 1.4 MB and 1.7 MB as GIF (Low, Medium, High): about a quarter. The bitrate asked for was only a ceiling (a target of 2 Mbit/s gave a file of about 160 kbit/s). Not measured: a recording with video or animation in it, which will be much bigger. Installer: the Mac bindings added about 22 KB to a release binary (the compared `openh264` built from source added 666 KB, and needs a patent licence of its own); the 0.6.0 installers are 10.7 MB (universal DMG) and 4.5 MB (Windows).

**Parts.**

- `recorder.rs`: `Format` (`gif` or `mp4`; the name is also the extension) and `Job.format`; `Format::working_size` gives each format its size of picture, so that the capture thread keeps the pictures already at the size the encoder wants. `record`'s `tick` also gives the size of a kept picture (the MP4's estimate needs it).
- `mp4enc.rs`: pure and tested: `working_size` (the area's own size, at most `max_width` of the quality: 960 at Low, 1280 at Medium, 2560 for High since 2026-12-23, **even** each way), `bitrate` (0.03, 0.06, 0.12 bits for each pixel of each frame for Low, Medium, High, at least 100 kbit/s), `estimated_bytes` (the bitrate times the recorded time, times `FILE_SHARE` 0.5: a guess, to be calibrated on real recordings, as the GIF's was), `starts` (when each picture starts, from the delays, so that a still screen and a pause keep their timing), `available`, and `encode`, which refuses an empty clip or an odd size before the system is asked and then calls `platform::encode`. Where there is no encoder (neither a Mac nor Windows) `platform` is a stub that says no, and `available()` is false.
- `mp4_mac.rs`: AVAssetWriter with an `AVAssetWriterInput` (H.264, High profile, auto level, the bitrate, a key frame every 10 seconds) and a pixel buffer adaptor. Each picture (RGBA from the spool) is copied into a BGRA `CVPixelBuffer` and appended at its start time; the writer is told when it is ready (waits up to 60 seconds, then gives up), `endSession` is the recording's end, and `finishWriting` is waited for on a channel. A test writes a 12-frame clip with the real encoder and checks for `ftyp` and `moov`.
- `mp4_win.rs` (R4b, 2026-12-21): Media Foundation's **sink writer** (`MFCreateSinkWriterFromURL` on the `.mp4` file, throttling off) with the system's H.264 encoder: `COM` (multithreaded) and `MFStartup` for the length of the encoding on its thread (`Session`, shut down on drop; a thread that has COM in another mode keeps it and does not close it). Out: `MFVideoFormat_H264`, High profile, `MF_MT_AVG_BITRATE`, progressive, square pixels, the size and the rate. In: `MFVideoFormat_NV12`, converted here from the spool's RGBA with the BT.709 matrix in the range of video (`to_nv12`, tested with pure colours; since 2026-12-23, see "Colour tags" below); rows top first. The encoder is told (`SetInputMediaType`'s attributes) to use its **quality mode** (Low 50, Medium 65, High 80 out of 100) and a key frame every 10 seconds; see "Quality mode on Windows" below. One `IMFSample` for each picture, with its start in 100 ns units and its duration up to the next start (the last up to `end_ms`), so that a still screen and a pause keep their timing; then `Finalize`. A failed file is deleted. **`available()` is a real try**: the first call writes a two-picture clip of 128 × 96 to a temporary file on a thread of its own, and the answer is kept; where Media Foundation has no H.264 encoder (a Windows N edition without the Media Feature Pack) the writer fails to take the input type and the answer is no, so the bar keeps the GIF label. No new crate: the `windows` crate gets `Win32_Media_MediaFoundation` and `Win32_System_Com`. Tests: a real 12-picture clip (`ftyp`, `moov`; skipped where `available()` is false), the conversion and its row order, a wrong size, a folder that is not there. **Fixed on 2026-12-23** (found in a recording of scrolling text): the file was upside down, as the rows were given bottom first with a stride above zero, which says top first; they are now given top first. And with the encoder's own B-frames a scrolling screen came out as old and new pictures on top of each other, at any bitrate, so none are asked for (`CODECAPI_AVEncMPVDefaultBPictureCount` 0; on 48 synthetic pictures read back in a web view the mean error a pixel went from about 59 to 1 to 10). Neither was seen by the tests, which looked only at the shape of the file. **Quality mode on Windows (2026-12-24):** until then the encoder was asked for peak-constrained VBR with the mean and the maximum both at the bitrate, and a recording of scrolling text at Medium and 15 FPS broke up after about 3 seconds, old and new text on top of each other. More bits did not cure it: at 8 FPS the pictures broke at 0.12 bits for each pixel as at 0.06, in files many times over the bitrate asked for, and constant bitrate did the same. Measured with a page scrolled by the same step for 6 seconds, five pictures read back with Windows' Media Player (mean difference a pixel from what was written): the old setting rose from 0.6 to 5.7 (Medium, 15 FPS); quality mode stayed flat at Low (2.3 to 2.7, at 8 and 15 FPS), Medium (0.6 to 1.5) and High (0.9 to 1.2), also at four times the scroll step at 8 FPS. A still page came out at 33 to 112 kbit/s. Files of a scrolling page are about the size they were or larger (Medium, 15 FPS: 371 to 497 kbit/s). The bitrate is still written into the media type and still makes the bar's estimate, which quality mode does not hold to. Not tried: video in the area, or a computer whose encoder is another one.
- `rec.rs`: `Inner.format` (kept in `settings.json` as `rec_format`, `gif` unless it says `mp4` and this computer can make one); `rec_set(fps, quality, format)` refuses an MP4 where it cannot be made; `View.format` and `View.mp4`; `make_file` (was `make_gif`) makes either, in a temporary file named for its format; the Save dialog's name, filter ("MP4 video") and default extension follow the format. `rec_start` and the bar's size estimate use the format.
- Page: a **GIF | MP4** segment in the bar where `View.mp4` is true, the `GIF` label where it is not; **Making the MP4…** while saving. The bar's buttons are 3 px tighter on each side and the groups 2 px closer, so that it still fits at 480 px with the MP4 group (measured in a browser at 480 px: 11 px to spare).

**The estimate.** `FILE_SHARE` is 1.0, that is the bitrate asked for times the time: the first real recording on a Mac made 820 KB where the bar had said 450 KB at 0.5, and the next 2.9 MB where it had said 2.6 MB at 0.9 (the scrolling test clip came out at about 0.4, a real screen with more going on did not). So the estimate is the encoder's ceiling, and a still screen will come out under it. Still to calibrate on a video.

**The shape of the frame (added the same day).** `rec.rs` has `Shape` (`free`, `1:1`, `4:3`, `3:2`, `16:9`; kept as `rec_shape` in `settings.json`) and the pure `shaped(frame, edge, (dx, dy), shape, screen, ui)`: it works out the width the ratio allows (at least the smallest width and the width that gives the smallest height; at most what the screen's room allows, both ways), takes the width the drag asked for (a side that is dragged sets the other: an east or west drag keeps the width, a north or south drag makes the width from the height, a corner follows the longer of the two moves, and a choice with no drag keeps the width), clamps it to that range, makes the height from it, and keeps the side that was not dragged where it was. `rec_resize` calls `resized` first and then `shaped`, and `rec_set` calls it for a newly chosen shape and then `place_all`, which moves the four windows (it was missing at first, so a shape chosen changed the size in the header but not the frame). A screen too small for the smallest size gives the screen's room (nothing panics). **The bar is 80 px high** (`BAR`, was 48) for a second row: FPS, Quality and Format on the first, **Shape** on the second, each shape button with a small rectangle (`shapeIcon` in `rec-bar.ts`: the same area for each, so that none looks bigger; Free is drawn as a box with a small square on each corner, `freeIcon` in `rec.ts`: a dashed box showed only as four corner marks at that size). The labels are 36 px wide so that the two rows line up, the buttons 3 px tighter, so that the first row still fits at 480 px (7 px to spare, measured in a browser; Windows' font may differ). Portrait ratios are not offered (spec 19.6). The tests of `rec_pointer.rs` and `rec.rs` that had the bar's height in them are changed to 80.

**A narrow frame, Esc and the file's size (2026-12-28).** `SMALLEST_WIDTH` is 240 logical pixels. `bar_height(width, ui)` gives 80 (`BAR`) or, under a clear area narrower than 500, 114 (`tall_bar()`; 146 with Sound, 21.17); `placed`, the screen limits (`Limits::of` takes the width, so `fitted` settles the width first) and the Mac's grips (`rec_pointer.rs`) use it. `rec.css` breaks at the same width (`max-width: 511px`: the bar window is 12 px wider than the area), with further steps at 439 (no title) and 379 (no row names, Record beside Quality). **16:9** is gone from `Shape`; a kept "16:9" reads as free. **Esc:** the header is given the focus after My desk hides, and the page closes on Esc only when `allowed(view).close`. **On Windows** all four parts are focusable while the frame is ready, so a click on any of them takes the keyboard back after another app had it (the first build only let the header take it once, and Esc then went to the other app); `announce` calls `set_focusable(view.phase == "ready")`, so from Record on a click takes none. The bar and the sides are **owned** by the header, or each would be a window of its own in Alt+Tab. At **Record**, if the keyboard is the frame's, `give_keyboard_back` gives it to the top window under the middle of the clear area (`WindowFromPoint`, `SetForegroundWindow`). **On a Mac** only the header is focusable, and `handle_event` calls `set_focusable(false)` when it loses the focus: Esc works until another app is used.

**The sizes (changed 2026-12-28).** A picture is made smaller only when the area is wider than the quality's limit (GIF 640 at Low, else 1000; MP4 960, 1280, 2560); `Quality::scale`, the share of 0.5 and 0.75 that Low and Medium took of every area, is gone: it softened the text of small areas, which were small files anyway. **The file's size:** `file_size` (the area less the inset, times the screen's pixels to a unit, then the format's `working_size`) is in the `View` as `fileWidth` and `fileHeight`; `sizeText` says it in the header, and `sizeTip` says the clear area on the pointer; within 3 px (the 2 of the Windows inset and 1 of an MP4's even size) the two are one size and the area is shown. Tried on Windows in a test copy; **not on a Mac** (the focus, and the narrow frame's grips).

**High made the best an MP4 can be (2026-12-23).** Three changes (the bitrate was left alone, see the last point), all for the MP4 (what the GIF got is in the next paragraph):

- **Pixels.** `max_width(High)` is `MAX_WIDTH_HIGH` 2560, so a Retina area up to 1280 points wide keeps its own pixels (the picture was cut to 1280 before: about half the pixels, and text that was soft). Low and Medium stayed at 1280 (Low is 960 since 2026-12-28). The temporary file holds pictures of that size, so a busy minute at High on a Retina screen takes about 3.5 times what it did (disk.rs, `KEEP_FREE`, still stops the recording cleanly); 4K is not tried.
- **Filter.** `Format::filter()`: an MP4's pictures are shrunk with CatmullRom, a GIF's with Triangle as before (its sizes were measured with it).
- **Colour tags.** Measured on a Mac with a chart of eight colours (spike with AVAssetWriter, read back by `AVAssetImageGenerator` into sRGB): with **no tags** a picture under 720 lines came back with the BT.601 matrix (red 255,0,0 as 229,33,0; green 0,200,0 as 61,234,0) and a larger one with BT.709's camera curve (grey 128 as 139, green 200 as 207, skin 200,150,120 as 204,161,131); tagged **BT.709 primaries + BT.709 curve + BT.709 matrix** the grey was still 139; tagged **BT.709 primaries + IEC sRGB curve + BT.709 matrix** every colour came back within 1 of what was written (grey 128, green 200, skin 199,150,120); tagged Display P3 primaries with the sRGB curve the colours shifted as a P3 picture should (red 255,0,0). `xcap` hands over the pixels **in the colours of the screen** (measured: a chart of sRGB colours shown on the Mac's built-in screen and recorded came back, tagged sRGB, as green 91,197,59 for 0,200,0 and skin 192,152,124 for 200,150,120: Display P3 numbers; recorded from an external sRGB screen they were right), so the tag follows the screen: `mp4enc::Colours` (`Srgb`, `DisplayP3`), found by `colours_of(monitor)` when the recording starts (`Recording.colours`; a frame moved to another screen later keeps the first one's tag) and passed to `encode` and `Clip`. On a Mac `mp4_mac.rs` asks `CGDisplayCopyColorSpace` and `CGColorSpaceIsWideGamutRGB` (the built-in screen: yes, the two externals here: no) and writes `AVVideoColorPropertiesKey` with BT.709 or Display P3 primaries, the IEC sRGB curve and the BT.709 matrix (left out if the system lacks a constant). With that tag a Retina recording read back within 1 of the chart (green 0,200,0 as 8,200,6, skin 200,150,120 as 200,150,119, orange 255,128,0 as 255,129,0). `mp4_win.rs` is always sRGB: `MF_MT_VIDEO_PRIMARIES` BT.709 and `MF_MT_TRANSFER_FUNCTION` sRGB on both media types, `MF_MT_YUV_MATRIX` BT.709 and `MF_MT_VIDEO_NOMINAL_RANGE` 16 to 235 on the H.264 type, 16 to 235 on the NV12 type too. **Found on Windows on 2026-12-23:** given RGB32, the sink writer converted with the BT.601 matrix whatever either type said (pure red came back as 255,25,0 and green as 0,216,0, under a BT.709 tag), so the pictures are now converted to NV12 in `mp4_win.rs`; every colour of the chart then came back within 1 in a web view and within 3 in Windows' Media Player. The H.264 stream carries no colour description of its own, only the file's `colr` box. **Not known:** what a screen in HDR or with an ICC profile of its own gives. A screen of another wide gamut than P3 would be tagged P3.
- **Bitrate: left at 0.12.** A moving scene of text and coloured bars over 2400 × 1400 px at 30 FPS (a Retina screen, 7.5 s) came out at 1.9 MB, 2 Mbit/s or 0.02 bits for each pixel of each frame, a sixth of the ceiling, so a higher ceiling would change nothing for a screen; it matters only for video, and 0.12 is about what a 1080p stream at 30 FPS is given. The same scene at Medium (1280 × 730) used its whole ceiling (1.6 MB), so the pixels, not the bits, are what High gains.
- **Measured (Mac, debug build at the optimised profile, 30 FPS asked):** High at 2400 × 1400 (an area of 1200 × 700 points, no shrinking): 30.8 frames a second received, 1.8 s of work for 7.5 s, spool 256 MB for the 7.5 s of that scene (about 2 GB a minute), encoding 1.6 s. **An area over 1280 points wide on a Retina screen has to be shrunk to 2560, and that is the cost:** 1400 × 800 points (2800 × 1600 px) gave 14 frames a second and a full core (75 ms a frame; Medium shrinks the same area to 1280 and kept 28 frames a second). `imageops::resize` is not fast (28 to 45 ms for 2800 to 3024 px wide in a release build, Triangle and CatmullRom alike). A big area at High therefore films at about half the rate asked; Medium is the choice for a full-screen recording at 30 FPS. A thread of its own for the shrinking, or an area-averaging shrink, would fix it and is not built.

**An odd last row or column is cropped, not resized (2026-12-23).** An MP4's size must be even, so a capture of 1437 × 807 px (958 × 538 at 150 %) is kept at 1436 × 806. `add_frame` resized the whole picture for that, with CatmullRom: 10.5 ms a frame at that size on a Mac (a crop is 0.6 ms) and, worse, text softened by resampling the whole picture a fraction of a pixel off. Windows measured High at 30 FPS keeping 25 to 26 frames a second against about 30 before the change, and this resize was part of it (the rest is 25 % more pixels to compare and pack). `is_odd_edge` is true when the working size is the capture's less at most one row and one column, and `add_frame` then crops. A real shrink (an area over 2560 wide at High, or Low and Medium) is still resized.

**GIF High (2026-12-23).** Three changes, each measured on a Mac:

- **Colours.** A GIF has no colour tag, and the built-in screen's pixels are Display P3 (21.15). `gamut.rs` (`display_p3_to_srgb`: the sRGB curve to light, the P3 to sRGB matrix, the curve again, out-of-gamut colours cut) runs on each frame as it is read for the encoder (`make_file`; not at capture, which would cost the recording's time) when `Recording.colours` is `DisplayP3`, so the palette is made from sRGB. Before: a chart of eight colours recorded as a GIF on the built-in screen gave green 0,200,0 as 90,197,58 and orange 255,128,0 as 238,135,50. The conversion agrees with what AVFoundation does to the tagged MP4 (green 8,200,6 in both). Tests in `gamut.rs`. A screen that is not wide-gamut, and Windows, are not touched.
- **Shrinking.** `recorder::SHRINK` is CatmullRom for both formats (a GIF had Triangle). On a moving scene of text and bars, 1000 × 583, 15 FPS, the file came out 4 % smaller (9.05 against 9.41 MB), the capture's work rose from 18 to 30 ms a frame (about half a core at 15 FPS), and text edges are at least as sharp.
- **Palette.** `SAMPLE_FACTOR` 10 to 1: the palette's error on that clip fell from 43.4 to 46.4 dB PSNR (3 at 45.4), the encoding took 0.2 s longer once, and the file size stayed within 3 % (9.41, 9.61, 9.34 and 9.75 MB at 10, 5, 3, 1). A clip with up to 255 colours still uses its own colours. More sample frames made it worse (the 400 000 pixels are spread thinner). **Not done:** a wider cap than 1000 px (a GIF is shown at 800 to 900 px in chat and pull requests, and its size grows with the area), dither (21.8: 35 to 40 % bigger), `gifski` and `imagequant` (AGPL and GPL).

**Windows, measured on 2026-12-21** (release build, 2560 × 1600 at 150 %, a test window of scrolling text and a moving box): an MP4 of 28 seconds at 15 fps, High, with a pause of 3 seconds, area 958 × 538: 1.14 MB, 28.25 s long, 226 pictures, read by Windows (length, size, H.264) and played in a browser with the picture changing; the bar's guide said 1.7 MB (1.5 times too high). At 8 fps, Medium, 8 seconds: 143 KB, the guide 149 KB. A 1751-pixel-wide area, 15 fps, High, 11 seconds: 1280 × 394, 546 KB, guide 615 KB. The encoding took under 2 seconds for each of them (stop until the Save dialog, ±1 s). The same short recording as a GIF was about three times the size. The bar with the MP4 group fits at the smallest frame with 23 px to spare. Not made: a Windows N edition (there is none here); `available()` says no when the writer cannot be made, which only that computer can prove.

**30 frames a second, measured on a Mac on 2026-12-21** (a debug build with the optimised dev profile, a window in the middle that changes at every refresh, 760 × 460 points of a Retina screen, `DESKNOTES_REC_FORMAT=mp4` in `recorder::debug_run`): the capture delivers what is asked, 30.5 frames a second at 30 (15.5 at 15), with about 4.3 s of work for 9.5 s of recording (under half a core). Encoding is quick: High, 1280 × 774, 9.5 s at 30: 4.1 MB in 0.76 s; the bar's guide said 4.2 MB. At 15: 2.1 MB (guide 2.1); Medium at 30: 1.7 MB (guide 1.7); Medium at 8: 0.49 MB (guide 0.45). So for a picture that changes all the time the encoder spends the whole bitrate and the guide is right; for calmer pictures it stays high, as before. **The cost was the spool,** which kept every kept frame whole: 1.1 GB for those 9.5 s at 30, so about 7 GB for a minute of constant change at 1280 px (3.5 GB at 15). **It is now packed** (`Spool` in `recorder.rs`: each frame is compressed with `lz4_flex` 0.14 (MIT), `default-features = false`, features `std`, `safe-encode`, `safe-decode`: pure Rust, safe code, no other crate; a frame that does not get smaller is stored as it came; `ends` holds where each frame ends, so a frame is found without fixed slots, and `truncate_after` cuts at `ends`). Measured the same way: the window of text and a moving box, 30 FPS, High: **1.09 GB became 156 MB** (7 times less); a photo panned across the window (the system's `DefaultAerial.jpg`, as video would be): 1.11 GB became **0.83 GB** (1.3 times less; about 5 GB for a minute at 30, 2.5 GB at 15 for the same). The work in the capture thread grew from about 4.3 s to 4.7 s (text) and 5.5 s (photo) for 9.5 s of recording, so a little over half a core at 30, and the capture still delivered 30.3 to 30.5 frames a second. A smaller spool for video (a stronger compressor, or the changed box only) is not built. The disk check of 21.13 makes a full disk a notice (stopped, saved), not a loss. **"Starting..."** (`startingNote` in `rec-bar.ts`, driven by a timer in `rec.ts` from the moment the bar's phase becomes `starting`) loses a dot every 250 ms of the 1 second of `START_AFTER`; Rust sends nothing new. `Format::fps_choices` and `fit_fps` (Rust) and `fpsChoices` (`rec-bar.ts`) hold the two lists; `rec_set` and `rec_open` fit the kept rate to the format.

**Not done, to check.** Also not tried: the MP4 played in a browser, a recording with a pause (variable times), an area that is odd or at 2× scale at the widest, the processor use while recording an MP4 (the capture and the encoder do not overlap: the encoder runs after Stop), and a disk that fills during the encoding (the writer's error text is shown if it is short, else "The recording failed.").

### 21.16 Full screen, and 2 minutes for an MP4 (2026-12-29)

Spec 19.1a. `Shape::Full` ("full") is a fifth shape; `Shape::for_format` makes it Free for a GIF, in `rec_set` and `rec_open`. `Format::longest` (60 s, 120 s) takes the place of the one `LONGEST`; `longestMs` in `rec-bar.ts` is the same.

- **The area** is the screen itself (`Inner::cover_screen`), with no pixel left off its sides (`Inner::inset`).
- **Windows.** The panel and the control are `rec-top` and `rec-bottom` (the control is the bar alone, `:root.control` in `rec.css`); the border is `rec-left`, `rec-right` and two more, `rec-north` and `rec-south`, made when Full screen is first chosen and hidden after. `Inner::arrangement` says where each goes and which are not shown; `rec_full.rs` has the arithmetic, with tests. The border lets clicks through (`set_ignore_cursor_events`) and takes no focus; on Windows showing it still took the keyboard, so `rec_set` gives it back to the header.
- **Kept out of the picture.** A Mac: `xcap` leaves the calling app's windows out of a recording by default (`excludes_own_windows`), for those on screen when the capture starts. Windows: `set_content_protected` (`WDA_EXCLUDEFROMCAPTURE`) on the recorder's windows, only while Full screen is chosen, which hides them from screenshots and screen sharing too.
- **Screens** are ordered from the left (`rec_full::ordered`); `View` has their sizes in pixels and the chosen one's number; `rec_screen(index)` chooses one. The panel or control moves with `rec_move` in any phase (`Inner::move_control`), and only before Record does it change the screen.
- **Stop keys.** `take_stop_keys` registers Ctrl+Shift+R or Cmd+Ctrl+R with the global-shortcut plugin at Record and `release_stop_keys` gives it back when the capture ends, the recorder closes or an error returns to the panel.

- **Screens of different scaling (Windows).** A window that comes onto a screen with another scale is resized by Windows, by the ratio of the two, after the app has placed it. So `put` moves a window first and sizes it after, and does both twice (with its old size it can be taken to be on the neighbouring screen). The other order left the panel at two thirds of its size on a 100 % screen beside a 150 % one, with a gap between header and bar, and the border thin and two thirds as long.
- **A page larger than its window (Windows, found 2026-12-30).** At 150 %, a window whose width is not a multiple of 3 pixels gets a page a pixel wider, so the header's and the bar's line on the right fell outside the window (799 px: 533.33 CSS pixels, drawn as 800 px). Each part is therefore drawn short of the page's right and bottom by what is outside the window (`src/rec-fit.ts`, from the window's size in pixels; `core:window:allow-inner-size` for `rec-*`). Checked at 150 % a pixel at a time, narrower and wider, and on the windows of Full screen. **Not tried:** 125 % and 175 %.
- **Dragging across scales (Windows).** Where screens of different scaling meet, the page's `screenX` and `screenY` jump (by 185 px up in one try, the mouse going sideways), so a window moved by the page's distances ran off from the pointer. After a drag's first move, which tells where the window is held, `rec_move` follows the system's pointer (`followed`). The panel or control takes the size of the screen the pointer is on while it is still held (`rescale_under`); the frame takes it at the drop.

- **Over an app in full screen (Mac).** A window of the app is not shown over another app's full-screen Space unless its collection behaviour says so. `capture::over_full_screen_apps` adds `FullScreenAuxiliary` and `CanJoinAllSpaces` to it, after `above_menu_bar` (level 25), each time `show_all` shows a part. Without it the small control was hidden by a browser in full screen (tried 2026-12-29).

**Checked on a Mac** (debug build, 2026-12-29, macOS 27.2.1, three screens): Esc, the border and the panel, the Screen row (1 to 3, by number and by dragging), Pause and Resume, the small control over a program in full screen (after the change above), **Cmd+Ctrl+R** stopping the recording, and none of the panel, control or border in the MP4 (by the owner's eye). An MP4 of 11 s, High, 30 FPS, of a 1920 × 1080 screen: H.264, 314 frames (27.5 a second on average; the file says 27.1), about 5.2 Mbit/s, 7.4 MB. The temporary file grew about 64 MB a second on the Retina screen (2.6 GB in 40 s; a whole 2 minutes would be about 7.7 GB). Not tried: whether the key is free after the stop (not answered), GIF, Medium, a program using the same keys.

**Checked on Windows** (debug build, one screen of 2560 × 1600 at 150 %): with the control and the border on screen over a plain test window, the MP4 had none of their pixels; Pause, Resume, the control moved, the stop keys, Esc and the change between GIF and MP4 worked. Later, with three screens (150 % in the middle, 100 % on each side), every window had its exact place and size: the panel moved by number and by dragging, the border, the small control dragged during a recording, and the normal frame dragged across. With the mouse, the panel, the control and the frame stayed under the pointer across scales. **Not tried:** anything on a Mac (the border over the menu bar, the control over a program in full screen); the frames a second of a whole screen in a release build (21.15: a Retina screen at High gave about half the rate asked).

### 21.17 The computer's sound in an MP4 (designed 2026-12-29; built, tried on Windows and on a Mac)

Spec 19.2a. The system captures the sound and the system encodes it (AAC), as for the H.264 pictures: no codec is shipped. Not `cpal`: it would cover the capture on both systems, but its Mac loopback needs macOS 14.6 (and, as far as is known, a permission of its own), where ScreenCaptureKit needs macOS 13 and the permission the pictures already use. Not FFmpeg or `fdk-aac`: size, licence and patents.

**Parts.**

- `audio.rs`, the shared part, with no system calls, so it is tested: the **sound spool** and where each piece goes in it. The system's part is `audio_win.rs` and `audio_mac.rs`, as `mp4enc.rs` has its two.
- **The spool** is a second temporary file of raw samples: 48 kHz, stereo, 16-bit, 192 000 bytes a second, 23 MB for 2 minutes. It is not packed. It is named, removed and swept up as the picture spool is (21.13, 21.14).
- **Windows** (`audio_win.rs`): WASAPI loopback on the default output (`eRender`), shared mode, `AUDCLNT_STREAMFLAGS_LOOPBACK` with `AUTOCONVERTPCM` and `SRC_DEFAULT_QUALITY`, so that the system gives the spool's format and no resampler is needed; polled about every 10 ms on a thread of its own. The `windows` crate gets `Win32_Media_Audio`; no new crate.
- **Mac** (`audio_mac.rs`): an `SCStream` of its own, as `xcap`'s stream gives pictures only: the first display as filter (the sound is the whole computer's whichever screen is named), `capturesAudio`, 48000 and 2 channels, a 2 × 2 picture once a second. The pictures are taken and dropped: a stream with no one for them says so in the system's log at each. The samples (float; a buffer for each channel, or both side by side, as their format description says) are made 16-bit and interleaved. A piece's time is its presentation time stamp by the host's clock. The system's answers are waited for, 5 s each. macOS 13 is asked at run time (`available!`), so `audio::available()` is no longer known when the app is built. Direct crates, all of the `objc2` family: `objc2-screen-capture-kit` (already built for `xcap`), `objc2-core-audio-types`, `objc2-core-foundation`, `objc2-avf-audio`, `dispatch2`, and more features of `objc2-core-media`.

**One clock.** The sound goes by the recording's clock (`Timeline` in `recorder.rs`), which stays in the one thread that has it: the capture of sound only sends pieces, each with the time of its last sample, and `record` takes them in its loop. That time is the system's own for the piece (on Windows the packet's performance-counter time), not the moment the capture thread took it: after a busy moment several pieces wait, and stamped as they are taken they would all land at one time, the earlier ones cut as overlap.

- A piece starts at the recorded time of its end less its own length. Pieces that follow each other are written one after the other; only one that is more than 100 ms from where the spool ends is put by the clock, with silence before it, or its overlap cut. So the small unevenness of arrival makes no clicks.
- Windows may send nothing while nothing plays: the silence above fills it.
- Pieces from before the first picture, and while paused, are dropped. **Pause** and **Stop** cut the spool at the same time as the pictures (the 0.4 s trim too). A Resume in another place leaves the sound's capture running.
- At the end the spool is made exactly `end_ms` long, without writing to the file (what it does not hold is read as silence), so that a full disk cannot lose the recording there.

**Encoding.** Both encoders get a second track and write the two **in order of time**, a piece of sound of at most 0.5 s at a time; a still screen's one long picture does not hold the sound back.

- **Windows** (`mp4_win.rs`): a second stream of the sink writer, out `MFAudioFormat_AAC` (48 kHz, 2 channels, `MF_MT_AUDIO_AVG_BYTES_PER_SECOND` 16000, that is 128 kbit/s), in `MFAudioFormat_PCM`.
- **Mac** (`mp4_mac.rs`): a second `AVAssetWriterInput` for audio (AAC, 48000, 2, 128000 bit/s), the PCM wrapped in `CMSampleBuffer`s with an audio format description. An input may not be ready while the writer waits for the other, so the loop takes whichever is ready, the one that is due first, and closes each track after its last piece. The keys of the audio settings are from `objc2-avf-audio`.

**The rest.** `rec_sound` in `settings.json`, false unless true; `rec_set` takes it; the view says whether it can be had and whether it is on; `Clip` gets the sound, or none. The bar's estimate adds 16 000 bytes a second. A GIF never starts a capture of sound: `Job::records_sound` asks for both the choice and MP4. **Sound** goes on the second row after **Shape**. Measured when built (A1): it fits from a clear area of 560 px, and from 500 px with **Full screen** as its icon alone; under 500 px it has a row of its own and the tall bar (`tall_bar()`) is 146 instead of 114 where Sound is offered, which takes a system sound that can be captured and an MP4 encoder. A whole screen's panel (560 px) has room.

**Build order.** Each step its own pull request.

| Step | What | Done when |
|---|---|---|
| A0 (done, below) | A trial on Windows, by a debug command: loopback to the spool and into the MP4 | A flash and a beep are together at the start and after 2 minutes; a silent stretch is right |
| A1 (done) | `audio.rs` with its tests, the setting, the bar | `cargo test` and `npm test` pass |
| A2 (done, below) | Windows | The sound rows of 19.5 on Windows |
| A3 (built, tried in part, below) | Mac | The same on a Mac |

**Results of A0 (2026-12-29, Windows, debug build, one screen of 2560 × 1600 at 150 %).** Built: `audio.rs`, `audio_win.rs`, the second stream in `mp4_win.rs`, `Job::sound` (always off from the bar until A1), and the trial itself, an ignored test `sound_trial` in `mp4_win.rs`, run by hand while something flashes and beeps.

- `AUTOCONVERTPCM` works with loopback: the pieces came as 48 kHz 16-bit stereo, 10 ms each. Nothing came while nothing played, and the gaps of about 5 s were silence in the right places.
- **In step:** in a recording of 119 s with a 12 s pause, the gap between each flash and its beep was the same in the MP4 as measured live, within about 12 ms, at the start, after the pause and at the end. No correction for late pieces is needed.
- **A stalled capture thread** (made to stop for 500 ms now and then): the packets' own times stayed within 2 ms of even, where the times they were taken were up to 0.5 s off.
- The AAC encoder added no delay, as read back by Media Foundation (a beep was at the same millisecond in the spool and in the file). Not looked at: other players, and by ear.
- **A clock fault found:** on Windows `xcap` counts a frame's time from the end of its recorder's making (on a Mac from the start), and the app counted from before it: 87 ms here, which made the recorded time that much too long and shortened the trim. Put right in `open_capture`.

**Results of A2 (2026-12-29, Windows, one screen of 2560 × 1600 at 150 %).** The app itself under a test identifier, its bar pressed through the web view's debugging port; the sound from a test page that flashes and beeps every 2 s; the files decoded in Chrome.

- **The bar:** Sound is Off at first, shown for MP4 only, and kept over closing and over GIF. Nothing is cut off or overlaps at clear widths of 240 to 800 px or on a whole screen's panel. While recording the choices are hidden and `rec_set` is refused.
- **The file:** with Sound on, stereo AAC at 48 kHz and 128 kbit/s (Windows' file properties read the same); with Off, no sound track. A GIF recorded with Sound left On made no sound spool.
- **In step:** over 120.0 s, ended by itself, each flash was 24 to 93 ms ahead of its beep from start to end, also after a pause (a picture at 30 FPS lasts 33 ms).
- **Silence and pause:** 15 s with nothing playing was at -86 dB or less, so no microphone is mixed in; nothing of the paused time was heard. A steady tone of 15 s had no gap and no jump.
- **A sound that cannot be taken** (made to fail by a temporary hook): the bar said **Couldn't record the computer's sound**, nothing started, **OK** brought the choices back, and with Off the recording was made.
- **Full screen:** 20 s with 10 flashes and 10 beeps, -70 to +31 ms. This needs an optimised build: an unoptimised one keeps about a picture a second, or less, of a screen of this size.
- **Seen beside it:** the bar's size estimate said 14.5 MB at 110 s of a nearly still picture; the finished file was 2.8 MB.
- **Not tried:** listening by ear, Windows' media player, Edge, a video file as the source, an output changed or removed during a recording.

**Results of A3 (2026-12-29, Mac with Apple Silicon, macOS 27.2.1).** First the tests, then the app.

- `cargo fmt --check`, `clippy` and `cargo test` pass on the Mac (325 tests, 4 ignored), among them the MP4 writer with an AAC track: one long picture, a gap between two pictures, 40 pictures, and no sound. The loop that takes whichever input is ready does not hang, and the length is within 100 ms.
- **Capture** (`the_computers_sound_arrives`, run by hand while `afplay` played a system sound for 3 s): started in about 210 ms; 149 pieces, 143 040 frames over 2.96 s; loudest sample 11 761.
- **A whole recording** (a debug build of the app): about 11 s with **Sound** On, a normal frame. By ear the sound is good and in step with the picture. Read with AVFoundation, the video track is 11.49 s and the AAC track 11.48 s, both from 0, the sound at about 112 kbit/s.
- **Two minutes** (2026-12-30, an optimised build, **Full screen**, High, 15 FPS, Sound On, a YouTube video, a pause of a few seconds, ended by itself): in step from start to end by eye and ear, the sound good, nothing of the panel, control or border in the picture. Read with AVFoundation: 56.6 MB; video 1739 pictures, 120.0 s, 1920 x 1080, about 3.7 Mbit/s, 14.5 pictures a second on average (15 asked), no gap over 1 s, first picture at 0.21 s; sound 120.0 s from 0.0, about 115 kbit/s.
- **Sound Off:** a new recording (13.6 s) has only a video track. Sound cannot be changed once Record is pressed. The owner confirmed that the bar starts Off and keeps it.
- **Not tried:** a flash and a beep measured together, a silent stretch, a pause of 10 s; the bar kept after closing and after GIF and back, one by one; the narrowest frame with the Sound row; sound already playing at the very start; the app's own chime; output muted, turned down or changed; whether macOS asks for anything besides Screen Recording; macOS older than 27.

**Tests.** `audio.rs`: a gap becomes silence, an overlap is cut, a pause and its trim, the length at the end. Each encoder: a clip with sound has an `mp4a` entry, one without has none.

**Still to check:** what Windows and a Mac give with the output muted or turned down; how late a Mac's pieces arrive; that a second `SCStream` runs beside `xcap`'s and asks for no new permission; whether the app's chimes (played by the web view's process) are heard; an output changed during a recording.

## 22. A compact My desk

Functional spec 18.11, built on 2026-12-22. No new crate; one command.

- **`notes.html`:** the header keeps the back arrow, the title, the gear and hide. `<footer id="desk-bar">` holds `#add` and `<div class="tools">` with `#capture`, `#record-screen` (same ids, same handlers) and the new `#clip-open`. A `<p id="notes-label">Notes</p>` stands above `#rows`, hidden with no notes. A `<template id="check-icon">` is the check of a row with nothing open. The Settings page still hides the footer (`deskBar.hidden`), so the tools go with it; the two lines in `notes.ts` that hid and showed the old header buttons are gone.
- **`src/notes.ts`:** `listRow` and `rowOf` build one line (sign, name, line, due, marks, tag; the title, then a `.meta` of time, dot, due, badge, **Main**, tag). `countOf(open)` makes the tag: a `.count` pill with the number, a `.count.none` with the check for 0, nothing for `null`. `progressOf`, `MOST_MARKS` and the `.steps` CSS are gone. An older Focus or Reminders that is a card of its own gets the same tag.
- **`src/focus-card.ts`:** `openOf(card, haveCopy)`: for a Focus `of - done` from the card's progress, for Reminders `of` (the open items, as `reminderCard` counts them); 0 for an empty list whose text is here, and `null` when only the first line is known, so no tag and no check then. Tested in `tests/focus-card.test.ts`.
- **`src/styles.css`:** `.row .open` is a row of 40 px (`height: 40px`, `padding: 10px 8px`, `gap: 6px`) whose texts share a baseline (`align-items: baseline`; the sign, the dot and the check are centred by themselves); `.row .title-text` is one line with an ellipsis; `.row.home .line` takes what is left (`flex: 1 1 0; min-width: 2.5em`) and `.row.home .due` keeps its width while the line can give way; in a window too narrow for that it is cut with an ellipsis too (`flex: 0 1 auto; min-width: 0`), so the count tag is never pushed out. The time is `rowTime` (`reminder.ts`, with `shortWhen` in `schedule.ts`), not the chip's words; `notes.ts` draws the list again at each whole minute (`untilNextMinute`), as what it says depends on the day. `.count` takes the row's own ink at 12 %, so it reads on every paper. The bin is placed at `top: 7px; right: 7px` and hides `.meta` while it shows (`.row:hover:has(.remove) .meta`). `#desk-bar`, `#add`, `.tools` and `.tool` (34 px, 20 px icons with `stroke-width: 1.2` (a line of about 1 px: sharp on Retina, a little soft on a screen that is not; 24 px with 1.4 was tried and looked heavy on Retina), three pale colour classes: `#eff6fc`/`#4a86bd`, `#fcf1ed`/`#d07a5c`, `#e9f6f1`/`#3f9378`) are new. `#new-note` and `.add-item` are 28 px high, `.add-item` has a 15 px plus and weight 600, and `#clear-bar` is 28 px, so the three add buttons and the strip across from them are one size; `main`'s bottom padding for them is 36 px.
- **`clip_open` (`clip.rs`, `lib.rs`, `build.rs`, `capabilities/all-notes.json`, `api.ts` `clipOpen`):** called by `#clip-open`, only from the `notes` window. Refused with `NOT_ON` ("Clipboard history is off. Switch it on in Settings.") while `Clip::is_on` is false; closes the window when it is open; else sets `before` to `last_other` and runs `show(app, false)`, which puts the window beside the pointer. My desk has the focus when the button is pressed, so `pasteboard::frontmost()` (which skips this app) cannot be asked then: the clipboard thread (`look`, every 400 ms while the history is on) keeps the last program it saw with the focus in `last_other`, and a pick gives the focus back to it and pastes, as with the hotkey. A program that took the focus less than 400 ms before the click is missed. The message shows in the status line (`tellCapture`).
- **The second press of the button (Windows, found 2026-12-22):** the press takes the focus from the open list, which closes it before the click is heard, so the click opened it again. `handle_event` notes when a lost focus closed the list (`lost_at`), and `clip_open` does nothing when that was less than `SAME_CLICK` (400 ms) ago. A press held longer than that opens the list again.
- **`NOTES_WINDOW_SIZE`** is 340 × 360 (it was 340 × 420) for a My desk opened the first time; `window-state` keeps a size already chosen.
- **The record key (2026-12-22):** `capture-key.ts` has `isRecordKey` (the same modifiers as `isCaptureKey`, code `KeyR`; both use `isKey`), `recordShortcut` and `recordTitle`; `notes.ts` runs `record()` (the click handler of `#record-screen`, now a function) from the `keydown` listener when `page.hidden` (not in Settings) and `asking === null`; `rec_open` hides the window it is called from, so the key is not wired into `main.ts` (a note's window), where it would hide the note and bring My desk back. `tests/capture-key.test.ts` covers the key and the words.
- **A window on no screen, or half below one (2026-12-23):** a saved place can lie on no screen now (found on a Mac: My desk at 4952, 2568 px, below every screen, and the tray's **My desk** showed nothing), or let most of the window hang below a screen's bottom edge (a Reminders window at 2206, 1154 and My desk with only its header on the second screen, again after a restart: the window-state plugin saves and restores pixels, and on a Mac with screens of two scales a pixel place does not mean the same thing on each). `keep_on_screen` runs for My desk and for every note's window when it is made, opened, or shown by **Show all**. It works in points on a Mac (a pixel position there is counted with the scale of the window's own screen, so two screens cannot be compared in pixels) and in pixels elsewhere. A window with less than 120 × 40 of its top left on a screen (`is_reachable`) goes to `put_in_corner`; any other is moved, and made smaller if it is bigger than the free area, until all of it lies in the free area (`work_area`) of the screen it shares most with (`fit_in`). What is fitted is the part that can be seen (`seen`): on Windows the outer box has an unseen border at the left, the right and the bottom (11 px at 150 %), and without this a window snapped to an edge was pushed in by that much. **What the owner sees:** after a restart on Windows the window-state plugin itself did not restore a place on no screen, and My desk opened at the top left of a screen (at 190, 190; Win, 2026-12-23), so `put_in_corner` does not run there; it is the net for a window moved off screen while the app runs (tried on Windows) and for a place the plugin did restore (seen on a Mac).
- **Not tried:** anything on Windows (the two-row line at 150 % and 100 % with Windows fonts, the tool buttons, `clip_open` and where its window lands); a note title with an emoji or a long Vietnamese line; the clipboard window opened from My desk on a second screen; High-contrast or large-text settings; a window made lower than 200 px.
- **A saved place in points, on a Mac (2026-12-23):** the window-state plugin saves a window's place and size as pixels, and gives them back with `set_position` and `set_size` in pixels, which a Mac counts with the scale of the screen the window is on when that is done: the main one, at start. With a Retina screen and a 1x one, My desk saved at 288 × 254 px on the 1x screen came back as 144 × 127 points on the Retina one (found on a Mac: the window was half as wide as the smallest allowed, and its place changed from start to start). `places.rs` keeps a second file, `places.json` (in points: outer x and y, inner width and height, by label; only `notes`, `main` and `note-<uid>`), written beside the plugin's at every `save_place` (hide, lost focus, put away) and merged into what is there, so a window that is destroyed keeps its place. `places::restore` runs right after a window is built (after the plugin and `keep_top_edge`): size first, then position, as points; `keep_on_screen` follows as before. A place that is not a number, under the smallest window or over 8000 points is ignored. On Windows pixels are the same on every screen as far as seen, so nothing is added there. `make_big_enough` (`keep_on_screen`, both systems) grows a window that is under `SMALLEST` to it, which also takes care of a profile that has only the plugin's wrong pixels (the first start after this change).

#### Every screen (2026-12-24)

The owner asked for Capture to work on any screen, as the recording frame does. `start_capture` takes the picture of **every** monitor (`grab_all`: one thread each, the `xcap` calls are independent; a screen that cannot be taken is left out, none at all is `failed`). `Shots` keeps the pictures under their numbers and, for the picker windows, a list of (label, number) in place of the one number (`add_picker`, `picker_of`, `end` drops them all). Each screen gets a window `capture-<n>` made hidden over it (`open_picker`, `cover`, as before: size first, then place; the level above the menu bar on a Mac), which asks `capture_frame` for the picture **of its own label** and answers `capture_choose` with fractions of that picture. A window never names its screen.

- **Focus.** Only the window over the screen the calling window was on (`primary_index`: the screen that has `middle`, else the first) takes the focus when it shows itself (`capture.html?focus=1`), so that Esc works at once. A click on another screen's picker takes it there (`accept_first_mouse`), and the first loses it. **A Mac gives no mouse moves to a window that is not the key one**, so the red lines of a picker on another screen stood still (found by the owner on 2026-12-24): `follow_pointer` looks every 40 ms where the pointer is (`CGEventGetLocation`, in the points of `xcap`) and gives the focus to the picker of that screen (`Shots::picker_at`), except while the left button is down, so a drag goes on where it started, and except while no picker has the focus (the user went to another app: without this the loop took the focus back at once and the capture never ended; found on 2026-12-24 when checking Windows' change, tried on a Mac). Windows delivers the moves to any window and does nothing here. The page's own "blur cancels" is gone: a window losing the focus to a sibling must not end the capture. `handle_event` sees `Focused(false)` of any picker, waits 250 ms, and ends the capture if no picker has the focus then (another app was chosen). Which picker has it is recorded from the `Focused` events (`Shots::set_focused`): on Windows `is_focused` is false while the web view has the keyboard (tao looks at the window, and the view is a child of it).
- **Labels.** `capture.json` is for `capture-*`; the window-state plugin skips them (`starts_with("capture-")`); `tests/capabilities.test.ts` follows.
- **Cost.** Three screens are three full pictures in memory until the area is chosen (24 MB for a Retina 3024 × 1964 one), dropped at once after. The wait at the click is that of the slowest screen (2.0 s for the Retina one in a debug build, 17.1a).
- **Tried on a Mac (2026-12-24, three screens, a test app driven by synthetic keys and mouse events):** the capture key opens three pickers, one on each screen at its frame; Esc closes all three; switching to another app closes all three within a second; a drag on a screen other than the focused one (the 1x screen on the right, and the Retina one) opens the editor on that area, at the right size; the first press on an unfocused picker starts the drag.
- **Not tried:** anything on Windows (negative places, pixels counted per screen, screens of two scales); the pixels of an area on the 1x screen by eye.

## 23. A new version is out

Functional spec 20. `update.rs` asks `GET https://api.github.com/repos/tuangatech/desk-notes/releases/latest` (no drafts or pre-releases there) with the `User-Agent` `desk-notes`, no token, no redirects and a 15 s timeout.

- A task made at start asks at once, then wakes every hour and asks when 24 hours of wall-clock time have passed since the last answer, or the clock was set back. One 24-hour sleep would not count the time the computer slept.
- A release counts when its `tag_name` is three numbers newer than the app's version and an asset ends in this system's installer name. The page opened is built from those numbers, so no address is taken from the reply.
- `settings.json` has `update_dismissed`, the version whose line was closed.
- Commands, for the `notes` window only: `update_offer`, `update_open`, `update_dismiss`; the event `update-available`. `update-line.ts` shows the line.
- To try it: run a test copy with a lower version (`tauri dev --config` with `"version": "0.7.0"`).

## 24. The tray menu

Functional spec 21.

- **Windows.** `muda`, which Tauri uses for menus, shows the Win32 menu: it takes icons, but not the spacing or the card. So the tray has no menu there, and `tray_menu.rs` has one window, `tray-menu` (250 by 188 points, no frame, on top, not in the taskbar, corners rounded by DWM), drawn by `tray-menu.html`. It is made hidden at the start, so that it opens at once; this keeps one more small web page in memory.
- A right button release on the tray icon places it: left edge at the pointer and bottom at the pointer, turned to the other side where that would leave the screen's work area. The position is set, then the size, then the position again, as a move to a screen of another scale resizes the window.
- Losing the focus hides it, and so does a close (Alt+F4), which keeps the window for next time. `windows::handle_event` hands its events to `tray_menu.rs` only, so opening the menu neither saves places nor counts as coming back to the app. The window-state plugin leaves it out.
- A choice calls `tray_menu_pick`, which does the work of `tray::choose` first and hides the menu after, while the app still has the foreground. `tray_menu_close` is for **Esc**. Only the `tray-menu` window may call them.
- **Mac.** `tray.rs` builds the system menu with `IconMenuItem` and `set_icon_templated`, so macOS colours the icons (`src-tauri/icons/menu/`, 36 px black on clear; needs Tauri's `image-png` feature).
- **macOS 27** hides the pictures of menu items in an app linked with its SDK, unless each item sets `preferredImageVisibility` to visible; a release built on a `macos-26` runner is not affected, a build made with the newer tools is. Tauri gives out no `NSMenu`, and `muda` 0.22.3 does not set it, so `mac_menu.rs` watches `NSMenuDidBeginTrackingNotification` and asks for each item then, by selector, so that it also builds with the older SDK. Written on Windows; tried on a Mac on 2026-12-28 (macOS 27.2.1, SDK 27.3, a debug build): the three icons show. Before it, none did, also not in a separate Swift test built with the same SDK. Not tried: dark mode, an older macOS, a release build.
