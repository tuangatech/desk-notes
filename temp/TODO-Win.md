# TODO for the Windows Claude session

## Result (Windows, 2026-12-11)

**Reviewed and OK. PR open, not merged yet:** https://github.com/tuangatech/desk-notes/pull/1
The owner decides on the merge. CI had not reported when this was written.

- Added one commit to the branch, `87fa2ba` (a stray blank line in `CHANGELOG.md`), so run
  `git pull` on the branch before changing anything there.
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
Mac with that commit, so that branch was dropped. One branch is left, pushed to `origin`, with no
pull request yet.

**Your job:** review the branch, check it on this Windows machine, and open a pull request
against `main`. Read `CLAUDE.md` first. In particular:
no AI contribution text in commits, PR titles or PR descriptions, and run the matching tests.

```bash
git fetch origin
git checkout fix/keychain-failure-cache
```

## Branch: `fix/keychain-failure-cache` (1 commit, on top of `8734dd6`)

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

## Pull request

Open it against `main` (`gh pr create`), titled in the style of the repo's history, for example
"Ask the keychain once". Describe the problem, the fix and what you ran. No AI text. Do not bump
the version or tag a release (`CLAUDE.md`: only when asked).

## Not part of this branch (do not fix here)

Other findings from the review, left for later: capabilities and the app command list in
`build.rs` (commands are callable from every window; split the capability files), main-thread
disk writes in `set_pinned`, `set_color` and `set_font_size` (plus `fsync` of `settings.json`),
a stale timer in `flush_all`, and whether hidden macOS web views keep their timers (design 15.7).

## Report back

When it is merged, tick the boxes above in this file, add a line with the PR link
and what you found, commit it to `main` and push, so the Mac session can read it with `git pull`.
