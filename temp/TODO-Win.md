# TODO for the Windows Claude session

## Result (Windows, 2026-12-11)

**Item 1 reviewed and merged into `main`** as `4fbebd3` (squash):
https://github.com/tuangatech/desk-notes/pull/1. CI passed on Windows and macOS. The branch
`fix/keychain-failure-cache` is still on `origin`; do not build on it. Run `git pull` on `main`.

- The squash includes one commit added here (a stray blank line in `CHANGELOG.md`).
- **"Once" or retry:** agreed, once. The old retry did not fully recover either: note windows are
  opened only at the start, and Settings reads the saved address only when it opens its page or
  connects.
- `connect` after a failed read: checked by hand with a damaged entry. It replaces the entry and
  opens the main note.
- Left for later, not blocking: Settings says "Not connected" without saying why or that a restart
  may be enough; after a failed read, Connect to the same address can still warn that unsent text
  will be set aside, though it will not be (as before, while the read kept failing).
- Still to check on the Mac: a really refused keychain prompt (asked once, "Not connected", then
  Connect or Quit and reopen recovers), and macOS snapping (technical design 15.1).

Written on the Mac on 2026-12-11. The Mac session reviewed the code after the fix `f47a3c3`
and found two problems to fix. The first (clippy `-D warnings` failing on macOS because `snap.rs`
was unused there) was solved meanwhile by `8734dd6` (macOS snapping): clippy is clean on the
Mac with that commit, so that branch was dropped. Two independent branches are pushed to `origin`. Item 1 has its PR (see the result above).
Item 2 was added later the same day (Mac), and has no PR yet.

**Your job (item 2 now):** review the branch, check it on this Windows machine, and open a pull
request against `main`. They touch different files, so either can go first. Read `CLAUDE.md` first. In particular:
no AI contribution text in commits, PR titles or PR descriptions, and run the matching tests.

```bash
git fetch origin
git checkout fix/keychain-failure-cache    # item 1
git checkout fix/app-command-permissions   # item 2
```

## Item 1. Branch: `fix/keychain-failure-cache` (1 commit, on top of `8734dd6`)

**Problem.** `Api::server()` in `src-tauri/src/api.rs` kept only a successful keychain read. On
macOS, a refused or unreadable keychain made the app ask again at every 30 s poll of every window,
and the `std` mutex was held during each read. Empty keychains were re-read too. The Mac session
read this from the code and did not reproduce the prompt storm.

**Fix.** The outcome of the first read is kept in a small enum, `Saved`: `Unread`, `Nothing`,
`Server`, `Unusable(error)`. A refused, unreadable, empty or rule-breaking read is read once and
then remembered until a successful `connect` replaces it, or the app restarts. Windows that ask
together wait on the same lock for that one read. `server_from(load)` takes the read as a closure
so it can be tested. The commit also updates `docs/02-technical-design.md` (section 4.2) and the
`Unreleased` part of `CHANGELOG.md`.

**Please look hard at this one.** It changes behaviour on Windows too.
- A keychain read that fails once (a locked Credential Manager, say) now stays failed until the
  owner connects again or restarts the app. The old code retried at the next poll. Is that
  acceptable, or should a failure be retried after some minutes? The Mac session chose "once"
  because a macOS prompt that comes back every 30 s is worse. Say if you disagree.
- `connect` still works after a failure: `before` is read with `.ok().flatten()`, so it counts as
  a first connection and opens the main note. Check that path.
- The first read still happens on the main thread, in `windows::start` during setup. That is
  unchanged and intended: with no connection there is nothing to show yet.

**Check on Windows**
- [x] `cargo fmt --check` and `cargo test --locked` pass in `src-tauri/` (68 tests pass on the
      Mac, 5 of them new, named `the_keychain_is_read_once`, `a_refused_keychain_is_not_asked_again`,
      `no_saved_connection_is_remembered_too`,
      `a_saved_address_that_fails_the_rules_is_unusable_not_retried`,
      `a_connection_made_after_a_refusal_replaces_it`).
- [x] `cargo clippy --all-targets --locked -- -D warnings` is clean here (clean on the Mac).
- [x] By hand, with a debug build and its own keychain entry so the real note is not touched
      (`DESKNOTES_PROFILE=<name>` and `tauri dev --config '{"identifier":"com.andy.desknotes.<name>"}'`,
      technical design 15.9) against a local Andy on `127.0.0.1:8099`:
  - [x] Connected start: the note loads and syncs as before.
  - [x] Delete that profile's entry in Credential Manager, start: the All notes window opens on
        Settings, **Connect** works, the main note opens, and syncing resumes.
        (Done without deleting: the same app data started under a profile that had no entry.)

## Item 2. Branch: `fix/app-command-permissions` (1 commit, on top of `29750d1`)

**Problem.** `src-tauri/build.rs` was plain `tauri_build::build()`. Without an app manifest,
Tauri lets **every window call every app command**: `capabilities/default.json` only governed the
core and plugin calls. So a note window could call `connect`, `list_notes` or `delete_note`, and
All notes could call `write_note`. The design (15.3) says only `notes` may do those things, and
the old capability gave the autostart calls to the note windows too, against 15.3's last line.
Found by reading the code on the Mac. Not exploitable today (the UI is bundled, the CSP is
strict and the note is only ever put in `textContent`), so this is defence in depth.

**Fix.**
- `build.rs` lists the 24 commands in `AppManifest::commands`. Each now needs an
  `allow-<name>` permission.
- `capabilities/default.json` is replaced by `note.json` (windows `main`, `note-*`) and
  `all-notes.json` (window `notes`), each with only what its page calls. The split came from the
  imports of `src/main.ts` and `src/notes.ts` (nothing else in `src/` calls `invoke`). The autostart
  and version calls are in `all-notes.json` only, as the design says; `set-title` is in `note.json` only.
- `tests/capabilities.test.ts` (vitest, 5 cases) keeps `build.rs`, `generate_handler!` in
  `lib.rs` and the capability files equal: a new command has to be added in all three or the test
  fails. It also checks that no window label is in two files and that the All notes commands are out
  of the note windows and the other way round.
- `.gitignore` gets `src-tauri/permissions/autogenerated/` (Tauri writes it at build time).
- `docs/02-technical-design.md` (4.5 and 15.3) is updated. No changelog line: nothing the user sees.

**Not verified on the Mac.** `cargo fmt`, `clippy -D warnings`, `cargo test` (63 pass), `npm run
build` and `npm test` (177 pass) are clean there, and the build resolves every permission name. I
started a debug build with its own keychain entry, but this session cannot capture the screen, so
I did **not** see the windows work. A command wrongly left out of a capability fails only when the
page calls it, with a rejected `invoke` and nothing in the terminal. That is why the Windows run
below matters.

**Check on Windows**
- [ ] `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test
      --locked`, `npm run build` and `npm test` pass.
- [ ] A debug build with its own profile (see item 1) against a local Andy at v1.3 opens and works:
  - [ ] All notes: the list, **+** (new note), open a note, delete a note, the Settings page
        (version shown, **Start at login** switch reads and changes, **Connect** and **Open
        releases** work).
  - [ ] A note window: the text loads and saves, pin, colour, text size, the title follows the
        first line, drag, close, **All notes** and **Open backups** in the menu, delete this note,
        **Quit** with unsent text (`flushed`).
  - [ ] Open the web view's inspector (debug build) in each window: no `... not allowed` errors in
        the console.
- [ ] If a call is refused, add its `allow-…` line to the right file in `capabilities/` (and tell the
      Mac session in the report), do not widen both files.

## Pull requests

Open each against `main` (`gh pr create`), titled in the style of the repo's history, for example
"Ask the keychain once" and "Limit each window to its own commands". Describe the problem, the fix
and what you ran. No AI text. Do not bump the version or tag a release (`CLAUDE.md`: only when
asked).

## Not part of these branches (do not fix here)

Other findings from the review, left for later: main-thread
disk writes in `set_pinned`, `set_color` and `set_font_size` (plus `fsync` of `settings.json`),
a stale timer in `flush_all`, and whether hidden macOS web views keep their timers (design 15.7).

## Report back

When they are merged, tick the boxes above in this file, add a line per item with the PR link
and what you found, commit it to `main` and push, so the Mac session can read it with `git pull`.
