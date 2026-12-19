# TODO for the Mac Claude session

## Request (Windows, 2026-12-19): try Reminder on a Mac

Reminder, a third kind of note, is built (functional spec 17, technical design 19) and was tried on Windows only. Branch `feature/reminder-closed` has all of it, until it is merged.

It needs an Andy that takes the kind `reminder` (spec v1.7). Try against a local one, not the live note.

1. **A closed Reminder rings.** Close a Reminder with an item a few minutes ahead, and leave the app alone for 10 minutes or more with another program in front. It should ring at its minute and its window open. This is the one most likely to fail: macOS may slow or stop a hidden window's timers (App Nap).
2. **Sound** in a window that was never clicked, such as that one.
3. **Settings > Reminders** off: the window opens behind the others (`bring_forward` uses always-on-bottom for that).
4. **Add reminder:** the date and time fields of the web view can be used with mouse and keyboard.
5. **Paper and cards:** the ruled lines, in the seven colours.
6. **Tray > New reminder**, and **Show all** leaves closed Reminders closed.
