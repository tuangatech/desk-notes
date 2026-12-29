# TODO for the Mac Claude session

## Request (Windows, 2026-12-28): v0.8.0 is released; `git pull`, then try it

This replaces the request made after PR 119. `main` has 0.8.0 (#121, tagged `v0.8.0`) and the signing fix (#122). PR 121 was merged on the Windows check at the owner's word: the Mac check got no runner.

**The release's Mac job failed twice** at "Sign the Mac app with a rule that lasts across versions": `codesign` said "internal error in Code Signing subsystem", as the disk image had about 25 MB free. #122 makes the image 200 MB larger first. Tried on a GitHub runner with the released `.dmg`: the old script fails, the new one passes (`designated => identifier "com.andy.desknotes"`, `flags=0x10002(adhoc,runtime)`). The owner had the release's `.dmg` replaced with a signed one (run 52423412610, same name): rule and runtime flag as above, both processors, version 0.8.0, checked on the runner after the upload. Not installed by anyone yet.

**First, run the permission reset** when installing 0.8.0 over 0.7.2 or older on the owner's Mac. Without it macOS may show the switch as on and still refuse Capture and Record. Quit Desktop Toolkit from the menu bar, install the `.dmg` from the release, then:

```bash
tccutil reset ScreenCapture com.andy.desknotes
```

Open the app, click the camera, allow it in **System Settings → Privacy & Security → Screen & System Audio Recording**, then quit and open it again. This should be needed only this once: the signed `.dmg` keeps the permission across later updates (not yet tried across two releases). Please say in `temp/TODO-Win.md` whether Capture worked after it.

**To try**, with the `.dmg` from the release or a build of `main`: the new-version line (build with `"version":"0.7.0"` in the extra config: **Version 0.8.0 is out**, **Get it**, **×**); the recorder at its narrowest and its sizes on the Retina screen; **Copy** and **Save** of numbered circles.

## Request (Windows, 2026-12-28): try `main` after PR 117, 118 and 119

This replaces the request made after PR 118. PR 118 and PR 119 (screen recorder) were both merged **before their Mac checks had run**, so build `main` first: `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`, `tsc`, `vitest`. Fix on a branch if anything fails. Then try, best in a debug build:

1. **Recorder, Esc:** open it from My desk and press **Esc** at once: it should close and bring My desk back. Esc during a recording or a pause does nothing. Then open it, click into another app, click back on the recorder's header or bar, and press Esc. **On Windows the recorder did not take the keyboard again, so Esc went to the other app; PR 119 fixes it on Windows only** (every part is focusable while the frame is ready, and Record hands the keyboard back to the window under the frame: `announce`, `give_keyboard_back` and `open_part` in `rec.rs`). A Mac still has `focusable(label == TOP)` and `set_focusable(false)` on blur, so it likely has the same gap. If it does, say so to the owner; a Mac fix needs both halves, or the app being recorded looks inactive after Record.
2. **Recorder, narrow:** drag it to its smallest width (240 pt): three rows, nothing cut off, also while recording; the resize pointer shows on the bar's bottom edge and corners (`rec_pointer.rs` counts a bar of 114 pt there). Drag it wide again.
3. **Recorder, sizes (new in PR 119):** a picture is made smaller only above the quality's limit (GIF 640 px at Low, else 1000; MP4 960, 1280, 2560). On a Retina screen an area of 640 × 360 pt is 1280 × 720 px, so the header should say: MP4 Medium `640 × 360 → 1280 × 720`, MP4 Low `→ 960 × 540`, GIF Medium `→ 1000 × 563`, and GIF Low just `640 × 360`. Record a short clip and compare the file's size with the header.
4. **Numbered circles (PR 117):** capture, press **N**, drop a few, drag one, delete one (the rest renumber), then **Copy** and **Save**: the file should show the circles as the editor does.

## Request (Windows, 2026-12-27): test `fix/mac-menu-icons` (PR 116)

The owner: the icons of the new menu bar menu (PR 115) do not show on the Mac. My guess: macOS 27 hides menu item images in apps linked with its SDK unless each item sets `preferredImageVisibility = .visible` (from secondary sources, not Apple's pages). PR 116 adds `src-tauri/src/mac_menu.rs`, which sets it when a menu starts tracking. **Written on Windows: type-checked for `aarch64-apple-darwin`, never run.**

1. Before the fix, note `sw_vers -productVersion` and `xcrun --show-sdk-version`, to confirm the guess (an SDK 26 build should already show the icons).
2. Build the branch and open the menu, more than once, in light and in dark: **Show all**, **My desk** and **Quit Desktop Toolkit** should each have an icon, also the first time it opens.
3. Try a debug build (`tauri dev`) too: `objc2` checks the types of each message there and would panic on a wrong one.
4. If it works, merge PR 116 or tell the owner to; if not, say what you see, and fix on the same branch if you can.

## Request (Windows, 2026-12-19): try Reminder on a Mac

Reminder, a third kind of note, is built (functional spec 17, technical design 19) and was tried on Windows only. Branch `feature/reminder-closed` has all of it, until it is merged.

It needs an Andy that takes the kind `reminder` (spec v1.7). Try against a local one, not the live note.

1. **A closed Reminder rings.** Close a Reminder with an item a few minutes ahead, and leave the app alone for 10 minutes or more with another program in front. It should ring at its minute and its window open. This is the one most likely to fail: macOS may slow or stop a hidden window's timers (App Nap).
2. **Sound** in a window that was never clicked, such as that one.
3. **Settings > Reminders** off: the window opens behind the others (`bring_forward` uses always-on-bottom for that).
4. **Add reminder:** the date and time fields of the web view can be used with mouse and keyboard.
5. **Paper and cards:** the ruled lines, in the seven colours.
6. **Tray > New reminder**, and **Show all** leaves closed Reminders closed.
