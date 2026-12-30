# Desktop Toolkit

<img src="design/app-icon.png" alt="Desktop Toolkit icon" width="96">

Plain-text notes that stay on top of your windows and stay the same on your Windows laptop, Mac and iPhone. The notes are stored in [Andy](docs/03-andy-spec.md); this repo is the Windows and Mac app.

> **Status: version 0.8.0 is released** (up to 0.6.0 the app was called DeskNotes, and 0.1.0 was published as Sticky Note). The [changelog](CHANGELOG.md) lists what each version added. The installed app works on Windows and on a Mac.

## What it does

- Small note windows that stay on top (pin on or off), with a tray / menu-bar icon.
- Several notes, up to 20, each in its own window. **+** (bottom left of the note) or Ctrl+N makes a new one; **My desk** lists, opens and deletes them. The first line names a note.
- Each note has its own colour (seven, including a dark one), shared with your other computers through Andy, and its own pin and place.
- Saves by itself while you type. Changes from your other devices show when you click a note, and by themselves within 30 seconds while another device is in use, otherwise within 5 minutes.
- Keeps working offline and sends your text later.
- If two devices edit at once, the replaced text is kept as a backup you can restore.
- Bullets, numbered lists and tickable `[ ]` checkboxes continue on Enter.
- **Focus**, one task list beside your notes, the same on every computer: short tasks, one on each line (up to 40 characters unless changed in Settings), each with a countdown clock (20 minutes unless changed) and a chime when it is done. The one you are on stands at the top with a large dial.
- **Reminders**, one list of things to be reminded of: at a time, on a date, or again and again (`[Tue Thu 3pm] Standup`). It rings also with its window closed, while Desktop Toolkit is running.
- **Capture** (the camera in the footer of **My desk**): drag over part of the screen, mark it with arrows, rectangles and text, then copy it or save it as a PNG. The picture is never sent anywhere (see below).
- **Screen recording** (the film strip in the footer of **My desk**): a frame over part of the screen saved as a GIF (60 seconds at most), or that or a whole screen as an MP4 (2 minutes at most). The recording is never sent anywhere.
- The text size is adjustable.
- Settings (Andy address and token, start at login, the Focus and Reminder settings) are in the **My desk** window.
- A note let go near another note or a screen edge snaps into place, and a resized one takes the width or height of a note beside it.

## How to use

- **New note:** **+** at the bottom left of a note, or Ctrl+N (Cmd+N on Mac), or **+ Note** in **My desk**.
- **Focus:** click **Focus** at the top of **My desk**. **+ Focus** at the bottom left opens a box for one task: type it and press **Save** or Enter. The **pencil** in the header shows all the lines, to change or remove them, where `[x]` marks a task done. Press **play** on a task to start its clock and click the dial to pause it. Click a task's circle to mark it done (a short chime sounds), and a done task's checkmark to run it again. **Clear done** at the bottom right removes the ticked lines, here and in Reminders, with **Undo** for a few seconds (a ticked repeating reminder stays: it is only switched off).
- **Reminders:** click **Reminders** in **My desk**. Press **+ Reminder** at the bottom left and fill in the form, or press the **pencil** and write one item on each line. A line that starts with a time in brackets rings:

  | You type | It rings |
  |---|---|
  | `[3pm] Call Sam` | once, at the next 3 PM |
  | `[1/15 3pm] Renew passport` | once, on 15 January (the app adds the year) |
  | `[Tue Thu 3pm] Standup` | every Tuesday and Thursday |
  | `[weekday 3pm] Stretch` | Monday to Friday |
  | `[daily 9am] Pills` | every day |
  | `[1st 9am] Pay rent` | every month on the 1st |
  | `[yearly 1/15] Mum's birthday` | every year, at 9:00 |

  The chip under an item says how it was read, and **not read** means it will not ring; click a chip to change it. A one-time reminder is ticked for you once it has rung, and a short chime follows its ring; a repeating one stays marked until you click its repeat sign. It rings with its window closed (the window opens and comes to the front, unless switched off in Settings), but not when Desktop Toolkit is quit, and never on the iPhone. Every computer rings by its own clock. Write it at least 5 minutes ahead if you use more than one computer, because the others check for changes only every 5 minutes while no device is in use.
- **Colour:** the **palette** button in a note's header, then pick one. Every computer shows it.
- **Checkbox:** type `[ ]` and a space at the start of a line (or after `-` or `1.`). Click the box, or press Ctrl+Enter (Cmd+Enter on Mac), to tick or untick it. Enter starts the next one; Enter on an empty one ends the list.
- **Lists:** Tab and Shift+Tab indent and outdent a list line.
- **Show all:** right-click the tray (menu bar) icon → **Show all** brings every note and **My desk** to the front. A left click does the same, or hides them all if they are all showing and pinned.
- **Pin:** the pin button turns staying on top on or off for one note.
- **Close:** **−** puts a note away without deleting it. Open it again from **My desk**, which opens with the app; hide it with its **−** and bring it back from the tray.
- **Delete:** the **palette** button → **Delete…** in the note, or point at its card in **My desk** and click the bin. A note with no text is deleted at once; any other asks first. The first note, labelled **Main**, cannot be deleted, and neither can what is in the Focus and Reminders rows. To restore a deleted note, use **Show deleted** on the web page.
- **Normal size:** double-click the header of a note (not a button) to give back its normal size when the system has made it fill the screen. On a Mac a drag to the top edge does that, and a note has no title bar to undo it.

## Capture the screen

The **camera** button in the footer of **My desk** (not shown in Settings) takes a still picture of part of a screen. With **My desk** in front, **Cmd+Ctrl+S** (Mac) or **Ctrl+Shift+S** (Windows) does the same.

1. **My desk** hides and every screen goes dim. The mouse keeps its cross cursor, with two thin red lines running from it to the screen's edges. Drag over the area you want; **Esc**, a right click, a very small drag or leaving the window cancels.
2. The area opens in an editor window, in front of the other windows. Tools (with their keys): **Select** (V), **Arrow** (A), **Rectangle** (R), **Text** (T) and **Number** (N, numbered circles for the steps of a guide), six colours, three text sizes, and the **line width** and **dashes** of arrows and rectangles (what you pick is remembered for next time). Point at an arrow's line, a rectangle's edge or a text and it lights up; click to select it, drag to move it, drag a corner or an end to resize it. Hold **Alt** (Option on a Mac) to draw over a mark instead. **Delete** removes the selected mark. Hover over any button to see its name and shortcut.
3. **Copy** (Ctrl/Cmd+C) puts the picture with its marks on the clipboard; **Save…** (Ctrl/Cmd+S) writes a PNG, by default `Capture-261221-1442.png` on the Desktop. Undo is Ctrl/Cmd+Z. **Esc**, the **×** and Ctrl/Cmd+W close the editor; if there are marks you have not copied or saved, it asks first. **Save…** also closes the editor, and **My desk** shows the file's name for 15 seconds with **Open** and **Show in folder**; the same follows a saved recording.

**Privacy.** The picture stays on this computer: it is kept in memory only, never sent to Andy or anywhere else, and never written to a file unless you press **Save…**. Only the area you choose is kept; the rest of the screen is dropped as soon as you let go. Nothing about the picture is logged.

**Limits.** An area lies on one screen; no capture of a single window, no timer, and a saved PNG cannot be opened in the editor again. Copy-protected video may come out black, which is the system's rule.

**Mac: the Screen Recording permission.** macOS lets an app see other windows only with this permission. Without it the system gives no error, only an empty picture, so Desktop Toolkit asks first:

1. Click the camera. macOS asks whether Desktop Toolkit may record the screen; no picture is taken yet. (If it was refused before, **My desk** says what to do and shows an **Open System Settings** button.)
2. In **System Settings → Privacy & Security → Screen & System Audio Recording**, switch **Desktop Toolkit** on.
3. **Quit Desktop Toolkit from the tray (menu bar) menu and open it again.** macOS lets only a newly started app use the permission. Then click the camera again.

Because the app is not signed with a paid certificate, macOS may keep the switch on after an update and still refuse the new version (every update up to 0.7.2; releases from 0.7.3 are signed to keep it, after one more reset). Switching the app off and on again does not help. Quit the app, run this in Terminal, then open the app and click the camera: macOS asks again, as in the steps above.

```bash
tccutil reset ScreenCapture com.andy.desknotes
```

On Windows nothing is asked.

## Record the screen

The **film strip** button in the footer of **My desk**, next to the camera (keys with My desk in front: **Cmd+Ctrl+R** on a Mac, **Ctrl+Shift+R** on Windows), records part or all of the screen to a GIF or an MP4 (H.264, usually a good deal smaller than the GIF, with the computer's sound if you turn **Sound** on; a Windows N edition needs Microsoft's Media Feature Pack for it).

1. **My desk** hides and a **frame** opens: a thin border with a header and a bottom bar. What lies between them, the clear area, is what is recorded, and the apps behind it keep working. Drag the header to move the frame (also to another screen) and drag an edge or corner to resize it; the header shows the size in pixels of the pictures in the file. **Esc** or **×** closes the frame.
2. In the bar choose the **format** (GIF or MP4), **FPS** (5, 8, 10 or 15 for a GIF; 8, 10, 15 or 30 for an MP4) and the **quality** (Low, Medium, High); a second row holds the **shape** of the frame (Free, 1:1, 4:3 or 3:2: the frame takes that ratio and keeps it while you resize; with MP4 also **Full screen**, below). They are kept for next time. FPS is a ceiling: the screen sends a picture only when something changes. Press **Record**.
3. After 1 second the frame turns red and the bar shows the time (of 01:00 for a GIF, 02:00 for an MP4) and about how big the file will be. It is only a guide: high for a flat or still picture, and on Windows an MP4 of a busy or scrolling screen can be much larger. The pointer is in the recording, and no clicks or keys are shown. A GIF has no sound. For an MP4, **Sound** **On** records what the computer plays (on a Mac, macOS 13 or later; a whole recording with sound has not been tried there); it is **Off** at first, and there is no microphone.
4. **Pause** (the frame turns amber) holds the recording, and **Resume** goes on from what the screen shows then, with no gap in the file. A paused frame can be moved to another screen. The paused time is not counted, and there is no limit on a pause.
5. **Stop**, or the longest time, ends it. The bar says **Saving…** while the file is made, then the **Save** dialog opens with a name like `Record-261221-1207.gif` (`.mp4` for an MP4). **Cancel** throws the recording away. Then **My desk** comes back.

**Full screen** (MP4 only). The frame gives way to a small panel, and a blue border shows which screen will be recorded; with two or more screens, pick one by number (from the left) in the **Screen** row, or drag the panel to it. **Record** turns the border red and the panel into a small control with the time, **Pause** and **Stop**, which you can drag out of the way. Neither the control nor the border is in the file. **Ctrl+Shift+R** (Mac: **Cmd+Ctrl+R**) stops it too.

**Privacy.** The recording stays on this computer. While it runs, the frames are held in a temporary file, which is removed at the end, on Cancel and when the app is quit. Nothing of it is logged or uploaded.

**A full disk.** With less than 500 MB free, **Record** says there is not enough room. If the disk fills up during a recording (300 MB left), it stops as if you pressed **Stop**, and you can still save what was recorded.

**Limits.** One screen at a time, 60 seconds at most for a GIF and 2 minutes for an MP4, no trimming or editing. While it records, the temporary file grows as fast for an MP4 as for a GIF: a long full-screen video can need many gigabytes. A wide area is made smaller: a GIF to 1000 px (640 at Low), an MP4 to 1280 px (960 at Low, 2560 at High). Only one recording or capture at a time.

**Mac:** the recording needs the same **Screen Recording** permission as the capture (see above). **Windows:** nothing is asked.

## Install on Windows

You don't need Node or Rust to install or run the app.

1. Download the `-setup.exe` file from this repository's **Releases** page.
2. Run it. If SmartScreen appears, choose **More info**, then **Run anyway**.
3. It installs for your user only; no administrator rights are needed.

## Install on Mac

No Node or Rust needed here either.

1. Download the `.dmg` file from the same page, open it and drag the app to **Applications**.
2. Open the app once. macOS will refuse; choose **Done**.
3. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**, then **Open**.
4. If the Keychain asks for permission, choose **Always Allow**.

The warnings appear because the app is not signed with a paid certificate. Only install builds from this repository's releases.

**Mac: "keychain: Platform failure: A default keychain could not be found".** The Mac has no login keychain, so the token cannot be saved. Check with `security default-keychain`: if it prints the same error, create one in Terminal. Type your Mac login password in the dialog, so the keychain unlocks by itself when you log in:

```bash
security create-keychain -P ~/Library/Keychains/login.keychain-db
security default-keychain -s ~/Library/Keychains/login.keychain-db
security login-keychain -s ~/Library/Keychains/login.keychain-db
security set-keychain-settings ~/Library/Keychains/login.keychain-db
```

The last line turns off the automatic lock after 5 minutes and on sleep. Then quit the app from the tray menu, open it again and connect. If the password was mistyped, remove the keychain with `security delete-keychain ~/Library/Keychains/login.keychain-db` and create it again.

## Connect it to your notes

On first run the Settings page opens. Enter:

- **Server:** `https://andy-service-production.up.railway.app` (filled in already)
- **Token:** the value of `STICKY_API_TOKEN` from Railway

The token is saved in Windows Credential Manager or the macOS Keychain. Never put it in a file in this repo, and never share it in a chat or an issue.

If the token is rejected, check it before trying again: 5 wrong tries lock your connection out for 15 minutes.

The app has no disconnect button. To take the token off a computer, delete the `andy.desk-notes` entry in Windows Credential Manager (under Generic Credentials), or the `desk-notes` item in Keychain Access on a Mac, then quit and start the app. Changing `STICKY_API_TOKEN` in Railway shuts out every copy at once.

## Settings

Open them with the gear button in the **My desk** window: start at login (off by default), the two settings of Focus (task time, characters in a task), whether a ringing reminder comes to the front, Andy address and token (**Connect** once you have typed one), the version and a link to the releases. The back arrow or Esc returns to the list.

## Shortcuts

| Keys (Windows / Mac) | Does |
|---|---|
| Ctrl / Cmd with + or − | Bigger or smaller text |
| Ctrl / Cmd with 0 | Default text size |
| Ctrl / Cmd with N | New note; in Focus or Reminders, add an item |
| Ctrl / Cmd with W | Close (put away) the note |
| Ctrl / Cmd with Enter | Tick or untick the checkbox on the line |
| Cmd+Ctrl+S (Mac) / Ctrl+Shift+S (Windows) | In My desk: capture the screen |
| Cmd+Ctrl+R (Mac) / Ctrl+Shift+R (Windows) | In My desk: record the screen |

In the capture editor: V, A, R, T, N choose a tool; Ctrl / Cmd with C copies, S saves, Z undoes (with Shift, redoes), W closes; Esc lets go of a mark, then closes; Delete removes the selected mark.

**Open backups**, at the bottom of Settings, opens the page where replaced text can be restored.

## Upgrading

The app does not update itself. When a newer version is out, **My desk** says so: **Get it** opens its release page, and **×** hides the line until the next version. (**Releases** at the foot of Settings lists them all.) Download the installer, **Quit** the app from the tray and run the installer. Your notes, token and settings are kept. The same warnings appear as at the first install.

**Up to version 0.6.0 the app was called DeskNotes.** The notes, token and settings carry over.

- **Windows:** run the Desktop Toolkit installer. It closes and uninstalls DeskNotes itself, and keeps start at login as you had it. If you had pinned DeskNotes to the taskbar, pin Desktop Toolkit again.
- **Mac:** quit DeskNotes from the menu bar first, drag **Desktop Toolkit** into Applications, then move **DeskNotes** to the Trash. Start at login moves over when the new app first starts. macOS may ask again for the keychain, Screen Recording and Accessibility.

Up to version 0.1.0 it was called Sticky Note, and that one is not replaced: uninstall Sticky Note and connect again.

## Versions and releases

Versions are `MAJOR.MINOR.PATCH`, set in `package.json` only. A version tag makes CI publish both installers; the rules and steps are in the [technical design](docs/02-technical-design.md#10-versions-build-and-release).

## iPhone

No app to install. Open `https://andy-service-production.up.railway.app/sticky` in Safari, sign in, then use Share → **Add to Home Screen**. The page lists your notes, and a tap on a `[ ]` box ticks it. The same one Focus and one Reminders are under its **+ New**. A Focus shows there as plain text, with up to 30 characters in a task and no clock. A Reminder shows as plain text too and does not ring. You will be asked to sign in again every 7 days, and the page cannot be opened without a signal.

## Build from source

Prerequisites:

- Node 26 LTS (24 LTS also works)
- Rust, current stable via `rustup` (at least 1.94)
- Windows: Visual Studio C++ Build Tools (WebView2 comes with Windows 11)
- Mac: Xcode command-line tools (`xcode-select --install`)

```powershell
npm install
```

```powershell
npm run tauri dev
```

```powershell
npm run tauri build
```

To run the tests:

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Each system can only build its own installer. A GitHub Actions check builds and tests on both at each pull request and push to `main` that changes more than documents and design files; a version tag starts the release workflow, which builds both installers.

## Technical solution

| Part | Choice |
|---|---|
| App framework | Tauri 2 |
| UI | TypeScript with plain Vite |
| Native side | Rust: HTTPS calls, keychain, local files, tray |
| Server | Andy's `/api/sticky/notes` (already running) |
| Sync | Polls every 30 s, or every 5 min while no other device is in use; last save wins, with backups |

The UI never talks to the network and never reads the saved token; the Rust side does both.

## Documents

- [Functional spec](docs/01-functional-spec.md): what the app does and how to check it
- [Technical design](docs/02-technical-design.md): architecture, sync rules, security, build plan
- [Andy sticky spec](docs/03-andy-spec.md): the server and API
