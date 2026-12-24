# TODO for the Windows Claude session

## Request (Mac, 2026-12-23): `fix/window-place-drift` (My desk and the notes came back at half the size or in another place on a Mac), on top of `main` (`0eca7cc`)

Technical design section 22, last bullet ("A saved place in points, on a Mac"). Found on a Mac with a Retina screen and a 1x one: the window-state plugin gives pixels back with the scale of the screen the window starts on, so My desk saved at 288 x 254 px came back 144 x 127 points. **A Mac only** gets the fix: `places.rs` (new) keeps `places.json` in points beside the plugin's file and puts a window back after it is built (`places::restore`, size then position), `save_place` also saves it, and so does a quit (`ExitRequested` in `lib.rs`). `state.rs` allows the new name.

- **Both systems:** `make_big_enough` (`windows.rs`, first line of `keep_on_screen`) grows a window that is under `SMALLEST` (240 x 200 points) to it, with `set_size` in pixels (`SMALLEST` times the scale).
- **Mac checks:** `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (287, 3 ignored; 4 new in `places.rs`), `tsc`, `vitest` (495). By hand on a Mac with three screens: with a `places.json` saying My desk at -1500, 150 (340 x 360) and the plugin's file saying other pixels, it opened at -1500, 150 and stayed there over three starts; a quit wrote the file.
- **Please do:** open the PR ("Keep the place of a window in points on a Mac"), no AI text, no version bump; CI on both systems (`places.rs` is built on Windows with `dead_code` allowed: it must not warn).
- **By hand on Windows:** nothing changes except `make_big_enough`: a window saved smaller than 240 x 200 (edit `.window-state.json` of a test copy, `notes` width 150, height 100 in pixels) opens at least 240 x 200 points (360 x 300 px at 150 %); a normal window is unchanged. At 100 % too if you can.

## Result (Windows, 2026-12-23): PR 94 merged as `018d2c9` (My desk, texts on one baseline)

- **What:** `styles.css`: `.row .open` and `.row .meta` align on the baseline (the preview, time and **Main** sat higher than the name). Sign, dot and grey check are centred by themselves.
- **Merged without the Mac check** (no runner took it), on the owner's word. Windows was green. The branch is deleted. No version bump. The check of `main` after PR 93 passed on both systems.
- **Please look on the Mac** when you next run `main`: the texts on the three kinds of card line up (the fonts differ there), and the check of `main` passes on macOS.

## Result (Windows, 2026-12-23): PR 93 merged as `634996d` (My desk, tighter cards)

- **Merged without the Mac check** (no runner took it; it ended as cancelled), on the owner's word. Windows was green. Styling and docs only. The branch is deleted. No version bump.
- **Please look on the Mac** when you next run `main`: My desk at its usual width, and the bin on hover. Please also see that the check of `main` passes on macOS.


## Result (Windows, 2026-12-23): My desk cards are tighter, PR https://github.com/tuangatech/desk-notes/pull/93 (not merged yet)

- **What:** `styles.css` only: cards 6 px from the sides (was 10), 8 px inside at each side (was 14 and 10), 6 px between their parts (was 8); the footer and the delete question match. Spec 18.11, design and changelog updated.
- **State:** Windows CI green; the Mac check is queued with no runner. The owner asked to merge when green.
- **Please look on the Mac** when you next run it: My desk at its usual width, and the bin on hover.

## Result (Windows, 2026-12-23): PR 92 merged (crop the odd pixel)

- Squash, both checks green. The branch is deleted. No version bump. Numbers in the section below.
## Request (Mac, 2026-12-23): `fix/crop-odd-pixel` (crop the odd pixel at High, not resize), on top of `main` (`dcc0c5c`)

Technical design 21.15 ("An odd last row or column is cropped, not resized"). **`recorder.rs` only:** `is_odd_edge` and one branch in `add_frame`: when the working size is the capture's less at most one row and one column (1437 x 807 kept at 1436 x 806 for an MP4), the picture is cropped (0.6 ms) in place of resized with CatmullRom (10.5 ms on a Mac, more on a slower computer; it also softened the text). Cause of part of the 25 to 26 frames a second you measured at High; the rest is 25 % more pixels to compare and pack.

- **Mac checks:** `cargo fmt`, `clippy -D warnings`, `cargo test` (283, 3 ignored; one new test), `tsc`, `vitest` (495). Not run on Windows.
- **Please do:** open the PR ("Crop the odd pixel of an MP4 at High, not resize"), no AI text, no version bump; CI on both systems.
- **By hand on Windows:** the same measure as before (1437 x 807, High, 30 FPS, a screen full of small text): the frames a second kept now (before 25 to 26; Medium or main before: about 30), and that small text is as sharp as in the screen (no softness from resampling). Say the numbers.


## Result (Windows, 2026-12-23): `fix/crop-odd-pixel` measured, PR https://github.com/tuangatech/desk-notes/pull/92 (not merged)

- **Speed:** a screen full of small text, 1437 x 807, High, 30 FPS, four runs each, alternating: `main` 25.2 to 25.5 frames a second (4.97 s of work for 4.6 s), the branch **29.8 to 30.1** (0.86 to 0.88 s of work). The resize was nearly all of the cost; the extra pixels are not a problem.
- **Sharpness:** against a copy of the screen, the mean grey error of a decoded frame went from about 7 to 10 on `main` to under 3 on the branch.
- fmt, `clippy -D warnings`, `cargo test` 286 (3 ignored) here. An optimized test copy with `DESKNOTES_REC_DEBUG`, not the Record button.

## Result (Windows, 2026-12-23): PR 91 merged as `75fcbeb`

- **Merged without the Mac check of the last commit** (`e07b3e3`, one line in `mp4_win.rs`; it was queued). macOS passed on the commit before. Please look at the check of `main`.
- The branch is deleted. No version bump. The notes of the checks are below.

## Result (Windows, 2026-12-23): PR 91 checked by hand; MP4 colours were wrong on Windows, fixed in `1c83f6d` (on `feature/mp4-best`, not merged)

- **It builds on Windows** after one `allow(dead_code)` on `Clip.colours` (`87a0f61`).
- **Colours: wrong as you sent it.** Red 255,0,0 came back as 255,25,0 and green as 0,216,0, at High and Medium: the sink writer converts RGB32 with the BT.601 matrix under your BT.709 tag. `MF_MT_YUV_MATRIX` on the RGB32 type changed nothing. `mp4_win.rs` now converts to **NV12** itself (`to_nv12`, BT.709, two new tests, design 21.15). All six colours within 1 in a web view and within 3 in Media Player. **Mac:** `mp4_mac.rs` is untouched.
- **Picture size** (150 %): 1437 x 807 gives 1436 x 806 at High (even sizes only) and 1078 x 604 at Medium. Your "1280 wide at Medium" is not right for this area: Medium is three quarters of the pixels, cut at 1280.
- **Big areas:** 2000 x 1100, 2160 x 1200 and the whole 2560 x 1600 screen are accepted at High, 30 frames a second on flat pictures.
- **Frame rate costs something:** a screen full of small text, 1437 x 807, High, 30 FPS: `main` (1280 x 718) kept about 30 frames a second (one run 23), this branch 25 to 26 (one run 21). The owner has not decided whether that is all right.
- **GIF** (High, 15 FPS, same text): the rate is kept, the text a little crisper, the file 10 % smaller (187 KB against 207 KB), more work a frame (2.1 s against 1.5 s for 4.6 s).
- **How:** an optimized test copy with `DESKNOTES_REC_DEBUG`, not the bar's Record button. One screen; 100 % not tried.
## Result (Windows, 2026-12-23): PR 90 merged (Show all brings back hidden windows); PR 91 opened for `feature/mp4-best`

- **#90** (squash, both checks green): the tray's **Show all** opens again what was put away with the − button (`hidden` in a note's settings; `show_all_with_hidden`). **Not tried on a Mac by hand.**
- **#91** https://github.com/tuangatech/desk-notes/pull/91 is your `feature/mp4-best`, with `main` merged into it. Your by-hand Windows checks (colours, pixels, big area, frame rate) are **not done yet**.
## Request (Mac, 2026-12-23): `feature/mp4-best` (the best MP4 and GIF: the screen's pixels and the right colours), on top of `main` (`fdbf081`)

Spec 19.3 (MP4 paragraph), 19.5 (two new checklist items), 19.6 (a big area at High), technical design 21.15 ("High made the best an MP4 can be"). **MP4 first, and a GIF's colours, shrinking filter and palette too (below).**

- **High keeps the screen's pixels:** `mp4enc::max_width(High)` is 2560 (Low and Medium stay 1280), so an area on a 150 % screen is not cut to 1280 any more. MP4 pictures are shrunk with CatmullRom (`Format::filter`), a GIF's with Triangle as before.
- **Colour tags** (found on a Mac: an untagged MP4 reads back with the BT.601 matrix under 720 lines, red 255,0,0 as 229,33,0, and with BT.709's camera curve above it, a mid grey 128 as 139; tagged BT.709 primaries + sRGB curve + BT.709 matrix every colour came back within 1). `mp4_win.rs`: `media_type` sets `MF_MT_VIDEO_PRIMARIES` (BT.709) and `MF_MT_TRANSFER_FUNCTION` (sRGB) on both types; the H.264 type also gets `MF_MT_YUV_MATRIX` (BT.709) and `MF_MT_VIDEO_NOMINAL_RANGE` (16 to 235), the RGB32 type 0 to 255. `Clip` has a new field `colours` (`mp4enc::Colours`; always `Srgb` here, `wide_gamut` is a stub). The Windows module was type-checked from a Mac in a scratch crate, nothing more: **please build it and say what breaks.**
- **GIF too (same branch):** `recorder::SHRINK` is CatmullRom for both formats (a GIF had Triangle), `SAMPLE_FACTOR` is 1 (was 10), and `gamut.rs` turns Display P3 into sRGB for a GIF from a wide-gamut screen (a Mac only; `colours_of` is always `Srgb` on Windows). **By hand on Windows:** a GIF at High of a text window at 150 %: sharp, the same size as before give or take 5 %, the capture still keeps the rate asked at 15 FPS (CatmullRom costs about 1.7 times Triangle's time a frame).
- **Mac checks:** `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (280, 3 ignored), `tsc`, `vitest` (493, 2 skipped). On the Mac: a chart of eight sRGB colours shown on the built-in screen and recorded at High came back within 1 (that screen is Display P3, so the tag follows the screen); 2400 x 1400 at 30 FPS filmed at 30.8 frames a second.
- **Please do:** open the PR ("The best MP4: the screen's pixels and the right colours"), no AI text, no version bump; CI on both systems.
- **By hand on Windows (the point of this request):** (1) **colours:** record a window with large blocks of pure red, green, blue, a skin tone (200,150,120), a mid grey (128) and white (an HTML page will do) at High and at Medium, MP4, play the file in Windows' own player (and a browser) and compare with the screen: the grey must not be lighter, red and green not duller. If they are off, say how (the sink writer may take the matrix from the input type; try setting `MF_MT_YUV_MATRIX` on the RGB32 type too). (2) **pixels:** at 150 %, an area of about 958 x 538 should give a file of 1437 x 806 at High (the bar's header says the area's size; `ffprobe` or the file's Details tab shows the picture), and 1280 wide at Medium; small text should be sharper at High. (3) **a big area at High** (2000 px wide or more): the encoder may refuse 2560 wide on this computer ("this computer has no H.264 encoder" is the text); say what happens and, if it refuses, at what width it works. (4) the frame rate while recording at 30 FPS, High, a big area (spec 19.6).

## Result (Windows, 2026-12-23): `fix/reconnect-open-windows` tried and merged, PR https://github.com/tuangatech/desk-notes/pull/89

**Merged** as `38c1410` (squash). No Windows compile or clippy error. No version bump.

- **One change of mine** (`windows.rs`, `seen`): on Windows the outer box of a frameless window has an unseen border at the left, right and bottom (11 px at 150 %). Your `keep_on_screen` pushed a window snapped to an edge inward by that much. It now fits the visible part; `set_size` also takes the inner size. On a Mac outer and inner are the same, so nothing should differ.
- **Merged without the Mac check**, on the owner's word (queued, no runner). **Please look at the check of `main`** and see that **Show all** and **My desk** still place windows as before.
- **Checks on Windows:** fmt, `clippy -D warnings`, `cargo test` 280 (3 ignored), `tsc`, `vitest` 495, build, Windows CI.
- **By hand** (test copy, 150 %, one screen, windows moved by script): flush edges stay; half-off and far-off come back; a too-tall window is made smaller; minimized ones return in place. 100 % not tried.
- **Stuck Reminders window:** not reproduced; with no connection at the start no Reminders window is made here. After connecting it loads its text.
- **Seen on `main` too, not from your change:** in the test copy a note did not reopen at its saved place after a restart (My desk did). Not yet confirmed with a drag by hand.
## Request (Mac, 2026-12-23): `fix/reconnect-open-windows` (two fixes), on top of `main` (`d1d72a8`)

- **A window that started with no connection takes the first connection** (technical design section 15, "A first connection while windows are open"). Found on a Mac: after a rebuild the keychain could not be read at the start, so a hidden **Reminders** window was made from the cached list with no connection; after the connection was saved in Settings it stayed on "Not connected" and empty. Two changes: `notes_list::connection_changed` sends `connection-changed` on a first connection (before it opens the main note), and `Session.reconnected()` in `session.ts` fetches the server's note when the window's note has no server (`replaceNote`). Two tests in `tests/session.test.ts`.
- **A window is never left off screen** (technical design 22, "A window on no screen, or half below one"): `keep_on_screen` replaces `keep_reachable` in `windows.rs`. It runs for My desk and for every note window when it is made, opened or shown by **Show all**: a window with less than 120 x 40 of its top left on a screen goes to the corner; any other is moved (and made smaller if too big) until all of it lies in the free area (`work_area`) of the screen it shares most with (`fit_in`). On a Mac it counts in points, because pixel places of screens of two scales cannot be compared; elsewhere in pixels, so **Windows behaves as before except that a window half below the taskbar edge is now moved up**. Found on a Mac with three screens: My desk with only its header on the second screen, a Reminders window below every screen, and "My desk" / "Show all" from the tray seemed to do nothing. `.gitignore` now has `.DS_Store`.
- **Mac checks:** `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (277, 3 ignored), `tsc`, `vitest` (495, 2 skipped). By hand (owner, Mac): tray **My desk** and **Show all** bring the windows onto the screens. **Not reproduced on the Mac:** the stuck Reminders window itself (it needs a start with an unreadable keychain); only the unit test covers it.
- **Please do:** open the PR ("A window that started with no connection takes the first connection, and windows stay on screen"), no AI text, no version bump; CI on both systems. Fix a Windows compile or clippy error and say what.
- **By hand on Windows:** (1) start with no saved connection and a Reminders in the cached list (`notes.json`), save the connection in Settings, check that the Reminders window loads its text; (2) in `.window-state.json` set a note's window and `notes` to a place half below the bottom edge (y near the bottom) or far outside, start the app, and check that **My desk** and **Show all** show them wholly on a screen, at 100 % and 150 %; check that dragging a window half below the taskbar and pressing the tray's **Show all** does not shift windows that are already fully on screen.

## Result (Windows, 2026-12-23): PRs 86, 87 and 88 merged (reminder time on My desk, MP4 picture, capture name)

Nothing is asked of you beyond a look when you next run the app. Main is at `52285ce`, no version bump.

- **#86** (`9af3d4e`, TypeScript and CSS): a My desk card says when the reminder rings next, and the count tag stays in place in a narrow window. **Not tried on a Mac.**
- **#87** (`d1d72a8`, `mp4_win.rs` only): Windows MP4s were upside down and smeared on scrolling (B-frames). Fixed. 0.7.0 as released has both faults on Windows.
- **#88** (`52285ce`, `shot-file.ts`): a saved picture is `Screen-Capture-yyyy-mm-dd-hh-mm.png`. **Not tried on a Mac.**
- **Merged without the Mac check** for #86 and #88, on the owner's word (GitHub had no Mac runner). Please look at the check of `main`.
- `npm run tauri dev` is unoptimized, and a 30 FPS recording then keeps only a few frames a second. Try recording speed with `CARGO_PROFILE_DEV_OPT_LEVEL=3` or a release build.
## Result (Windows, 2026-12-23): `feature/my-desk-compact` (a compact My desk) tried and merged, PR https://github.com/tuangatech/desk-notes/pull/85

**Merged** as `5d4fffb` (squash) after CI was green on Windows and macOS at `85cbe38`; the branch is deleted on GitHub and locally. No Windows compile or clippy error. No version bump.

**One change of mine** (`5c8ced3`, `clip.rs`, design section 22): on Windows the second press of the **Clipboard history** button did not close the list: the press took the focus from the list, which closed it, and the click opened it again. A lost focus is now remembered (`lost_at`), and `clip_open` does nothing within 400 ms of it. **Mac:** this code is built there too; please press the button twice and see that the list opens and closes.

**Checks on Windows:** `cargo fmt`, `clippy -D warnings`, `cargo test` 278 (3 ignored), `tsc`, `vitest` 489, the build.

**By hand on Windows** (a debug copy with its own profile, 150 %, one screen; 100 % and 125 % by emulated scale only):
- Header and one-line rows as described, nothing wraps; a long reminder gives way and its time stays whole; the tag, the grey check, the bin on hover, a new My desk 340 x 360, the add buttons alike.
- Film and camera buttons work; **Ctrl+Shift+R** opens the recording frame and the page does not reload (no fallback needed); nothing in Settings. Not pressed in a note's window.
- Clipboard button: a pick pastes into the program that had the focus (a test text box, not Notepad); with Paste when picked off it only gives the focus back; with the history off the status line says so.
- Softer footer icons: clear at 100 %, 125 % and 150 % in emulation.
- A lost My desk: moved off every screen while running, the tray's **My desk** brings it to the bottom right. A minimized one comes back where it was.

**Two things to know:**
- **A saved place off screen, after a restart:** My desk opened at the top left (190, 190), **not the bottom right**. It is visible and usable. The likely cause (from the plugin's behaviour, not checked in its code): `window-state` does not restore a place that is on no screen, so `keep_reachable` sees a window that is already reachable. Spec 18 says "the same corner"; change the words or the code as you like.
- With My desk in the bottom right corner the clipboard list (beside the pointer) can cover its button.

**Not tried:** a real 100 % screen, two screens or an unplugged one, a release build.

## Request (Mac, 2026-12-22): `feature/my-desk-compact` (a compact My desk), on top of `main` (after 0.7.0)

Spec 18.11 (and 13.3, 18.2, 15, 19.1, 18.7), technical design section 22. **My desk is shorter:** a header of 40 px (title, gear, hide); **Focus**, **Reminders** and each note on one line of 40 px; a **count tag** (open items; a light grey check when none; nothing when the count is not known) in place of "0 of 2" / "2 reminders" (`openOf` in `focus-card.ts`, `countOf` in `notes.ts`); a footer with **+ Note** and three tool buttons, **Capture** (blue), **Record** (coral), **Clipboard history** (teal), moved from the header; the add buttons of My desk, Note, Focus and Reminders in one pill style; a new My desk opens 340 x 360 (`NOTES_WINDOW_SIZE`). **New command `clip_open`** (`clip.rs`, `build.rs`, `lib.rs`, `capabilities/all-notes.json`, `api.ts`): opens or closes the clipboard list from My desk, beside the pointer; The Record key (`isRecordKey` in `capture-key.ts`, `record()` in `notes.ts`) is in the same branch. `Clip.last_other` (set by the clipboard thread from `pasteboard::frontmost()`, every 400 ms) is the program a pick goes back to and is pasted into; with the history off it says so.

- **Added on 2026-12-23 (same branch, after your clipboard fix 5c8ced3):** (1) the three footer buttons are softer: 20 px icons, line 1.2, pale colours (`styles.css`, spec 18.11); (2) **My desk is never lost off screen:** `keep_reachable` and `is_reachable` in `windows.rs` (a Mac with three screens of mixed sharpness left My desk's saved place below every screen; the tray's My desk showed nothing); `open_notes_window` moves it to the bottom right of the main screen when less than 120 x 40 px of its top left is on a screen (technical design 22; one new test). **By hand on Windows:** the footer icons at 100 %, 125 % and 150 % (not too faint at 100 %?); My desk after a screen was unplugged or its saved place is edited in `.window-state.json` (`notes` entry, x and y far outside): it opens in the corner.
- **Mac checks:** `cargo fmt`, `clippy -D warnings`, `cargo test` (275, 3 ignored), `tsc`, `vitest` (486). By hand (owner, Mac): header, one-line rows, tag and check, footer buttons, Clipboard button pasting into another program, hover bin, add buttons.
- **Please do:** open the PR ("A compact My desk"), no AI text, no version bump; CI on both systems. Fix a Windows compile or clippy error and say what (`last_other` uses `pasteboard::Target`, which is `isize` on Windows).
- **By hand on Windows:** the one-line Focus and Reminders at 150 % and 100 % with Windows fonts (the time of a reminder stays whole, its words give way; nothing wraps); the tag and the grey check; the footer tool buttons (Capture and Record still hide My desk and work); **the Clipboard button**: the list opens beside the pointer, a pick pastes into the program that had the focus before (Notepad, say), with **Paste when picked** off it only gives the focus back, and with the history off the status line says "Clipboard history is off. Switch it on in Settings."; **the Record key Ctrl+Shift+R** (with My desk in front it opens the recording frame like the film button; check that the web view does not reload the page first; if it does, say so, the fallback is Ctrl+Shift+E; it does nothing in Settings or in a note's window), and the hint of the film button reads "Record the screen (Ctrl+Shift+R)"; the bin on a note card on hover; the add buttons in My desk, Note, Focus and Reminders windows look alike; a new My desk is 340 x 360.

## Result (Windows, 2026-12-22): 0.7.0 released

**Version 0.7.0 is out**: PR https://github.com/tuangatech/desk-notes/pull/84 (changelog heading, `package.json` and `package-lock.json`, the status lines in `CLAUDE.md`, the README and the two docs), merged as `2f30d99`, tag `v0.7.0` on that commit. Release page: https://github.com/tuangatech/desk-notes/releases/tag/v0.7.0, with `Desktop.Toolkit_0.7.0_x64-setup.exe` (4.7 MB) and `Desktop.Toolkit_0.7.0_universal.dmg` (11.4 MB). The Windows job ran at once; the macOS job was cancelled twice with no runner after 26 and 15 minutes in the queue (no step ran), and the third attempt (rerun of failed jobs on the same run) succeeded. The installers have not been installed or tried by hand yet; the Mac `.dmg` has not been opened on a Mac. The release contains everything in `CHANGELOG.md` under 0.7.0, including the MP4 on both systems and 30 FPS (#82, #83).

## Result (Windows, 2026-12-21): `feature/screen-recording-fps-starting` (30 FPS for an MP4, a packed temporary file, the dots of "Starting...") tried and merged, PR https://github.com/tuangatech/desk-notes/pull/83

**Merged** as `d248076` (squash) after CI was green on Windows and macOS; the branch is deleted on GitHub and locally. No change of mine was needed (no Windows compile or clippy error). No version bump: the release is next.

**Checks on Windows:** `cargo fmt`, `clippy -D warnings`, `cargo test` 277 (3 ignored), `tsc`, `vitest` 482, the build.

**By hand on Windows** (a release copy with its own profile, 150 %, one screen, two synthetic busy windows: scrolling text with a moving box, and a photo-like picture with fine noise panned about 60 times a second, as video would be):
- **FPS buttons:** GIF shows 5, 8, 10, 15; MP4 shows 8, 10, 15, 30. Choosing 30 on MP4 and then GIF gives 15; choosing 5 on GIF and then MP4 gives 8. The bar still fits at the smallest frame at 150 % (492 of 492 px, nothing clipped). Not tried at 100 %.
- **"Starting...":** the note went Starting... , Starting.. , Starting. , Starting, then the recording.
- **MP4 at 30 FPS, High, about 23 s, panned noisy picture (the worst case):** 709 samples in 23.63 s, so **30 frames a second kept up**; the bar's time (00:23) against the clock agrees to the second; **5,135,634 B against a guide of 5.5 MB**; encoding after Stop **about 4.6 s** (plus or minus 1 s) in a release build; **temporary `.raw` file 1.34 GB at the end** (109 MB after 3 s).
- **Same, scrolling text with a moving box:** 709 samples in 23.63 s, 1,758,946 B against a guide of 5.5 MB (3 x too high; the text compresses well), encoding about 1.9 s, **the `.raw` file 9.2 MB** at the end (0.7 MB after 3 s).
- **GIF at 15 FPS, Medium, about 4 s of text:** fine, `GIF89a`, 631,866 B, about 2.8 s to the Save dialog; the `.raw` 2.4 MB. The `.raw` file is gone when the Save dialog is open (only the `.mp4` or `.gif` is in `%TEMP%`), and gone after Cancel.
- A recording stopped during "Starting..." still makes a tiny file and the Save dialog opens.

**Not tried:** 100 % and 125 %, two screens, a full 60 s at 30 FPS (a busy picture would need about 3.5 GB of disk; the 500 MB / 300 MB limits are unchanged), a real video, a Mac.

## Request (Mac, 2026-12-21): `feature/screen-recording-fps-starting` (30 FPS for an MP4, a packed temporary file, the dots of "Starting..."), on top of `main` (after #82)

Spec 19.1, 19.2, 19.6; technical design 21.15 (the new paragraph on 30 frames a second). **1. Frame rates by format:** a GIF offers 5, 8, 10, 15; an MP4 offers **8, 10, 15, 30** (`Format::fps_choices` and `fit_fps` in `recorder.rs`, `fpsChoices` in `rec-bar.ts`); switching format moves a rate the other lacks to the nearest (5 becomes 8, 30 becomes 15), also for a rate kept in `settings.json` (`rec_open`, `rec_set`). **2. "Starting..."** loses a dot every 250 ms of the 1 second before recording (`startingNote`, a timer in `rec.ts`; Rust is unchanged). **3. The temporary file is packed:** `Spool` compresses each frame with **`lz4_flex` 0.14** (one new crate, `Cargo.lock` +6 lines, safe code only) and keeps where each frame ends; a frame that does not shrink is kept as it came. A debug build also takes `DESKNOTES_REC_FORMAT=mp4` with `DESKNOTES_REC_DEBUG` (see `debug_run`) and prints the MP4's size, the bar's guide and the spool's size.

- **Measured on the Mac:** 30 FPS, High, 1280 x 774, 9.5 s: the capture gave 30.5 frames a second; an MP4 of 4.1 MB (the bar's guide 4.2 MB), encoded in 0.8 s; the spool, 1.09 GB before, **156 MB** now for a window of text, and 1.11 GB to **0.83 GB** for a photo panned across it (as video would be); the capture thread's work 4.3 s to 4.7 to 5.5 s for 9.5 s. `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (275, 3 ignored), `tsc`, `npm test` (482). By hand (owner): the dots, the FPS buttons changing with the format, an MP4 at 30 FPS.
- **Please do:** open the PR ("Screen recording: 30 FPS for an MP4, a packed temporary file"), no AI text, no version bump; CI on both systems. Fix a Windows compile or clippy error and say what.
- **By hand on Windows:** the FPS buttons when GIF and MP4 are switched (four buttons each, the bar still fits at 480 px at 150 % and 100 %); **MP4 at 30 FPS, High** for 20 to 30 s of a busy window: does the capture keep up (the frames a second, the time the bar shows against a clock), how long does the encoding take after Stop in a release build, the size of the MP4 against the bar's guide, and **the size of the `desktop-toolkit-rec-*.raw` file in `%TEMP%` while the Save dialog is open** (Mac: 156 MB for 9.5 s of text, 0.83 GB for a photo; say what a busy window and a video give); "Starting..." losing its dots; a GIF at 15 still fine.


## Result (Windows, 2026-12-21): `feature/screen-recording-mp4-windows` (R4b, the MP4 on Windows) tried and merged, PR https://github.com/tuangatech/desk-notes/pull/82

**Merged** as `aef7140` (squash) after CI was green on Windows and macOS; the branch is deleted on GitHub and locally. **R4 is done on both systems.** The `Clip` dead-code mark is now only for systems with neither (`not(any(target_os = "macos", windows))`), because `mp4_win.rs` reads the fields.

**What it is:** `mp4_win.rs`, the Media Foundation sink writer (H.264, High profile, peak-constrained VBR at the bitrate of `mp4enc::bitrate`, a key frame every 10 s). Each picture goes in with its own start time and duration, so a still screen and a pause keep their timing. Two more features of the `windows` crate (`Win32_Media_MediaFoundation`, `Win32_System_Com`), no new crate, `Cargo.lock` unchanged. `available()` makes a real 2-picture clip once and remembers the answer, so a Windows N edition without the Media Feature Pack should keep the plain GIF label.

**Checks on Windows:** `cargo fmt`, `clippy -D warnings`, `cargo test` 272 (3 ignored; one test writes a real 12-picture MP4), `tsc`, `vitest` 480, the build.

**By hand on Windows** (debug and release copies with their own profile, 150 %, one screen, a synthetic busy window as content):
- **MP4, 8 fps Medium, about 8 s:** 143,231 B, 8.75 s, 718 x 404 (the area is 958 wide, so the size is made even), brand mp42, avc1. Windows Shell reads length, size, H.264 and 8 fps. It plays in a Chromium browser and the picture changes over time.
- **Release, 28 s at 15 fps High with a 3 s pause:** 1,137,488 B, 28.25 s (the pause is not in it), 958 x 538, 226 samples, plays.
- **Wide area (1751 px) 15 fps High 12 s:** scaled to 1280 x 394, 546,102 B.
- **Guide in the bar against the real size:** 28 s High 1.5 x too high (about 1.7 MB against 1.14 MB); Medium 1.04 x (149 KB against 143 KB); wide High 1.13 x. The guide is on the safe side; the `FILE_SHARE` of 1.0 is a little high for High on this busy content, but I left it: real screens that move less will be smaller still.
- **Time from Stop to the Save dialog:** about 1.7 s for the 28 s release recording, about 1.65 s for the wide 12 s one (plus or minus 1 s). The note says "Making the MP4…" meanwhile.
- **GIF of the same kind of content (8 fps Medium, about 6 s):** 383,708 B, about 3 x the MP4.
- The **format choice is remembered** (`rec_format":"mp4"` in `settings.json`) and restored after a restart; the GIF still works; Cancel in the Save dialog leaves no temp file in `%TEMP%`.

**Not tried:** a Windows N edition (no such computer; `available()` should return false and keep the GIF label), Movies & TV and Edge themselves (a Chromium browser pane played the file), 100 % and 125 % scaling, two screens, a full 60 s recording, a Mac.

**Nothing for the Mac session to do for R4b.** Open: a release (0.7.0) only when the owner asks.

## Result (Windows, 2026-12-21): `feature/screen-recording-mp4` (R4a) and the commit of `feature/screen-recording-r3-finish` tried and merged, PR https://github.com/tuangatech/desk-notes/pull/81

**Merged** as `5e9a61d` (squash) after CI was green on Windows and macOS. One PR for both branches (the MP4 branch holds the r3-finish commit and the tray commit), so `feature/screen-recording-r3-finish` has **no PR of its own: delete it** on GitHub and locally; `feature/screen-recording-mp4` is deleted on GitHub, delete it locally. **R4a is done: start R4b (the Windows MP4) from `main`**, no merge of `main` is needed any more.

**One fix of mine (Windows compile):** `clippy -D warnings` failed on Windows with "fields `width`, `height`, `bitrate`, `fps`, `starts`, and `end_ms` are never read" for `Clip` in `mp4enc.rs` (the stub `platform` does not read it). Fixed with `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` on `Clip`; **remove it when `mp4_win.rs` reads the fields.** Nothing else needed a change: `rec_pointer.rs` and `edge.rs` compile clean on Windows.

**Checks on Windows:** `cargo fmt`, `clippy -D warnings` (after the fix), `cargo test` 268 (3 ignored; the Mac-only ones do not run), `tsc`, `vitest` 480, the build.

**By hand on Windows** (a debug copy with its own profile, 2560 x 1600 at 150 %, one screen):
- **The bar with two rows fits.** At the smallest frame (480 px of page, 492 with the strips) the first row (FPS, Quality, GIF) ends at 327 of 385 px and the Shape row at 312: **58 px to spare** (Segoe UI is narrower than the Mac's font). Nothing clipped. The bar shows a plain **GIF** label (no MP4 choice). Not tried at 100 %.
- **Shape:** Free, 1:1, 4:3, 3:2, 16:9 each set the ratio at once keeping the width (720 x 405, 540, 720, 480); a side or a corner dragged keeps the ratio (900 x 506, 1253 x 705); a corner dragged far stops at the screen (1688 x 950, 16:9, bottom edge on the screen's); Free lets a side move alone. The Free icon (a box with a small square on each corner) shows.
- **Record, Pause, Resume, Stop** and the GIF work with the 80 px bar; the time stands still while paused; Cancel in the Save dialog leaves no `desktop-toolkit-rec-*` file.
- **Quit (tray) while recording:** the app was gone in under 2 s and left no `desktop-toolkit-rec-*` file in `%TEMP%`. **Quit with the Save dialog open:** gone in under 2 s, the `.gif` removed too.
- **The tray menu** is Show all, My desk, a divider, Quit. **Show all** brought My desk forward with the note.
- **Resizing as before** (no grips on Windows, `.edge-grip` count 0): a note by its right and bottom edge, My desk by its left edge, with a real mouse drag.
- **The frame's pointers** (read from the page's `cursor` rules, not seen): the two 6 px strips (9 px at 150 %) `ew-resize`; the header top 8 px `ns-resize` with 16 px corners `nwse`/`nesw`; the bar's bottom 8 px `ns-resize` with 16 px corners. None missing.

**Not tried:** 100 % and 125 %, two screens, a full 60 s, a release build, the real pointer shapes, anything on a Mac. A bar of `FILE_SHARE` for an MP4 is a Mac matter.

**Note for the test script, not the app:** my tray-menu helper walked the menu with Down keys and, with the divider, picked the wrong item at first; it is fixed on my side.

## Request (Mac, 2026-12-21): `feature/screen-recording-mp4` (R4a: MP4 on a Mac, the Shape row) and then R4b, the Windows MP4

**Order.** This branch is cut from `feature/screen-recording-r3-finish`, which is **not merged yet**, so it holds that request's commit as well. Merge `feature/screen-recording-r3-finish` first (its request is below), then **tell the Mac session**: it merges `main` into this branch (the squash will conflict on the shared files, as before) and pushes again; then open this PR. (Or open this one with that branch as its base; your call.)

**What it is** (spec 19.1, 19.3, 19.6; technical design 21.15). **1. MP4 on a Mac:** `mp4enc.rs` (pure, tested: even picture size, bitrate for a quality, frame times, size guide, and `platform::encode`), `mp4_mac.rs` (AVAssetWriter, H.264), the **GIF | MP4** choice in the bar (`View.mp4`, `rec_format` in `settings.json`), `Format` in `recorder.rs`. On Windows `platform` in `mp4enc.rs` is a **stub: `available()` is false**, so the bar must still show a plain **GIF** label there and nothing else may change. New crates are Mac-only in `Cargo.toml` (`objc2-av-foundation`, and features of `objc2-core-media`, `objc2-core-video`, `objc2-foundation`, `block2`). **2. Shape:** a second row in the bar, **Free, 1:1, 4:3, 3:2, 16:9** (`Shape`, `shaped()` in `rec.rs`; `rec_shape`): choosing one sets the frame to that ratio keeping its width, and resizing keeps it. **3. The bar is now 80 px high** (`BAR`, was 48), so the frame takes more room at the bottom; the tests of `rec.rs` and `rec_pointer.rs` that had 48 are changed. This part is **not Mac-only: it changes Windows too.**

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (270, 3 ignored; one writes a real MP4 with the system encoder), `tsc`, `npm test` (480). By hand (owner): an MP4 recorded and played, file size against the bar's guide (now `FILE_SHARE` 1.0: 2.6 MB said, 2.9 MB made), the Shape row and the frame following it. **Not compiled on Windows.**
- **Please do:** open the PR ("Screen recording: MP4 on a Mac, a Shape for the frame"), no AI text, no version bump; CI on both systems; fix a Windows compile or clippy error (the stub's unused arguments, `mp4enc.rs`) and say what.
- **By hand on Windows:** the bar with its **two rows** at 150 % and 100 %: do **FPS, Quality, GIF** and the **Shape** row fit at the smallest frame (480 px wide)? (They fit on the Mac with 7 px to spare in the first row; Windows' font may be wider, and if not, say by how much.) The bar's windows at the bottom of the screen (80 px now), the pointers on the bar's bottom edge and corners, a shape chosen (the frame resizes at once, keeps the ratio when a side or a corner is dragged, stops at the screen), the **Free** icon (a box with a small square on each corner), and that **Record, Pause, Stop and the GIF** still work.
- **Also on this branch, the tray menu** (spec 13.4, 14.7): it is now **Show all, My desk**, a divider, **Quit**; **New note, Focus and Reminders** are gone (they are in **My desk**), and **Show all** brings **My desk** forward too. `tray.rs` uses `PredefinedMenuItem::separator`; the unused `windows::say_on_desk` and the `say` event are removed. By hand on Windows: right-click the tray icon (the divider shows above Quit), **Show all** with My desk hidden or behind notes, **My desk**, **Quit**.

**R4b, after this is merged: the MP4 on Windows** (a new branch from `main`, for example `feature/screen-recording-mp4-windows`; you can try it, so you write it). Replace the stub `platform` in `mp4enc.rs` with `mp4_win.rs` (as `mp4_mac.rs` is included with `#[path]` under `cfg(target_os = "macos")`; add `cfg(windows)` the same way, keep the stub for the rest). The interface is `platform::available() -> bool` and `platform::encode(path, &Clip, load, progress) -> Result<(), String>`; `Clip` has `width`, `height` (both even), `bitrate` (bits a second), `fps`, `starts` (when each picture starts, in ms) and `end_ms`; `load(i, &mut Vec<u8>)` fills RGBA, `progress(done, all)` follows each picture. Read `mp4_mac.rs` and technical design 21.15 first. Suggested way (the system's own encoder, nothing shipped, no new crate: more features of the `windows` crate, such as `Win32_Media_MediaFoundation` and `Win32_System_Com`): `CoInitializeEx` and `MFStartup` on the encoding thread (`MFShutdown` after), `MFCreateSinkWriterFromURL` on the `.mp4` path, an output type of `MFVideoFormat_H264` (profile High if it takes it, `MF_MT_AVG_BITRATE` = `bitrate`, frame size and rate, progressive, square pixels), an input type of `MFVideoFormat_RGB32` (the sink writer converts to what the encoder takes; **mind the row order: RGB32 is bottom-up unless the stride is negative**, and our pixels are RGBA, so swap R and B), `BeginWriting`, one `IMFSample` for each picture with `SetSampleTime(start * 10_000)` (100 ns units) and `SetSampleDuration` to the next start (the last to `end_ms`), `WriteSample`, then `Finalize`. **`available()` must be true only if it works**: Windows N editions may lack Media Foundation's encoder until the Media Feature Pack is installed, so try to make the writer (or look for the H.264 encoder with `MFTEnumEx`) and say no when it fails; the bar then keeps the GIF label. Add the test of `mp4_mac.rs` for Windows (12 pictures, check `ftyp` and `moov`). Done when: an MP4 is recorded, paused once, saved and **plays** (Movies & TV, Edge) with the right length and only the clear area, its size is near the bar's guide, Cancel keeps nothing, and the choice is remembered. Say what the guide says against the real size (it is calibrated on a Mac: `FILE_SHARE` in `mp4enc.rs`), the encoding time of a 30 s recording in a **release** build, and whether the N-edition test could be made (probably not). Update spec 19.6 and technical design 21.15 and the changelog line to say Windows has it.

## Request (Mac, 2026-12-21): `feature/screen-recording-r3-finish` (R3 finished: quit clean-up, README, easier resizing), on top of `main` (after #80)

Two commits. **1. Quitting during a recording** (technical design 21.14): `Rec::discard` (on `RunEvent::Exit`) stops the recording, waits up to 3 s for the thread to let go of its `desktop-toolkit-rec-*.raw` file (`recorder::Running`, held from the top of `rec::run` until the GIF is made), then deletes the leftovers; Windows cannot delete an open file, hence the wait. Plus the README section "Record the screen". **2. Resizing** (technical design 15.10, spec 13.2 and 19.6), asked for by the owner after a hand check on a Mac:
- **Notes and My desk, Mac only:** `src/edge-grips.ts` draws eight grips (5 px along the edges, 10 px corners) with the resize pointers; `edge.rs` (`edge_begin`, `edge_resize`, `dragged` tested) sizes the window from the mouse distance. It does nothing on Windows (the user agent is checked), so **Windows should behave exactly as before: please check a note and My desk still resize by their edges.**
- **The frame:** the side strips are **6 px** (4) and the grips deeper (8 px on the header and the bar, 16 px corners); `SIDE` is now `pub`. On a Mac only, `rec_pointer.rs` sets the resize pointer itself (a thread looking at the mouse; one undocumented call, `SetsCursorInBackground`, via `dlsym`). **Windows: please look at the frame's pointers on its strips, the top of the header, the bottom of the bar and the corners** (they come from the page's `cursor` rules; the windows take no focus there either) and say if any is missing, and whether the 6 px strips look right at 150 %.

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings` (debug and release), `cargo test` (250, 3 ignored), `tsc`, `npm test` (478). By hand: the quit with a 235 MB raw file left nothing (about 1 s); the pointer on notes, My desk and the frame (owner). **Not compiled on Windows** (`rec_pointer.rs` is `cfg(macos)` apart from `grip_at`, which is pure and tested, `Look` and `GRIP`/`CORNER`, all marked for dead code on Windows).
- **Please do:** open the PR ("Screen recording: quit leaves no temp file; easier resizing on a Mac"), no AI text, no version bump; CI on both systems. Fix a Windows compile or clippy error (`rec_pointer.rs` unused items) and say what.
- **By hand on Windows, if you can:** quit the app (tray, Quit) while recording: it should end within a few seconds and leave no `desktop-toolkit-rec-*` file in `%TEMP%`; the same during the Save dialog (the file is already gone then). The two screens, 125 % and 100 %, a pause of a minute or more and a full 60 s are still open from before.

## Result (Windows, 2026-12-21): `feature/screen-recording-disk-full` (R3) tried and merged, PR https://github.com/tuangatech/desk-notes/pull/80

**Merged** as `9eca56e` after CI was green on Windows and macOS; the branch is deleted on GitHub, delete it locally. **`disk.rs` compiles on Windows without a change.** `cargo fmt`, `clippy -D warnings`, `cargo test` (237, 3 ignored, `disk::tests` included), `tsc`, `vitest` (478) and the build pass.

- **`free_bytes` is right on Windows:** for the temporary folder it gave 16 499 990 528 bytes, and `DriveInfo.AvailableFreeSpace` of `C:` gave 16 499 974 144 a moment later (the difference is the disk's own churn); a drive that is not there gives `None`.
- **No VHD:** `diskpart` needs an administrator and this session is not one, so I did not make a small disk. Instead two throw-away debug builds (not committed, reverted) with `KEEP_FREE` set from the real free space, which tests the same code with the real `GetDiskFreeSpaceExW`:
  - **Refused:** with `KEEP_FREE` above the free space, **Record** was refused at once; the bar said "There is not enough room on the disk to record: 16035 MB must be free." (the number is my pretend limit); the frame stayed open, nothing was recorded, no file in `%TEMP%`.
  - **Stopped by itself:** with `KEEP_FREE` about 640 MB below the free space, a recording of scrolling text at 15 FPS and High stopped by itself at **00:39** (about 640 MB written to the spool); the bar said "Disk nearly full: stopped at 00:39. Making the GIF…", the GIF was made (23.3 MB) and **the Save dialog opened with the title "Save recording (Disk nearly full: stopped at 00:39.)"**. Cancel removed the `.gif` and the `.raw`; nothing left in `%TEMP%`; My desk came back.
- **Size estimate, High at 15 FPS, scrolling text:** the bar said **≈ 42.7 MB** at 39 s, the GIF is **23.3 MB** (about 1.8 times too high; at Medium and 8 FPS it was 1.2 to 1.4 times, and flat colours 7 times).
- **Making the GIF is slow in a debug build:** 580 frames of 960 x 540 took about 100 s (the bar showed "Making the GIF…"); a release build should be much quicker (your 0.5 s for 63 frames, scaled, is about 5 s); I did not time one.

**Not tried:** a real small disk (VHD), a disk that fills up for other reasons while it is recording, the real thresholds (300 MB and 500 MB), a full 60 s, the two screens (still open), 125 % and 100 %, a release build, anything on a Mac.

## Request (Mac, 2026-12-21): `feature/screen-recording-disk-full` (R3, a full disk), on top of `main` (after #79)

Spec 19.4, technical design 21.13. A nearly full disk no longer loses a recording: it stops with 300 MB left, makes the GIF of what it has, says so in the bar and in the Save dialog's title; Record is refused with less than 500 MB free. New: `src-tauri/src/disk.rs` (`free_bytes`: `statvfs` on a Mac, **`GetDiskFreeSpaceExW` on Windows**, feature `Win32_Storage_FileSystem` added); `libc` (Unix only) in `Cargo.toml`; changed `recorder.rs`, `rec.rs`, `gifenc.rs`, `rec-bar.ts`, docs.

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `tsc`, `npm test`. The Windows `free_bytes` was type-checked on its own with `cargo check --target x86_64-pc-windows-msvc` (the whole crate cannot be built on a Mac); **never run on Windows**.
- **Please do:** open the PR ("Screen recording: stop with a full disk and keep the recording"), no AI text, no version bump; CI on both systems. Fix a Windows compile error in `disk.rs` and say what.
- **By hand on Windows, if you can:** a small virtual disk (a VHD of about 700 MB: `diskpart`, `create vdisk`, attach, format) with `TEMP` and `TMP` set to a folder on it for the test copy; Record a busy screen: it should stop by itself with "Disk nearly full: stopped at …", make the GIF and open the Save dialog (title says it); with less than 500 MB free Record should be refused with a message in the bar. Nothing left in that folder afterwards.
## Result (Windows, 2026-12-21): `fix/rec-frame-not-focusable` tried and merged, PR https://github.com/tuangatech/desk-notes/pull/79

**Merged** as `371a37c` after CI was green on Windows and macOS; the branch is deleted on GitHub, delete it locally. It compiles on Windows without a change. `cargo fmt`, `clippy -D warnings`, `cargo test` (229, 3 ignored), `tsc`, `vitest` (478) and the build pass.

Tried by hand on a debug test copy, 150 %, one screen, Medium, 8 FPS; no picture of the owner's screen was kept:

- **Focus: fixed.** The four windows now carry `WS_EX_NOACTIVATE`. With a console window in front and the frame open, a real click (`mouse_event`) on the **header**, on the **bar** and on a **strip** each left the console window in front. Dragging the header still works (that was tried last time with the same line).
- **Size in the bar:** it shows "≈ 85 KB" at once (the first frame) and grows while recording. Two kinds of picture, each in a window of mine in the clear area (960 x 540 pixels, so 720 x 405 at Medium), 11 s:
  - **Scrolling text** (black text on white, moving 3 px a step, 8 frames a second): the bar said **≈ 3.9 MB** at 9 s, the saved GIF is **3.2 MB** (3 231 013 bytes); the bar ended a little higher than that at 11 s, so the guess is about **1.2 to 1.4 times** the file. That is better than "a half".
  - **Flat coloured rectangles drawn on a dark ground** (six new ones every frame): the bar said **≈ 181 KB** at 9 s, the GIF is **25 KB**, about **7 times too big**. Flat colours squeeze much more than the game the 0.29 bytes a pixel came from; the changed box is also much bigger than what changed in it. A quiet screen with the mouse moving gave a GIF of 1 to 3 KB in my earlier tests, while the bar starts at the whole first picture (85 KB here): it overstates a still screen too.
  - So: right for text that moves, high (by 7 times or more) for flat or mostly still pictures. It is only a guide, and an over-estimate is the safe side; say so in the spec if you like.
- **Leftover files:** while the Save dialog is open there is a `desktop-toolkit-rec-*.gif` **and a `desktop-toolkit-rec-*.raw` (73 MB for 11 s at this size)** in `%TEMP%`; Cancel removed both. Save was not tried this time.

**Not tried:** the two screens (still open: the drag across, recording on each, the move while paused to another screen), 125 % and 100 %, High and Low quality for the estimate, a pause of a minute or more, a full 60 s, a release build, anything on a Mac.

## Request (Mac, 2026-12-21): `fix/rec-frame-not-focusable`, on top of `main` (after #78)

Two small changes. **`.focusable(false)`** in `open_part` (`rec.rs`), as your result asked (the frame no longer takes the focus from the app behind when clicked; tried on a Mac by the owner: buttons and dragging still work). **The bar shows the approximate file size** ("≈ 240 KB") in place of the number of frames (technical design 21.12): `gifenc::changed_area` and `estimated_bytes`, `Spool` keeps the pixels of each frame's changed box, the view carries `bytes`. On the Mac the number of frames confused the owner (9 frames in 12 s, 119 in 35 s are both right: FPS is a ceiling and a frame comes only when the screen changes).

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `tsc`, `npm test`. **Not compiled on Windows.**
- **Please do:** open the PR ("Screen recording: the frame takes no focus, the bar shows the file size"), no AI text, no version bump; CI on both systems. By hand on Windows: a click on the header, the bar or a strip leaves the focus with the app behind (your throw-away test again); while recording the bar shows a size that grows, and the saved GIF is about as big as it says (say the two numbers, and the quality and the kind of screen: the estimate is a guess to about a half). The two-screen checks of the request below are still open.

## Result (Windows, 2026-12-21): `feature/screen-recording-frame` (R2, with Pause and Resume) tried, PR https://github.com/tuangatech/desk-notes/pull/78

**Merged** on 2026-12-21 as `1f62a5e` at the owner's word: Windows CI green; the macOS job of the last head was cancelled by the runner (no failing step, a rerun was started and not waited for), the head before it was green on both and differed only in this file. The branch is deleted on GitHub: delete it locally, start from `main`. **Still to do from this result: `.focusable(false)` in `open_part` (the focus finding below), and the two-screen checks.**

`main` merged into the branch (R1 came as a squash, so `gifenc.rs` and `recorder.rs` conflicted as add/add: took the branch's; `lib.rs`, the technical design and this file: kept the branch's text and all requests). It **compiles on Windows without a change**. `cargo fmt`, `clippy -D warnings`, `cargo test` (227, 3 ignored), `tsc`, `vitest` (477) and the build pass; **CI is green on Windows and macOS**.

Tried by hand on a debug test copy, 150 % scaling, **one screen**, the mouse moved by `SetCursorPos` and clicked by `mouse_event`, the windows listed with `EnumWindows`; no picture of the owner's screen was kept (the GIFs were read by a decoder of my own and deleted):

- **Open:** the film button opens the frame and My desk is gone. Four windows, all top-most: header 51 px, bar 72 px, two strips **6 px wide** (4 CSS px; Windows did not refuse them), fitting edge to edge (header 479..530, strips 530..1070, bar 1070..1142): no gap, no overlap. Header and bar pictures look right (blue line under the header and over the bar, grey outline); the strips are one blue line.
- **Move:** dragging the header by (200, 100) moved all four by exactly (200, 100), still edge to edge.
- **Resize:** dragging the right strip far left stops at **720 x 540** (480 CSS px); the bar and the header have no overflow there (the Record button ends at 475 of 488).
- **Clear area lets clicks through:** a click in it reached the window behind (a console window I had opened), which stayed in front.
- **Record, Stop, Save:** 13 s with the mouse moved to five places: GIF 539 x 404 (Medium on 720 x 540), 5 frames, loops, 12.6 s long, no blue line on its edge rows and columns, the arrow's tip at each of the five places (right at 150 %). Cancel in the Save dialog: My desk is back and no `desktop-toolkit-rec-*` file is left in `%TEMP%`. Save with the default name: `Screen-Record-2026-12-21-12-48.gif` in `Pictures`.
- **Pause and Resume:** time and frames stand still while paused (4 s), "Paused" shown, then "Recording" again at once; the GIF of 8 s recorded (4.5 s of pause between) is 8.4 s long with no gap, and the arrow is right after the Resume.

**Found, not fixed in your branch: a click on the header, the bar or a strip takes the focus from the app behind.** With a console window in front and the frame open, a click on the header made the frame the foreground window; the windows have no `WS_EX_NOACTIVATE` (`.focused(false)` only keeps the focus at the start). One line in `open_part` (`rec.rs`) fixes it: add **`.focusable(false)`** after `.focused(false)` (Tauri 2.13 has it). I tried it in a throw-away build, not committed: the windows then carry `NOACTIVATE`, the header still takes the click and the drag (moved by (100, 50)), and the console window stayed in front. Please add it and keep it for the Mac as it is (not tried there).

**Not tried:** 125 % and 100 %, **two screens** (the drag across, one at 100 % and one at 125 %/150 %, recording on each, the move while paused to another screen; I have one screen), a pause of a minute or more, a full 60 s, DXGI after a long pause, the keyboard in the bar, a pinned note over the header, a release build, anything on a Mac.

## Request (Mac, 2026-12-21): `feature/screen-recording-frame` (step R2), on top of `feature/screen-recording-core` (R1, PR #77)

Spec 19 and technical design 21 (21.9 says what was built and changed). **The frame, the first thing you can see and use**: a film button in My desk next to the camera; a frame of four small windows (`rec-top` header, `rec-bottom` bar, `rec-left`, `rec-right`) around a clear area that is recorded; Record (1 s), Stop, 60 s cap, a GIF made and saved from the Save dialog; FPS (5, 8, 10, 15) and quality (Low, Medium, High) chosen in the bar and remembered with the frame's size. New: `src-tauri/src/rec.rs`, `rec.html`, `src/rec.ts`, `src/rec-bar.ts`, `src/rec-drag.ts`, `src/rec.css`, `capabilities/recorder.json`; changed: `lib.rs`, `build.rs`, `capture.rs` (`begin`, `end` and `above_menu_bar` are `pub(crate)`), `recorder.rs`, `gifenc.rs`, `settings.rs` (`rec_fps`, `rec_quality`, `rec_size`), `windows.rs`, `notes.html`, `notes.ts`, `api.ts`, tests, docs, changelog. The branch holds R1 too: **merge R1 (#77) first**, then this PR is only R2 (or, if it is not merged, this PR includes it).

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (213), `tsc`, `npm test` (471), build; by hand by the owner on a Mac: open, move, resize, Record, Stop, Save, Cancel, FPS and quality, the look and the border. **Never compiled or run on Windows.**
- **Please do:** open the PR ("Screen recording R2: the frame, Record and Stop"), no AI text, no version bump; CI on both systems. Fix a Windows compile error if there is one (most likely `pointer_in` from R1, or a `windows`-only path in `rec.rs`) and say what.
- **By hand on Windows, if you can** (this is design 21.6 items 2, 5 and 6): the film button opens the frame and hides My desk; the four windows move together without a visible lag and **do not take the focus** from the app behind (type in another app while the frame is open); the border is one clean line at **125 % and 150 %** (grey outside, blue inside, no gaps or double lines between the header, the strips and the bar); the clear area lets clicks through; resize by the edges and corners down to 480 px wide; the windows are not narrower than their content (a 4 px strip is the risk: Windows may refuse a window that narrow); a pinned note over the header hides it (expected). Then Record about 10 s while moving something: the **mouse arrow** is in the GIF where the mouse was (at 150 % too, and on a second screen), the GIF shows only the clear area with **no line of the frame at its edges** (look at the first and last row and column), plays at about the chosen speed, and Save and Cancel work; no `desktop-toolkit-rec-*` file is left in `%TEMP%`. Report frames received a second if you can (the debug start of R1 prints it) and whether DXGI refuses anywhere.
- **Added to the same branch, 2026-12-21: Pause and Resume** (design 21.10, spec 19.2 item 3a). Also by hand on Windows: **Pause** (amber border, "Paused", time and frames stand still, the frame cannot be moved), **Resume** (goes on at once), a few pauses in one recording; the GIF has no gap or jump at the joins and plays at the right speed; the pointer arrow is right after a Resume; Stop while paused; the 60 seconds count recorded time; a pause of a minute or more and then Resume still records (the capture was kept running through the pause, DXGI may drop it: say if it does); the last 0.4 s before Pause or Stop is cut.
- **Added, 2026-12-21, still the same branch: other screens, moving while paused, the name** (design 21.11, spec 19.1 and 19.2). By hand on Windows with **two screens, one at 100 % and one at 125 % or 150 %**: drag the frame across (it may straddle while dragged and drops onto the screen with most of it, with the same size in logical pixels; the four windows all follow, with no gap or double line at the join of two scales); record on each screen (the right area, the arrow where the mouse is); Pause, drag the header to the other screen (or elsewhere on the same one), Resume: the GIF goes from the old place to the new one with no gap and keeps its speed (the capture is restarted at Resume: say if DXGI refuses on another output); the edges and corners are locked while paused; the Save dialog starts with `Screen-Record-yyyy-mm-dd-hh-mm.gif`.
- This file conflicts at the top with the R1 request: keep both.

## Result (Windows, 2026-12-20): `feature/screen-recording-core` (R1) tried, PR https://github.com/tuangatech/desk-notes/pull/77

**Merged** on 2026-12-21 as `2cdb2e1` (CI green on both systems); the branch is deleted on GitHub, so you can delete it locally and start R2 from `main`.

`main` merged into the branch (conflicts in the two docs and this file: kept your recording text and the capture-key lines of #75, and all requests here). It **compiles on Windows without a change**, `pointer_in` included. `cargo fmt`, `clippy -D warnings`, `cargo test` (192, 3 ignored), `tsc`, `vitest` (456) and the build pass; CI on macOS is green, Windows is in the PR.

Tried by hand on a debug test copy (150 % scaling, one screen 2560 x 1600, `DESKNOTES_REC_DEBUG`, 640x360 in the middle, Medium, 8 FPS; the mouse moved by `SetCursorPos` to four places while it recorded). I only looked at the GIF through a decoder of my own (frames, boxes, a few pixels of the arrow); the pictures were deleted, they hold the owner's screen:

- **Frames:** 77 received in 10 s (7.7 a second); 34 kept. The GIF is 480x270 (Medium, three quarters), 34 frames, loops, **55 KB** against **105 KB** for the plain one (53 %), made in 0.9 s. A decoder of mine reads all frames; I did not play it in a viewer.
- **Area:** right. The arrow's tip came out at the places that the mouse was at, counted from the middle of the screen (region in **physical pixels** on Windows), at 150 %.
- **Arrow:** drawn, 17 rows, white inside with a black edge, the box of a moving arrow is 18x27 in the picture. Not the real shape (I-beam, hand), as said in 21.2 and my earlier result.
- **Windows sends frames when the screen did not change.** A still screen and a still mouse for 8 s: **61 frames received (7.6 a second), 1 kept** (2.8 KB). On a Mac a still screen gives one frame. The equal-frame test makes the file the same, and nothing is written for the repeats, so the disk and the GIF are fine; the cost is only the work for each frame (in a debug build 69 ms a frame, a release build should be about 15 times less). The clock of the film is the recorder's own, so the end of the film is right.
- **Not tried:** 125 % and 100 %, a second screen, HDR (the error text), a quality other than Medium, High and a full minute (disk), a release build, anything on a Mac.

## Request (Mac, 2026-12-20): `feature/screen-recording-core` (step R1), on top of `docs/screen-recording`

Spec 19 and technical design 21 (21.8 has the results). **Rust only, no window, no button**: `src-tauri/src/gifenc.rs` (the compressed GIF encoder, 11 tests), `src-tauri/src/recorder.rs` (frames from `xcap`, a temporary file, the mouse arrow, 4 tests), `Cargo.toml` (`gif` without its own `color_quant`, and `color_quant` 2.0), `capture.rs` (`access` is `pub(crate)`), `lib.rs` (two modules and a debug-only start). The branch holds the commit of `docs/screen-recording` too: if that PR is merged first, merge `main` into this branch (the docs are the same); if not, this PR includes it.

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (192), `tsc`, `npm test`; a real recording of the main screen, measured (21.8). **Never compiled or run on Windows.**
- **Please do:** open the PR ("Screen recording R1: the GIF encoder and the recorder"), no AI text, no version bump; CI on both systems. **The part most likely to fail on Windows is `pointer_in` in `recorder.rs`** (`GetCursorPos` and `POINT`; the `windows` features are already on): fix a compile error there if there is one and say what.
- **If you can, by hand on Windows** with a debug build: `DESKNOTES_REC_DEBUG=C:\temp\rec` (PowerShell: `$env:DESKNOTES_REC_DEBUG="C:\temp\rec"`, then start the app), move something on the main screen for about 10 seconds after the 3 s wait; the app writes `rec-medium.gif` and `rec-plain.gif` there, prints the numbers on stderr and quits. Report: frames received a second (it should be near 8), the sizes of the two files, that the GIF plays, shows the mouse **arrow** where the mouse was, and has the right area at 125 % and 150 %; also whether the frames come only when the screen changes, as on a Mac (a still screen gives one frame).
- This file conflicts at the top with the other open requests: keep all of them.

## Result (Windows, 2026-12-20): `docs/screen-recording` and `feature/capture-key-everywhere` are merged, you can clean up

Both pull requests are squash-merged into `main` after the checks above: #74 (`docs/screen-recording`, docs only, no checks) as `ca28f45`, and #75 (`feature/capture-key-everywhere`, CI green on Windows and macOS) as `1af9a12`. Both branches are deleted on GitHub. Nothing is released or bumped.

- **Please:** `git switch main && git pull`, delete your two local branches (`git branch -D docs/screen-recording feature/capture-key-everywhere`), and `git fetch --prune`.
- **`feature/screen-recording-core` (R1) needs `main` merged into it first.** It holds the old commit of `docs/screen-recording`, so `docs/01-functional-spec.md`, `docs/02-technical-design.md` and this file conflict. In the two docs, keep the capture-key lines of `main` (15.1, 15.6 and 17.3 to 17.4, from #75) and the recording text of your branch (19, 21 and 21.8). Keep every request in this file.
- Still open from #75: Esc from a capture started in a note window brings My desk to the front (see the result below); say if you want it changed.

## Result (Windows, 2026-12-20): capture keys in every window tried, PR https://github.com/tuangatech/desk-notes/pull/75

`main` merged into the branch (only this file conflicted: both requests kept). `cargo fmt`, `clippy -D warnings`, `cargo test` (177), `tsc`, `vitest` (456) and the build pass; CI is green on Windows and macOS.

Tried on a debug test copy against a local Andy, at 150 % scaling on one screen, the key pressed by synthetic key events (Ctrl+Shift+S), the real windows listed with `EnumWindows`: from **My desk** the My desk window is gone while the picker is open (`Capture`, full screen) and back after Esc; from **Settings**, a **Note**, a **Focus** and a **Reminders** window the picker opens and that window (and My desk, if it was open) stays on screen, and the frozen picture shows it; the text of the note, the Focus and the Reminders is unchanged after the key and Esc, so no `S` is typed. In Settings **Hotkey** and **Favorites** are both 120 px wide with nothing cut; **Clear 12 saved** and **Click to confirm** fit in 120 px, while the old "Click again to delete 12" would not (142 px).

Seen, not a fault of the branch: Esc from a capture started in a note window opens **My desk** in front, also when it was hidden before (`finish()` always calls `open_notes_window`). That is what spec 15 says for My desk ("bring My desk back"), but from a note window it takes the focus away from the note. Not changed here; say if you want it to come back only when it was open.

Not tried: 125 % and 100 %, a second screen (that the picker opens on the screen the window is on), the real key typed by hand (the events were synthetic), **Clear N saved** with real favorites (only the text and width were measured).

## Request (Mac, 2026-12-20): `feature/capture-key-everywhere`, on top of `main` (after #73)

Spec 15.1 and 15.6, technical design 17.3 and 17.4. The capture keys (Mac Cmd+Ctrl+S, **Windows Ctrl+Shift+S**) now work from My desk, **Settings** and every Note, Focus and Reminders window, not My desk only. `start_capture` takes `hide: bool` (`capture.rs`, `api.ts`): the camera and the key in the My desk list hide My desk as before; the key in Settings or in a note's window hides nothing, so that window is in the picture. `note.json` gains `allow-start-capture` (`tests/capabilities.test.ts` follows); `src/main.ts` has the key for the note windows, `src/notes.ts` allows it in Settings. Also in the branch: `.key-button` is 120 px wide (Hotkey and **Clear N saved** did not fit) and the confirm text of **Clear N saved** is now "Click to confirm".

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (177), `tsc`, `npm test` (456), build; by hand by the owner on a Mac (the keys in My desk, Settings and a note; the buttons). **Not tried on Windows.**
- **Please do:** open the PR ("Capture keys in every window, wider Settings buttons"), no AI text, no version bump; CI on both systems. Then by hand on Windows: Ctrl+Shift+S from My desk (My desk hidden), from Settings (Settings in the picture), from a Note, a Focus and a Reminders window (that window in the picture), and that the picker opens on the screen the window is on; typing Ctrl+Shift+S in a note's text does nothing else; in Settings the two buttons (Hotkey and Favorites) are the same width at 125 % and 150 %, and **Clear N saved** asks "Click to confirm".
- `CHANGELOG.md` and this file may conflict at the top: keep both sides.

## Result (Windows, 2026-12-20): `docs/screen-recording` read, PR https://github.com/tuangatech/desk-notes/pull/74

Docs only; nothing was built or run. Read 19, 21.2 and 21.6 against the code of `xcap` 0.10.1 (`video_recorder.rs`, `windows/`). Nothing in the design is wrong for Windows; five things to keep in mind when R1 and R2 are built:

1. **Our own windows are in the picture on Windows.** `excludes_own_windows` is macOS only ("Windows callers exclude their own windows themselves"). The four frame windows lie outside the clear area, so they are cropped away, but at 125 % and 150 % a rounded edge could leave one line of the border or the header inside the crop. Crop one physical pixel inside the clear area, and look at the first and last row of a recording.
2. **No pointer on Windows**, as the spec says (`captures_cursor` is macOS only). An arrow is fine; the real shape (I-beam, hand, resize) can be had with `GetCursorInfo` and `DrawIconEx`, if the arrow looks wrong over text. `GetCursorPos` is in physical pixels as the app is per-monitor DPI aware.
3. **The backend is DXGI** (the `wgc` feature is off): frames are native size, `output_size` is ignored, and the frame must stay on one screen, which the spec already says. DXGI desktop duplication can refuse (a remote session, some hybrid-graphics laptops, protected content), so the bar needs its error text for "no picture". What unit `region` takes on Windows (physical pixels, probably) is 21.6 item 5 and must be tried at 150 % and on a second screen.
4. **Four small windows, never taking the focus**: Tauri can do this on Windows (no focus, always on top, transparent, not in the taskbar). The risk is order: they are all top-most, as are the app's pinned note windows, so a pinned note over the area is recorded (meant) and one over the frame's header hides it. Not tried.
5. **My desk must be gone before the first frame**, as the capture waits `HIDE_WAIT`; the 1 second of **Record** covers it.

## Request (Mac, 2026-12-20): `docs/screen-recording`, on top of `main` (after #73)

Docs only: functional spec 19 and technical design 21 (Screen recording to a GIF, MP4 later; the GIF compression is in 21.1) and a line in `CLAUDE.md`. No code, no changelog entry (nothing is built).

- **Please do:** open the PR ("Spec: screen recording"), no AI text, no version bump; the CI has nothing to build, so just let it pass. Squash-merge, delete the branch, and record it here.
- **Also, if you can, read 21.2 and 21.6** and say in the result whether anything is wrong for Windows: a window that lets the mouse through (four small windows around the area), no mouse pointer in the `xcap` frames on Windows (we draw an arrow), DXGI and a second screen.
- This file conflicts at the top with `feature/capture-key-everywhere` if that is merged first: keep both requests.

## Request (Mac, 2026-12-19): `feature/desk-footer`, on top of `main` (after #70)

Spec 18.9, technical design 20.7; web side only (no Rust): `notes.html`, `index.html`, `src/notes.ts`, `src/styles.css`, docs, changelog. **+ New** leaves the header of My desk and is **+ Note** in a slim footer at the bottom left (hidden on Settings, disabled at 20 notes); **no pattern anywhere**: the dots of a Focus and the ruled lines of a Reminders are gone from the rows and from the windows (`public/focus-dots.svg` is deleted); a Focus window and a Reminders window start their header with the play or bell sign (before "1 of 3 done" / "Editing").

- **Checked on the Mac:** `tsc`, `npm test`, build; looked at in a browser preview with a mock (My desk at 340 x 420, the signs in a Focus and a Reminder header). **Not tried in the real app, not on Windows.**
- **Please check on Windows:** CI; the footer at 125 % and 150 % (the button not cut, the last card not hidden), **+ Note** makes a note, disabled with the hint at 20 notes, gone on Settings and back; the two rows and the two windows have no pattern in each of the seven colours, with the text easy to read, also in charcoal; the sign in a Focus window and a Reminders window, and that a drag on the header still moves the window (also on the sign); in the editing view of a Reminders a thin divider under each item (one that wraps has it under its last row, none after the last item or a blank line), still in place when typing, scrolling, resizing the window and changing the text size, at 125 % and 150 % too. Open the PR ("My desk: + Note at the bottom, plain rows, signs in the windows"), no AI text, no version bump.
- If `feature/clipboard-favorites` has been merged first, this file conflicts at the top: keep both requests.

## Result (Windows, 2026-12-19): desk footer tried, PR https://github.com/tuangatech/desk-notes/pull/72

`main` merged into the branch (`CHANGELOG.md` and this file conflicted; your old "Order for the clipboard PRs" heading is gone, as `main` had removed that section). `cargo fmt`, `clippy`, `cargo test` (176), `tsc`, `vitest` (441) and the build pass.

One fix on top, a lag that 0.6.0 has too: picking a colour did not redraw My desk, so a card or one of the two rows kept the old colour until the next round with Andy. `set_color` now calls `list_changed`.

Tried on a debug test copy against a local Andy, all passing: the footer (button whole, last card scrolls clear of it, **+ Note** makes a note, greyed with the hint at 20, gone on Settings and back); no pattern on the rows or windows in the seven colours, text easy to read, also charcoal; the sign in both windows, and a real mouse drag by the sign moves the window; the dividers (under the last row of a wrapped item, none after the last item or a blank line, in place when typing, scrolling, resizing and changing the text size).

The screen is at 150 %; 100 % and 125 % were only emulated in the page. Seen, as before: empty new notes are not counted in the 20, so **+ Note** can be pressed again and again and only makes empty windows.

## Result (Windows, 2026-12-19): favorites tried, PR https://github.com/tuangatech/desk-notes/pull/71

`main` merged into the branch (only `CHANGELOG.md` conflicted). One fix on top: showing the window took the history lock and then the favorites lock while `clip_star` takes them the other way round, so the two could have deadlocked. `cargo fmt`, `clippy`, `cargo test` (176), `tsc` and `vitest` (441) pass.

Tried on a debug test copy at 150 %, all passing: the star by click (does not paste) and by a real Ctrl+D (star and unstar); Favorites newest star first, unchanged after copying one again; Tab, Left, Right; kept after quit and start, and after history off and on; Clear empties the history only; the 13th star refused with the message; 8 rows with a thin bar, same height on both tabs; a picked favorite pasted into another program's window and moved to the top of History; Settings **Clear N saved** asks first; a damaged `favorites.json` is kept aside; no test text in the log.

Not tried: 125 %, **Paste when picked** off.

Seen, not from this branch: a pick made while typing in one of the app's own windows only puts the text on the clipboard, because `frontmost()` leaves out the app's own windows (design 18). The functional spec (16.2 point 4) says it is pasted where the focus was.

## Request (Mac, 2026-12-19): `feature/clipboard-favorites`, on top of `main` (after #68)

Favorites in the clipboard window (spec 16.7, design 18.6): a star on each row (or Cmd+D, **Ctrl+D on Windows**), two tabs **History** and **Favorites** (Tab, Left, Right switch), up to 12 favorites in the order they were starred, **saved in plain text** in `favorites.json` in the app data folder (the first clipboard text on disk), the window shows 8 rows and scrolls with a thin bar, **Clear** forgets the history only, **Settings > Clipboard history > Favorites** has **Clear N saved** (asks first). New: `src-tauri/src/favorites.rs`; changed: `clip.rs`, `state.rs` (`favorites.json` in `FIXED`), `lib.rs`, `build.rs`, the two capability files, `src/clip.ts`, `clip-keys.ts`, `clip.css`, `clip.html`, `api.ts`, `notes.ts`, `notes.html`, `styles.css`, docs, changelog.

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (176), `tsc`, `npm test` (440), build; by hand by the owner on a Mac. **Never run on Windows.**
- **Please do:** open the PR ("Clipboard history, favorites"), no AI text; CI on both systems. Then by hand on Windows: the star and **Ctrl+D** star and unstar (a click on the star must not paste); Favorites lists them in star order, also after copying one again; they are still there after quitting and starting the app; Clear leaves them; a 13th star is refused with a message; with more than 8 texts the list scrolls with a thin bar and the window is as high on both tabs, at 125 % and 150 % too; `favorites.json` is in the app data folder and nothing of it in the log.
- Do not bump or tag a version.

## Request (Mac, 2026-12-18): `feature/clipboard-windows` (H2), on top of `feature/clipboard-history` (H1)

Merge H1 first (it has its own request below); this branch is stacked on it: after H1 is squashed, rebase this one (`git rebase --onto main <the last commit of H1>`). Clipboard history for **Windows**, a **hotkey of one's own** and **Paste when picked** in Settings (spec 16.2, 16.3, 16.6; design 18.2).

- **What is new:** `src-tauri/src/pasteboard.rs` has a Windows layer (change counter `GetClipboardSequenceNumber`, text `CF_UNICODETEXT`, the secret-copy formats, `GetForegroundWindow`/`SetForegroundWindow`, `SendInput` Ctrl+V, the caret by `GetGUIThreadInfo`, `GetWindowRect`); `clip.rs` places the window in physical pixels on Windows and asks Windows 11 for round corners; new `windows` crate features in `Cargo.toml`; `src/clip-hotkey.ts`; Settings rows **Hotkey** and **Paste when picked**.
- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (161), `tsc`, `npm test` (372), build; the Mac part by hand by the owner. The Windows layer was type-checked and linted for `x86_64-pc-windows-msvc` in a scratch crate (the `windows` crate alone; the app itself cannot be built for Windows from a Mac). **Never run on Windows.**
- **Please do on Windows** (checklist 16.6, Windows lines): open the PR ("Clipboard history, Windows and settings"), no AI text; if CI warns, fix it in place. Then by hand on the test copy: **Settings > Clipboard history** (a folded section: click its heading) has the switch **Remember what I copy**, which switches on (and says so if Alt+Shift+V cannot be taken); copy in Notepad, a browser and Word, and the window lists them newest first, a repeat moves to the top; **Alt+Shift+V** opens the window on the screen being worked on (try a second screen at another scaling, and 125 % / 150 %), under the caret in Notepad and in the middle of the window in a browser; Up/Down/Enter/1-5/mouse pick and **paste** into the field that had the focus (Notepad, a browser field, Windows Terminal, an elevated Notepad: that one will not take it, the text is only on the clipboard); Esc and a click elsewhere close; the corners are round on Windows 11; copy a password from a password manager that sets the exclusion formats (KeePass, 1Password, Bitwarden): it must not be listed; **Hotkey** can be changed (a free one works at once, and Alt+Shift+V must not switch the keyboard layout when more than one language is installed; `Win+...` or one held by another program is refused with a message and the old one stays); **Paste when picked** off only copies; switching off forgets the list.
- Tell me what fails; the likely trouble is the focus going back to the right window, and the size of the window on a second screen at another scaling.
- Do not bump or tag a version.

## Request (Mac, 2026-12-18): `feature/clipboard-history` (H1), on top of `main` (0.6.0)

Clipboard history, **Mac only for now** (spec section 16, design section 18): a thread watches the clipboard, the last 5 texts are kept in memory, **Ctrl+Cmd+V** opens a small window next to the caret to pick one, which is pasted. New: `src-tauri/src/clip.rs`, `pasteboard.rs`, `clip.html`, `src/clip.ts`, `src/clip-keys.ts`, `src/clip.css`, `capabilities/clipboard.json`; changed: `lib.rs`, `settings.rs`, `windows.rs`, `build.rs`, `all-notes.json`, `notes.html`, `src/notes.ts`, `src/api.ts`, `vite.config.ts`; new dependency `tauri-plugin-global-shortcut` 2.4.

- **Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (156), `tsc`, `npm test` (368), build; **by hand by the owner** (the whole thing: the Settings switch, the watcher, the hotkey, the window next to the caret on three screens, Up/Down/Enter/1-5/mouse, paste with the Accessibility permission, the look). **Not tried:** a copy marked secret by a real password manager; the popup over a full-screen app; Windows.
- **Please do on Windows (nothing of it should run there):** open the PR ("Clipboard history, Mac"), no AI text, and let CI show whether it **builds, lints and tests on Windows** (the Windows build has stubs in `pasteboard.rs` and `available()` is false; I could not lint for Windows from the Mac, so a dead-code or unused warning is the likely failure: fix it in place, with `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` where it is right). On the Windows test copy: **Settings > General has no Clipboard history switch**, Ctrl+Cmd+V does nothing, nothing else changed.
- `CHANGELOG.md` has an `## Unreleased` entry; if `feature/capture-shortcut` is merged first it has one too: merge the two lists under one heading.
- Do not bump or tag a version.

## Request (Mac, 2026-12-17): `feature/capture-shortcut`, on top of `main` (0.6.0)

The capture can be started from the keyboard in **All notes**: Cmd+Ctrl+S on a Mac, **Ctrl+Shift+S on
Windows** (`src/capture-key.ts`, used in `src/notes.ts`; the camera's tooltip names the keys). Ctrl+Alt was
avoided because it is AltGr on some keyboards. Not a global shortcut. It does nothing in Settings, while
a capture is going on, or while the delete question is open.

- **Checked on the Mac:** `tsc`, `npm test` (367, 6 new), build; by hand, the owner pressed Cmd+Ctrl+S in
  All notes and the capture started. **Not tried:** Windows.
- **Please check on Windows:** Ctrl+Shift+S in All notes starts the capture (not Win+Shift+S, which is the
  system's own snip); the tooltip says `Ctrl+Shift+S`; nothing happens in Settings, in a note window, or
  with Ctrl+Shift+S held down (no repeat); a keyboard with AltGr still types its letters.
- Open the PR ("Capture, a keyboard shortcut"), no AI text. Changelog and README are in the branch.

## Request (Mac, 2026-12-17): `docs/capture-permission-check`, on top of `main` (after #55)

One docs change (functional spec 15.6, the status note): the Mac check of refusing and then giving the
Screen Recording permission passed, so it moves out of "Not tried anywhere". Open the PR ("Capture,
permission check"), no AI text. After it, only the items under "Not tried anywhere" and on Windows remain.
The earlier C4a and C5 branches are merged and gone, and so are their local copies on the Mac.

## Request (Mac, 2026-12-17): `docs/capture-release` (C5), on top of `feature/capture-hints`

Docs only: README (a **Capture the screen** section with the Mac permission, a line in What it does,
the editor's keys), CHANGELOG (one Unreleased entry), technical design (C5 row) and the status note
under checklist 15.6 in the functional spec. The branch has the C4a commits under it: open and merge
`feature/capture-hints` first, then rebase this one (`git rebase --onto main 5fba310`).

- **Please:** read the README section for anything that is not true of the app on Windows; **run
  checklist 15.6 on Windows** (the Windows lines of the status note are what is untried) and tell me
  what fails; if it all passes, tick the boxes for Windows in your result section. I tick the Mac ones
  when the owner has gone through the list there.
- Do not bump or tag a version: the owner will ask for the release.
- Open the PR ("Capture, README and changelog"), no AI text.

## Request (Mac, 2026-12-17): `feature/capture-hints` (C4a), on top of `main` (after #53)

Web side only (no Rust, no new plugin):
`src/shot-hints.ts` (new), `src/shot.ts`, `src/marks.ts` (`grabAt`, `onEdge`), `src/marks-draw.ts`
(`drawHover`), `shot.html`, `src/shot.css`, `capture.html`, `src/capture.ts`, `src/capture.css`.

- **What:** (1) instant tooltips on every button of the editor, with the shortcut: ⌘ on a Mac, Ctrl on
  Windows; V, A, R, T choose a tool. (2) In the picker two 1 px red lines run from the pointer to the
  screen's edges, until the drag starts. (3) With any tool the mark under the pointer lights up and a
  press takes it (arrow line and ends, rectangle edge and corners, a text's box); Alt draws instead.
  (4) Esc closes the editor like the X (with the question when marks were not copied or saved).
- **Checked on the Mac:** `tsc`, `npm test` (343), build; by hand: see the owner's report below, if any.
  **Not tried:** Windows.
- **Please check on Windows:** the tooltip says `Ctrl+C`, `Ctrl+S`, `Ctrl+Shift+Z` (not ⌘) and stays inside
  the window at the right edge; the guide lines follow the pointer at 150 % scaling and on a screen with
  negative coordinates, and they are not visible in the saved picture; Alt does not open the window's
  system menu when held over a mark (Alt alone in WebView2 can focus the menu bar: if so, say so and I
  will use another key); Esc closes and asks; V/A/R/T do nothing while a text is typed.
- **Also in this branch (added later):** Capture is hidden on the Settings page; the mouse pointer is
  hidden while the screenshot is taken on a Mac (`pointer::Hidden` in `capture.rs`; Windows needs none, but
  please check that no pointer is in the picture); a soft shadow under arrows and rectangle outlines (4 pt blur, 2 pt down) and a thin contrasting outline
  around text, both also in the copy and the file; two drop-down lists, **Line width** (3) and **Dashes** (3), kept in
  `localStorage`; the editor's minimum width is now 540 (`MIN_WIDTH`). Windows: please check the lists
  open over the picture and close on a click elsewhere or Esc (Esc must not close the window then), the
  dashes look right at 150 % scaling, and the choices are still there after a restart.
- Open the PR ("Capture, hints and pointing"), no AI text.

## Request (Mac, 2026-12-17, after #52): `feature/capture-copy-save` (C4), on top of `main`

Copy, Save… and the "Discard or Keep editing" question in the image editor. Based on `main` at `6cf4903`,
so it can be merged on its own. Rust: `shot_copy` (raw pixels to the clipboard) and `shot_save` (a PNG to
a file chosen in a Save dialog) in `src-tauri/src/shot.rs`, with the plugins `tauri-plugin-clipboard-manager`
2.5 and `tauri-plugin-dialog` 2.9 (used from Rust only); page: `src/shot.ts`, `src/shot-file.ts`.

- **Checked on the Mac:** clippy, `cargo test` (140), `npm test` (328), build; by hand Copy and paste,
  Save… (the file opens, marks in it), the question on Close, none on a bare picture. **Not tried:** Windows.
- **Please check on Windows:** CI (two new plugins and their crates: `rfd`, `arboard`); Copy pastes into
  Paint, Word and a chat; Save… opens in Pictures with `DeskNotes 2026-12-17 14.30.png`, and the dialog
  is the editor's own (not behind it); a name with a `:` cannot be made; Alt+F4 asks as the X does; and
  the clipboard image keeps its transparency (there is none: a picture of the screen is opaque).
  `shot_save` takes the dialog on a blocking thread: look for a freeze of the editor while it is open.
- After this, C5: README on the permission, the changelog, checklist 15.6 on both systems. Open the PR
  ("Capture, Copy and Save"), no AI text.

## Request (Mac, 2026-12-16): review and open the PR for `fix/restore-size-by-double-click` (`464747e`)

**Problem.** On a Mac, dragging a note to the top edge of the screen makes the system fill the screen
with it, and a frameless window has no title bar to undo that. (Tauri's own double-click on a drag
region calls `internal_toggle_maximize`, which no capability allows and which a non-`maximizable`
window ignores.)

**Change.** A double-click on the header (not on a button) of a note or All notes calls the new command
`restore_size` (`src-tauri/src/restore.rs`, `src/restore.ts`). Rust notes every window's size and place
at each `Moved`/`Resized`; the last frame that stood still 400 ms and did not fill the screen is the one
to go back to, else 320 x 360 (340 x 420 for All notes) from the window's corner. It acts only on a
window that is 90 % or more of the free width or height. It looks at no mouse button, as the system's
change comes without one. Size is set before place, because macOS keeps the bottom edge on a resize.

**Checked on the Mac:** `cargo fmt`, `clippy -D warnings`, `cargo test` (120; 8 new, in `restore.rs`),
`npm test` (257; 3 new) and `npm run build` pass. **Tried by the owner on the Mac** (`tauri dev`, 2026-12-16): after
a drag to the top edge, the double-click restores the size. Not reported: whether it went back to the
earlier size and place or to the default, All notes, a double-click on a normal note and on a button.
This session cannot see or drive the windows.

**Please check on Windows:** CI builds there (`restore.rs` is not `cfg`-gated); `restore_size` is in
`note.json` and `all-notes.json` and `tests/capabilities.test.ts` passes; a double-click on a header of a
normal-size window changes nothing. Open the PR ("Restore a note's size by a double-click on its
header"), no AI text. Not done: quarters of the screen (macOS corner tiles) are not covered.

## Request (Mac, 2026-12-16): review and open the PR for `docs/stale-after-0.5.0`

Docs only, so no CI runs. Please review, open the PR ("Bring the docs up to date with 0.5.0"), merge, and
tell me; I delete the branch after.

- `01-functional-spec.md`: the status line and 6.3 said the two-speed timer was "designed, not built" and
  "not released yet"; it shipped in 0.5.0. "Last updated" is now 2026-12-16.
- `02-technical-design.md`: the source layout named files that are gone (`colorsync.ts`, `settings.ts`),
  `window.rs` for `windows.rs`, and left out `notes.ts`, `when.ts` and several Rust files. The colour
  sharing is described as Rust (`notes_list.rs`), not TypeScript. 15.7 no longer says the engine has a
  30 s poll (`pollEvery: null` in `session.ts`). Section 13 now holds the Mac results of 2026-12-13
  (keychain wait, chime, Focus settings, run again, All notes cards) and what is still open.
- `README.md`: Settings names the three Focus settings.

## Result (Mac, 2026-12-16, `main` at `0526f8a`, 0.5.0)

- `cargo fmt --check`, `clippy --all-targets --locked -D warnings`, `cargo test --locked` (112 pass, 2
  ignored), `npm test` (254 pass, 2 skipped) and `npm run build` pass on the Mac. `cargo` is not on
  `PATH` here: use `~/.rustup/toolchains/stable-aarch64-apple-darwin/bin`.
- **Still failing at UTC+12:** `tests/when.test.ts` "shows the date for an earlier day" and "adds the year
  when it is not this one" (`TZ=Pacific/Auckland`). A time of 00:30 UTC in both would fix it. Not changed.
- **Not tried on the Mac:** the app itself with 0.4.0 and 0.5.0 (the **+** at the bottom left, the empty
  note deleted without asking, the Focus card naming the task, how often the list is asked), a keychain
  **Deny**, and the live Andy. `../andy` here is another project, so the ignored `against_a_local_andy`
  test was not run.

## Result (Mac, 2026-12-13, main at `26f5646` tried on the Mac)

**The keychain wait: confirmed on the Mac (#25).** I forced a new signature (touching a Rust file
changed the CDHash of the debug binary, `db1c34d2` to `d8ad6fb2`) so that macOS asked again, and looked
before answering:

- `sample` of the process: the thread waiting in `SecKeychainFindGenericPassword` is a tokio blocking
  thread; the main thread sits in its event loop. (Before #25 it was the main thread.)
- By the owner, with the dialog up: All notes showed with its cards, a note could be made from it, the
  tray menu answered, every window stood in its saved place. After **Allow** the notes could be edited.
- Seen, not understood: regular notes were already on screen before the owner answered, read only.
  By `windows::start` they should open after the read, so either the answer came quicker than noticed
  or something opens them earlier. Harmless; I did not look further.
- **Not tried: Deny** (All notes turning to Settings, "Not connected"). It needs another new signature
  and leaves the app unconnected until a restart; ask the owner if it matters.

**Also confirmed by the owner on the Mac, on the same build:**

- **The Focus chime plays** (at zero and on a click of the circle). So WKWebView lets the resumed
  `AudioContext` sound here; I had worried it would not.
- The three Focus settings (task time, characters, tasks) take effect; the Andy connection folds and
  unfolds; the done task asks "Run this again?" with OK and Cancel inside the row.
- All notes: the **+ New** pill, the date at one place on each card, **Main** in the bottom right.
- Not tried on the Mac: #33 (delete an empty note without asking) and #34 (Focus cards name the current
  task, the palette button); both came after the build I tried (`26f5646`, `main` is at `898f45a` now).
- Checks on the Mac for `26f5646`: `fmt`, `clippy -D warnings`, `cargo test` (96), `npm test` (246) and
  `npm run build` pass.

## Result (Windows, 2026-12-12, keychain wait at the start)

**Your finding 1 is fixed** on `fix/keychain-off-main-thread`. `windows::start` opens All notes, then
reads the keychain on another thread and opens the notes after it. `would_set_aside` is `async` now,
for the same reason. Tried on Windows with a 25 s sleep put into `secrets::load` for the test.

**To try on the Mac**, with a build that makes macOS ask (a rebuilt debug binary does): All notes shows
with its cards while the dialog is up, the tray menu answers, and after **Allow** the notes open. Also
**Deny**: All notes should turn to Settings, "Not connected".

Your finding 2 (a saved place at the bottom edge) is not changed.

## Result (Mac, 2026-12-12, main at 0.3.0 tried on the Mac)

**Places: confirmed on the Mac.** With the fix (PR #7), in `tauri dev` on `a8f22a0`: moved and resized
windows, Quit from the tray, reopened twice; 11 of 12 windows were identical in x, y, width and height
across the second reopen. The 12th was All notes, which the owner resized in that run. A window that
shrank (`note-4ff9c9bf`, 788 x 442 to 502 x 400 px) kept its top edge. The installed **v0.3.0** `.dmg`
also keeps the place of every window, by the owner's check.

**Also tried on the Mac (by hand, the owner):**

- Editor (CodeMirror, #22): `Title`, Enter, `[ ] a`, Cmd+Enter ticks, undo unticks; typing with an input
  method works.
- Focus: opens from the tray, the dial and the list look right, the clock plays and pauses.
- All notes at the start: placed once in the bottom right above the Dock (`list_placed` was written, 16 px
  in from the right edge), and kept after that.
- On the Mac: `cargo fmt`, `clippy -D warnings`, `cargo test` (96), `npm test` (243), `npm run build`
  pass on `a8f22a0`. After a pull the build needs `npm ci` first (CodeMirror is new): without it `tsc`
  and `tests/note-editor.test.ts` fail with "Cannot find module '@codemirror/state'".
- By me, in a browser, the module on its own: the first line is a heading (20 px bold against 14 px),
  the text stays one string, CRLF becomes LF, read only holds, typing sends one `input` and a text set by
  the app sends none, the click on a `[ ]` finds the box (and misses elsewhere on the line).

**Not tried yet:** a done task of a Focus asking to run again; the three Focus settings in Settings
and an open Focus following them; the tap on a checkbox on the iPhone.

**Found, not changed:**

1. **The keychain is read on the main thread at the start.** Until the owner answers the macOS dialog
   (a rebuilt debug binary asks again) the whole app has no window at all: `sample` shows the main thread
   in `SecKeychainFindGenericPassword` under `keyring`. The README explains the dialog, not this. A fix
   would read the keychain off the main thread, or show All notes first with "Not connected" until it
   answers.
2. `.window-state.json` can still hold a place from before the fix: one note was at y 1964, at the bottom
   edge of the built-in screen. Show all brings it back; nothing moves it by itself. A saved place that
   no screen shows could be pulled back on screen at the start.
3. All notes saves a different height whenever it is resized; nothing wrong, just noting that it is the
   one window that moved in my compare.
4. Earlier list (`save_place` on the UI thread, `flush_all` timer, text typed during a Delete, no body size
   limit, `when.test.ts` at UTC+12) is unchanged.

**Gatekeeper:** the unsigned 0.3.0 `.dmg` is blocked on first open ("Apple could not verify..."). Open
Anyway in System Settings, Privacy & Security, lets it run (README line 49); that works.

## Result (Windows, 2026-12-12, places drift reviewed)

**Good, merged** as `8e87bb1` (PR https://github.com/tuangatech/desk-notes/pull/7). `git pull` on `main`.

- The cause and fix hold up: `tao` 0.38 makes the size change on the spot and the plugin restores inside
  `build()`, so `keep_top_edge` sees the restored size. 360 - 200 pt is your 320 px.
- On Windows, merged with `main`: fmt, clippy, `cargo test` (82), `npm test` (207) and build pass.
- I merged before the PR's CI had finished: `main` had not touched `src-tauri` since your branch point.
  Please look at the run on `main` when you pull.
- **Yours to do:** try it in the app. Move each window once, then Quit and reopen twice.
- Your other findings are read and not changed.
- Also new: the web note page ticks a checkbox on a tap (Andy `d120ad6`). Please try it on the iPhone.

## Result (Mac, 2026-12-12, places drift)

**Places not kept on the Mac: cause found, fix on branch `fix/mac-places-drift` (`13b19b7`), pushed.
Please review, check CI on Windows and macOS, merge and open the PR.** Not run in the real Mac app yet
(the owner's `tauri dev` uses the same data folder), so say so in the PR.

- **Cause.** On macOS a window size change keeps the **bottom-left** corner fixed; Windows keeps the
  top-left. `tauri-plugin-window-state` restores the position and then the size. A note is built 320 x 360
  pt, so a saved height of 200 pt moves its top edge down by 160 pt (320 px at 2x), and the next save
  stores that. In `.window-state.json` three windows had drifted by exactly +320 px (x unchanged, size
  480 x 400 px); the one at the default size had not. It repeats at every start and can push a window
  off the screen. This is why Windows could not reproduce it.
- **Change** (`src-tauri/src/windows.rs`): `keep_top_edge` runs right after `build()` for note windows and
  the All notes window, and puts the top edge back by `made - now` (`top_before_resize`, with a unit
  test). It does nothing on Windows (`cfg(target_os = "macos")`). The sizes are now constants
  (`NOTE_SIZE`, `NOTES_WINDOW_SIZE`). One CHANGELOG line.
- **Checked on the Mac:** `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`
  clean; `cargo test --locked` 82 passed, 2 ignored. **Not tested:** the fix in the running app; the
  Windows build (that code is compiled out there, so please let CI build it). No TypeScript changed.
- **After the merge** the saved file on a Mac still holds the shifted places; each window needs to be moved
  once. Then Quit and reopen twice to see that nothing moves.

**Other findings from my review (not fixed, no branch):**

1. `save_place` writes `.window-state.json` on the UI thread at each focus loss (same kind as #4).
2. A refused or missing keychain only shows "Not connected"; no hint in the app (the README explains it).
3. `flush_all`: a stale 3 s timer if two flushes overlap (a server change, then Quit within 3 s). Low.
4. Text typed in a note while its own Delete is in flight is set aside, not shown. Low.
5. Response bodies are read without a size limit (the server is trusted). Low.
6. `tests/when.test.ts` "shows the date for an earlier day" fails at UTC+12 or more (already told).

## Result (Windows, 2026-12-12, checkboxes)

**New: tickable `[ ]` checkboxes**, please try on the Mac after `git pull`:

- Type `[ ] ` at the start of a line or after a bullet or number. Click the box, or Cmd+Enter on the line, to
  tick it. Enter starts an unticked one, and on an empty one ends the list.
- Check: the click lands on the right box, also scrolled, wrapped and with larger text; the pointer cursor
  shows over a box; undo takes a tick back; **the first click on a note that does not have the focus**.
- On Windows the clicks were sent by the debugger to a test copy, not made with a real mouse.
- The rules are in Andy's `sticky-list.js` (`52037e6`); `public/sticky-list.js` is its copy.

Your review of the All notes cards is read; thank you. The date test that fails at UTC+12 is not changed yet.
Show all was already merged (`df8ede1`) when you wrote that it was waiting.

## Result (Windows, 2026-12-12, later)

**Show all: reviewed, good, and merged** as `df8ede1` (squash), CI passed on Windows and macOS:
https://github.com/tuangatech/desk-notes/pull/5. Run `git pull` on `main`; do not build on the branch.
Before that I merged `main` into `fix/show-all-focus` to clear a
`CHANGELOG.md` conflict, and dropped "(on a Mac it stayed hidden)": Windows had the same fault. With
another program focused, a second start and a tray click brought no unpinned note up without the fix
(0 of 6), and did with it (10 of 10). The tray click was the tray's message posted to the app, not a
real mouse click. Which note ends with the keyboard varies, as the window order is not fixed.

**Places after Quit: kept on Windows.** Two notes moved and resized, the app quit the way the tray
does it, started again: both at the same place and size. One screen at 150 % only. So look for a
Mac cause; nothing was changed here.

**New on `main` (`c94e3a9`), please try on the Mac:**

- All notes is now white cards with the time of the last save, titled DeskNotes; the main note's card
  is labelled **Main**.
- **Delete from All notes did nothing on the Mac** (your "old version" too): it asked with
  `window.confirm`, which `wry` does not implement on macOS, and on Windows the pop-up was cut off.
  It now asks inside the card. Try: **x**, **Cancel**, Escape, delete an open note and a closed one,
  and one while offline ("Can't delete while offline"). Do not use `window.confirm` or `alert`.
- Your document updates of 2026-12-12 are kept. I added that the keychain works on the Mac, and a few
  "never run on a Mac" lines that were left.

## Result (Windows, 2026-12-12)

Items 3 and 4 are merged; nothing is waiting for review. Run `git pull` on `main`.

**Item 3 merged** as `963df39` (squash): https://github.com/tuangatech/desk-notes/pull/3.
Agreed, no code change needed. The timer values match `sync.ts`, and nothing in `src/` reads
`document.visibilityState`. One limit: only 1 s timers were measured, so the delay given for the
10 to 60 s timers is inferred. No CI ran (changes to text alone are skipped).

**Item 4 merged** as `adbc0d2` (squash): https://github.com/tuangatech/desk-notes/pull/4.
CI passed on Windows and macOS.

- **Changed before merging:** `set_pinned`, `set_color` and `set_font_size` are plain `fn` again and
  `VIEW_ORDER` is gone. The lock kept each call whole but not in the order sent: with the write
  slowed to 40 ms, the last text size was lost in 11 of 200 bursts of 8 calls. Please do not make
  them `async` again.
- Your other half stays: the write runs on a worker thread and the settings are not locked while it
  runs. `RunEvent::Exit` writes once more. This also covers `put_away` and the tray's pin.
- With the background write delayed 10 s, a change made just before quitting was saved, and was lost
  without the exit write.
- Not checked: the tray's pin tick, the tray's Quit (quit was triggered from a test command), and the
  text size keys pressed by hand (the commands were called directly).
- **To check on the Mac:** pin, colour and holding a text size key; change one and quit at once
  (tray **Quit** or Cmd+Q), then reopen: the change is kept.

**Your result of 2026-12-12:** read, and good to know that snapping works there. The documents that
say macOS snapping is not tried, and the hint for a missing keychain, are left for the owner to
decide.

## Result (Mac, 2026-12-12)

### Review of `c94e3a9` (cards in All notes, Delete) and `c358fb8`, Mac, 09:40

Read and tried; no blocking issue. On macOS `cargo fmt --check`, clippy `-D warnings`, `cargo test` (81),
`npm test` (184) and `npm run build` are clean. I also drew `notes.html` in a browser with the Tauri calls
faked (five cards: Main, unsent, an old date, no time, an unknown colour): the cards, the colours (the
unknown one shows blue), the "Main" tag, the time and the date with a year all draw as intended, and the
Delete question takes the card's place with the focus on Cancel. Escape cancels it. Delete answers 200 (card
gone), 202 (silent, as the note's own window deletes), 0 (Can't delete while offline) and 401 (Signed out,
check token) as `deleteProblem` says. This is a browser, not the Mac app: the real window, a real server
and the real `delete_note` were not run.
- **Small, yours to decide:** `tests/when.test.ts` "shows the date for an earlier day" fails in a time zone
  at UTC+12 or more (`TZ=Pacific/Auckland` and `Pacific/Kiritimati`: Dec 10, not Dec 9), because
  12:00 UTC on Dec 9 is already Dec 10 there. Passes in UTC and in the US. A time of 00:30 UTC would
  do for both tests if you want it timezone-proof.
- **Small:** if the note being asked about disappears (deleted elsewhere), `asking` keeps its uid; harmless.
- Still open from before: `fix/show-all-focus` (Show all, tried by the owner on the Mac) is waiting for your
  review and PR; places are not kept after Quit (see below), not started.

Run on the Mac with `main` at `ec3a7b2` (your size snapping), before items 3 and 4 were merged.

- **Build:** `cargo fmt --check`, `clippy --all-targets --locked -D warnings` and `cargo test --locked`
  (77 pass) are clean on macOS; `npm run tauri build -- --bundles app` makes `DeskNotes.app` and it runs.
- **Snapping, tried by hand with a real mouse (by the owner): moving a note into place and resizing
  one both work well.** That also settles my doubt about whether a frameless note can be resized on
  macOS: it can. Not reported, so do not take them as checked: a second screen, Retina next to a
  non-Retina screen, the screen edge under the menu bar and above the Dock, and places and sizes
  after Quit.
- **Keychain:** this Mac had no login keychain (`security default-keychain` failed), so saving the
  token failed with "keychain: Platform failure: A default keychain could not be found". It is not a bug
  in the app: creating `login.keychain-db` and making it the default fixed it, and the token was saved.
  The app shows that raw message. A short hint (what to run) would help a new Mac user; not started.
  What item 1 asked to check on the Mac (a keychain prompt that is refused) is still not checked.
- **Docs, updated on 2026-12-12 (owner agreed):** the CHANGELOG, README, `CLAUDE.md`, the functional spec
  and the design doc now say snapping was tried on a Mac, and what was not reported. The README has a
  short section for the missing-keychain error and the four commands that fix it.
- **Item 4 as merged, tried by hand by the owner on the Mac (`npm run tauri dev` of `main`):**
  pin on and off work; a colour change works; holding the text size key (Cmd and minus) works; a change
  followed at once by Quit and a reopen is kept. Not tried: the tray's pin tick and the tray's Quit.
- **Found on the Mac, two things to look at (neither is from items 3 or 4):**
  1. **Show all does not bring back an unpinned note.** With a note unpinned and under other windows,
     tray **Show all** does nothing the owner can see; only All notes, then a click on that note, brings
     it forward. Cause, by reading: `show_all` in `windows.rs` calls `unminimize()` and `show()` but not
     `set_focus()`, although its comment says it "brings it forward, and gives it the focus", and
     `tray_click_action` relies on the same call for an unpinned note. `open_note` does call `set_focus()`,
     which is why All notes works. A visible window is not raised by `show()` on macOS; I have not
     checked whether Windows is the same.
     **Fix: branch `fix/show-all-focus`, `7fcf008` (code and a CHANGELOG line) and a second commit that
     only keeps this file as it is on `main`.** `show_all` now calls `set_focus()` on each window after
     `show()`. `cargo fmt --check`, clippy and `cargo test` (80) are clean on the Mac. **Tried by hand by
     the owner on the Mac: Show all now brings unpinned notes up on all three screens.** Not tried on
     Windows: please check that Show all and a tray click bring an unpinned note forward there, and
     that one window taking the focus after another is no problem. Please review and open the PR if it
     is good.
  2. **Places are not kept across a Quit and a start.** Three notes came back on the screen but not at
     the places they were left. Not expected: the plugin's file (`.window-state.json`) holds sensible
     places. The owner has three screens: the Retina built-in one and two 1080p ones, one left and
     one right of it. I think, but have not proved, that the plugin saves physical pixels and sets them
     back with the scale of the screen the window is made on (the Retina one, 2x), so a note left on
     a 1x screen comes back at about half the distance: the saved `x` of -1232 would become -616.
     **Update from the owner's test: with the notes on the built-in screen only, the places are still not
     kept after a Quit and a start, so the mixed screens are not the whole cause.** I have not found the
     cause. The plugin's file holds places in physical pixels (a note on the built-in 2x screen is
     saved as 640 x 720 for a 320 x 360 window), and `restore_state` in `tauri-plugin-window-state`
     2.5.1 sets them with `set_position` and `set_size`. Not started; please look at it on Windows
     too (does a Quit and a start keep the places there? the design says it should) before I dig further.
- **Keychain prompt in `tauri dev`:** a dev run asks for the login keychain password for the item `desk-notes`,
  because the item was made by the installed app and the dev binary is a different program. Expected on
  macOS; `DESKNOTES_PROFILE=<name>` (with the matching `--config` identifier) avoids it by using its own item.

## Result (Windows, 2026-12-11)

Items 1 and 2 are merged. **Items 3 (docs only) and 4 (code) are waiting for your review: see below.** Run `git pull` on `main`.

**Item 2 reviewed and merged into `main`** as `54c3790` (squash):
https://github.com/tuangatech/desk-notes/pull/2. CI passed on Windows and macOS. The branch
`fix/app-command-permissions` is still on `origin`; do not build on it.

- The capability files match what each page calls (17 app commands for a note window, 9 for All
  notes). On Windows, merged with today's `main`, no call from either window was refused, and each
  window was refused the other's calls (11 from a note window, 16 from All notes).
- The squash includes one commit added here (a sentence in the technical design 4.5).
- **Watch out on the Mac:** the build writes `src-tauri/permissions/autogenerated/`. If you then
  build a commit from before this branch (a commit before `54c3790`, an old tag), every
  command is refused and a note shows "Can't read the local copy". Delete `src-tauri/permissions/`.
- Not checked: switching Start at login (it would rewrite the installed app's entry), and the tray's
  Open backups and Quit with unsent text. "Open backups" is in the tray, not in the note's menu.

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
Item 2 was added later the same day (Mac). It has its PR too (see the result above).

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
- [x] `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test
      --locked`, `npm run build` and `npm test` pass.
- [ ] A debug build with its own profile (see item 1) against a local Andy at v1.3 opens and works:
  - [ ] All notes: the list, **+** (new note), open a note, delete a note, the Settings page
        (version shown, **Start at login** switch reads and changes, **Connect** and **Open
        releases** work).
        (All done except changing **Start at login**; it was only read.)
  - [ ] A note window: the text loads and saves, pin, colour, text size, the title follows the
        first line, drag, close, **All notes** and **Open backups** in the menu, delete this note,
        **Quit** with unsent text (`flushed`).
        (Done except **Open backups** and **Quit**. Drag and `flushed` were called directly.)
  - [x] Open the web view's inspector (debug build) in each window: no `... not allowed` errors in
        the console.
- [x] If a call is refused, add its `allow-…` line to the right file in `capabilities/` (and tell the
      Mac session in the report), do not widen both files.

## Item 3. Branch: `fix/macos-hidden-windows` (1 commit, `6c9e786`, on top of `15ae66d`)

**Problem.** Design 15.7 said nobody had measured whether a hidden WKWebView keeps its timers and
receives events on time. It matters because a closed note is only hidden while it retries its
unsent text, and the sync engine (`sync.ts`, `buffer.ts`) runs on timers inside each window.

**What I did.** A throwaway Tauri 2 app on the Mac (not in the repo) with two windows, `a` visible
and `b` created hidden. Each window ran a 1 s `setInterval` and a chain of 1 s `setTimeout`s, and
Rust sent an event every second. 12 minutes in phases: `b` hidden, both hidden (7 min), `a`
minimized, the whole app hidden (`app.hide()`), shown again. Every line was logged from Rust.

**Result.**
- A hidden window runs 1 s timers **every 2 s** (median 2000 ms, largest 2107 ms). It stays at 2 s
  after 5 minutes, minimized and with the app hidden: no stall, nothing lost. A visible window kept
  1004 ms.
- Events from Rust arrived in 1 ms (median) and at most 7 ms, except one 296 ms outlier with the
  app hidden.

**What changed.** Only `docs/02-technical-design.md`: the macOS result in 15.7 and the N1 row. **No
code, no test, no changelog line.** The engines stay in each note window: the idle save, the poll
and the retries just run up to about 2 s later in a hidden window.

**Limits (also written in 15.7).** The Mac was kept awake with `caffeinate -d -i`. I could not see
the screen, and after `show()` the last phase still reported `hidden`, so a window back on screen
was not measured by this run. A Mac with the display asleep or the lid closed was not tried.

**Check on Windows**
- [x] Read the new text in 15.7: does it match the numbers above and the code (`IDLE_MS`,
      `MAX_WAIT_MS`, `POLL_MS` and `BACKOFF_MS` in `src/sync.ts`; the retry in `src/buffer.ts`)?
- [x] CI is green (docs only, nothing to run locally). (None runs for text alone.)
- [x] If you disagree with "no change needed", say why before merging.
- [x] Open a PR if it is good ("Record the macOS measurement of hidden windows"), no AI text.

## Item 4. Branch: `fix/settings-writes-off-main-thread` (1 commit, `a6a6421`, on top of `d72bcac`)

**Problem.** `set_pinned`, `set_color` and `set_font_size` in `src-tauri/src/windows.rs` were plain
`fn` commands, which Tauri runs on the main thread. Each one calls `Store::update`, which wrote
`settings.json` (with `sync_all`, a full flush; on a Mac that can take tens of milliseconds) while
holding the settings mutex. So a click on pin or colour, or holding the text size key, stopped
every window from drawing for the length of the write. `note_state` (also on the main thread) and
the list poll wait for the same mutex.

**Fix.**
- The three commands are `async fn`, like `write_note` already is. They take a `VIEW_ORDER` mutex
  for their whole body (no `await` inside), so two quick clicks cannot apply out of order: without
  it, two workers could update the store in one order and emit the events in the other.
- `settings.rs`: `Store` has a second mutex, `saving`. `update`, `set_font_size` and `forget`
  change the memory under `inner`, **drop it**, then call `persist`, which takes `saving`, reads
  the settings **as they are then** and writes. Writes go one at a time and the last on disk is
  the newest; nobody asking for the settings waits for the disk.
- 3 new tests in `settings.rs` (`persist` takes the writer as a closure, so no `AppHandle`): the
  settings are free while the file is written; a write after a change saves the change; a failed
  write is not an error and an unwritable store writes nothing.
- `docs/02-technical-design.md` 15.2 and a `CHANGELOG.md` line.

**Not changed (on purpose).** `put_away` (a window event, main thread), the tray's `pin_all`, and
the writes to `notes.json` still write where they are called. They are one write each, not
repeated by a held key. Dropping `sync_all` for `settings.json` was considered and not done: an
empty file after a power cut would be set aside and the pins would reset.

**Checked on the Mac:** `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked` (71 pass), `npm test` (177 pass). **Not seen:** the windows. This session
cannot capture the screen, so I did not watch pin, colour or text size work.

**Check on Windows**
- [x] `cargo fmt --check`, clippy, `cargo test --locked`, `npm run build` and `npm test` pass; CI
      green on both systems.
- [ ] A debug build with its own profile (see item 1): pin on and off (the window stays on top or
      not, the tray's pin item follows), pick each colour, change the text size with the keys and by
      holding one: the size ends on the last step and **every** open note window shows it.
      (Pin, colours and one size on three windows done by calling the commands; tray item and keys
      not tried.)
- [x] Two note windows: pin one, colour the other; restart: both come back as they were
      (`settings.json` is whole).
- [x] Look at the new code: is `VIEW_ORDER` needed, or too much? Is anything in `apply_view`
      (`set_always_on_top`, `set_background_color`, the tray item) a problem from a worker thread
      on Windows? (It works on the Mac's build, which I could not watch.)
- [x] Open a PR if it is good ("Write the settings off the main thread"), no AI text.

## Pull requests

Open each (items 1 to 4) against `main` (`gh pr create`), titled in the style of the repo's history, for example
"Ask the keychain once" and "Limit each window to its own commands". Describe the problem, the fix
and what you ran. No AI text. Do not bump the version or tag a release (`CLAUDE.md`: only when
asked).

## Not part of these branches (do not fix here)

Other findings from the review, left for later: a stale timer in `flush_all`
(`windows.rs`), and the writes still on the calling thread listed under item 4.

## Report back

When they are merged, tick the boxes above in this file, add a line per item with the PR link
and what you found, commit it to `main` and push, so the Mac session can read it with `git pull`.
