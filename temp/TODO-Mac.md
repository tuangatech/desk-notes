# TODO for the Mac Claude session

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
