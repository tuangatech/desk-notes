# DeskNotes Server: Spec

**Status:** draft for review, nothing built · **Owner:** Tuan · **Last updated:** 2026-12-12

This is the server for the **community edition of DeskNotes**, whose source code will be public: a free, multi-user service built for the community on Cloudflare. It starts as a new repository holding a copy of the app's code and this document. The author's own private setup stays as it is and is not migrated.

Choices marked **(proposed)** are open to change. All limits and default numbers are proposals.

---

## 1. Overview

DeskNotes keeps small notes on your screen. People sign in with Google, install the desktop app on Windows or Mac, and read and edit the same notes on a web page, on a computer or an iPhone.

| Part | What it does |
|---|---|
| Desktop app | Already built (section 2) |
| Server | Accounts, each account's notes, sync, backups |
| Web pages | Sign in, the notes, the account page |
| Admin dashboard | Usage numbers and account management, for whoever runs the server |

| Topic | Choice |
|---|---|
| Users | Many. Each account sees only its own notes; no sharing |
| Sign-in | Google only. The server holds no passwords and sends no email |
| Connecting the app | **Sign in with browser** in the app (section 5.5); pasting a token from the account page is the fallback |
| Notes | Up to **10** per account that are not deleted (admin setting). The first non-blank line is the title |
| Kinds | `note`, or `focus` (a very short task list). Set when the note is made, never changed |
| Colour | One name per note, shared by all of the user's computers |
| Format | Plain text, any Unicode, at most **20 000** characters a note (admin setting). Never rendered as HTML or markdown |
| Concurrent edits | **Last save wins.** The text it replaces is kept as a backup |
| Sync | Clients ask at start and on a click (section 9.1), and on a timer the server sets (section 9.2). No live connection |
| Admin | Sees numbers and account details, never the text of a note |
| Cost | Free to users. The server starts on Cloudflare's free plan (section 15) |
| Self-hosting | Anyone can run their own server for non-commercial use, and close registration on it |
| Licence | PolyForm Noncommercial 1.0.0 **(proposed)**, section 20 |

**Not building:** passwords, email, teams or sharing, payments, markdown, real-time push, search, diffs, server-side merge, end-to-end encryption.

## 2. The app (already built)

DeskNotes is a Tauri 2 desktop app for Windows and Mac. Today it is connected by pasting a token; section 19 lists its changes.

- One small window per note, optionally always on top, with a tray icon.
- The first line of a note is shown as its heading.
- A Focus window shows each line as a task card with a countdown clock. Clocks and limit settings stay on each computer.
- **All notes** lists the notes, opens and deletes them, and holds Settings (server address and token).
- The app keeps a local copy of every note, so it works offline and sends the text later.
- The token is kept in the Windows Credential Manager or the macOS Keychain. All requests are made from Rust.
- Each computer asks for the list of notes every 30 s for as long as the app runs, also with every window hidden, and when a window becomes active. It fetches only notes whose version changed; a note window that becomes active also asks for its own note. Note windows have no timer of their own.

The web page is the second client. It is how notes are read and edited on a phone, and the only place where backups are restored.

## 3. Architecture

```
Windows / Mac app ── Bearer token ──┐                      ┌── Google sign-in
                                    ├─▶ Cloudflare Worker ─┤
iPhone / any browser ─ cookie ──────┘      │  /api/v1/…    └── D1 (SQLite): accounts, tokens, notes, backups
                                           │  /notes, /account, /admin
                                           ├─ daily: clean up
                                           └─ weekly: D1 export ──▶ R2 bucket
```

| Part | Choice |
|---|---|
| Runtime | Cloudflare Workers, TypeScript (strict) |
| Routing and HTML | Hono **(proposed)**, with its escaping HTML templates |
| Database | One D1 database for all accounts. Plain SQL, Wrangler migrations, no ORM |
| Static files | Workers static assets (free and not counted as requests) |
| Sign-in | Google OpenID Connect, handled by the Worker |
| Rate limit | Workers rate limiting binding, keyed by account |
| Jobs | Cron Triggers: daily clean-up, weekly export (a Workflow) to R2 |
| Tests | Vitest with Cloudflare's Workers test pool |

No Durable Objects, KV or queues.

## 4. Names

"Sticky" is dropped: it was a working name and collides with Microsoft Sticky Notes.

| In the copied code | New |
|---|---|
| `/api/sticky/notes`, `/api/sticky/notes/{uid}` | `/api/v1/notes`, `/api/v1/notes/{uid}` |
| `/api/sticky` (the one-note call) | Dropped. The app does not use it |
| `/sticky`, `/sticky/notes/{uid}` | `/notes`, `/notes/{uid}` |
| `/sticky/backups/{id}` | `/backups/{id}` |
| `STICKY_API_TOKEN` (one secret for the server) | A token for each computer, made on the account page |
| `sticky-list.js`, `sticky-focus.js`, `sticky-drafts.js` | `list.js`, `focus.js`, `drafts.js` |

## 5. Accounts

### 5.1 Sign-in with Google

- Server-side authorization code flow with `state`, `nonce` and PKCE. Scopes: `openid email` only.
- The ID token comes straight from Google's token endpoint over HTTPS; check `iss`, `aud`, `exp`, `nonce` and `email_verified`.
- An account is identified by Google's `sub`, not by the email address, which can change. The stored email is refreshed at each sign-in.
- The sign-in button says that continuing accepts the Terms and the Privacy Policy; the time is stored.
- A first sign-in creates the account and its `main` note, if registration is open and there are fewer than `max_accounts`. Otherwise a "not accepting new accounts" page. Addresses in `ADMIN_EMAILS` can always register.

Consequences to accept: someone without a Google account cannot register, and someone who loses their Google account loses access here. GitHub sign-in can be added later if people ask.

### 5.2 Tokens

- Made when the app signs in through the browser (section 5.5), or on the account page. Each has a name ("Work laptop"). `dn_` followed by 32 random bytes in base64url. One made on the account page is shown **once**; one made by sign-in is never shown.
- Only its SHA-256 hash is stored. At most 10 per account. Signing in again on the same computer replaces its token.
- The page lists each token's name, app version and last use, and revokes it.
- A token can list, read, save, colour and delete notes. It cannot reach the account page, backups, export or the admin dashboard.

### 5.3 States

| State | How | Tokens | Web | Data |
|---|---|---|---|---|
| `active` | registration | work | everything | kept |
| `deactivated` | by the user | refused | signing in turns it back on | kept |
| `suspended` | by an admin | refused | only export and delete account | kept |
| `deleting` | by the user or an admin | refused | signing in offers to cancel (not after an admin's delete) | removed after **14 days** |

A refused token answers `401`, so the app stops asking and keeps any unsent text.

Removal takes the account's notes, backups and tokens. It reaches D1's restore history after 7 more days and the weekly exports within 4 weeks, so **every copy is gone within 6 weeks**. The privacy policy says this.

### 5.4 Limits per account

| Limit | Default | Admin setting | When reached |
|---|---|---|---|
| Notes not deleted, Focus included | **10** | `max_notes` | `409 {"error": "note limit reached"}` |
| One note | **20 000** characters | `max_note_chars` | `413 {"error": "note too long"}` |
| Backups of one note | **20** | `max_backups` | the oldest are removed (section 8.4) |
| Deleted notes | kept **7 days**, at most `max_notes` of them | `deleted_days` | removed for good |
| Text of all notes, deleted ones included | 2 MB | `note_storage_mb` | `413 {"error": "account storage full"}` for a save that would grow it |
| Backups of one account | 5 MB | `backup_storage_mb` | the oldest are removed |
| Tokens | 10 | no | the account page says so |
| Requests | 120 a minute | no | `429` with `Retry-After` |

These are the limits of the free plan, and every account has them. No paid plan is defined yet. The defaults are comfortable for notes and low on purpose: raising a limit later is easy, lowering one is not.

### 5.5 Signing in from the app

The user clicks **Sign in with browser**, signs in with Google and presses **Allow**. Nothing is copied or typed. This is the usual way for a desktop app to sign in: a redirect to the computer itself, protected with PKCE ([RFC 8252](https://www.rfc-editor.org/rfc/rfc8252)).

1. The app asks `GET /api/v1/server`. A server that answers `{"browser_sign_in": true}` gets the button; otherwise the app shows only the token field.
2. The app makes a random `state` and `code_verifier`, listens on `127.0.0.1` on a free port, and opens the browser at `https://<domain>/connect?port=…&state=…&challenge=…&client=…&system=windows`. `challenge` is the SHA-256 of the verifier; `client` is its `X-Client` id.
3. Not signed in yet: the page goes through Google first and comes back. A new user gets an account here (5.1).
4. The page shows which account it is (with **Not you? Sign out**), a name for the computer that can be changed ("Windows computer"), and **Allow** and **Cancel**.
5. **Allow** makes a one-time code and sends the browser to `http://127.0.0.1:<port>/callback?code=…&state=…`. **Cancel** sends `error=cancelled` there instead.
6. The app checks `state`, shows "Connected, you can close this tab" in the browser, and sends the code and verifier to `POST /api/v1/connect/token`. The reply holds the token and the account id.
7. The token goes straight to the keychain.

- The server builds the redirect address itself from the port number. It never takes an address from the request.
- A code works once, for 5 minutes, and only with its verifier. Only the hashes are stored.
- The app listens on `127.0.0.1` only, takes one answer, and stops after 5 minutes or **Cancel**.
- The token it replaces is removed when the new one is first used, so a sign-in that fails leaves the computer connected.
- With 10 tokens already, the page says to revoke one first.

## 6. Data model

`migrations/0001_init.sql`:

```sql
CREATE TABLE accounts (
    id                TEXT    PRIMARY KEY,            -- random, not the email
    google_sub        TEXT    NOT NULL UNIQUE,
    email             TEXT    NOT NULL,
    status            TEXT    NOT NULL DEFAULT 'active'
                      CHECK (status IN ('active', 'deactivated', 'suspended', 'deleting')),
    delete_after      TEXT,                           -- set while 'deleting'
    session_version   INTEGER NOT NULL DEFAULT 1,     -- +1 signs out everywhere
    terms_accepted_at TEXT    NOT NULL,
    created_at        TEXT    NOT NULL DEFAULT (datetime('now')),
    last_seen_at      TEXT    NOT NULL DEFAULT (datetime('now'))   -- written at most hourly
);

CREATE TABLE tokens (
    hash         TEXT PRIMARY KEY,                    -- SHA-256 of the token
    id           TEXT NOT NULL UNIQUE,                -- used to revoke it
    account_id   TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    app_version  TEXT,
    system       TEXT,                                -- 'windows' or 'mac', from User-Agent
    client       TEXT,                                -- X-Client, when made by sign-in (5.5)
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    last_used_at TEXT                                 -- written at most hourly
);
CREATE INDEX tokens_by_account ON tokens (account_id);

CREATE TABLE connects (                               -- app sign-ins under way, section 5.5
    code_hash  TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    challenge  TEXT NOT NULL,
    client     TEXT NOT NULL,
    name       TEXT NOT NULL,
    system     TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE presence (                               -- who was in use lately, section 9.2
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    client     TEXT NOT NULL,                         -- the client's X-Client id
    active_at  TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (account_id, client)
);

CREATE TABLE notes (
    account_id TEXT    NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    uid        TEXT    NOT NULL,                      -- [a-z0-9-]{1,36}; chosen by the client
    content    TEXT    NOT NULL DEFAULT '',           -- LF line endings
    version    INTEGER NOT NULL DEFAULT 1,            -- +1 on every change of the text
    device     TEXT,                                  -- label of who saved: 'mac', 'windows', 'web'
    color      TEXT,                                  -- NULL until one is picked
    kind       TEXT    NOT NULL DEFAULT 'note' CHECK (kind IN ('note', 'focus')),
    deleted_at TEXT,                                  -- NULL: not deleted
    size       INTEGER GENERATED ALWAYS AS (length(CAST(content AS BLOB))) STORED,
    created_at TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT    NOT NULL DEFAULT (datetime('now')),         -- when the text was saved
    PRIMARY KEY (account_id, uid)
);

CREATE TABLE backups (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  TEXT    NOT NULL,
    note_uid    TEXT    NOT NULL,
    content     TEXT    NOT NULL,
    version     INTEGER NOT NULL,                     -- the version that text had
    device      TEXT,
    size        INTEGER GENERATED ALWAYS AS (length(CAST(content AS BLOB))) STORED,
    saved_at    TEXT    NOT NULL,                     -- when that text was saved
    replaced_at TEXT    NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (account_id, note_uid) REFERENCES notes (account_id, uid) ON DELETE CASCADE
);
CREATE INDEX backups_by_note ON backups (account_id, note_uid, id);

CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);  -- section 11.3

CREATE TABLE daily_stats (                            -- one row a day, written by the daily job
    day      TEXT PRIMARY KEY,
    accounts INTEGER NOT NULL,
    active   INTEGER NOT NULL,                        -- accounts seen that day
    notes    INTEGER NOT NULL,
    bytes    INTEGER NOT NULL,                        -- notes and backups
    requests INTEGER,                                 -- NULL: analytics not set up
    errors   INTEGER
);

CREATE TABLE admin_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    at         TEXT NOT NULL DEFAULT (datetime('now')),
    admin      TEXT NOT NULL,
    action     TEXT NOT NULL,
    account_id TEXT
);
```

- Every account has a note `main` that cannot be deleted and is always of kind `note`. The app relies on this.
- **Every query on notes and backups is scoped by `account_id`.** The data functions take it as their first argument.
- Times are UTC text, `YYYY-MM-DD HH:MM:SS`. The app reads this form.
- A backup is never changed, only removed: by its owner, by pruning, or with its note.
- Migrations are additive, so an older Worker keeps running on a newer database.

## 7. API

### 7.1 Rules for every call

- Credential: `Authorization: Bearer <token>`, or the web session cookie. It decides the account; no request names one. `/api/v1/server` and `/api/v1/connect/token` need none.
- Missing, wrong, revoked, or an account that is not active: `401 {"error": "unauthorized"}`. The API never redirects.
- Replies are JSON with `Cache-Control: no-store`. Errors are `{"error": "..."}`.
- Writes need `Content-Type: application/json`, otherwise `415`. With a session cookie they also need the server's own `Origin`. A body over 1 MB is `413` before parsing.
- `uid` is `[a-z0-9-]{1,36}`, lowercase only (the app uses it in file names). Anything else is `422`.
- Unknown path under `/api/`: `404 {"error": "not found"}`. Unknown method on a known path: `405`.
- Every client sends `X-Client`, a random id of 1 to 36 `[a-z0-9-]` it made once, and `X-Active: 1` as section 9.2 says. A missing or malformed one is ignored, never refused.
- The list and single-note reads answer with `X-Poll-Seconds`, on `200` and `304` alike.

### 7.2 Calls

| Call | Send | Success |
|---|---|---|
| `GET /api/v1/server` | nothing | `200 {"browser_sign_in": true}` |
| `POST /api/v1/connect/token` | `{code, code_verifier}` | `200 {token, account}`; a used, old or wrong code is `400 {"error": "sign-in failed"}` |
| `GET /api/v1/notes` | optional `If-None-Match` | `200 {account, client, notes: [{uid, title, version, updated_at, device, color, kind}]}` with `ETag`, or `304` |
| `GET /api/v1/notes/{uid}` | optional `If-None-Match: "<version>"` | `200 {content, version, updated_at, device, kind}` with `ETag: "<version>"`, or `304` |
| `PUT /api/v1/notes/{uid}` | `{content, base_version, device, kind?}` | `200 {version, updated_at, conflict, backup_id}` |
| `PATCH /api/v1/notes/{uid}` | `{color}` | `200 {color}` |
| `DELETE /api/v1/notes/{uid}` | nothing | `200 {"deleted": true}` |

**The list** holds the notes that are not deleted, newest change first.

| Field | Meaning |
|---|---|
| `account` | The account's id. The app uses it to notice that a token belongs to another account |
| `client` | Settings for the app (section 9.3) |
| `title` | First non-blank line, whitespace collapsed, cut to 60 characters (`…` as the last), or `""` |
| `color`, `kind` | On every entry; `color` is a string or `null` |

The `ETag` is a hash of the whole reply. Clients treat it as an opaque string. Accept a weak `W/"…"` form and a comma-separated list in `If-None-Match`.

The app sends `User-Agent: DeskNotes/<version> (<system>)`; the server notes the version and system on the token.

### 7.3 Reading

| Case | Answer |
|---|---|
| Deleted note | `410 {"error": "note deleted"}`, also when `If-None-Match` names its version |
| No such uid in this account | `404 {"error": "no such note"}` |

The exact words `no such note` matter: the app treats that `404` as "gone" and any other `404` as "try again later".

### 7.4 Saving (`PUT`)

| Field | Rule |
|---|---|
| `content` | String. `\r\n` and `\r` become `\n`. Over `max_note_chars` is `413`, unless the text is no longer than what is stored; a lone surrogate is `422` |
| `base_version` | Integer: the version the text was based on, `0` if never synced. Otherwise `422` |
| `device` | Optional. Reduced to letters, digits, space, dot, dash and underscore, at most 32 |
| `kind` | Optional `note` or `focus`; anything else is `422`. Counts only when this save creates the note; ignored for `main` |

| Case | Answer |
|---|---|
| Same text as stored | No change, no backup: `200` with the current version, `conflict: false` |
| Creates a note | `200 {"version": 1, …, "conflict": false, "backup_id": null}` |
| Blank text, unknown uid, `base_version` 0 | `200` with `"version": 0, "updated_at": null`; nothing stored |
| Blank text, unknown uid, `base_version` above 0 | `404 {"error": "no such note"}` |
| Would be one note over `max_notes` | `409 {"error": "note limit reached"}` |
| Would grow the account past 2 MB | `413 {"error": "account storage full"}`. The app keeps the text |
| Changed text to a deleted note | Brings it back, even above `max_notes` |
| Stale `base_version` and a backup was made | `conflict: true`, `backup_id: N` |
| Anything else | `conflict: false`, `backup_id: null` |

A save never fails because of another device.

### 7.5 Colour (`PATCH`) and delete

`color` is 1 to 20 lowercase letters `a-z`; anything else, `null` included, is `422`. The server keeps no palette. A colour change is **not an edit**: `version`, `updated_at`, `device`, list order and backups stay. Deleted note: `410`. Unknown uid: `404`, and nothing is created.

Delete is a soft delete. Repeating it, or naming an unknown uid, also answers `200`, so a lost reply can be retried. `main`: `403`. **Delete forever** exists on the web page only.

## 8. Saving rules

### 8.1 When the replaced text is kept

Blank text is never kept. A save that only adds text, with an up-to-date base, keeps nothing. Otherwise the replaced text becomes a backup when **any** of these is true:

| Rule | Condition | Catches |
|---|---|---|
| Clash | `base_version` is stale (the only case reporting `conflict`) | two devices saving over each other |
| Big removal | at least 100 characters removed, or at least half of the note | wipes, deleted blocks, paste-overs |
| No recent copy | something was removed or changed, and the note has no backup or the newest is over 60 minutes old | the first change after a break |
| Shrinking | the new text is shorter, and the replaced text is at least 100 characters longer than the newest backup | many small deletions that add up |

"Removed" is the stretch of the old text between the start and the end it shares with the new text.

**Count characters by code point**, not by JavaScript's `length`, for every character limit and rule. Storage limits count bytes.

### 8.2 Two saves at the same moment

Several Workers can run at once and D1 has no interactive transactions, so the server does not lock. It writes only if the note is still at the version it read:

```
save(account, uid, content, base_version, device, kind), at most 3 tries:
    cur = SELECT … FROM notes WHERE account_id = ? AND uid = ?
    check the storage limit if the text grows
    if no row:
        blank text: 404 if base_version > 0, else {version: 0}
        INSERT INTO notes (…) SELECT … WHERE (SELECT COUNT(*) FROM notes
               WHERE account_id = ? AND deleted_at IS NULL) < max_notes
               ON CONFLICT (account_id, uid) DO NOTHING
        stored: done.  At max_notes: 409.  Otherwise another request made it: try again
    else:
        same text: return the current version
        keep = worth_keeping(cur, content, base_version != cur.version)
        DB.batch([                                  -- one transaction
            if keep: INSERT INTO backups (…) SELECT … FROM notes
                     WHERE account_id = ? AND uid = ? AND version = ?,
            UPDATE notes SET content = ?, version = version + 1, device = ?,
                   updated_at = datetime('now'), deleted_at = NULL
                   WHERE account_id = ? AND uid = ? AND version = ?,
            if keep: the pruning of section 8.4
        ])
        the UPDATE changed a row: done.  Otherwise try again
3 tries used: 503
```

Restoring a deleted note uses one conditional `UPDATE` with the same count.

### 8.3 Server errors

A database error, including a used-up daily quota, must answer `5xx`, never `4xx`. The app keeps the text and retries on `5xx`, but stops retrying that text on most `4xx`.

### 8.4 Pruning backups

Without pruning, one account could fill the database that everyone shares.

| Rule | Value |
|---|---|
| Count | at most `max_backups` (**20**) backups a note |
| Size | at most **5 MB** of backups an account |
| Age | older than **90 days** is removed, but the newest 3 of each note stay |

**What survives a flood.** A bug or a stolen token could save over and over and push every good backup out. So for each note, **the first backup of each of the last 7 days** is protected: it holds the text as it was before that day's first replacement.

- To meet the count or size rule, remove the oldest unprotected backups first, then the oldest protected ones.
- A note's newest backup is never removed.
- Count and size are applied in the batch that adds a backup; age by the daily job.

The web page says that old backups are removed automatically.

## 9. What clients rely on

The desktop app does this already; the web page must too.

| Event | Action |
|---|---|
| Every keystroke | Write the text to a local draft. No network |
| 1 s pause, or 10 s of continuous typing | Save |
| Window loses focus, hides or closes | Save at once |
| The app starts, a window becomes active, or time passes | Ask with `If-None-Match` (sections 9.1 and 9.2) |

- One save in flight at a time; nothing is sent when the text is unchanged.
- Text arriving from the server never replaces unsent typing. Line endings are compared as LF.
- The cursor stays in place when a newer text is shown.
- A late reply from the server never puts older text back on screen.
- A change made on another device is not skipped when local typing is undone.
- Network error or `5xx`: keep the draft, retry after 5, 10, 30, then every 60 s.
- `401`: stop and ask the user to sign in or check the token. `429`: wait `Retry-After`.
- A note missing from the list is closed only after asking for it (`410`, or `404 no such note`) and only with nothing unsent.
- **Local copies and drafts belong to one account.** Nothing typed under one account is ever sent with another's credential.

### 9.1 When the app fetches

| When | What is asked for |
|---|---|
| The app starts | The list of notes, and each open note |
| A note window becomes active (a click, Alt+Tab) | That note, and the list |
| **All notes** becomes active | The list, then every open note that changed |
| A closed note is opened | That note |
| The network comes back | Each open note |
| The timer, below | The list, then every open note that changed |

- The list carries every note's title and time, not its text. The text of a closed note is fetched when it is opened.
- Only what changed is downloaded: otherwise the server answers "not changed".
- A list asked for less than 5 seconds ago is not asked for again.
- A note with unsent typing sends it first, and nothing that arrives replaces it. The text it replaces on the server is kept as a backup.
- The timer runs while the app runs, with every window hidden too.
- Nothing is asked while the app is quit, the computer sleeps, no connection is set up, the token is rejected, or a lockout is running.

The web page asks when it is shown or given the focus, then on the same timer; hidden, it asks nothing.

### 9.2 How often the timer runs

A change can only come from another device, and only while someone is using it. So the server, not the app, decides the interval, and says it in `X-Poll-Seconds`:

| Another device was in use in the last 10 minutes | The timer runs |
|---|---|
| yes | every **30 seconds** |
| no | every **5 minutes** |

**In use** means that a window has just become active, or a note was saved. A computer that only runs, or sits locked with a window in front, does not count.

- The app sends `X-Client`, a random id it made once, and `X-Active: 1` with the first request after one of its windows becomes active. A save, colour change or delete counts by itself.
- "Another device" is any other `X-Client`: a second computer, or the web page on a phone.
- One computer used alone therefore asks every 5 minutes, and at once on a start or a click.
- The first change from a device that was quiet can take up to 5 minutes to show on another, unless you click a window there.
- The app holds any value between 15 and 3600 seconds, and uses **30** when the header is missing or wrong, so a server without this feature behaves as before.

On this server:

- The two values are `poll_busy_seconds` (30) and `poll_quiet_seconds` (300), set on `/admin/settings`.
- "Another device" means another `X-Client` of the same account. Two computers that share a token still count as two.
- The server notes who is in use in `presence`, writing only if the stored time is over 2 minutes old.

### 9.3 Settings the server sends

An admin changes these on `/admin/settings`. They travel in the list reply, under `client`, so no extra request is made; a change reaches each app the next time it reads the list.

| Field | Default | The app |
|---|---|---|
| `max_notes` | 10 | stops offering **+** at this many |
| `max_note_chars` | 20 000 | says "Too long to save" over this; it never cuts text |
| `latest_app` | none | offers the update, with a link to the app's own releases page |
| `min_app` | none | says that an update is needed; it keeps working |
| `notice` | empty | shows it as plain text (at most 200 characters) in **All notes** |

A server that sends no limits gets the app's own, 20 notes and 100 000 characters. The server sends no addresses, markup or code.

## 10. Web pages

Server-rendered pages with a little script, usable at 320 px wide and on a desktop. Own stylesheet, no CDN. Light and dark follow the system.

### 10.1 Public

| Page | Shows |
|---|---|
| `/` | The homepage (below). Signed in: redirects to `/notes` |
| `/download` | Windows and Mac installers (latest GitHub release), what the unsigned-app warnings look like and how to get past them |
| `/guide` | How to start, using notes, using the phone, questions and fixes |
| `/privacy`, `/terms` | Plain-language pages |
| `/auth/google`, `/auth/callback`, `POST /logout` | Sign-in and sign-out |

**Homepage**, from the top:

1. One sentence on what it is, a screenshot, **Sign in with Google** (this is also how to register) and **Download**.
2. Three steps: download the app, click **Sign in with browser**, press **Allow**.
3. What it does: notes that stay on top, the same on every computer and the phone, lists and checkboxes, Focus, replaced text kept.
4. What it is not: not end-to-end encrypted; free and best effort.
5. Links: guide, source code on GitHub, report a problem, privacy, terms.

When registration is closed or full, the sign-in button says so before the user goes to Google.

**Guide** topics: connect a computer (and with a token, if the browser way fails); add the web page to an iPhone home screen; lists and checkboxes; Focus; get back replaced text; "my note did not update" and "token refused"; download or delete your data; run your own server.

### 10.2 Signed in

After the first sign-in, `/notes` shows a **Get started** panel with the three steps until the first computer has connected.

| Page or action | Shows / does |
|---|---|
| `GET /connect`, `POST /connect` | **Allow this computer?** (section 5.5) |
| `GET /notes` | Notes, newest change first: title, time, device, **Focus** label. **+ New** (hidden at the note limit), **Show deleted** |
| `GET /notes/new` | Redirects to a new uid. Nothing is stored until something is typed |
| `GET /notes/{uid}` | Editor, status line, **Delete** (not on `main`), backups |
| `POST /notes/{uid}/delete`, `/restore`, `/purge` | Delete, restore (refused at the note limit), delete forever (deleted notes only) |
| `POST /notes/{uid}/backups/delete-all` | Delete that note's backups |
| `GET /backups/{id}`, `POST /backups/{id}/restore`, `/delete` | Read one backup; make it the note's text; delete it. Another account's id is `404` |
| `GET /account` | computers with **Revoke**, **Make a token** (if signing in from the app does not work), storage used, **Download my data**, **Sign out everywhere**, **Deactivate**, **Delete account** |

**Download my data** is put together in the browser from several small requests, to stay within the CPU limit, and saved as one JSON file.

Actions that destroy something ask for confirmation. Deleting the account asks the user to type the word "delete".

**Note page**

- While visible it follows sections 9.1 and 9.2.
- One large textarea. It says "Too long to save" over `max_note_chars` and never cuts text. Status: "Saved · just now", "Unsaved changes", "Not saved, retrying…", "Signed out".
- Drafts in `localStorage` under `{account}:{uid}`, pushed when the page returns, when it goes online, and by the list page (which marks them **Unsaved**). A draft is removed once saved; signing out sends and then removes them.
- On `pagehide` or a hidden tab, one `fetch(…, {keepalive: true})` (only for bodies under 60 KB).
- A conflict shows a notice with a link to the backup.
- A deleted note is read-only, with **Restore** and **Delete forever**. **Delete** sends unsent text first.
- **Backups (N)**: time, device, character count and first line. Select a short `substr` and `length`, never whole notes.

**Typing helpers** (the same files the app uses)

- Lists continue on Enter (`-`, `*`, `•`, `1.`, `1)`, `[ ]`); Enter on an empty item ends the list; Tab and Shift+Tab indent list lines. Vietnamese Telex and other IME input are left alone while composing.
- A tap or click on `[ ]` ticks it without opening the phone keyboard.
- A Focus stops typing and pasting at 3 tasks of 30 characters. The server never cuts or refuses text for these limits.

**On an iPhone:** a web app manifest and `apple-touch-icon` for **Add to Home Screen**. The page does not open without a signal (no service worker in version 1).

Times are shown in the viewer's own time zone. Not on the web page in version 1: making a Focus, clocks, colours.

## 11. Admin pages

Under `/admin`, for signed-in accounts whose Google email is in `ADMIN_EMAILS`. Everyone else gets `404`. **No admin page shows the text or title of a note.**

| Page | For |
|---|---|
| `/admin` | Dashboard: is the service healthy, and is it growing |
| `/admin/accounts`, `/admin/accounts/{id}` | Find and manage accounts |
| `/admin/settings` | What can be changed without a release |
| `/admin/log` | What admins did, and when |

### 11.1 Dashboard

**Health**, first on the page. Each line is fine, **warning** or **problem**, with what to do:

| Line | Warning when | Suggested action |
|---|---|---|
| Requests today (of 100 000) | over 70 000 | raise `poll_busy_seconds` |
| CPU time, 99th percentile | over 8 ms | look for large notes, or move to Workers Paid |
| Errors today | over 1% of requests | read the Worker's logs |
| Database size (of 500 MB) | over 350 MB | lower the storage limits, or move to Workers Paid |
| Accounts (of `max_accounts`) | over 90% | raise the cap if the lines above allow it |
| Last weekly export | older than 8 days | check the export token |
| Last daily job | older than 2 days | check the Cron Trigger |

**Numbers:** accounts (all, and by state), new in 7 and 30 days, active in 1, 7 and 30 days, computers connected (Windows and Mac), notes, Focus notes, storage used.

**Charts, 30 days:** new accounts a day, active accounts a day, requests a day, storage.

**Lists:** app versions in use; the 10 accounts using the most storage.

Requests, errors and CPU time come from Cloudflare's [GraphQL Analytics API](https://developers.cloudflare.com/analytics/graphql-api/tutorials/querying-workers-metrics/), asked when the page loads, so nothing is written for each request. It needs `ANALYTICS_API_TOKEN` (analytics read only) and `CF_ACCOUNT_ID`; without them those lines say "not set up" and link to Cloudflare's dashboard. The figures are sampled and a few minutes late.

### 11.2 Accounts

- **List:** email, created, last seen, state, notes, storage, computers. Search by email, filter by state, sort by last seen or storage.
- **One account:** the same, plus its computers (name, system, app version, last use). Actions: **Suspend**, **Reactivate**, **Revoke all tokens**, **Delete**. Each asks for confirmation and is logged.

### 11.3 Settings

Each shows its value, default and allowed range.

| Group | Setting | Default |
|---|---|---|
| Sign-ups | Registration open | yes |
| | `max_accounts` | 100 |
| Sync (section 9.2) | `poll_busy_seconds` (15 to 300) | 30 |
| | `poll_quiet_seconds` (30 to 3600) | 300 |
| App (section 9.3) | `latest_app`, `min_app` | none |
| | `notice` | empty |
| Website | Banner text on every page | empty |
| | Contact address for problems and data requests | empty |
| Free plan limits (section 5.4) | `max_notes` (1 to 20) | 10 |
| | `max_note_chars` (1 000 to 100 000) | 20 000 |
| | `max_backups` (5 to 50) | 20 |
| | `deleted_days` (1 to 30) | 7 |
| | `note_storage_mb` (1 to 20): text of all notes, per account | 2 MB |
| | `backup_storage_mb` (1 to 50): backups, per account | 5 MB |

Under these the page estimates requests a day for the computers now connected, so the effect of a change is seen before saving it.

The free plan limits can be changed here at any time and apply to every account. There is no paid plan yet, so there are no limits per account or per plan.

Lowering a limit never cuts a note's text or deletes a note that is not deleted: a long note can be shortened but not grown, and no note can be added over the count. Fewer backups or days take effect at the next save or daily job, and remove old copies for good.

**Not settings:** secrets (Google, session, API tokens) and `ADMIN_EMAILS` are set with `wrangler`, never on a page. Tokens per account and requests a minute are fixed.

## 12. Security and privacy

| Concern | Measure |
|---|---|
| Account isolation | Account id comes only from the credential. Every query is scoped by it. Tested with two accounts on every route |
| App tokens | 256 random bits, stored hashed, revocable. Guessing is hopeless, so there is no lockout |
| App sign-in | The code goes only to the computer the browser runs on, needs the verifier only the app holds, and works once. **Allow** is a click on the server's own page, so a link alone connects nothing. The two calls without a credential are rate limited by IP address, which is not stored |
| Web session | Signed cookie (`SESSION_SECRET`) with account id and `session_version`; `HttpOnly`, `Secure`, `SameSite=Lax` (`Strict` would not survive the return from Google); 30 days. The account's state is checked on every request |
| Forged requests | State-changing requests with a cookie must carry the server's own `Origin` |
| Abuse | Per-account rate limit and storage limits, registration cap, suspend. Google keeps most bots out at sign-up |
| Headers | `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'; object-src 'none'` (on `/connect`, `form-action` also allows `http://127.0.0.1:*`, or the browser blocks the redirect), `Strict-Transport-Security`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` |
| Output | Text only goes into a `<textarea>` or through escaping. No inline scripts |
| Logs | Never a token, cookie or note text |
| Secrets | `wrangler secret put`; locally in `.dev.vars` (ignored by git). None in the repository |
| Stored personal data | Email address and Google `sub`. No name, no photo, no IP address |
| Local sign-in for development | `DEV_SIGN_IN` works only when the request's host is `127.0.0.1` or `localhost` |

**Not protected**, and said plainly on the privacy page:

- Notes are not end-to-end encrypted. Whoever runs the server, and Cloudflare, can read them. Do not keep passwords in notes.
- The address is public. Anyone can use up the free daily request quota, which stops the server until 00:00 UTC.

## 13. Backups and recovery

| Layer | Covers | Kept |
|---|---|---|
| `backups` table | One user's overwritten or wiped text; restored by the user | Section 8.4 |
| D1 Time Travel (built in) | The whole database | 7 days on the free plan |
| Weekly export to R2 | A lost or damaged database | 4 weeks |

Time Travel rewinds **every account** to the same minute, so use it only for damage to everyone's data.

**Daily job** (SQL, and one analytics request): write the `daily_stats` row; remove accounts past `delete_after`; notes deleted over `deleted_days` ago; backups past the age rule; accounts with no note text that have not been seen for 90 days; `presence` rows older than a day; `connects` rows older than 5 minutes.

**Weekly export**

- A Cron Trigger starts a Workflow that asks D1's REST API for an export and streams the SQL file into R2 as `exports/desknotes-YYYY-MM-DD.sql`, following [Cloudflare's example](https://developers.cloudflare.com/workflows/examples/backup-d1/). Exports older than 4 weeks are deleted.
- It needs `EXPORT_API_TOKEN` (the narrowest D1 permission that allows an export) and `CF_ACCOUNT_ID`. Without them it does nothing and logs a warning.
- The bucket is private. An export holds everyone's notes: never put it in a public place, such as a public repository's build artifacts.
- An export can hold up other queries while it runs. Clients retry.

**Restore** (written into the README and tried once before release): `wrangler d1 time-travel restore`, or create a new database, `wrangler d1 execute <name> --remote --file <export.sql>`, and point the Worker at it.

## 14. Deployment on Cloudflare

Needs a Cloudflare account, a Google account, Node, and a domain (section 16).

**Google, once**

1. In Google Cloud Console, create a project and set up the OAuth consent screen: external, scopes `openid` and `email`, with the home page, privacy and terms links.
2. Create a web OAuth client with redirect URIs `https://<domain>/auth/callback` and `http://127.0.0.1:8099/auth/callback`.
3. **Publish the app** (in testing mode only listed users can sign in). Submit brand verification so that the app's name and logo are shown.

**Cloudflare**

```bash
npm install
npx wrangler login
npx wrangler d1 create desknotes                 # put the database_id in wrangler.jsonc
npx wrangler r2 bucket create desknotes-exports
npx wrangler d1 migrations apply desknotes --remote
npx wrangler secret put GOOGLE_CLIENT_ID
npx wrangler secret put GOOGLE_CLIENT_SECRET
npx wrangler secret put SESSION_SECRET           # python -c "import secrets; print(secrets.token_urlsafe(32))"
npx wrangler secret put ADMIN_EMAILS
npx wrangler deploy
```

```jsonc
{
  "name": "desknotes",
  "main": "src/index.ts",
  "compatibility_date": "2026-12-01",
  "routes": [{ "pattern": "<domain>", "custom_domain": true }],
  "assets": { "directory": "./public" },
  "d1_databases": [{ "binding": "DB", "database_name": "desknotes", "database_id": "<yours>" }],
  "r2_buckets": [{ "binding": "EXPORTS", "bucket_name": "desknotes-exports" }],
  "ratelimits": [{ "name": "LIMIT", "namespace_id": "1001", "simple": { "limit": 120, "period": 60 } }],
  "workflows": [{ "binding": "EXPORT", "name": "export", "class_name": "ExportWorkflow" }],
  "triggers": { "crons": ["0 3 * * *", "0 9 * * SUN"] }
}
```

- Cloudflare may ask for a payment card before R2 can be turned on (not confirmed). Without R2, leave out the weekly export.
- Keep bot protection off for `/api/`: the app is not a browser.
- **Updating:** `git pull`, apply migrations, `wrangler deploy`. Going back: `wrangler rollback`.
- **Local development:** `npx wrangler dev --port 8099`, secrets in `.dev.vars`, `DEV_SIGN_IN=1` to skip Google. The app accepts `http://127.0.0.1:8099`.
- **CI:** GitHub Actions runs the type check and tests on each push. Deploying stays a manual command.
- **Self-hosting:** the same steps with your own domain and Google client, then close registration on `/admin`.

## 15. Free plan budget

On its timer a quiet computer asks 12 times an hour and a busy one 120 (section 9.2). A sleeping computer does not ask.

| 30 users | Requests a day (limit 100 000) |
|---|---|
| 1 computer each, never asleep | about 29 000 |
| 2 computers each, awake 8 hours | about 26 000 |
| 2 computers each, never asleep | about 37 000 |
| For comparison: 2 computers each, never asleep, always every 30 s | about 186 000 |

Assumed for each user: another device in use for 2 hours a day, during which a computer asks every 30 s, and about 450 requests for saves, reading changed notes, starts, clicks and the web page. These are estimates, not measurements. By the same sums the free plan has room for **about 80 to 115 users**.

If a day passes 70 000 requests, raise `poll_busy_seconds` to 60.

Limits as read from Cloudflare's pages on 2026-12-12; check them again before release.

| Limit | Free plan | Expected at 30 users |
|---|---|---|
| Worker requests | 100 000 a day | the table above |
| CPU per request | 10 ms | **not measured** (step S0) |
| D1 rows written | 100 000 a day | under 40 000 |
| D1 rows read | 5 million a day | under 2 million |
| D1 size | 500 MB a database | well under, at a few hundred KB a user |
| R2 storage | 10 GB | far below |
| Cron Triggers | 5 an account | 2 |

- **At the limit**, requests fail until 00:00 UTC. Computers keep their text and send it later.
- **Levers without a new app release:** raise `poll_busy_seconds`, then `poll_quiet_seconds`; lower `max_accounts`.
- **Move to Workers Paid** ($5 a month; 10 million requests a month, 10 GB database) when requests stay near the limit after those, CPU errors appear, or the database passes 350 MB.
- The storage limits of 5.4 are upper bounds. If every account filled them, about 70 accounts would fill 500 MB; watch the size on the dashboard.

## 16. Running it alone, with little money

| Practice | Why |
|---|---|
| Own a domain from the first day (about $10 a year) | The app stores the server address. Moving from a free `workers.dev` address later would break every user's setup. Google's branding check also needs a domain you own |
| No passwords, email or payments | Nothing to reset, bounce or refund |
| Everything self-service: tokens, restore, export, delete | No support requests for routine things |
| Settings the server sends, registration cap, banner | Handle load and news without releasing the app |
| App offers the new version (`latest_app`) | Otherwise old versions have to be supported for ever |
| Support through GitHub Issues and Discussions | Free, public, and users answer each other |
| GitHub Actions and Releases for builds and downloads | Free for public repositories |
| Leave Windows installers unsigned for now | Free signing by [SignPath Foundation](https://signpath.org/terms) needs an OSI-approved licence without commercial dual licensing, which the proposed licence is not. Mac signing has no free route (Apple charges yearly) |
| A free uptime checker on a health address (`/health`) | You hear about an outage before users tell you |
| Say what the service is: free, best effort | Put it in the terms, with how to export everything |

**Email later, if ever.** It would be needed to warn people before removing an unused account, or to announce something. Candidates: [Resend](https://resend.com/pricing) (free for 3 000 a month, 100 a day, needs your own domain) or Cloudflare Email Sending (needs Workers Paid). Keep it behind one `send_email` function.

## 17. Tests

| Area | Cases |
|---|---|
| Isolation | two accounts: same uid, other account's backup id, export, tokens; nothing crosses |
| Accounts | first sign-in; closed and full registration; admin bypass; each state and its effect on tokens and pages; delete, cancel, removal; sign out everywhere |
| Sign-in | wrong `state`, `nonce`, audience, expired or unverified token; `DEV_SIGN_IN` refused on a public host |
| App sign-in | wrong verifier or `state`; used and expired code; a port that is not a number; **Allow** without the server's `Origin`; **Cancel**; signing in again replaces the token only once the new one is used; 10 tokens |
| Save | create and repeated create; `ETag`/`304`; stale base makes one backup; identical text does nothing; blank unknown uid; the note and length limits, lowered limits, and revival; `404` and `410`; line endings; 413, 415, 422 |
| History and pruning | every rule of 8.1 and its opposite; count, size and age; a flood of saves keeps each day's protected backup; newest never removed |
| Concurrency | parallel saves to one note keep every replaced text; parallel creates never exceed `max_notes` |
| Security | every route without a credential; token on no web page; `Origin` check; hostile text is escaped; admin routes for a non-admin |
| Polling | alone: 300; another client active: 30; its own activity never makes it busy; 10 minutes later: 300 again; header on `304`; a missing or absurd value falls back |
| Settings | bounds on the server; a change alters the list `ETag` |
| Jobs | clean-up removes only what is due; export writes and prunes; missing export token does nothing |
| Scripts | list and Focus rules under Vitest |
| By hand | sleep and wake, offline then reconnect, two computers at once, iPhone Safari with Telex, ticking by tap, Google sign-in on the real domain, **Sign in with browser** on Windows and Mac |

## 18. Build plan

| Step | Content | Done when |
|---|---|---|
| S0 | Spike on a free Worker: a 100 000-character save and read; the app's `ETag` round trip; the reply when a limit is hit; the rate limit binding; a trial export Workflow; a redirect to `127.0.0.1` from the browser to the app, on Windows and Mac | CPU stays within 10 ms or the design is changed; nothing surprises the app's status handling (it reads `429` as a wait) |
| S1 | Schema, notes API, saving rules, limits, pruning, with test accounts | Save, history, concurrency and isolation tests pass |
| S2 | Google sign-in, sessions, app sign-in (5.5), account page, tokens, export, deactivate and delete | Account and security tests pass |
| S3 | Homepage, download, guide, note pages and scripts | Checked by hand on a desktop browser and an iPhone |
| S4 | Admin pages | An admin can suspend an account, and a changed interval reaches a running app |
| S5 | Daily job, weekly export, restore | One export restored into a new database |
| S6 | App changes (section 19) | The app's checklists pass against a local server |
| S7 | Release: domain, privacy and terms, Google app published, a few invited users first | The checklist of section 20 |

## 19. Changes to the desktop app

| File | Change |
|---|---|
| `src-tauri/src/api.rs` | `/api/sticky/notes` becomes `/api/v1/notes`; send `User-Agent`, `X-Client` (an id made once) and `X-Active`; read `account`, `client` and `X-Poll-Seconds` |
| `src-tauri/src/notes_list.rs` | Wait `X-Poll-Seconds`, within the bounds of section 9.2, instead of a fixed 30 s |
| `api.rs`, `notes_list.rs`, `windows.rs` | Switching accounts (below) |
| `src/sync.ts`, and wherever 20 notes or 100 000 characters is written | Take `max_notes` and `max_note_chars` from the server; treat `note limit reached` like `20 notes already` |
| `src/sync.ts` | Show **Account storage full** for that reply; today it would say "Can't save: app problem" |
| new `src-tauri/src/sign_in.rs`, `Cargo.toml` | Section 5.5: ask `/api/v1/server`, listen on `127.0.0.1`, open the browser, exchange the code, hand the token to the connect code used today. Needs SHA-256 (`sha2`) |
| `src-tauri/src/web.rs` | `/sticky` becomes `/notes`; `/sticky/backups/{id}` becomes `/backups/{id}`; a **Get a token** link to `/account` |
| `src/notes.ts`, `notes.html` | **Sign in with browser** first, with the token field under **Use a token instead**; the service's address as the default, editable for self-hosters; replace "Andy" in the wording; show the notice and the update offer |
| Tests and docs | Point the stand-in and contract tests at the new paths |

**Switching accounts.** Today, a new token for the same server address keeps the local copies: only a new address sets them aside (`connection_changed`). On a multi-user server that would mix two people's notes. The fix:

1. Keep the `account` id with the address and token.
2. When connecting, compare it with the new token's reply. The same account: carry on.
3. Another account or address: first send what is unsent **with the old token**, set the local copies aside, and only then start using the new one.

Step 3 also matters for the order: today the new connection is put in use before the windows are asked to send what they have. This was found by reading the code, not by running it.

Switching accounts applies to both ways of signing in.

Unchanged: saving, offline copy, the keychain, and window behaviour.

**Sharing code with the private app.** One app can serve both, because each new thing falls back to today's behaviour when the server does not send it: the timer (30 s), the limits (20 notes, 100 000 characters), `account` (no account check) and browser sign-in (no `/api/v1/server`, so only the token field). What really differs is the API and web paths and the wording; keep those in `api.rs`, `web.rs` and one place for text.

## 20. Repository, licence and public release

One public repository **(proposed)**, so the app and the API change together:

```
desk-notes/
├── src/  src-tauri/       the app
├── server/
│   ├── wrangler.jsonc · package.json · migrations/
│   ├── src/               index.ts, auth/, api/, web/, admin/, jobs/,
│   │                      notes/ (saving and pruning rules, no Cloudflare imports)
│   ├── public/            styles, page scripts, icons, manifest
│   └── tests/
├── shared/                list.js, focus.js: used by the app and the web pages
├── docs/
├── .github/               pull_request_template.md, if contributions are taken (20.2)
├── CONTRIBUTING.md        if contributions are taken (20.2)
└── LICENSE                section 20.1
```

Before making it public:

- [ ] The licence below, and the credit for Tabler Icons.
- [ ] Contributions decided (section 20.2). If taken: `CONTRIBUTING.md` and the pull request template in place, the owner's name filled in, and private vulnerability reporting turned on in the repository's settings.
- [ ] No private server address, account id or database id in files.
- [ ] Docs about the private server removed or rewritten, and `temp/`. Start a fresh git history.
- [ ] Privacy policy and terms published; a contact address for abuse and data requests.
- [ ] README: what it is, screenshots, install, self-host, restore, security limits.
- [ ] Installers' warnings explained (not signed), and that the Mac build is as tested as it really is.

### 20.1 Licence

**[PolyForm Noncommercial 1.0.0](https://spdx.org/licenses/PolyForm-Noncommercial-1.0.0.html) (proposed)**, a licence written for software that may be used for non-commercial purposes only. Personal use, study, charities, schools and government bodies are covered. Selling it, or a company running it for itself, needs a separate licence from the author.

- It is **source available**, not "open source": the Open Source Initiative does not approve licences that forbid commercial use. The homepage and README say "source available".
- People using the hosted service may use the app for anything, at work too. The terms of the service say so **(proposed)**; the licence alone would not allow it.
- The author owns the code and can offer a paid plan. Code from other people needs the terms of section 20.2.
- Libraries and Tabler Icons keep their own licences.

The alternative, if it should be open source, is AGPL-3.0: commercial use is allowed, but whoever runs a changed server must publish the changes. Have a lawyer check the choice before money is involved.

### 20.2 Contributions **(proposed)**

To consider when the public repository is opened. Without separate terms, [GitHub's terms](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service) (D.6) put a contribution under the repository's licence. That licence is non-commercial, so the owner could not sell what contains it. The idea:

- **Terms** in `CONTRIBUTING.md`: the contributor keeps the copyright, and gives the owner a licence to use the work under any licence, commercial ones included, plus a patent licence and a promise that the work is theirs to give.
- **Acceptance** by a box ticked in the pull request, from a pull request template. No signature and no bot. The owner does not merge without the tick, and asks for code sent any other way to come as a pull request, which is then the record.
- This is lighter proof than a signed agreement. Before there is a paid plan, have a lawyer read the terms. If contributions become regular, a bot that records each person's agreement is the next step.
- A change to the terms covers only what is contributed after it.
- With AGPL-3.0 instead (20.1), the terms still work, but `CONTRIBUTING.md` must no longer say "source available".

Draft of `CONTRIBUTING.md`:

```markdown
# Contributing to DeskNotes

Thank you for helping. Please read this first, because the terms differ from a usual open-source project.

DeskNotes is **source available**, not open source: the [LICENSE](LICENSE) allows non-commercial use only. The owner may later sell DeskNotes or a paid plan, and your contribution may be part of it, without payment to you. If that does not suit you, please don't send code. Bug reports and ideas are still welcome.

## Before you write code

- For anything bigger than a small fix, open an issue first, so no work is wasted.
- Run the tests, and add one for what you change.
- Never put tokens, passwords or text from real notes in code, issues or screenshots.
- Report a security problem privately, with **Report a vulnerability** on the repository's Security tab, not in a public issue.

## Contributor terms

These terms cover everything you submit to be part of this project: code, documents, designs and images, in a pull request or any other way.

**The owner** means [OWNER'S NAME], and anyone the owner transfers this project to, such as a company.

1. **You keep your copyright.**
2. **Copyright licence.** You grant the owner a perpetual, worldwide, non-exclusive, irrevocable, royalty-free licence to use, copy, modify, make derivative works of, display, sublicense, sell and distribute your contribution under any licence, including proprietary and commercial ones.
3. **Patent licence.** You grant the owner, and everyone who receives the software from the owner or under the owner's licence, a perpetual, worldwide, non-exclusive, irrevocable, royalty-free patent licence to make, use, sell, offer for sale, import and otherwise transfer your contribution. It covers the patent claims you can license that your contribution infringes, alone or combined with the project.
4. **It is yours to give.** You wrote it, or you have the right to submit it under these terms. If your employer or a client owns what you write, you have their permission.
5. **Other people's work.** If part of it is not yours, say so in the pull request, and give its source and licence.
6. **No obligations.** The owner does not have to use your contribution. You give it as it is, without warranty.

## How you agree

Tick the agreement box in the pull request description. There is nothing to sign. A pull request without the tick is not merged.
```

Draft of `.github/pull_request_template.md`:

```markdown
## What this changes



## Agreement

- [ ] I have read [CONTRIBUTING.md](../blob/main/CONTRIBUTING.md) and agree to its contributor terms for this contribution.
```

## 21. Open questions

| # | Question | Assumed here |
|---|---|---|
| 1 | One repository for app and server, or two? | One |
| 2 | Which domain? Needed before release, and it becomes the app's default | To be chosen |
| 3 | Are the limits right (10 notes, 20 000 characters, 20 backups, deleted notes for 7 days, 100 accounts)? | Yes |
| 4 | Weekly export: worth a Cloudflare API token and perhaps a card for R2? | Build it, optional to set up |
| 5 | Licence: non-commercial (PolyForm) or open source (AGPL-3.0)? | PolyForm Noncommercial |
| 6 | Take code from others, and on the terms of section 20.2? | Yes, with a tick box |
