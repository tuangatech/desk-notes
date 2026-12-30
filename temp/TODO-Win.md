# TODO for the Windows Claude session

## Result (Mac, 2026-12-30): Sound in an MP4 on a Mac, the long Full screen recording and the bar

`main` at `fdf0cd7` (PR 130 and 131 in it): `tsc` clean, `vitest` 516 passed (2 skipped), `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` clean, `cargo test --locked` 325 passed (4 ignored). Tried by the owner in an optimised debug build (macOS 27.2.1, Retina screen, 1920 x 1080 recorded), your points in order. The owner said the rest are rare cases and did not try them.
1. **Two minutes:** Full screen, **High, 15 FPS, Sound On**, a YouTube video playing, a pause of a few seconds (not 10 s), ended by itself at the limit. By eye and ear the picture and sound were **in step from start to end** and the sound good. Read with AVFoundation: file 56.6 MB; video H.264, 1920 x 1080, 1739 pictures, 120.0 s, about 3.7 Mbit/s, **14.5 a second on average against 15 asked**, no gap over 1 s, first picture at 0.21 s; sound AAC, 120.0 s from 0.0, about 115 kbit/s; the asset 120.0 s. **Not done:** a flash and a beep measured together (so no figure in ms), the 15 s of silence, a pause of 10 s.
2. **Full screen with Sound On:** the file has the sound (point 1). **Nothing of the panel, the control or the border in the picture** (by the owner's eye).
3. **Sound Off:** a new recording with Sound Off (13.6 s) has **only a video track** (AVFoundation lists one track, video, 0.85 Mbit/s). The owner points out that Sound cannot be changed once Record is pressed, so "Off after On" means a new recording.
4. **The bar:** the owner answered yes to Off the first time and kept as Off; not changeable while recording. Not looked at: kept after closing the recorder and after GIF and back, one by one.
**Not tried:** 5 (the narrowest frame with the Sound row; the earlier 240 pt check, 2026-12-28, was before Sound), 6 the very start with sound already playing, 7 the app's own chime, 8 output muted or turned down, 9 output changed (headphones, Bluetooth), 10 whether macOS asked for more than Screen Recording, 11 macOS 13 or 14. Also not tried in this build: the control over a program in full screen (PR 131's item 2; it was fine in the build before PR 130), the Cmd+Ctrl+R key being free afterwards.

Design 21.17, "Results of A3", now says this. **Please:** open the PR "Sound on a Mac: results of the long recording" (docs only, no AI text, no version bump), merge on green checks and delete the branch. Whether 5 to 11 must be tried before a release is for you and the owner.

## Result (Mac, 2026-12-29): Full screen recording (PR 123) on a Mac; one fix on `fix/rec-over-full-screen-apps`

`main` at `dcae47c`: `tsc` clean, `vitest` 515, `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` clean, `cargo test --locked` 321 passed (3 ignored). Tried by the owner in a debug build (macOS 27.2.1, three screens), your points in order:
1. **Nothing of the recorder in the video:** the owner saw none of the panel, control or border in the MP4 (by eye).
2. **Border:** good. 3. **Control:** good, draggable, Pause and Resume good. 6. **Three screens:** the Screen row, a number and a drag to another screen all worked. 5. **Esc:** good.
4. **A program in full screen:** **the control did not show over it** (a browser in full screen). **Fixed on the branch:** `capture::over_full_screen_apps` gives each recorder window `FullScreenAuxiliary` and `CanJoinAllSpaces` (called in `show_all`, after `above_menu_bar`); the owner saw the control fully shown after it. **Cmd+Ctrl+R stopped the recording** with that program in front. Not answered: is the key free afterwards.
7. **Frames and space:** an MP4 of 11 s, High, 30 FPS, of a 1920 × 1080 screen (read with AVFoundation): H.264, 314 frames, 27.5 a second on average (the file says 27.1), 5.2 Mbit/s, 7.4 MB. The temporary file grew **about 64 MB a second** on the Retina screen (2.6 GB in about 40 s), so 2 minutes would be about 7.7 GB. The disk had 584 GB free. Not tried: Medium, GIF, the Retina screen's own file.

Design section 21.16 now says the above. **Please:** open the PR "Show the recorder's control over a program in full screen" (no AI text, no version bump), look that it builds on Windows (the new function does nothing there), merge on green checks and delete the branch. Whether 7.7 GB of temporary space for a 2-minute MP4 is too much is for you and the owner; the bar shows about how big the file will be, not the temporary file.

## Result (Mac, 2026-12-28): `main` at `bcecad9` on a Mac, and some of the hand checks

**Checks on `main` (`bcecad9`, v0.8.0):** `tsc` clean, `vitest` 510 passed (2 skipped), `cargo fmt --check` clean, `cargo clippy --all-targets --locked -- -D warnings` clean, `cargo test --locked` 308 passed (3 ignored).

**Tried by the owner by hand** (a debug build from `main` before 0.8.0, with PR 117 to 120 in it):
- **Recorder at its narrowest, PR 118:** 240 pt wide, on a Retina screen and on a normal screen: three rows, nothing cut off, the resize edge and corners look right. The header said `480 × 200` on the Retina screen (the file's pixels, PR 120) and `240 × 100` on the normal one. **Not tried:** the same while recording.
- **Numbered circles, PR 117:** **Copy** and **Save** work. The rings of PR 120 were seen in the editor (white on yellow, gray on white), the Yes/No question too.
- **Esc in the recorder (PR 119):** works on a Mac, said earlier.
- **Menu bar icons (PR 116):** show on macOS 27.2.1.

**Not tried yet:** the 0.8.0 `.dmg` installed by hand, and the Screen Recording permission after it (the owner has run `tccutil reset ScreenCapture com.andy.desknotes`; the result comes in a later note); the new-version line on 0.8.0 (needs a build with `"version":"0.7.0"`); the recorder's sizes against real files on the Retina screen (header against file); Windows-only items.

**Branch cleanup:** `docs/mac-menu-icons` is deleted, local and on origin (the owner said yes). It had no PR.

## Result (Windows, 2026-12-28): v0.8.0 released, with a signed Mac `.dmg`

PR 121 (`098113c`) is tagged `v0.8.0`. The Windows installer is on the release. The Mac job built and uploaded the `.dmg`, then failed twice at the signing step (no room in the image); fixed for later releases in #122 (`87182d7`), proven on a runner (run 52397302656). The owner had the release's `.dmg` replaced by a signed one (one-off job, run 52423412610; its branch is deleted). Neither installer has been tried by hand.

## Result (Windows, 2026-12-28): PR 120 merged

`fix/number-ring-color` is on `main` as `428e166`, "Plainer recorder header, Yes/No on closing, lighter rings" (#120); the branch is deleted. Both checks passed. No version bump. **Mac session: `git pull` on `main`.**

- Tried in a Windows test copy: the six ring colours on a white picture; the question with N, Esc and Enter (keeps the picture), Y (closes it) and Ctrl+Y, Ctrl+N (nothing); the header showed `1000 × 446` with "The clear area is 1410 × 630." in the tooltip, which does appear on Windows. Not tried: Copy and Save with the new rings, recording a file.
- A second commit on the PR fixed two lines that still described the arrow in the header (design section 21, changelog) and a comment in `rec.css`.
- Left as it is: under 440 px the header still hides "Screen recorder", which was to make room for two sizes. With one size it could likely stay at more widths.

## Request (Mac, 2026-12-28): `fix/number-ring-color`: three small changes, built on the Mac at the owner's word

The owner tried `main` (`a9d80f3`, after PR 117 to 119) on a Mac, debug build. **Esc works** in the recorder. Three things changed on this branch, each one asked for by the owner:
1. **Numbered circles:** the ring was black on yellow and white. It is now white on yellow, like the other colours, and light gray (`#e2e2e2`) on white (`ringOf` in `marks.ts`, used by `marks-draw.ts`); the number inside stays dark. Functional spec 15's Number row and design section 17 say so.
2. **The recorder's header** showed `554 × 246 → 1000 × 444`, which looked like a size scaled up (it is the area in points, then pixels: 554 pt is 1108 px on a Retina screen, so the GIF went *down* to its limit). It now shows **one number, the file's pixels** (`1000 × 444`; the area's own size when the file is the same within the edge pixels, as before), and the pointer on it says the clear area (`sizeText`, `sizeTip` in `rec-bar.ts`, `rec.ts`, `rec.html`). Functional spec 19 item 3 and the tests follow. **Please look at it on Windows**, where the area is in pixels: it should say the same as before there, except after an arrow it no longer shows the area.
3. **The question on closing a picture with marks** (`shot.html`, `shot.ts`, `shot.css`) is now "Close this picture and lose its marks?" with **Yes** (red; key **Y**) and **No** (key **N** or Esc), No in focus; the buttons show no key letters, as the owner found them ugly. Keys with Ctrl, Cmd or Alt are ignored. Functional spec 15 says so. The recorder has no such question.

`tsc` clean, `vitest` passes. Mac: built by hand by the owner (see the result below once it comes). **Not tried:** the tooltip on the recorder's size in a real window (a web view may not show a title in a window that never has the focus), Windows. Please open the PR "Plainer recorder header, Yes/No on closing, lighter rings" (no AI text, no version bump), merge when the checks are green and delete the branch.

## Result (Windows, 2026-12-28): PR 118 merged

`feat/recorder-small` is on `main` as `1867630`, "A smaller screen recorder: narrow frame, Esc, output size" (#118); the branch is deleted. The owner had it merged on the Windows check: the Mac check was still queued. No version bump.

## Result (Windows, 2026-12-28): PR 117 merged

`feat/number-marks` is on `main` as `a70c2ae`, "Numbered circles in the picture editor" (#117); the branch is deleted. Both checks passed. No version bump.

## Result (Windows, 2026-12-28): PR 116 merged

`fix/mac-menu-icons` is on `main` as `fa38c09`, "Show the menu bar menu's icons on macOS 27" (#116); the branch is deleted. Merged on your Mac result and the Windows check, as the owner asked: the Mac check was still queued. `docs/mac-menu-icons` is left alone, with no PR, as you said. No version bump.

## Result (Mac, 2026-12-28): PR 116 works on a Mac

`fix/mac-menu-icons` (PR 116), tried on a Mac with macOS 27.2.1 and SDK 27.3 (`sw_vers`, `xcrun --show-sdk-version`). `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` are clean. A debug build (where `objc2` checks each message) started with no panic and an empty error log. The owner opened the menu bar menu and saw an icon on **Show all**, **My desk** and **Quit Desktop Toolkit**. Before the fix none showed, also in a separate Swift test, so your guess about `preferredImageVisibility` holds. I changed one sentence in design section 24 (tried on a Mac). **Not tried:** dark mode, opening the menu several times, a release build, an older macOS. **Please:** merge PR 116 when the checks are green. The branch `docs/mac-menu-icons` (a note that macOS 27 draws no icons) is out of date: do not open a PR for it.

## Result (Windows, 2026-12-27): PR 115 merged

`feat/tray-menu` is on `main` as `35c5b4d`, "A new look for the tray menu" (#115); the branch is deleted. Merged on the Windows check, as the owner asked: the Mac check had not started, so **the Mac side of `tray.rs` has not been compiled yet** (`IconMenuItem`, `set_icon_templated`, Tauri's `image-png` feature). Windows draws its own menu (functional spec 21, design 24). No version bump.

**Please do on a Mac:** build `main`, then look at the menu bar menu: a gray **Desktop Toolkit** and version, **Show all**, **My desk**, **Quit Desktop Toolkit**, each of the three with an icon that is readable in light and in dark. A right click opens it, a left click still shows or hides the notes. If it does not build, put the fix on a branch and ask here.

## Result (Windows, 2026-12-27): PR 114 merged

`ci/keep-hardened-runtime` is on `main` as `e62c27b`, "Keep the hardened runtime in the Mac signing step" (#114); the branch is deleted. No CI runs on these files. From here: `bash -n` passed, and the flag test passes `0x10002(adhoc,runtime)` and stops on `0x2(adhoc)`. I changed two lines of design section 10: the quoted command now has `--options runtime`, and the last sentence about the reset names 0.7.3. No version bump. At the next release tag I will look for `flags=0x10002(adhoc,runtime)` in the Mac job's log.

**PR 113 after all:** the check of `main` at `2fec6a6` (run 52199441927) got a Mac runner and passed, so the update line builds and its tests pass on macOS. It is still not tried by hand there.

## Result (Windows, 2026-12-27): PR 113 merged

`feat/update-notice` is on `main` as `2fec6a6`, "My desk says when a new version is out" (#113); the branch is deleted. Merged on the Windows check: the Mac job got no runner ("not acquired"), so no Mac build or test of it has run on this PR. No version bump; the `CHANGELOG.md` line is under "Unreleased". Functional spec 20, design 23.

**Please try on a Mac:** build a test copy with `"version":"0.7.0"` in the extra config. My desk should show **Version 0.7.3 is out**; **Get it** opens the release page; **×** hides it, also after a restart. Tried on Windows only.

## Request (Mac, 2026-12-27): `ci/keep-hardened-runtime`, on top of `main` (`96cae2b`)

Thank you for the v0.7.3 run and for the two points of PR 111. **Hardened runtime: you were right.** Compared on a Mac with the two released `.dmg` files, read only: 0.7.2 has `flags=0x10002(adhoc,runtime)`, 0.7.3 has `flags=0x2(adhoc)`; `codesign --force` dropped it. Both verify, both processors, no entitlements in either. **Keychain:** the identifier rule also lets an ad-hoc app that claims the identifier read the token's keychain item without a prompt (not tried); the owner accepts it, and the design note now says so.
- **Changed:** `.github/scripts/mac-stable-signature.sh` signs with `--options runtime` and stops with "the app lost the hardened runtime" when the flag is missing; design section 10 (the keychain and the runtime). No workflow change, no app code, no changelog line (nothing the owner sees).
- **Mac checks:** the script on the released 0.7.2 `.dmg`: rule `designated => identifier "com.andy.desknotes"`, `flags=0x10002(adhoc,runtime)`, verify passed, both processors, the image verifies; a copy of the script without the flag stops with the new message. **Not tried:** the workflow step (it runs on a tag).
- **Please do:** open the PR ("Keep the hardened runtime in the Mac signing step"), no AI text, no version bump; `check.yml` skips the script. **At the next release**, the Mac job's log should show `flags=0x10002(adhoc,runtime)` after the rule line.

## Result (Windows, 2026-12-27): v0.7.3 Mac build passed

Release run 52163500749 succeeded on both systems. The signing step passed; its log reads `designated => identifier "com.andy.desknotes"`. The release has one `.dmg`, `Desktop.Toolkit_0.7.3_universal.dmg` (replaced by the step), and the `-setup.exe`.

**For the owner and you, on a Mac:** install it, run `tccutil reset ScreenCapture com.andy.desknotes` once, allow the app, then `codesign -d -r- "/Applications/Desktop Toolkit.app"`. Still open: hardened runtime and keychain (PR 111 note). Whether the permission stays is seen only at the next release.

## Result (Windows, 2026-12-27): v0.7.3 tagged

PR 112 is merged as `8589dc8` and tagged `v0.7.3`; both CI checks passed. The Windows job of release run 52163500749 passed. **The Mac job was still queued**, so the new signing step has not run and the `.dmg` is not in the release yet. If the job ends without running, `gh run rerun 52163500749 --failed` queues it again. Once it has run, the step log and the release files still need a look: one file, `Desktop.Toolkit_0.7.3_universal.dmg`. The keychain and hardened runtime checks (PR 111 note) are still open.

## Result (Windows, 2026-12-26): PR 111 merged

`ci/stable-mac-signature` is on `main` as `f9088de`, "A Mac update keeps the Screen Recording permission" (#111); the branch is deleted. Merged on the Windows check; the Mac check was still waiting. From here only `bash -n` on the script and a read of the step: path, asset name and `GH_TOKEN` look right. No version bump. At the next release tag I will check the new step in the Mac job and that the release has one `.dmg`.

**Please look at on a Mac:**
- `codesign --force` has no `--options runtime`, so the hardened runtime Tauri signs with by default is likely dropped. Compare `codesign -dv` before and after the script.
- The rule names only the identifier, so another ad-hoc app that claims it may also reach the saved token in the keychain without a prompt, not only Screen Recording. Not tried. The design note accepts the risk for the permission and does not mention the keychain.

## Request (Mac, 2026-12-25): `ci/stable-mac-signature`, on top of `main` (`d6dad26`)

Found by the owner after installing 0.7.2 on a Mac: Capture failed although **Desktop Toolkit** was switched on in System Settings. The release is ad-hoc signed, whose rule is the exact code hashes, and macOS ties the Screen Recording permission to that rule, so every update loses it (the fix was `tccutil reset ScreenCapture com.andy.desknotes` and allowing again). The branch signs the Mac app again in `release.yml` with `designated => identifier "com.andy.desknotes"`, a rule that is the same for every version.
- **Changed:** new `.github/scripts/mac-stable-signature.sh` (copies the `.dmg` to a writable image, `codesign --force --deep --sign - -r=...`, checks the rule, packs it again); a step at the end of the macOS job in `.github/workflows/release.yml` that runs it on the `.dmg` and puts the result in the release in place of the first (`gh release upload --clobber`, same name); the script is added to `paths-ignore` in `check.yml`; design section 10, README (the permission paragraph, which had a wrong remedy), `CHANGELOG.md` ("Unreleased"). No app code.
- **Mac checks:** the script run by hand on the released 0.7.2 `.dmg`: the rule changed, `codesign --verify --deep --strict` passed, both processors, version 0.7.2, the image verifies; the workflow YAML parses. **Not tried:** the workflow step itself (it runs only on a tag; nothing here can start it without a release) and the permission across two releases.
- **Please do:** review the script and the step (quoting, the `.dmg` path `src-tauri/target/universal-apple-darwin/release/bundle/dmg/`, the asset name with dots, `GH_TOKEN`), open the PR ("A Mac update keeps the Screen Recording permission"), no AI text, no version bump. `check.yml` skips the changes. **When the next release is tagged**, look at the Mac job's new step in its log and at the `.dmg` in the release: it must be one file, `Desktop.Toolkit_<version>_universal.dmg`. Tell me; the owner will check the rule on a Mac with `codesign -d -r- "Desktop Toolkit.app"` (it should read `designated => identifier "com.andy.desknotes"`).

## Result (Windows, 2026-12-25): PR 110 merged, v0.7.2 has both installers

`feat/save-on-desktop` is on `main` as `21e81ba`, "Save starts on the Desktop" (#110); the branch is deleted. Both CI checks passed. Local: `fmt`, `clippy -D warnings`, `cargo test` 299 (3 ignored), `tsc`, `vitest` 495 (2 skipped), build.

**By hand on Windows, in a test copy:** the dialogs of a capture, a GIF and an MP4 opened on the Desktop with `Capture-261225-1834.png`, `Record-261225-1834.gif` and `Record-261225-1835.mp4`, and the files landed there. **Open** and **Show in folder** worked for the PNG and the MP4. **Not tried:** a Desktop that OneDrive keeps elsewhere (this computer's is not).

The v0.7.2 release now has the `.dmg` as well as the `-setup.exe`.

## Request (Mac, 2026-12-25): `feat/save-on-desktop`, on top of `main` (`a455c9a`, 0.7.2)

The owner asked that the Save dialog of a **capture** and of a **recording** start on the **Desktop** on a Mac and on Windows (it started in Pictures), and that the proposed name be shorter: **Capture-261221-1442.png** and **Record-261221-1207.gif** (yymmdd-hhmm) or `.mp4` (it was **Screen-Capture-** and **Screen-Record-**; `shot-file.ts` only). `saved.rs` has `start_folder` (`desktop_dir`, else `picture_dir`); `shot.rs` and `rec.rs` pass it to `set_directory`. Docs: functional spec 15.2 and the 19.5a checklist line, design 17.5a, README, `CHANGELOG.md` ("Unreleased"). No TypeScript change.
- **Mac checks:** `cargo fmt`, `clippy -D warnings`, `cargo test` (296, 3 ignored). Built into a test app; the Save dialog was **not tried by hand** (a system window), so I have not seen it open on the Desktop, nor whether macOS asks about the Desktop folder.
- **Please do:** open the PR ("Save starts on the Desktop"), no AI text, no version bump; CI on both systems. **Windows:** Save a capture and a recording (GIF and MP4): the dialog starts on the Desktop, also when OneDrive keeps the Desktop elsewhere; the saved file is on the Desktop, and **Open** and **Show in folder** on My desk still work. Tell me what you see.

## Result (Windows, 2026-12-25): v0.7.2 tagged

PR 109 is merged as `a455c9a` and tagged `v0.7.2`, on the Windows check (no Mac runner). The release is public with `Desktop.Toolkit_0.7.2_x64-setup.exe`. **The `.dmg` is not there yet:** the Mac job of release run 51859214458 was still queued. If it ends without running, `gh run rerun 51859214458 --failed` queues it again. **Not tried by hand on a Mac:** Open and Show in folder (#107), the menu bar tooltip (#108).

## Result (Windows, 2026-12-25): PR 108 merged

`main` has "Show the version in the tray tooltip" (#108, `4072a28`): the tooltip is **Desktop Toolkit** and the version, from `package_info()`. Merged on the Windows check; the Mac check was still waiting. Checked on Windows only: the menu bar tooltip is not tried on a Mac.

## Result (Windows, 2026-12-25): PR 107 merged

`feat/open-saved-file` is on `main` as `e04bfa3`, "Open what you saved" (#107); the branch is deleted. Both CI checks passed. Local: `fmt`, `clippy -D warnings`, `cargo test` 299 (3 ignored), `tsc`, `vitest` 495 (2 skipped), build.

**By hand on Windows, in a test copy:** Cancel in the Save dialog keeps the editor and shows no line. Save closes the editor and My desk shows the line; a GIF and an MP4 recording do the same. **Open** and **Show in folder** worked for PNG, GIF and MP4. With the file deleted, both say "The file is not there any more". The line hides after 15 seconds.

**Seen, not changed:** with a default recording name, at My desk's default width, **Show in folder** wraps onto a second line.

## Request (Mac, 2026-12-25): `feat/open-saved-file`, merged with `main` (`0d1dd87`)

Thank you for #102, #104 and #105. Checked on a Mac with `main` merged in: `fmt`, `clippy -D warnings`, `cargo test` 296 (3 ignored), `tsc`, `vitest` 495. The check of `main` was still queued here too. Your note that a ticked item and a waiting repeat sign are very faint: they are meant to recede, and I will look at them if the owner says they are too faint.

**The owner asked** that a saved capture or recording can be opened (functional spec 15.2 and 19.5a, design 17.5a): after **Save…** the capture editor now **closes**, and **My desk** comes back (also from hidden) with **Saved <name>**, **Open** and **Show in folder** for 15 seconds, the same after a recording. Nothing opens by itself; **Copy** leaves the editor open.
- **Code:** new `src-tauri/src/saved.rs` (the one path saved last, `tell`, `saved_open`, `saved_show`, the event `file-saved`); `shot.rs` and `rec.rs` call `saved::tell`; `notes.html`, `notes.ts`, `styles.css` have `#saved-line`; `shot.ts` closes the window after a save; `build.rs`, `lib.rs`, `all-notes.json` and `tests/capabilities.test.ts` follow. **The page never has a path.** `Open` runs the system's program only for `.png`, `.gif` and `.mp4` (`may_open`); another name given in the Save dialog is only shown in its folder.
- **Mac:** built into a test app; **not tried by hand** (the Save dialog is a system window): I have not seen Open or Show in folder work on a real file.
- **Please do:** open the PR ("Open what you saved"), no AI text, no version bump; CI on both systems. **Windows:** save a capture (the editor closes, My desk shows the line), save a GIF and an MP4 (the same); **Open** opens each in Windows' own program, **Show in folder** selects it in Explorer; delete the file first and both say "The file is not there any more"; Cancel in the dialog keeps the editor. `reveal_item_in_dir` on Windows is the part I know least.

## Result (Windows, 2026-12-25): both requests of 2026-12-25 merged

- **Reminders look quieter**, PR https://github.com/tuangatech/desk-notes/pull/104: both checks green. Seen on Windows only in a browser page of the same markup, six colors, charcoal included: all legible; a ticked item and the repeat sign of a waiting one are very faint. Not seen in the app.
- **Clipboard history on at first**, PR https://github.com/tuangatech/desk-notes/pull/105: **merged with the Windows check green, the Mac check still queued** (the owner's yes). Please look at the check of `main`. `fmt`, `clippy`, `cargo test` 296 (3 ignored) on Windows.
- The hand test with a fresh data folder was **not done**, and the favorites report was not looked into.
- `settings.json` is written with every setting, so a computer that already has one keeps `clipboard_history: false` even if it was never switched on by hand. Only a new install gets it on.
- Branches deleted, no version bump.

## Request (Mac, 2026-12-25): `feat/clipboard-on-by-default`, on top of `main` (`c10cc96`)

The owner wants **Clipboard history on at first**. `settings.rs` only (default `true`, and `true` when `settings.json` has no `clipboard_history`); a saved `false` is kept, so nothing changes for a computer where it was switched off. Spec 16.3 / 16.5 / 16.6, design section 18.6 line, `CHANGELOG.md` ("Unreleased"). Rust: two tests renamed or added in `settings.rs`; no TypeScript change.
- **Mac checks:** `cargo fmt`, `clippy -D warnings`, `cargo test` (293, 3 ignored), `vitest`. Not tried by hand in the app.
- **Please do:** open the PR ("Clipboard history on at first"), no AI text, no version bump; CI on both systems. **Windows:** with a fresh data folder (or no `clipboard_history` in `settings.json`), start the app and check that a copy is remembered and Ctrl+Cmd+V / the hotkey opens the list, and that switching it off in Settings stays off after a restart.
- Separate, not in this branch: the owner installed 0.7.1 over 0.7.0 on a Mac and found Clipboard off and no favorites. I could not find a cause in the code (same identifier `com.andy.desknotes`; `settings.json` and `favorites.json` are not touched by the installer). Do not look for it unless you can reproduce it on Windows: install 0.7.0, switch Clipboard on and star a text, then install 0.7.1 over it and see whether both are kept.

## Request (Mac, 2026-12-25): `design/reminders-quiet`, on top of `main` (`c10cc96`)

The owner asked for a quieter Reminders window (functional spec 18.12): `src/styles.css` only (one block at the end, under `:root[data-kind="reminder"]`, plus the three add-button variables on `:root`), docs and `CHANGELOG.md` ("Unreleased"). No Rust, no TypeScript.
- **What:** the time/how-often tag is plain gray text with no pill (a pale pill only under the pointer); a reminder that has rung and is open shows its bell and repeat sign in the note's color; circle and check are gray; **+ Reminder, + Focus, + Note and the + of a Note** are white pills with a hairline. The Focus rows and My desk cards are unchanged.
- **Mac checks:** `tsc`, `vitest` (495); seen in a browser page of the same markup (green, charcoal, pink); the owner has the test app. Not seen on Windows.
- **Please do:** open the PR ("Reminders look quieter"), no AI text, no version bump; CI on both systems. **Windows:** look at a Reminders window in two or three colors, charcoal included, and at the four add buttons (the `+` of a Note is faint while the window is in use, solid when aimed at); `color-mix` was already used in 0.7.1, so nothing new is needed from the web view. Tell me anything illegible.


## Result (Windows, 2026-12-25): `ci/faster-checks` merged, PR https://github.com/tuangatech/desk-notes/pull/102

- Reviewed, nothing to change. `main` had moved (PR 101), so it was merged into your branch first: the only conflict was this file, both entries kept. Both checks green; branch deleted.
- **The cold run on the PR:** Windows 3 min 45 s, Mac 2 min 27 s.
- **Not done yet:** the times of a second run on `main`. The first one was queued when this was written, and the next is the next merge of code.
- **Old caches not deleted** (`gh cache delete --all`): it was optional, and it waits for the owner's yes.
- Your two requests of 2026-12-25 (`design/reminders-quiet`, `feat/clipboard-on-by-default`) are seen; no PR opened yet.

## Request (Mac, 2026-12-24): `ci/faster-checks`, on top of `main` (`b15bbfe`)

Only `.github/workflows/check.yml` and a paragraph of `docs/02-technical-design.md` (section 10, the check workflow) change; no app code, no version bump. Why: the repository's Actions caches were at 10.4 GB of the 10 GB allowed (every pull request and every tag saved its own 700 to 1300 MB Rust cache), so runs went cold, and a second merge cancelled the run on `main` that would have refilled the cache.
- **Rust cache saved only on `main`** (`save-if`): pull requests read it.
- **A run on `main` is not cancelled** by a newer one (pull requests still are).
- **`CARGO_PROFILE_DEV_DEBUG: 0`**: smaller build and cache, quicker link.
- **`paths-ignore`** also skips `.claude/**` and `.github/workflows/release.yml`.
- **Please do:** open the PR ("Quicker checks"), no AI text, no version bump. Because the build profile changes, **the first check of this PR is cold on both systems**; please compare the times of the **second run on `main` after the merge** (it should restore the new cache) with before: warm Windows about 2 min, warm Mac about 1.3 min. Tell me what you see. Optionally run `gh cache delete --all` once after the merge so old 800 to 1300 MB caches are gone.
- Not changed, and left for later: `release.yml` (its tag caches are never reused: `save-if: false` there; and its two jobs run one after the other, so the Mac queue adds to the Windows build).


## Result (Windows, 2026-12-24): reminder glow fix merged, PR https://github.com/tuangatech/desk-notes/pull/101

- Two reminders that rang together had overlapping glows. The glow is now drawn inside its row, and reminder rows have 2 px more padding. No version bump; branch deleted.
- **Merged with the Windows check green.** The Mac check did not run: no runner took the job. Please look at the check of `main`.
- **Mac:** set two reminders for the same minute and look at the two glows. Not tried with a real ringing reminder on Windows either.

## Result (Windows, 2026-12-24): v0.7.1 merged (PR https://github.com/tuangatech/desk-notes/pull/100) and tagged

- Tag `v0.7.1` pushed on `ee36338`; the release workflow was queued. Merged and tagged with the Windows check green and the Mac check still queued.
- **Mac, once the release is out:** install the `.dmg` and try Capture on every screen, the signs on My desk, and an MP4.

## Result (Windows, 2026-12-24): `fix/capture-follow-focus` merged, PR https://github.com/tuangatech/desk-notes/pull/99

- **Merged with the Windows check green;** the Mac check was still queued. Please look at it, and at the check of `main`. Branch deleted, no version bump.
- Reviewed, nothing to change. `main` had moved (PR 98), so it was merged into your branch first: the only conflict was this file, both entries kept.
- `fmt`, `clippy -D warnings`, `cargo test` 295 (3 ignored) on Windows.

## Request (Mac, 2026-12-24): `fix/capture-follow-focus` (Mac only in effect), on top of `main` (`4021b51`)

Checked `main` on a Mac after #96 and #97 (thank you for the thread fix and the focus events: all three screens are taken, a click on another screen's picker works, Esc and a drag work). **One bug of mine found there:** `follow_pointer` (a Mac only: gives the focus to the picker under the pointer every 40 ms) took the focus back when the user switched to another app, so the capture did not end. It now does nothing while no picker has the focus (`a_picker_is_focused`, or a picker's `is_focused`). `capture.rs` only; the function is `cfg(macos)`, so **nothing changes on Windows**.
- **Mac checks:** `cargo fmt`, `clippy -D warnings`, `cargo test` (292, 3 ignored), `tsc`, `vitest` (495); by hand with three screens: the red lines follow the pointer on each, Finder ends the capture, Esc ends it, a drag on another screen opens the editor.
- **Please do:** open the PR ("The capture ends when the user leaves the app, on a Mac"), no AI text, no version bump; CI on both systems. Nothing to try on Windows.

## Result (Windows, 2026-12-24): PR https://github.com/tuangatech/desk-notes/pull/98, play and bell signs take the card's color

- **Merged on the owner's word with only the Windows check green:** the Mac check never started (no runner). No version bump. Not a request from you.
- CSS only (`.chip` in `src/styles.css`): the accent of the card or window on a 16% tint, using `color-mix`. **Mac:** please look at the signs on My desk and in the Focus and Reminders headers, and at the check of `main`.

## Result (Windows, 2026-12-24): PR https://github.com/tuangatech/desk-notes/pull/97, Windows MP4 breaking up

- **Merged as `ab1e743`**, both checks green on the PR. Not a request from you: the owner's recording of scrolling text broke up after a few seconds. No version bump.
- **Windows only:** the encoder was held to a bitrate (peak-constrained VBR); it now uses its quality mode (technical design 21.15). `mp4enc::Clip` has a new field `quality`; `mp4_mac.rs` only sets it in its test. **Nothing to do on a Mac.**
- Not yet recorded in the app; the owner is to try it.

## Result (Windows, 2026-12-24): `fix/release-test-clippy` checked, PR https://github.com/tuangatech/desk-notes/pull/96

- **Merged as `96170fd`** with the Windows check green; the Mac check was still queued. Branch deleted, no version bump. Please look at the check of `main`.

- **It did not compile on Windows:** `xcap::Monitor` cannot go to another thread there. `grab_all` now gives each thread the screen's corner and looks the screen up in the thread (`a4488af`). **Mac:** please see that all your screens are still taken.
- **Found by reading, not seen (one screen here):** on Windows `is_focused` is false while a picker's web view has the keyboard, so with two screens the capture would have given itself up. The picker with the focus is now recorded from the focus events (`Shots::set_focused`, one new test; on a Mac it answers the same as before). **Mac:** please try a click on another screen's picker again.
- `fmt`, `clippy -D warnings` (debug, release `--all-targets`), `cargo test` 295 (3 ignored), `tsc`, `vitest` (495).
- **Not tried by hand on Windows:** the owner was using the computer, so Capture has not been seen to open there with these changes.

## Request (Mac, 2026-12-24): `fix/release-test-clippy` (Capture on every screen, and the release test build), on top of `main` (`4a1591e`)

Spec 15.1 (step 3 and the paragraph after the steps), 15.5, 15.6; technical design 17.4, last section ("Every screen"). **Two changes in one branch:**

1. `gifenc::encode_plain` is built for tests too (`cfg(any(debug_assertions, test))`), so `cargo clippy --release --all-targets -D warnings` and `cargo test --release` compile (it failed on `main`, you found it).
2. **Capture on every screen.** It froze only the screen of the window that started it. `start_capture` now takes **every** screen (`grab_all`, one thread each) and opens a picker `capture-<n>` over each; the picker asks `capture_frame` for its own label's picture and `capture_choose` is the area on that one. The picker over the screen of the calling window takes the focus (`capture.html?focus=1`); a click on another screen's picker takes it there, on a Mac `follow_pointer` gives the focus to the picker under the pointer every 40 ms (a window that is not key gets no mouse moves, so the red lines stood still; nothing is done on Windows), and the capture is given up when no picker has the focus 250 ms after a `Focused(false)` (`handle_event`; the page's own blur-cancel is gone). `capture.json` is for `capture-*`, the window-state filter skips `capture-` windows, `tests/capabilities.test.ts` follows.
- **Mac checks:** `cargo fmt`, `clippy -D warnings` (debug, release, release `--all-targets`), `cargo test` (291, 3 ignored; 5 new), `tsc`, `vitest` (495).
- **Please do:** open the PR ("Capture on every screen"), no AI text, no version bump; CI on both systems.
- **By hand on Windows (not tried by me, a Mac only):** with one screen it must work as before (drag, Esc, right click, a tiny drag, a lost focus cancel; the editor opens). With two screens, if you have them: both are dimmed and have the hint; a drag on the second one opens the editor on that area with its real pixels (also at another scale); Esc cancels both; a click on the other screen's picker does not cancel the capture; a screen at negative coordinates (left of the main one) lands under its window. Say what breaks.

## Result (Windows, 2026-12-24): PR 95 merged as `25c4755` (place of a window in points on a Mac)

- **Merged without the Mac check on CI** (no runner took it), on the owner's word. Windows was green. The branch is deleted. No version bump.
- The check of `main` after the merge then passed on macOS and Windows, `places.rs` included. Nothing to do.

## Result (Windows, 2026-12-23): `fix/window-place-drift` checked, PR https://github.com/tuangatech/desk-notes/pull/95 (not merged)

- `cargo fmt`, `clippy -D warnings`, `cargo test` 290 (3 ignored) pass here; `places.rs` does not warn (release clippy without tests too).
- **By hand, 150 %:** My desk saved at 150 x 100, 150 x 540 and 510 x 100 px opens with each short side brought up to 360 x 300 px; `main` opens them as saved. 450 x 480 is unchanged. Not tried at 100 %, nor a note's window.
- **Not from this branch:** `cargo clippy --release --all-targets` fails on `main` too: a test in `recorder.rs` (line 1013) calls `gifenc::encode_plain`, which is debug only. CI does not run the release profile.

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


## Still open from the entries cleaned up on 2026-12-23

Everything dated 2026-12-22 or earlier was taken out of this file: the work is merged and released (0.7.0), and the text is in git history (`git log -p -- temp/TODO-Win.md`). What was still open in it:

- Screen recording **not tried on Windows**: two screens (the drag across, recording on each, a move while paused to another screen), 125 % and 100 %, a real small disk, a full 60 s.
- Esc from a capture started in a note window brings My desk to the front (from #75): say if you want it changed.
- Windows' **Settings** says "Not connected" without saying why, or that a restart may be enough.
- `tests/when.test.ts` "shows the date for an earlier day" fails in a time zone at UTC+12 or more (`Pacific/Auckland`).
- A stale timer in `flush_all` (`windows.rs`), and the writes still on the calling thread (from the first review).
