# CLAUDE.md

## Overview

Desktop Toolkit (DeskNotes until 0.6.0): one plain-text note in a small always-on-top window on Windows and Mac. The note is stored in Andy (separate repo, `../andy`, on Railway); this repo is only the desktop client. The iPhone uses Andy's `/sticky` page, so nothing is built for it here.

**Status:** v0.8.0 released on 2026-12-28 (v0.1.0 went out as Sticky Note; the app was then renamed). Steps 1 to 7 of the technical design's section 11 (window and tray, local buffer, connection and Settings, sync, list helpers, pin, text size, start at login, Open backups, release workflow) are done; the installed app works on Windows and, tried by hand on 2026-12-12, on a Mac; the Mac checks still open are in the technical design, section 13. A third kind of note, **Reminder** (functional spec 17, technical design 19), is released in 0.7.0, not tried on a Mac. Designed on 2026-12-19 (functional spec 18, technical design 20): no limit on tasks, 12 clipboard texts, one Focus and one Reminders, **My desk** in place of All notes and the **+ Focus** and **+ Reminder** buttons and the name **Desktop Toolkit** are released in 0.7.0. Designed on 2026-12-20: **Screen recording** to a GIF or an MP4, 60 seconds at most (functional spec 19, technical design 21); **Full screen** and 2 minutes for an MP4 (2026-12-29, spec 19.1a, design 21.16) are built, not released. Built in steps R1 to R4 (encoder, recorder, the frame, Record, Stop, Save, the Shape row, the MP4 on a Mac and on Windows, 30 FPS) and released in 0.7.0. **Sound** in an MP4, the computer's own, no microphone (spec 19.2a, design 21.17), is designed on 2026-12-29 and built, not released; tried on Windows. On a Mac the capture and the MP4 writer are tried by their tests, **not a whole recording**. What is below and not yet built is the plan.

| Document | Content |
|---|---|
| `docs/01-functional-spec.md` | What the app does, acceptance checklist, owner decisions |
| `docs/02-technical-design.md` | Architecture, Rust commands, sync rules, build order |
| `docs/03-andy-spec.md` | Copy of Andy's spec: the API contract (sections 4, 5, 11; 13 for several notes, 13.8 for Focus, 13.9 for how often to check) |

For the desktop app, 02 wins over section 12 of 03.

## Architecture

- **Tauri 2**.
- `src/`: TypeScript + plain Vite, no framework. Editor, list helpers, sync engine, Settings page.
- `src-tauri/`: Rust. All HTTP, the keychain, local files, tray, window.
- Andy API: `GET` / `PUT /api/sticky` with a Bearer token. Poll as often as `X-Poll-Seconds` says (30 s while another device is in use, else 5 min); last save wins and the replaced text becomes a backup.

## Key design decisions

- The tray menu is drawn by the app on Windows (`tray_menu.rs`, `tray-menu.html`) and is the system's menu on a Mac (`tray.rs`): change the items in both.
- All network calls are in Rust. The UI never reads the saved token.
- Token and server address are stored together in the OS keychain. `https` only (plus `http://127.0.0.1` for testing), no redirects.
- Every change goes to `buffer.json` first, atomically, one write at a time. Typed text is never lost.
- `sync.ts` has no DOM or Tauri imports. Drop a poll reply that a save has overtaken; polled text never replaces unsent typing.
- The editor is read only until a connection is set up and its note has arrived. Offline or a rejected token stays editable.
- `public/sticky-list.js` and `public/sticky-focus.js` are copied unchanged from Andy. Fix list or limit behaviour there, then copy again. They are loaded by script tags: do not import them.
- The note is plain text: a `textarea` (Focus, Reminder), CodeMirror (Note) or `textContent`, never HTML. No remote code.
- A Note is typed in CodeMirror (`src/note-editor.ts`), which gives the first line its heading size. Its commands do not all look at read only: check any new key binding.
- App icon: `design/app-icon.svg` (Windows), `design/app-icon-mac.png` (macOS padding).
- No updater in the app: a version tag publishes installers in this repo, and the owner runs them by hand. My desk only says that a newer one is out (functional spec 20).
- Several notes, one window each (functional spec section 13, technical design section 15): released in 0.3.0; snapping (15.1, N7) is checked on Windows and, by hand, on a Mac. Andy's side is built and live (spec v1.3: section 13, with a shared colour per note in 13.7; v1.4 adds the Focus kind, 13.8).
- Not building: markdown, real-time push, a native iOS app.

## Coding standard

- TypeScript strict mode, no `any`. Small modules with one job.
- Rust: `rustfmt` and `clippy` clean; commands return errors, never panic on bad input.
- Compare and send text with LF line endings.
- Never log the token, the `Authorization` header or the note, and never put them in files in this repo.
- Add a dependency only when a few lines of code would not do.
- Use latest stable releases, no alphas or deprecated packages (Tauri stays on 2). Node 26 LTS (24 works), Rust stable. Commit lockfiles; versions are listed in the technical design, section 1.
- Develop against a local Andy on `127.0.0.1:8099` (technical design, section 9). Do not write to the real note without asking.

## Versioning and releases

- `MAJOR.MINOR.PATCH`; the only source is `version` in `package.json` (`tauri.conf.json` points to it).
- Every user-visible change gets a line in `CHANGELOG.md`.
- Release with `npm version`, tag `vX.Y.Z`; see the technical design, section 10. Bump or tag only when asked.

## Workflow

- Read existing files before writing code. Prefer editing over rewriting.
- For non-trivial tasks: discuss impact → plan affected code → update specs → implement.
- Push back with evidence when appropriate.
- Never mark a task complete without proving it works. Say what was not tested, such as anything on macOS from a Windows machine.
- After touching token handling, a Rust command, the sync engine, the local buffer or the list helpers, run the matching tests (`tests/` with vitest, `cargo test` in `src-tauri/`) and add a check for the new case. `.github/workflows/check.yml` builds and tests on Windows and macOS on each pull request and push to `main`; add new test commands there too.
- `docs/03-andy-spec.md` describes the server. A change to the API belongs in the Andy repo first.
- Do not add AI contribution text to commits, PRs, code or docs.
- User instructions always override this file.
