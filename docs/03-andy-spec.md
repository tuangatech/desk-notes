# Sticky Note — Spec

**Status:** v1.8 — built, including note history (marked v1.1 below), multiple notes (section 13), a shared colour per note (section 13.7) and a second kind of note, Focus (section 13.8), a server-chosen wait between checks (section 13.9) the look of the web pages taken from the DeskNotes web (section 13.10) a third kind, Reminder (section 13.11), and one Focus and one Reminders (section 13.12); the page's save, poll, conflict, offline-draft and signed-out paths were checked in a real browser  
**Owner:** Tuan · **Last updated:** 2026-12-17

---

## 1. Purpose and decisions

Plain-text notes (up to 20, v1.2, each with a shared colour, v1.3, and a kind, Note or Focus, v1.4, or Reminder, v1.7) that live in Andy and are shown in sticky-note windows on the owner's Windows and Mac laptops (a separate desktop app, in its own repo) and on a web page in the web viewer (including the iPhone). Andy is only the storage and the API.

| Decision | Choice |
|---|---|
| Number of notes | Up to **20** (v1.2, section 13); the first line is the title. Sections 2 to 12 describe one note; each note behaves that way |
| Format | **Plain text.** Not markdown, never rendered as HTML |
| Storage | One row per note in `personal.db` (so the weekly R2 backup covers it). Not a file |
| Concurrent edits | **Last save wins.** The text it replaces is kept in a new row with `status = 'backup'` (section 5) |
| History (v1.1) | Replaced text is also kept after a large removal, and about once an hour while text is being changed (section 5), so a wiped note can be restored. Nothing is pruned automatically |
| Versioning | No full history: not every save is kept, and there are no diffs |
| Sync | Desktop app and web page **poll**: every 30 s while another device is in use, otherwise every 5 minutes (v1.5, section 13.9); no streaming connection |
| Telegram, briefing, search, dashboard | **Not involved.** The agent never reads or writes this table |
| Sensitivity | Accepted: the text sits on the server and in the R2 backups. With history, erased text stays too until its copies are deleted (section 8) |

Not building: markdown, real-time push, history diffs or search, automatic pruning, line-level rows (revisit only if the note should become a checklist with checkboxes), a server-side merge (the server holds no base text to merge against).

## 2. Architecture

```
Mac / Windows sticky app ──┐  Authorization: Bearer STICKY_API_TOKEN
                           ├─▶ /api/sticky  (GET, PUT) ──▶ sticky_note table in /opt/data/personal.db
iPhone / any browser  ─────┘  session cookie (same login as andy)
   └─ /sticky page (textarea + backups) uses the same /api/sticky endpoint
```

- A router `webapp/routers/sticky.py`; no new service.
- **Same database as the rest of Andy:** the existing `personal.db`, opened through the web viewer's one shared connection (WAL mode). The note is one new table, `sticky_note`; the agent never reads or writes it. No second database file, so the weekly R2 backup and the Online Backup API cover it with no changes.
- The desktop app keeps its own local copy of the text. Andy restarts on every deploy, so a failed request must never lose text (section 6).

## 3. Data model

Migration `021_add_sticky_note.sql` (idempotent, like the others):

```sql
CREATE TABLE IF NOT EXISTS sticky_note (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    status     TEXT    NOT NULL CHECK (status IN ('current', 'backup')),
    content    TEXT    NOT NULL DEFAULT '',
    version    INTEGER NOT NULL DEFAULT 1,   -- current: +1 on every change; backup: the version the text had
    device     TEXT,                         -- who wrote the text: 'mac', 'windows', 'web', ... (label only)
    created_at TEXT    NOT NULL DEFAULT (datetime('now')),  -- backup: when it was replaced
    updated_at TEXT    NOT NULL DEFAULT (datetime('now'))   -- when the text was saved
);

INSERT INTO sticky_note (status)
SELECT 'current' WHERE NOT EXISTS (SELECT 1 FROM sticky_note WHERE status = 'current');

INSERT OR IGNORE INTO schema_migrations (version, name)
VALUES (21, 'add_sticky_note');
```

- One `current` row per note; migration 022 (section 13.2) adds `uid`, `note_id`, `archived` and the indexes.
- A backup row is never changed. It is removed only when the owner deletes it on the web page (v1.1). That is a hard delete, because `archived=1` would keep the text the owner wants gone, so `archived` is never used on a backup row.
- **No automatic pruning.** A rule such as "keep the newest 500" would let a token holder erase old copies by saving over and over. Automatic copies are at most about one an hour of editing, plus clashes and removals; expected size is a few MB a year (an estimate, not measured).
- v1.1 needs no migration.
- On a backup row `updated_at` is when that text was saved and `created_at` is when it was replaced.
- `version` is an integer counter, not a timestamp: it cannot collide and clients compare it with `!=`.
- Times are UTC; the web page shows them in ET with `to_et_day`.

## 4. API

Both endpoints accept the bearer token **or** the session cookie. Both are JSON; responses carry `Cache-Control: no-store`. Every call may send `X-Client` and `X-Active`, and the list and single-note reads under `/api/sticky/notes` answer with `X-Poll-Seconds` (section 13.9).

### `GET /api/sticky`

`200 {"content": "...", "version": 7, "updated_at": "2026-11-30 14:02:11", "device": "mac", "kind": "note"}` with `ETag: "7"` (`kind` since v1.4, section 13.8; always `"note"` here).
With `If-None-Match: "7"` and an unchanged note: `304` with no body (what a poll normally gets).

### `PUT /api/sticky`

Request (`Content-Type: application/json` required, otherwise `415`; this also stops cross-site form posts):

```json
{"content": "text…", "base_version": 6, "device": "mac"}
```

- `content` must be a string of at most **100 000 characters** (`413` above that; a body over 1 MB is refused with `413` before parsing). `base_version` must be an integer (`0` for a client that never synced); otherwise `422`. Invalid JSON, a non-object body or text that cannot be stored (a lone surrogate) is `422`.
- Line endings are stored as **LF** (`\r\n` and `\r` are converted), so a Windows and a Mac laptop never see each other's text as changed. Clients should compare texts after the same normalisation.
- `device` is optional and reduced to letters, digits, space, dot, dash and underscore, at most 32 characters.
- The save **always succeeds** (last save wins). Response: `200 {"version": 8, "updated_at": "...", "conflict": false, "backup_id": null}`.
- `conflict: true` and `backup_id: N` only when `base_version` was stale, the text changed **and the replaced text was not blank** (a blank note has nothing worth keeping, so no backup and `conflict: false`).
- (v1.1) A save with an up-to-date base may also keep a copy (section 5). It still answers `conflict: false`, `backup_id: null`, so no client announces an automatic copy. The API itself does not change.
- The same text as the current one is a no-op: no version bump, no backup, `conflict: false`.
- `401 {"error": "unauthorized"}` for a missing or wrong credential. The API never redirects to `/login`.
- Read, compare and write run under one `asyncio.Lock` (the web viewer shares a single database connection), then one commit; an error rolls the save back.
- Other methods on `/api/sticky` are `405`.

## 5. Conflicts and history: last save wins, replaced text is kept

```
laptop A and B both hold version 5
A saves  (base 5, current 5)  → normal save, current = version 6, no backup
B saves  (base 5, current 6)  → stale base: A's text (version 6) is copied into a new row with status 'backup',
                                 B's text becomes current = version 7, response says conflict + backup_id
```

- A stale base with different text always keeps the replaced text; the history rules below (v1.1) keep it in more cases.
- Nothing is lost, but the loser must notice. The client shows "Another device changed this note; its text is saved as a backup" with a link to the web page, where **Restore** puts a backup back. Restore first backs up the current text, so it can be undone.
- Known weakness: "last" means last to **save**, not last to **type**. A laptop that was offline all day and then reconnects replaces the other laptop's newer text with its old text plus one edit. The backup makes that recoverable. The desktop app can avoid it with the optional merge below.

### History: when the replaced text is kept (v1.1)

Without this, a save with an up-to-date base replaces the text with no copy: select all and delete followed by autosave, a client bug, or anyone holding the token could wipe the note, leaving only the weekly R2 backup.

Blank text is never kept, and a save with the same text does nothing. A save that only adds text, with an up-to-date base, keeps no copy: the old text is still inside the new one. Otherwise the replaced text is copied to a `backup` row when **any** of these is true:

| Rule | Condition | Catches |
|---|---|---|
| Clash | `base_version` is stale (the only case that reports `conflict`) | two devices saving over each other |
| Big removal | the save removes at least 100 characters, or at least half of the note | wipes, deleted blocks, paste-overs |
| No recent copy | the save removes or changes something, and there is no copy or the newest is more than 60 minutes old | the first change after a break; a checkpoint during long editing |
| Shrinking, not covered | the new text is shorter, and the replaced text is at least 100 characters longer than the newest copy | many small deletions that add up (ticking off lines one at a time) |

"Removes" means the stretch of the old text between the start and the end it shares with the new text. Typing and appending remove nothing.

**Tuned 2026-12-10** after the first evening of real use: 6 of 7 copies came from a 10-minute timer, several of text that was still in the next version. The timer is now 60 minutes and additions alone never copy. Edits in two places (such as Tab-indenting a whole list) count the stretch between them, which only means an extra copy.

**No minimum size for "half".** A short note is where 20 characters can be everything. A floor such as "half and at least 30 characters" would keep nothing when a 14-character gate code is cleared just after a copy. The cost of an unwanted copy is one small row.

```python
HISTORY_MINUTES = 60  # a save that changes text keeps it if no copy is this recent
BIG_REMOVAL = 100     # or if the save removes this many characters (or half the note)


def removed_chars(old: str, new: str) -> int:
    """Length of the stretch of old that new no longer has (between their common start and common end)."""
    limit = min(len(old), len(new))
    start = 0
    while start < limit and old[start] == new[start]:
        start += 1
    end = 0
    while end < limit - start and old[-1 - end] == new[-1 - end]:
        end += 1
    return len(old) - start - end


async def worth_keeping(db, old: str, new: str, stale: bool) -> bool:
    """True when the text being replaced should be kept as a backup."""
    if not old.strip():
        return False
    if stale:
        return True  # the author never saw the stored text
    removed = removed_chars(old, new)
    if not removed:
        return False  # only additions: the old text is still inside the new one
    if removed >= min(BIG_REMOVAL, len(old) / 2):
        return True  # may be an accidental wipe
    rows = await db.execute_fetchall(
        """SELECT created_at <= datetime('now', ?) AS aged, length(content) AS size
           FROM sticky_note WHERE status = 'backup' ORDER BY id DESC LIMIT 1""",
        [f"-{HISTORY_MINUTES} minutes"],
    )
    if not rows or rows[0]["aged"]:
        return True
    # shrinking while the newest copy is much shorter: small deletions would add up to text no copy holds
    return len(new) < len(old) and len(old) - rows[0]["size"] >= BIG_REMOVAL
```

`save_current` calls `worth_keeping` under the lock, before the `UPDATE`; `backup_id` is returned only when the base was stale.

Known limits:
- Within 60 minutes of the last copy, a change that removes less than 100 characters and less than half the note is not kept if it does not trip the shrinking rule. Example: replacing one gate code with another in a short note.
- The shrinking rule compares lengths, so a rewrite of about the same size can slip past it.
- A token holder can add many copies, pushing others off the first page (still reachable through **Older**) and growing the database. They cannot read, delete or alter a copy.

### Optional client-side merge (desktop app, v2)

The app keeps `base_text`, the text of the last exchange with the server. When a poll shows a newer server version while the local text is dirty:

```
merged = merge3(base = base_text, mine = local_text, theirs = server_text)
```

then push `merged` with `base_version` set to the server version, so it is not a conflict. A line-based three-way merge (git `diff3` style) or `diff-match-patch` (`patch_make(base, mine)` then `patch_apply(patches, theirs)`, which reports success per patch) both fit. It is about 20 lines plus tests. It works when the two edits touch different parts of the text. When both changed the same lines, or a patch fails to apply, skip the merge and push as-is; the server then keeps the other version as a backup. The merge is an improvement, not a requirement.

## 6. Save cadence and offline behaviour (client contract)

The text is never held only in memory and never sent per keystroke.

| Event | Action |
|---|---|
| every keystroke | write the text to the **local buffer** (desktop: a local file written atomically; web: `localStorage`) and set `dirty`; no network |
| 1 s after the last keystroke (a pause in typing) | push if dirty |
| 10 s of continuous typing | push anyway (maximum wait) |
| window loses focus, hides, closes, or the tab is hidden (`visibilitychange` and `pagehide` on the web) | push now |
| every `X-Poll-Seconds` (30 s or 5 minutes, section 13.9), and when the window regains focus | `GET /api/sticky` with `If-None-Match` |

Rules:
- At most **one request in flight**. If the text changed while it was in flight, send once more when it returns.
- Nothing is sent when the text equals the last synced text.
- A polled newer version replaces the text only when it is **not dirty** (and the caret is preserved when possible); otherwise the next push settles it (section 5).
- On a network error or `5xx`: keep `dirty`, keep the local buffer, retry with backoff of 5 s, 10 s, 30 s, then every 60 s. A deploy takes Andy down for a minute or two, so this is normal.
- On `401` (signed out, or the token was rejected): **stop syncing**, keep the buffer, show "Sign in / check token" and resume only after the user acts or the app restarts. Retrying a rejected token would trip the lockout. On `429` wait for `Retry-After`.
- Polls use the newest server version seen (not the version the text is based on), so a dirty client does not re-download the same newer text at every poll.
- `keepalive` requests are limited to about 64 KiB; a larger body is sent without `keepalive`.
- On a successful `PUT`: `base_version = response.version`; `dirty` stays set if the text changed meanwhile.
- **Type a line, then lock the phone or close the app.** The idle timer is only the first line of defence; the hide event pushes immediately, and the text is already in the local buffer. If the push cannot complete (iOS suspends the page first, the app is swiped away without an event, or there is no signal) nothing is lost: the draft stays in `localStorage` and is pushed the next time the page opens or the phone is back online. The cost is that the other laptop sees the text late, not that it disappears.
- No server-side buffer: Andy restarts on every deploy and the other laptop could not read it. One small `UPDATE` every few seconds is trivial for SQLite in WAL mode; the cadence is there to save network round trips and avoid out-of-order responses, not to spare the database. This matches the existing autosave (10 s, dirty flag) in section 7.10 of the web viewer spec.

### iPhone Safari offline

Safari does not queue anything for the page, and a page cannot send in the background (the Background Sync API is not supported in Safari). The page therefore works like the desktop app:

1. Every `input` event stores `{text, base_version, dirty}` in `localStorage`.
2. When the page is hidden (`visibilitychange` or `pagehide`, e.g. the phone is locked or the app is switched), it tries one `fetch(..., {keepalive: true})` push. This is best effort.
3. When the page returns (`pageshow`, `visibilitychange` to visible, the `online` event, page load), it checks `localStorage` for a dirty draft and pushes it with its stored `base_version`. A stale base is handled by section 5, so a draft written offline never silently overwrites newer text.
4. A `401` (session cookie expired, 7 days) keeps the draft and shows a "Sign in again" link; the draft is pushed after login.

Limits to know: iOS may discard a suspended tab from memory, which is why the draft goes to `localStorage` on every keystroke and not only when the page is hidden. Safari can also clear a site's storage after about 7 days without a visit (home-screen web apps are reportedly exempt; unverified), so a draft is safe for hours or days, not weeks.

## 7. Authentication and security

| Concern | Measure |
|---|---|
| API token (desktop app) | The sticky app is not a browser, so it cannot use the cookie login. Instead it gets its own long random password, `STICKY_API_TOKEN` (at least 32 characters, e.g. `python -c "import secrets; print(secrets.token_urlsafe(32))"`), set once as a Railway variable and pasted once into the app, which keeps it in the Windows Credential Manager / macOS Keychain and sends `Authorization: Bearer <token>` with every request. Both laptops use the same token. It is separate from `WEB_APP_PASSWORD`; to revoke it, change the Railway variable. The iPhone page does not use it (it uses the login cookie) |
| Scope | The token is accepted **only** on exactly `/api/sticky`, `/api/sticky/notes` and `/api/sticky/notes/{uid}` (section 13.3), for any method there. On any other path (or a look-alike such as `/api/sticky/x`) the middleware ignores it and the normal login redirect applies |
| Unset or short token | Bearer auth is off when `STICKY_API_TOKEN` is missing, empty or **shorter than 32 characters** (nothing matches, not even an empty header); a short value logs a warning at startup. Cookie login still works. Andy still starts |
| Comparison | `hmac.compare_digest` |
| Access log | A `GET` under `/api/sticky` answered `304` (a poll that found nothing new) leaves no line in the web server's access log; clients poll as often as every 30 s. `200` reads, so also reads with a stolen token, writes, `401`, `429` and `5xx` are logged. The cost: an idle computer no longer shows there |
| Brute force | 5 wrong tokens from one address lock the **API** for that address for 15 minutes (`429` with `Retry-After`). It is a **separate counter** from `/login`: a laptop with an old token must never lock the owner out of the website, and password failures never block the sticky app. Only a *wrong* `Authorization` header counts, not a signed-out request without one, and a valid login session is never blocked |
| History (v1.1) | Reading, restoring and deleting copies need the web login. The token reaches only the `/api/sticky` calls, which serve current text, so a token holder cannot read or destroy history |
| Web page | Same cookie session as the rest of the web viewer; `SameSite=Strict` plus the JSON content type on `PUT` |
| Output | The text is only ever put in a `<textarea>` or escaped by Jinja, never rendered as HTML or markdown. Backup previews are escaped |
| Exposure | The note is not in the dashboard feed, CSV export, search, briefing or any agent skill. It is in the weekly database backup to R2 |

Middleware change in `webapp/main.py`: for the exact API paths above, allow the request when the bearer token matches or the session is valid; otherwise return `401` JSON (not the `/login` redirect). Everything else is unchanged.

## 8. Web viewer page

- Nav item **Sticky** (after Net Worth, before Gallery) opening `/sticky`, the list of notes (section 13.6). The sticky pages themselves do not show the app menu (section 13.10). The editor below is the page of one note, `/sticky/notes/{uid}`.
- The note page: one large textarea (plain text) on the note's coloured paper, a status line ("Saved · just now"; no "last saved by" line), and a collapsed **Backups (N)** section under it (time, device, size, first 60 characters; see below). Its look is section 13.10.
- Uses the cadence and offline rules of section 6 through `/api/sticky/notes/{uid}` and polls while the tab is visible, as often as `X-Poll-Seconds` says (section 13.9).
- `GET /sticky/backups/{id}`: the backup text, read-only, with a **Restore** button. `POST /sticky/backups/{id}/restore`: backs up the note's current text, then makes the backup current and redirects to the note page.
- Not a list screen, so the list-screen layout rules do not apply; the sticky pages have their own stylesheet (section 13.10). The Andy logo at the top left of the list goes back to the home page.

### History on the page (v1.1)

- The list shows the newest **100** copies (`BACKUPS_SHOWN`), each with its character count: several copies can share a first line, and the size shows which one was taken before a deletion.
- An **Older** link (`/sticky/notes/{uid}?before=<id>`) shows the next 100 with the section open.
- The list query returns `length(content)` and a short `substr` of the text with leading blank space trimmed, not 100 whole notes.
- Text under **Backups**: "Earlier versions of the note, kept when two devices clash, when a lot of text is removed, and about once an hour while you change it."
- **Delete** on a backup page (`POST /sticky/backups/{id}/delete`) and **Delete all backups** under the list (`POST /sticky/notes/{uid}/backups/delete-all`). Both ask for confirmation, redirect to the note page and need the web login. The current note cannot be deleted this way (`404`, as for a missing id).
- **Erased text must not linger on disk.** The web viewer's connection has `PRAGMA secure_delete = ON` from the moment it opens (`webapp/db.py`), so freed pages are zeroed. Turning it on only for the delete is not enough: the earlier save that removed the text from the note would leave it in free pages, which the backup copies. After a delete, `wal_checkpoint(TRUNCATE)` clears the write-ahead log; if another process is busy it is skipped and a later checkpoint overwrites it.
- **To purge a secret:** remove it from the note first (that save may itself make a copy), then delete the copies that hold it. Weekly R2 backups made earlier still contain it, and so may free space left by saves made before v1.1 until it is reused.

### Typing helpers (page and desktop app)

The rules live in `webapp/static/sticky-list.js` as pure functions (no DOM), so they are tested under node and the desktop app can reuse or port them.

- **Lists continue.** Pressing Enter on a line that starts with optional indentation (spaces or tabs), then a marker, then a space, starts the next line with the same indentation and the next marker. Markers: `-`, `*`, `•` (repeated) and a number of 1 to 3 digits followed by `.` or `)` (counted up). `- milk` becomes `- milk` + `- `; ` - milk` becomes ` - milk` + ` - `; `1. milk` becomes `1. milk` + `2. `; `9. x` continues as `10. `.
- **Enter on an empty item ends the list** (the marker is removed), so you are never trapped in a list.
- **Checkboxes.** `[ ]` or `[x]` followed by a space is a list marker too, alone or after a bullet or number (`- [ ] milk`). Enter starts the next line with an unticked box. A box is ticked only at the start of a line or after its marker: ticking swaps the space between the brackets for `x`, so the note stays plain text. The desktop app ticks on a click on the box, or `Ctrl`/`Cmd`+`Enter` on its line; the page ticks on a tap or click on the box (below).
- **Not lists:** `-5 degrees`, `---`, `1.5 liters`, `2024. Plan` (no space after the marker, or a year of 4 digits), plain text, and a caret inside or before the marker; those keep the normal newline. With the caret in the middle of an item, the rest of the text moves to the new item.
- **Numbers are not renumbered.** Enter in the middle of `1. a` / `2. b` gives `1. a` / `2. ` / `2. b`; the owner fixes the duplicate. An indented sub-list continues the count instead of restarting at 1.
- **Tab / Shift+Tab** (desktop keyboards; phones have no Tab key) indent or outdent by two spaces, only when the first selected line is a list line; the key then applies to every line the selection touches (blank lines are skipped, and a selection that ends right after a line break leaves the next line alone). Shift+Tab also removes one tab character. On any other line Tab keeps its normal job of moving focus, so keyboard users are never trapped in the textarea.
- Shift+Enter, Ctrl/Alt/Cmd+Enter or Tab, a text selection on Enter, and an IME composition (Vietnamese Telex and similar) keep the plain key behaviour.
- The edit goes through `document.execCommand('insertText')`, so the browser's undo (Ctrl+Z) still works step by step; `setRangeText` is the fallback.

**Ticking on the page.** A tap (iPhone) or a mouse click on a box toggles `[ ]` / `[x]` and saves like typing (section 6).

- A tap on a box does not focus the textarea, so the keyboard stays closed, or stays as it is when already open, and the cursor does not move. Ticking does not scroll the page. A tap anywhere else behaves as before.
- A textarea cannot report what is under a finger, so a hidden copy of the text, laid out the same way, gives the position of each box (as in the desktop app). The extra inset iOS Safari gives a textarea's text is measured, not assumed.
- A box is small for a finger: a tap also counts on the line's full height and 8 px either side of the box. A mouse click must be on the box itself.
- Not a tap: a finger that moves over 10 px (scrolling), stays over 500 ms (long press, text selection), or stops a page that is still scrolling. A read-only (deleted) note does not tick.
- A tap is not in the browser's undo history (tap again to untick); a mouse click in a focused textarea is.
- The page has no `Ctrl`/`Cmd`+`Enter` shortcut.

Ideas not built yet: renumbering after an insert, a Copy-all button.

### Emoji and other characters

Any Unicode text works: the textarea, JSON, SQLite (UTF-8 text) and the backups all keep it, emoji and Vietnamese accents included (checked end to end: typed in the page, saved, reloaded, and in the API tests). The 100 000-character limit counts characters, not bytes. Only a lone surrogate half (invalid text that no keyboard produces) is refused with `422`.

## 9. Tests

Add to the existing suites (no new CI wiring):

`tests/test_security.py`
- `/api/sticky` is exempt from "every route redirects to `/login`" and instead returns `401` JSON, with no data, for anonymous `GET` and `PUT`.
- Wrong token, empty token, a token with the wrong scheme, and `Bearer ` with an empty value are all `401`; the right token is `200`.
- The token does not open `/notes`, `/api/sticky/x`, `/api/sticky/` look-alikes or `/sticky/backups/1`.
- With `STICKY_API_TOKEN` unset, no bearer value is accepted.
- 5 wrong tokens lock only the API for that address (`429` + `Retry-After`), not `/login`, and 5 wrong login passwords do not lock the API; requests with no credential never count; a logged-in session passes while the token lockout is active.
- A token shorter than 32 characters is never accepted.

`tests/test_features.py`
- Fresh database: `GET` returns empty content and version 1.
- `PUT` with the current base bumps the version, `conflict` is false (v1.0 also: no backup); `GET` returns the new text; `If-None-Match` returns `304`.
- `PUT` with a stale base and different text: `conflict` true, exactly one backup holding the previous text, current holds the new text.
- Stale base with identical text: no change, no backup.
- Over 100 000 characters is `413`; a non-JSON content type is `415`; a non-string `content` is `422`.
- Two quick `PUT`s in a row keep exactly one `current` row.
- `/sticky` renders, escapes hostile text, lists backups; **Restore** swaps and backs up the current text.
- The note appears in no search, dashboard, CSV export or briefing output.
- Migration 021 runs twice without error.

**v1.1 history, `tests/test_features.py`** (age copies by editing `created_at` instead of waiting):

| Case | Expect |
|---|---|
| Clear a long note, then restore the copy | the text is back |
| Clear a short note | copy kept |
| Append, even long after the last copy | no new copies |
| Fix a typo just after a copy | no new copy |
| Delete a 200-character block | copy of the text before it |
| Delete 90 characters per save from a note that grew after the last copy | the long text is in a copy |
| First change when the newest copy is over 60 minutes old | copy kept |
| Change 30 minutes after the last copy | no new copy |
| Automatic copy on an up-to-date save | `conflict` false, `backup_id` null |
| Stale save | `conflict` true, as in v1.0 |
| More than 100 copies | **Older** reaches the rest; character counts shown |
| Delete one copy; delete all; delete the current row or a missing id | gone; all gone, note unchanged; `404` |

Update the v1.0 checks that count copies, because replaced text is now copied in more cases: "exactly one backup" after A and B save, the blank-note count, and the parallel saves (16 new copies, not 15). Add the sticky delete to the allowed `DELETE FROM` exceptions check.

Also: after a large secret is removed from the note and the copies are deleted, its bytes are in neither the database file nor the write-ahead log.

**v1.1, `tests/test_security.py`:** the bearer token does not open either delete route.

**v1.2 multiple notes**

| Suite | Cases |
|---|---|
| `tests/test_features.py` | create (and a repeated create), list order and `ETag`/`304`, titles, the 20-note cap and revival above it, `410` and `404`, blank saves to unknown uids, repeated delete, `main` refused, history kept per note, restore into the right note, web list and note pages, restore and delete forever, migration 022 on a v1.1 database run three times |
| `tests/test_security.py` | the new paths answer anonymous calls with JSON `401`; the token opens exactly those and no look-alike, web page or web action |

**v1.3 colour:** `tests/test_features.py` (`test_sticky_color`): `PATCH` stores the colour and the list shows it with a new `ETag`; version, `updated_at`, device, list order and backup count stay; the single-note reply has no colour; the same colour again writes nothing; every case in 13.7 (bad names including a trailing newline, wrong content type, invalid JSON, 413, bad uid, `404` creating nothing, `410`); restore, edit and restore from a backup keep it; a never-coloured note lists `"color": null`; migration 023 runs repeatedly with the colour kept. `tests/test_security.py`: anonymous `PATCH` is JSON `401` and sets nothing; the token can `PATCH` its exact path and no look-alike.

**v1.4 Focus:** `tests/test_features.py` (`test_sticky_focus`): `kind` set on creation only, `422` for other values, ignored for `main`, no server-side limit, kept through delete, revival, restore and backup restore, taken again after delete forever; web labels; the limit and counting rules of `sticky-focus.js` under node; migration 024 runs repeatedly with the kind kept. Typing, pasting and IME behaviour on the page are checked by hand in a browser.

**v1.5 poll interval:** `tests/test_features.py`: `test_sticky_polling` (300 alone; 30 for another client that was active or wrote; never for one's own activity; 300 again after 10 minutes; the header on `304`; writes without `X-Client`; bad headers ignored) and `test_sticky_poll_script` (`sticky-poll.js` under node: header parsing, when a page counts as active, the quiet self-reload, the running wait replaced).

## 10. Rollout

1. Migration 021, `webapp/routers/sticky.py`, middleware change, nav item, tests, docs: done.
2. Before the desktop app can connect: generate a token and set `STICKY_API_TOKEN` on Railway (the web page works without it).
3. Build the desktop app in its own repo: section 12 is the recommended tech stack and build plan, section 11 the client guide (sections 4 to 6 are the reference).
4. v1.1 note history: the rule (section 5), the page and delete routes (section 8), the tests (section 9), and the hard-delete exception for sticky backups in `CLAUDE.md`: done. No migration, API change or new variable; the desktop app needs no change.
5. v1.2 multiple notes (section 13): migration 022, API, middleware, web pages, tests: done. Deploy Andy **before** a desktop app that uses it (that app refuses an older Andy).
6. v1.3 colour per note (section 13.7): migration 023, `color` in the list, `PATCH`, tests: done. Deploy Andy before the desktop app starts sending colours.
7. v1.4 Focus (section 13.8): migration 024, `kind` in the list, the note and the creating save, web labels and limits, tests: done. Andy goes live before the desktop app's Focus is built.
8. v1.5 how often to check (section 13.9): `X-Poll-Seconds`, `X-Client`, `X-Active`, tests: done. No migration; an older app keeps working.
9. v1.6 the look of the web pages (section 13.10): web only, no migration or API change, nothing for the desktop app to do: done.
10. v1.7 Reminder (section 13.11): the third `kind`, web pages, tests: done, no migration. Andy went live with it before the desktop app that has Reminders.
11. v1.8 one Focus and one Reminders, and **+** adding an item (section 13.12), with no task limit in a Focus (section 13.8): web only, no migration or API change; the desktop app copies the new `sticky-focus.js`.

## 11. Guide: connecting a desktop app

For whoever builds the Windows / Mac sticky-note app (separate repo). Sections 4 to 6 are the reference; this is the practical path through them.

### 11.1 Set up once

1. **Token.** The owner generates one (`python -c "import secrets; print(secrets.token_urlsafe(32))"`), sets it as `STICKY_API_TOKEN` in Railway (service `andy-service`, Variables) and redeploys. The app asks for the server URL and the token on first run.
2. **Keep the token in the OS secret store**: Windows Credential Manager or the macOS Keychain (Rust `keyring` crate for Tauri, Python `keyring`, Electron `safeStorage`, .NET `CredentialManager`, Swift `SecItem`). Never in a config file, the repo, logs, crash reports or a URL.
3. **HTTPS only**, certificate checks on, a **10 s timeout** per request. Send `Authorization: Bearer <token>` on every call and `device: "mac"` or `"windows"` on every save (it only labels who saved).
4. **Rotating the token** = change the Railway variable, redeploy, paste the new value in the app. The old one answers `401` from then on.

### 11.2 Try it with curl

```bash
B=https://andy-service-production.up.railway.app/api/sticky
T=<your token>
curl -s -H "Authorization: Bearer $T" $B                                  # {"content": "...", "version": 2, ...}
curl -s -X PUT -H "Authorization: Bearer $T" -H "Content-Type: application/json" \
     -d '{"content": "hello", "base_version": 2, "device": "mac"}' $B     # {"version": 3, "conflict": false, ...}
curl -si -H "Authorization: Bearer $T" -H 'If-None-Match: "3"' $B         # HTTP 304: nothing changed
```

### 11.3 Calls at a glance

| Call | Send | Success |
|---|---|---|
| `GET /api/sticky` | optional `If-None-Match: "<version>"` | `200 {content, version, updated_at, device, kind}` with `ETag`, or `304` and no body when still at that version |
| `PUT /api/sticky` | `Content-Type: application/json`, `{content, base_version, device}` | `200 {version, updated_at, conflict, backup_id}` |

`base_version` is the server `version` your text was based on (`0` if the app never synced). The save always succeeds: if the base was stale, the text it replaced is kept as backup `backup_id` and `conflict` is `true` (section 5). Times are UTC (`YYYY-MM-DD HH:MM:SS`). Backups are read and restored (and from v1.1 deleted) on the web page (`/sticky`), not through the API.

### 11.4 Errors and what to do

| Status | Meaning | The app should |
|---|---|---|
| `200`, `304` | success, unchanged | carry on |
| `401` | wrong or missing token (or signed-out cookie) | **stop syncing**, keep the local text, ask for the token. Do not retry in a loop: 5 wrong tokens lock the API for 15 minutes |
| `429` | locked out after repeated wrong tokens | wait `Retry-After` seconds, then try again; keep the local text |
| `502`, `503`, other `5xx`, timeout, DNS or connection error | Andy is restarting (every deploy takes a minute or two) or you are offline | keep the local text and **retry with backoff** 5 s, 10 s, 30 s, then every 60 s. Do not parse the body: Railway's error pages are HTML |
| `413` | text over 100 000 characters (or a body over 1 MB) | tell the user to shorten it; do not retry |
| `415`, `422` | a client bug: missing `Content-Type: application/json`, bad `base_version`, invalid text | log it (without the note) and do not retry |
| `404`, `405` | wrong URL or method | a client bug |

A failed request must never lose text: the local copy is written before any request is made (11.5).

### 11.5 What the app keeps

| State | Purpose |
|---|---|
| **local buffer** | the current text on disk (app data folder), written atomically (temp file, then rename) **on every change**, together with `base_version` and `dirty`. It is the source of truth if the app crashes or is offline |
| `base_version` | server version the text is based on; sent with every save |
| `seen_version` | newest server version seen; used for the poll's `If-None-Match` |
| `synced_text` | last text known to be on the server (nothing is sent when the editor equals it) |
| `dirty`, `inflight`, `auth_lost` | flags; at most one request in flight |

### 11.6 Syncing while typing

Do not send per keystroke and do not hold text only in memory (the reasons are in section 6).

```
on every edit:
    normalize the text (LF), write the local buffer, dirty = true
    restart a 1 s idle timer; start a 10 s max-wait timer if none is running

push(), called by either timer, when the window loses focus / hides, on quit, on startup if dirty, after a retry delay:
    if auth_lost: return
    if inflight: again = true; return
    if text == synced_text: dirty = false; return
    inflight = true
    PUT {content: text, base_version, device}
      200: base_version = seen_version = reply.version; synced_text = text
           dirty = (editor text != text)          # typed while the request was in flight
           if reply.conflict: show "another device's text was saved as backup #N" (link: <server>/sticky/backups/N)
      401: auth_lost = true; ask for the token
      429 / network error / 5xx: schedule push() again (Retry-After, or the backoff list)
    inflight = false; if again: again = false; push()

poll(), every X-Poll-Seconds (section 13.9) and when the window gains focus; skip while inflight or auth_lost:
    GET with If-None-Match: "<seen_version>"
      304: nothing
      200: seen_version = reply.version
           if not dirty and editor text == synced_text:
               show reply.content (keep the caret), base_version = reply.version, synced_text = reply.content, write the local buffer
           else: leave the editor alone; the next push settles it (the replaced text becomes a backup)
```

Never replace what the user is typing with polled text. A timed poll never needs to be faster than 30 s; how much slower it may be is `X-Poll-Seconds` (section 13.9).

### 11.7 Startup, quit, offline

- **Startup:** load the local buffer. If it is `dirty`, push it with its stored `base_version` (a stale base is handled as a conflict, so an offline edit never silently overwrites newer text); otherwise `GET` and show the server text. With no network, show the local buffer and keep retrying.
- **Quit:** try one push with a short timeout (about 2 s). If it fails, nothing is lost: the dirty buffer is on disk and goes out on the next start.
- **Offline for days:** the buffer simply stays dirty; the first push after reconnecting is a normal save (and a conflict if the other laptop changed the note meanwhile).

### 11.8 Conflicts and merging

Two laptops saving over each other is handled on the server (last save wins, the other text is kept as a backup), so the app has only two jobs: show a non-blocking notice when `conflict` is `true`, and never lose the local text. To avoid conflicts altogether, do the optional three-way merge from section 5 when a poll shows a newer server version while the local text is dirty; keep `base_text` (the text at the last sync) for it.

### 11.9 Text details

- The server stores **LF**. Windows editor widgets often produce CRLF: convert to LF **before comparing and before sending**, and convert back only for display if the widget needs it.
- Plain text only, any Unicode (emoji, Vietnamese). The limit is 100 000 characters.
- The editor's list helpers (bullets, `1.` numbering, Tab / Shift+Tab) are small pure functions in `webapp/static/sticky-list.js` (rules in section 8); port them so the desktop note behaves like the web page.

### 11.10 Reference client (Python)

The two calls with the error mapping above (`httpx`; tested against a local copy of the app). The sync loop of 11.6 sits on top of it.

```python
import httpx

BASE = "https://andy-service-production.up.railway.app"
TOKEN = "<read this from the OS keychain>"  # never hard-code it


class AuthLost(Exception):
    """401: the token is wrong; stop syncing and ask the user."""


class RetryLater(Exception):
    """Offline, restarting (5xx) or locked out (429): keep the text and try again after `after` seconds (None: use the backoff list)."""

    def __init__(self, after=None):
        self.after = after


def call(method, **kwargs):
    """One request to /api/sticky with the status mapping of section 11.4."""
    headers = {"Authorization": f"Bearer {TOKEN}", **kwargs.pop("headers", {})}
    try:
        r = httpx.request(method, f"{BASE}/api/sticky", headers=headers, timeout=10, **kwargs)
    except httpx.HTTPError:
        raise RetryLater()  # no network, DNS failure, timeout
    if r.status_code == 401:
        raise AuthLost()
    if r.status_code == 429:
        raise RetryLater(int(r.headers.get("retry-after", 60)))
    if r.status_code >= 500:
        raise RetryLater()  # a deploy is in progress; the body is an HTML error page
    if r.status_code >= 400:
        r.raise_for_status()  # 413 / 415 / 422 / 404 / 405: not retryable (a 304 is not an error)
    return r


def get_note(seen_version):
    """The note as {content, version, updated_at, device}, or None when it is still at seen_version."""
    r = call("GET", headers={"If-None-Match": f'"{seen_version}"'})
    return None if r.status_code == 304 else r.json()


def put_note(text, base_version, device="mac"):
    """Save the note; returns {version, updated_at, conflict, backup_id}."""
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    return call("PUT", json={"content": text, "base_version": base_version, "device": device}).json()
```

### 11.11 Before shipping

- The token is in the OS secret store and appears in no log, URL or config file.
- The local buffer is written on every change, atomically; a kill at any moment loses nothing.
- At most one request in flight; nothing is sent when the text is unchanged; saves wait for 1 s of idle or 10 s of typing, and go out immediately on blur, hide and quit.
- `401` stops the sync and asks for the token; `429` waits `Retry-After`; network errors and `5xx` back off and retry.
- Polled text never replaces unsaved typing.
- Line endings are normalized to LF before comparing and sending.
- Tested by hand with the server stopped (offline typing, then reconnect), with two laptops editing at once, and across a deploy.

## 12. Desktop app: recommended tech stack and build plan

For the new repo (working name `sticky-desktop`). Decided with the owner: Windows and Mac laptops, the note stays on top of normal windows, **no macOS fullscreen apps are used**, and installing Rust is fine. This section is self-contained next to sections 4 to 6, 8 (typing helpers) and 11 (client guide); copy those into the new repo's docs.

### 12.1 Decision

**Tauri 2**: a small native window (Rust) that shows a web UI (TypeScript, plain Vite, no framework). Research summary: Tauri apps are far smaller and lighter than Electron ones (reported installers of a few MB to about 60 MB against roughly 80 to 320 MB, and idle memory of roughly 30 to 170 MB against 100 to 410 MB; the figures vary by source and are not benchmarks of this app), which matters for a window that stays open all day.

| Option | Verdict |
|---|---|
| **Tauri 2** | **Chosen.** Light, one window config line for always on top, native keychain access from Rust, and the web page's JavaScript (sync logic, `sticky-list.js`) carries over |
| Electron | Fallback. Simpler (JS only, no Rust) but about 3 to 5 times the memory for an always-open note, and `safeStorage` wants a code-signed Mac app |
| Python + PySide6 | Works (the 11.10 client is Python) but a less polished window, a heavy bundle, and the typing helpers would be rewritten |

Known limits, accepted: an always-on-top window does not appear over another app's **fullscreen** Space on macOS (any framework; the owner does not use fullscreen apps), and Windows exclusive-fullscreen games cover it. The Tauri plugin ecosystem is young: check each plugin's current docs when adding it.

### 12.2 Architecture

```
┌───────────── Tauri app (one process, one window) ─────────────┐
│  Web UI (TypeScript + Vite, bundled locally, no remote code)  │
│    editor + typing helpers · sync state machine (11.6)        │
│            │  invoke()                                        │
│  Rust side ▼                                                  │
│    sticky_request   HTTPS to /api/sticky, 10 s timeout        │
│    token commands   OS keychain (macOS Keychain / Windows     │
│                     Credential Manager) via the keyring crate │
│    buffer commands  atomic read/write of buffer.json,         │
│                     settings.json in the app data folder      │
│    tray icon · autostart · window state · single instance     │
└───────────────────────────────────────────────────────────────┘
                 │ Authorization: Bearer <token>
                 ▼
        Andy  /api/sticky   (sections 4 to 6)
```

**Why the HTTP calls live in Rust:** Andy sends no CORS headers, so a `fetch()` from the webview would be blocked; the Rust side has no such rule. It also keeps the token out of JavaScript entirely (the UI never sees it), and one place owns the timeout and the status mapping of 11.4. The UI keeps the parts that need the editor: typing helpers, timers, the state machine.

The web page `webapp/templates/sticky/index.html` is a **working JavaScript implementation of the whole of 11.6** (push, poll, conflict notice, offline draft, backoff, one request in flight). Port its script nearly as is; only `fetch('/api/sticky')` becomes `api.request(...)` and `localStorage` becomes the buffer commands.

### 12.3 Rust commands (the whole native surface)

| Command | Does |
|---|---|
| `sticky_request(method, if_none_match?, content?, base_version?)` | Builds the URL and `Authorization` header from settings and the keychain token, sends the request with a 10 s timeout, and returns `{status, retry_after, body}`. `status` is `0` for a network error or timeout; `body` is the parsed JSON, or `null` when the reply is not JSON (Railway's 502/503 pages are HTML). The `device` label comes from the OS (`mac` or `windows`) |
| `save_token(token)`, `has_token()`, `clear_token()` | Keychain entry (service `sticky-desktop`, user `andy`). No command ever returns the token |
| `read_state(name)`, `write_state(name, text)` | Only the fixed names `buffer.json` and `settings.json`, in the app data folder; `write_state` writes a temp file then renames it (atomic) |

Crates and plugins (check the current versions when scaffolding): `tauri` 2, `serde`/`serde_json`, `reqwest` with `rustls-tls` and `json`, `keyring` (enable its per-platform native-store features), and the Tauri plugins `window-state`, `autostart`, `single-instance` (later: `global-shortcut`). A community plugin `tauri-plugin-keyring-store` also exists (version 0.1.x); a few lines with the `keyring` crate avoid depending on it. The tray icon is built into Tauri 2.

TypeScript side of the contract:

```ts
type ApiResult = { status: number; retryAfter: number | null; body: Record<string, unknown> | null };
// status 200/304 = success; 401 -> stop syncing; 429 -> wait retryAfter; 0 or >=500 -> back off; 413/415/422 -> do not retry (see 11.4)
api.request({ method: 'GET', ifNoneMatch: '7' }): Promise<ApiResult>
api.request({ method: 'PUT', content, baseVersion }): Promise<ApiResult>
```

### 12.4 Window and UX

- **Window** (`tauri.conf.json`, `app.windows[0]`): about 320 x 360, resizable with a minimum size, `decorations: false` (frameless), `alwaysOnTop: true`, `visibleOnAllWorkspaces: true` so it follows you across macOS Spaces and Windows virtual desktops where the platform allows, created hidden and shown after the saved position is restored. Verify these keys against the current Tauri configuration reference.
- **No transparency** in v1 (on macOS it needs the private-API flag); use a solid pale-yellow background with rounded inner content instead.
- **Header bar** (`data-tauri-drag-region`): a pin button that toggles always on top, a settings (gear) button, and a hide button. The window itself is the textarea; nothing else.
- **Tray / menu-bar icon**: click toggles show / hide; menu: Show, Pin on top, Settings, Quit. Closing the window hides it; Quit really exits (flush the push first, 11.7).
- **Behaviours:** remember position and size (window-state plugin), launch at login (autostart plugin, a setting), one instance only (single-instance plugin), no Dock icon on macOS is optional.
- **Editor:** a plain `<textarea>` with the typing helpers of section 8 (`sticky-list.js` converted to a TypeScript module; its node test cases in `tests/test_features.py` become the unit tests). Status label ("Saved · just now", "Not saved, retrying…", "Signed out") and the conflict notice as in the web page.
- **First run / settings panel:** server URL (default `https://andy-service-production.up.railway.app`) and token (password field). **Save** calls `save_token`, then a first `GET` to prove it works (`200` = connected, `401` = "token rejected"). Show "Token saved in the system keychain".
- **Theme:** one pale-yellow paper look, system font, 14 px text; font size and opacity settings come later.

### 12.5 Repo layout

```
sticky-desktop/
├── package.json · vite.config.ts · tsconfig.json · index.html
├── src/
│   ├── main.ts           editor wiring, timers, status line
│   ├── sync.ts           push / poll state machine (11.6), no DOM, unit-tested with a fake api
│   ├── api.ts            invoke('sticky_request') wrapper
│   ├── buffer.ts         read_state / write_state for buffer.json {text, base_version, dirty}
│   ├── sticky-list.ts    typing helpers (from webapp/static/sticky-list.js)
│   ├── settings.ts       first-run and settings panel
│   └── styles.css
├── src-tauri/
│   ├── Cargo.toml · tauri.conf.json · capabilities/default.json
│   ├── src/main.rs · src/lib.rs      the commands of 12.3, tray, plugins
│   └── icons/
├── docs/                 sections 4 to 6, 8, 11 and 12 of this spec
└── tests/                sync.test.ts, sticky-list.test.ts (vitest)
```

Keep `sync.ts` free of Tauri and DOM calls (it takes `api`, `buffer`, `editor` and a clock as parameters) so every rule in 11.4 and 11.6 can be tested with fakes and fake timers.

### 12.6 Set-up and build

- **Prerequisites:** Node 20 or newer; Rust via `rustup`; Windows: Visual Studio C++ Build Tools (WebView2 is preinstalled on Windows 11); macOS: Xcode command-line tools (`xcode-select --install`).
- **Scaffold:** `npm create tauri-app@latest` and pick the **vanilla TypeScript** template. Develop with `npm run tauri dev`; package with `npm run tauri build` (a `.dmg` / `.app` on macOS, an installer on Windows). A build runs only on its own OS, so use one GitHub Actions workflow with a macOS and a Windows runner (`tauri-apps/tauri-action`) to build both from one push.
- **Signing:** not needed for personal use. Expect a Gatekeeper warning on the Mac (right-click, Open) and a SmartScreen warning on Windows the first time. An unsigned Mac build can make the Keychain ask for permission again after each rebuild: choose **Always Allow**.
- **A local Andy to develop against** (from the `andy` repo, Python 3.12 venv with `pip install -r webapp/requirements.txt`):

```bash
# once: a throwaway database with the schema and migrations
python - <<'EOF'
import os, sqlite3
os.makedirs("devdata", exist_ok=True)
con = sqlite3.connect("devdata/personal.db")
con.executescript(open("scripts/init-schema.sql", encoding="utf-8").read())
for n in sorted(os.listdir("scripts/migrations")):
    try: con.executescript(open("scripts/migrations/" + n, encoding="utf-8").read())
    except sqlite3.Error: pass
con.commit()
EOF
# run it (the token must be at least 32 characters)
HERMES_DATA_DIR=devdata WEB_APP_PASSWORD=pw WEB_SESSION_SECRET=s ENVIRONMENT=development \
STICKY_API_TOKEN=dev-sticky-token-0123456789abcdefghij python -m uvicorn webapp.main:app --port 8099
```

  Then set the app's server URL to `http://127.0.0.1:8099` (plain http is allowed only for this local address; production is https only) and use that token. Open `http://127.0.0.1:8099/sticky` (login `pw`) to watch the other side.

### 12.7 Build order and acceptance

1. **Shell:** window, always on top, textarea, hide / show from the tray, remembered position. *Accept:* stays above a normal window on both OSes; survives a restart in the same place.
2. **Local buffer:** write on every change, restore on start. *Accept:* kill the process mid-typing; nothing typed is lost.
3. **Sync** (`sync.ts` plus `sticky_request`): 11.6 and 11.7 in full. *Accept:* the checklist of 11.11, and these by hand: stop the server and type, then start it; edit on the web page and see it arrive within 30 s (the web page counts as a device in use); edit on both at once and get the conflict notice and a backup.
4. **Token and settings:** keychain, first-run panel, `401` flow. *Accept:* the token is in the keychain, in no file or log; a wrong token shows "token rejected" and stops retrying.
5. **Typing helpers:** bullets, numbering, Tab / Shift+Tab, all cases of the web tests. *Accept:* behaves like the web page.
6. **Polish:** pin toggle, autostart, single instance, tray menu, icon, installers from CI.
7. **Later, only if wanted:** global show / hide shortcut, opacity and font size, the three-way merge of section 5, tick-able `[ ]` checkboxes.

### 12.8 Copy into the new repo

- This spec's sections 4 to 6, 8, 11 and 12 (as `docs/`), and `webapp/static/sticky-list.js` with its test cases from `tests/test_features.py` (`test_sticky_bullets`).
- `webapp/templates/sticky/index.html` as the reference for the sync script.
- A `CLAUDE.md` in the new repo stating: Tauri 2 + vanilla TypeScript, all network calls in Rust, token only in the OS keychain, `sync.ts` has no DOM or Tauri imports, every rule in 11.4 has a test.

## 13. Multiple notes (v1.2)

**Status:** built (server and web page). Sections 4 to 6 describe how one note behaves; this section applies them to up to 20.

### 13.1 Decisions

| Topic | Choice |
|---|---|
| How many | At most **20** notes that are not deleted |
| Title | The note's first non-blank line, cut to 60 characters (as `preview()` does for backups); `""` for a blank note. No title field |
| Identity | A `uid` chosen by the client (a UUID): lowercase letters, digits and dashes, at most 36 characters. The existing note has the fixed uid `main`. Lowercase only, because the desktop app uses the uid in file names and Windows and macOS do not tell `Main` from `main` |
| Conflicts, history | Sections 4 and 5, applied to **each note on its own** |
| Delete | Soft (`archived = 1`). **Delete forever** is a web-only button that removes the note and its backups |
| Colour (v1.3) | A colour name per note, shared by every computer; `null` until one is picked. Changing it is **not an edit** (section 13.7) |
| Kind (v1.4) | `note`, `focus` (a very short task list) or, since v1.7, `reminder` (a list the desktop app rings, section 13.11). Chosen when the note is made and **never changed**; `main` is always a `note` (section 13.8) |
| `/api/sticky` | Stays, permanently, as the `main` note, so an app that knows one note keeps working. `main` cannot be deleted |

### 13.2 Database

One table still: each note is one `current` row, and a backup points to its note. Migration `022_sticky_multiple_notes.sql`:

```sql
ALTER TABLE sticky_note ADD COLUMN uid TEXT;                              -- current rows: the note's public id
ALTER TABLE sticky_note ADD COLUMN note_id INTEGER;                       -- backup rows: id of the note's current row
ALTER TABLE sticky_note ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;   -- current rows: 1 = deleted

DROP INDEX IF EXISTS idx_sticky_one_current;
UPDATE sticky_note SET uid = 'main' WHERE status = 'current' AND uid IS NULL;
UPDATE sticky_note SET note_id = (SELECT id FROM sticky_note WHERE uid = 'main' AND status = 'current')
 WHERE status = 'backup' AND note_id IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS idx_sticky_current_uid ON sticky_note(uid) WHERE status = 'current';
CREATE INDEX IF NOT EXISTS idx_sticky_backups_by_note ON sticky_note(note_id, id) WHERE status = 'backup';

INSERT OR IGNORE INTO schema_migrations (version, name)
VALUES (22, 'sticky_multiple_notes');
```

- `entrypoint.sh` runs **every** migration on every start. The three `ALTER`s then fail with "duplicate column" and the `sqlite3` shell carries on, so every later statement must be safe to repeat. Python's `executescript` stops at the first error, so the test of re-running this file runs it one statement at a time.
- Migration 021 no longer builds `idx_sticky_one_current`. Left in, each start would try to build it again (and fail once there are two notes).
- Migration `023_sticky_note_color.sql` (v1.3) adds `color TEXT` the same way: one `ALTER` that fails harmlessly after the first start, then `INSERT OR IGNORE INTO schema_migrations (version, name) VALUES (23, 'sticky_note_color')`. Backup rows never use the column. Older code does not read it, so rolling back to this version or to `4183fd0` needs nothing.
- Migration `024_sticky_note_kind.sql` (v1.4) adds `kind TEXT NOT NULL DEFAULT 'note'` the same way, so every existing note is a `note`; it records itself as version 24. Older code does not read the column (a note it creates gets the default), so rolling back needs nothing.
- **Rolling back to a one-note version** is safe only if that version reads the oldest `current` row (`ORDER BY id LIMIT 1`), which is `main`. Commit `7786c04` and earlier do not: with two notes they serve, and save over, the newest one. So deploy that one-line change on the one-note code first, then this section. The other notes are untouched and come back on the next roll forward. While rolled back, the backup list mixes the copies of all notes, so do not use Restore or Delete all there.

### 13.3 API

Same credentials, headers and body rules as section 4. All errors are JSON `{"error": "..."}`.

| Call | Does |
|---|---|
| `GET /api/sticky/notes` | `200 {"notes": [{uid, title, version, updated_at, device, color, kind}]}` (`color` is a string or `null`, `kind` is `"note"`, `"focus"` or `"reminder"`; both are present on every entry): the notes not deleted, newest change first, with one `ETag` for the whole list (`304` when nothing changed). The `ETag` is an opaque string: send it back as it came |
| `GET /api/sticky/notes/{uid}` | One note, as `GET /api/sticky`, with its `kind` |
| `PUT /api/sticky/notes/{uid}` | Save, as `PUT /api/sticky`, with an optional `kind` that counts only when the save creates the note (v1.4, section 13.8). The first non-blank save to an unknown uid creates the note, so creating works offline and a retry cannot make a duplicate |
| `PATCH /api/sticky/notes/{uid}` | Set the colour, `{"color": "yellow"}` (v1.3, section 13.7) |
| `DELETE /api/sticky/notes/{uid}` | Soft delete |

| Case | Answer |
|---|---|
| `GET` of a deleted note | `410 {"error": "note deleted"}`, also when `If-None-Match` names its version |
| `GET` of a uid with no note (never saved, or deleted forever) | `404 {"error": "no such note"}`. A client treats this as gone, like `410`; a bare `404` from a host with nothing deployed has no such body |
| `PUT` creating a note | `200 {"version": 1, "updated_at": "...", "conflict": false, "backup_id": null}` |
| `PUT` of blank text to a uid with no note, `base_version: 0` | `200` with `"version": 0, "updated_at": null`; nothing is stored. The client keeps treating the note as new |
| `PUT` of blank text to a uid with no note, `base_version` above 0 | `404 {"error": "no such note"}` |
| `PUT` of other text to a uid with no note, any `base_version` | creates it (so text typed on a device that has not heard of a delete is never lost) |
| `PUT` that would create a 21st note | `409 {"error": "20 notes already"}`; the client keeps the text and says why |
| `PUT` with changed text to a deleted note | brings it back, even above the cap |
| `DELETE` of a deleted or unknown uid | `200 {"deleted": true}`, so a lost reply can be retried |
| `DELETE` of `main` | `403 {"error": "the main note cannot be deleted"}` |

- **uid:** `[a-z0-9-]{1,36}`. A signed-in call with another value is `422`.
- **Token:** the middleware accepts it only on `/api/sticky`, `/api/sticky/notes` and `/api/sticky/notes/{uid}`, matched exactly (a uid that breaks the rule above does not match); look-alikes get the login redirect. A token holder can create, recolour and soft delete, never delete forever, and cannot read or delete backups.
- **Database connection:** unchanged (one shared connection, WAL, one lock).

### 13.4 History per note

- The "newest copy" query in `worth_keeping` filters by `note_id`. Without it, a copy of one note stops another note from being copied.
- **Restore** writes to the note the backup came from, not to `main`.
- The backup list, its count, **Older** and **Delete all** are per note.

### 13.5 Sync (every client)

- Poll the list every `X-Poll-Seconds` (section 13.9); fetch only the notes whose `version` changed.
- Each note has its own `base_version`, `seen_version`, `synced_text`, `dirty` flag, local buffer and single request in flight (section 6).
- A note missing from the list is not closed on that alone: ask for the note. `410` or `404 no such note` means gone, and it is closed only if it has no unsent text; otherwise the next push brings it back.
- Desktop: one window per note, each with its own saved position.

### 13.6 Web page: a list, then one note per page

| Page | Shows |
|---|---|
| `/sticky` | The notes, the main note first and then newest change first, as coloured cards (section 13.10). **+ New** (a note, the Focus or the Reminders) in the header, hidden at 20 notes; **Show deleted** in the menu next to it. Tapping a card opens it |
| `/sticky/notes/{uid}` | The editor and backups of that note, a back link, a colour menu with **Delete…** (not on `main`) |
| `/sticky/new` | Redirects to a note page with a fresh uid; `?kind=focus` and `?kind=reminder` go to the one Focus and Reminders (section 13.12). Nothing is stored until something is typed |

**Why not tabs:** 20 tabs do not fit on an iPhone, and switching notes inside one page means moving timers, drafts and a request in flight from one note to another, an easy way to save text into the wrong note. A page per note reuses one script. The cost is one extra tap, and no switching while offline.

- No search, filter or per-row **Edit** button, unlike other list screens: there are at most 20 rows and the row already opens the editor.
- Drafts are kept per note (`andy_sticky_draft:{uid}`); a draft saved by the one-note page moves to `main` (`webapp/static/sticky-drafts.js`).
- An unsent draft does not wait until its note is opened again: the list page marks its card **Not saved** and pushes it.
- A **deleted** note's page is read-only, with **Restore** (refused while 20 notes exist) and **Delete forever**.
- **Delete** sends unsent text first and does nothing if that fails. **Delete** and **Delete forever** remove this browser's draft, so the list cannot send it back.
- Backup pages keep `/sticky/backups/{id}`; **Delete all** is `POST /sticky/notes/{uid}/backups/delete-all`.
- A Focus has a dotted paper in the list and on its page, which applies its limits (section 13.8). **New note**, **Focus** and **Reminders** are in the **+ New** menu; a Reminder has ruled paper (section 13.11).
- The web pages show each note in its colour and change it (section 13.10). A colour change changes the list's `ETag`, so another open web list reloads once.

### 13.7 Colour per note (v1.3)

Why: with several notes the colour is how the owner tells them apart, so it is the same on every computer. Nothing else about a window is shared: place, size, pin and open or closed stay on each computer.

`PATCH /api/sticky/notes/{uid}` with `{"color": "yellow"}`. The checks run in this order, so a malformed request is `422`/`415`/`413` before any lookup:

| Case | Answer |
|---|---|
| Stored, or already that colour (nothing is written) | `200 {"color": "yellow"}` |
| `main` | the same; it can be recoloured |
| Bad uid (section 13.3) | `422` |
| Not `Content-Type: application/json` | `415`, as for `PUT` |
| Body over 1 MB | `413` |
| Invalid JSON, not an object, or `color` missing, `null`, not a string, or not 1 to 20 lowercase letters (`a-z` only: no digits, dashes, capitals or spaces) | `422` |
| Deleted note | `410 {"error": "note deleted"}` |
| No note with that uid | `404 {"error": "no such note"}`; nothing is created |

- **A colour change is not an edit.** It leaves `version`, `updated_at` and `device` alone, makes no backup and does not move the note up the list. Other keys in the body are ignored.
- **The list** (`GET /api/sticky/notes`) carries `color` on every entry, `null` when never set. The app uses its presence to know that this Andy can store colours. The list's `ETag` is a hash of the entries as sent, so a new colour changes it by itself. A single note's `GET` has no colour: its `ETag` is the version, which a colour change leaves alone, so a colour there would hide behind `304`.
- **No way back to "none":** `null` is `422`. A note that has a colour keeps one; a client shows `null` and any name it does not know as blue.
- The server keeps no list of colours, so a new one needs no change in Andy. Because the name is checked as letters only, a palette must use names such as `darkblue`, not `dark-blue`.
- Last change wins. A **restored** note, an edit and a restore from a backup all keep the colour.
- Colour is sent after the note exists: a `PATCH` for a note not yet saved is `404`, and the client waits for the list. Taking `color` on the creating `PUT` was considered and left out (it would show blue on the other computer until its next poll).
- Deploy Andy before a desktop app that sends `PATCH`.

### 13.8 Focus notes (v1.4)

There are three kinds of note (the third, Reminder, is section 13.11). A **Note** is what the rest of this spec describes. A **Focus** is a task list, one short task per line: any number of tasks, each at most **30 characters** (until 2026-12-19 it was also at most 3 tasks); the desktop app shows each line as a card with a countdown clock. A done task has a ticked box, `[x]`, at the start of its line (section 8). Andy stores the kind so that every computer and the web page agree; clocks and the app's limit settings stay on each computer.

**API**

- `kind` is `"note"`, `"focus"` or `"reminder"`, in every list entry and in each note's `GET`. The list's `ETag` covers it.
- `PUT /api/sticky/notes/{uid}` takes an optional `kind`. It counts **only when this save creates the note** (also one that was deleted forever and is saved again) and is ignored for a note that exists, so the kind cannot change. Missing means `note`.
- Any other value, `null` included, is `422` and nothing is saved, also for an existing note.
- `main` is always a `note`: `kind` is ignored there, whatever it holds, on both `/api/sticky` and `/api/sticky/notes/main`.
- Soft delete, restore, backups and restoring a backup keep the kind.
- **The server does not apply the limits.** It never cuts or rejects a Focus for its length, so typed or offline text is never lost. The editors apply them.
- An older desktop app ignores the field and sends none.

**Web page** (`webapp/static/sticky-focus.js`, pure functions so the rules are tested under node). The desktop app copies this file unchanged: `allowed()` and `limit()` take each computer's own limits as an optional last argument, `{tasks, chars}`, defaulting to no task limit and 30.

- Shows **Focus** and "Up to 30 characters a task". The text stays plain; ticking and unticking work as in any note.
- **A task** is a line with something left after its indentation, bullet or number, and checkbox. A line holding only a marker (such as the empty `[ ] ` that Enter adds) is not a task.
- **Length** is counted after those, in characters: text is normalised to NFC and counted by code point, so an accented Vietnamese letter or a simple emoji counts as 1.
- Typing past a limit is undone and a paste is cut where the limit is reached (of a refused paste, at most the first 2,000 characters are tried). During an IME composition (Vietnamese Telex) nothing is changed until it ends.
- Text already over a limit (typed with higher limits on a computer) is shown in full and never cut: it can be shortened or ticked, but a long line cannot grow (and where a caller passes a task limit, no task is added past it). Undo is not blocked, though after a refused or cut edit the browser may have nothing left to undo.
- A draft remembers its kind, and both the note page and the list page send it, so text that brings back a note deleted forever keeps its kind.
- The web page has the default limit (30 characters); the one Focus is opened there with **+ New**, **Focus** (section 13.12).
- Other web actions: `POST /sticky/notes/{uid}/delete`, `/restore`, `/purge` (only for a deleted note).

### 13.9 How often to check (v1.5)

A change can only come from another device, and only while someone is using it. Andy sees every device, so it says how long a client should wait before it checks again. A client still asks at once on a start, and when a window of it is clicked, shown or given the focus.

**Sent by clients** (on every sticky API call; a missing or malformed one is ignored, never refused):

| Header | Meaning |
|---|---|
| `X-Client` | A random id the client made once, 1 to 36 `[a-z0-9-]`. Sent with **every** call, writes included: a write without it counts as another device, also for the one that sent it |
| `X-Active: 1` | A window of this client has just become active. Sent until a call carrying it has been answered (not `401`, `429` or `5xx`), so a failed request does not lose it |

**In use.** A client is in use when it sends `X-Active: 1`, or saves, recolours or deletes (a refused write does not count). A write without a usable `X-Client`, from an older app, counts as one more device that every client with an id sees. Andy keeps `client → last time` in memory: it runs one web process, and after a restart the next activity fills it again.

**Sent by Andy:** `X-Poll-Seconds` on `GET /api/sticky/notes` and `GET /api/sticky/notes/{uid}`, on `200` and `304` alike:

| | `X-Poll-Seconds` |
|---|---|
| A client **other than the caller** was in use in the last 10 minutes | `30` |
| Otherwise | `300` |
| The caller sends no `X-Client` | `30` |

**What a client does with it**

- Wait that long before the next check; hold the value between 15 and 3600, and use 30 when the header is missing or not a number.
- A reply with a shorter time **cuts the wait already running**: start the wait again from that reply.
- So the first change from a device that was quiet can take up to 5 minutes to show on another, unless a window there is clicked or shown.

**Web page** (`webapp/static/sticky-poll.js`, tested under node): the id is kept in `localStorage` (`andy_sticky_client`). Opening a page, showing it, and a focus after it had lost the focus count as becoming active. The list page reloads itself when another device changes something; that load does **not** send `X-Active`, or an untouched screen would count as in use. Both pages ask at once when opened, shown or focused. A hidden page asks nothing.

### 13.10 The look of the web pages (v1.6)

The pages follow the DeskNotes web (`desknotes-server`: `src/web`, `public/site.css`), so the browser and the desktop app look alike. Only the look: the save, poll, offline and conflict rules of sections 6, 13.5 and 13.9 are unchanged, and DeskNotes has nothing to do.

| | |
|---|---|
| Frame | `sticky/base.html` and `static/sticky.css` (no Tailwind, no CDN, light only) instead of the app menu, as the gallery does. The list's menu has **Back to Andy** |
| `/sticky` | A header (the Andy logo, which goes to the home page, then **Notes**, **+ New** menu with **New note**, **Focus** and **Reminders**, a menu with **Show deleted** and **Back to Andy**), then one column of cards, each in its note's colour. The main note first, tagged **Main**; the others newest change first. A card shows its title and the time (today: the time of day; this year: "Dec 14"; Eastern Time, `to_et_when`). A Focus card has a dotted paper and shows the task it is at (the first not ticked, else "All done") with "1 of 3" and, up to 8 tasks, a bar. A card with text not sent yet says **Not saved**. At 20 notes **+ New** is gone and a line says why |
| `/sticky/notes/{uid}` | The whole page is the note's paper (a card on a desktop, the full screen on a phone). Header: **‹ Notes** (44 px tall, label always shown) and a palette button. The palette menu: 7 colours (yellow, green, pink, purple, blue, gray, charcoal), **All notes**, **Backups (N)** (opens the section under the text) and **Delete…** (not on `main`; asks first). **+** floats at the bottom left (on a Focus or Reminder it adds an item, section 13.12). The status line stays at the bottom of the window. The textarea grows with its text and the page scrolls, as before |
| Colour | Picked from the menu and sent with `PATCH /api/sticky/notes/{uid}` at once. A note not stored yet keeps the pick in its draft (`color`) and sends it after its first save; the list page sends it for a draft it saves. A name the palette does not know, or none, is drawn blue. A colour changed on another device shows when the page is next loaded (the list reloads itself) |
| Focus | `/sticky/new?kind=focus` (section 13.12). The page is a textarea in the dotted paper with the limits hint, as in 13.8. **Not yet in the web pages:** the task panel (circles to tick, ▶ and a clock) and the editing view of the DeskNotes web |
| Deleted | A bar at the top of the page says so, with **Restore** and **Delete forever**; the list shows such cards dimmed under **Show deleted** |
| Backups | Still under the text on the note page, and `/sticky/backups/{id}` in the same frame |
| Not copied | The big first line (DeskNotes uses CodeMirror, which needs a build step that Andy does not have), dark mode, the account page |

**Tests:** `tests/test_features.py`: `test_sticky_pages` (cards with colour, kind and the main note first, the Focus card, the palette, an unknown colour, `?kind=focus`, deleted note, backup frame, the time on a card, the home link, the 20-note cap) and `test_sticky_tasks_script` (`static/sticky-tasks.js` under node gives the same card text as `focus_summary` in `routers/sticky.py`).

### 13.11 Reminder notes (v1.7)

A third kind, beside **Note** and **Focus**: a **Reminder** is a list, one reminder on each line, starting with its time in brackets (`[3pm] Call Sam`, `[Tue Thu 3pm] Standup`). The desktop app rings them. Andy stores, shows and edits the text; it does not read the times and rings nothing. It has **nothing to do with the `reminders` table**, `routers/reminders.py` or `scripts/check-reminders.py`.

**Data and API.** No migration: `sticky_note.kind` has no `CHECK`, and the lines are `content`. `kind` is `"note"`, `"focus"` or `"reminder"`, and any other value is `422` `kind must be note, focus or reminder`. No new endpoint, field or header. Every rule of 13.8 holds: set only by the save that creates the note, ignored for `main`, kept through delete, restore and backups, taken again after delete forever. Neither the server nor the editors limit a Reminder (up to the size of any note).

**Web pages**

| | |
|---|---|
| New | **+ New** has **Reminders** (bell icon), `/sticky/new?kind=reminder` (section 13.12) |
| Card | The first line not ticked, else **All done**, as written with its time in brackets; **New reminder** with no line. No count and no bar: a repeating reminder is never ticked. As for a Focus, the card reads the first 2,000 characters |
| Page | The textarea with the hint "One reminder on each line. They ring in the desktop app."; no typing limits; **+ Reminder** adds a line (section 13.12) |
| Paper | The pale colours of a Focus, with faint ruled lines in place of the dots |
| Drafts | A draft remembers `reminder`, and both pages send it |

`static/sticky-focus.js` does not change. `static/sticky-tasks.js` `summary(text, kind)` and `focus_summary(text, kind)` give the card text of both kinds.

**Rollout.** Andy goes live **before** the desktop app that has Reminders: until then a new one is refused with `422` and stays **Not saved**. Older desktop apps show a Reminder as a plain note and do not change its kind.

**Tests:** `tests/test_features.py`: `test_sticky_reminder`, and `test_sticky_tasks_script` compares both kinds.

### 13.12 One Focus, one Reminders, and adding items (v1.8)

The web page and the desktop app keep **one Focus** (id `focus`, kind `focus`) and **one Reminders** (id `reminders`, kind `reminder`). Nothing changes in the database or the API: both are ordinary notes and count towards the 20. Other Focus and Reminder notes, made before, stay in the list and work as before.

**Opening.** **+ New** has **New note**, **Focus** and **Reminders**. Focus is `GET /sticky/new?kind=focus` (Reminders: `?kind=reminder`), which goes to, in this order:

1. the fixed note, when it is not deleted;
2. else the note of that kind changed last;
3. else the fixed id: a new page, or, when that note was deleted, a blank page over it (`?fresh=true`).

On a blank page over a deleted note, a bar offers **Restore**. The first save brings the note back with the new text, and the old text is **always** kept as a backup (only for these two ids). Opened from **Show deleted**, the page is read-only as for any deleted note.

**Delete** is not offered on the pages of `focus` and `reminders`. The API still deletes them.

**Adding an item.** On the page of any Focus or Reminder the floating button reads **+ Focus** or **+ Reminder**. It puts the cursor on a new line at the end, continuing a `[ ]`, bullet or number as Enter does; an empty last line is used as it is. On a Note, and on a page that is only shown, **+** makes a new note.

**Tests:** `tests/test_features.py`: `test_sticky_fixed`. The button is checked by hand in a browser.
