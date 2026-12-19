# DeskNotes

<img src="design/app-icon.png" alt="DeskNotes icon" width="96">

Plain-text notes that stay on top of your windows and stay the same on your Windows laptop, Mac and iPhone. The notes are stored in [Andy](docs/03-andy-spec.md); this repo is the Windows and Mac app.

> **Status: version 0.5.1 is released** (0.1.0 was published as Sticky Note). The [changelog](CHANGELOG.md) lists what each version added. The installed app works on Windows and on a Mac.

## What it does

- Small note windows that stay on top (pin on or off), with a tray / menu-bar icon.
- Several notes, up to 20, each in its own window. **+** (bottom left of the note) or Ctrl+N makes a new one; **All notes** lists, opens and deletes them. The first line names a note.
- Each note has its own colour (seven, including a dark one), shared with your other computers through Andy, and its own pin and place.
- Saves by itself while you type. Changes from your other devices show when you click a note, and by themselves within 30 seconds while another device is in use, otherwise within 5 minutes.
- Keeps working offline and sends your text later.
- If two devices edit at once, the replaced text is kept as a backup you can restore.
- Bullets, numbered lists and tickable `[ ]` checkboxes continue on Enter.
- **Focus**, a second kind of note for a very short task list: a few short tasks (3 of 40 characters unless changed in Settings), each with a countdown clock (20 minutes unless changed) and a chime when it is done. The one you are on stands at the top with a large dial. 
- **Reminder**, a third kind, for things to be reminded of: at a time, on a date, or again and again (`[Tue Thu 3pm] Standup`). It rings also with its window closed, while DeskNotes is running.
- **Capture** (the camera in **All notes**): drag over part of the screen, mark it with arrows, rectangles and text, then copy it or save it as a PNG. The picture is never sent anywhere (see below).
- The text size is adjustable.
- Settings (Andy address and token, start at login, the Focus and Reminder settings) are in the **All notes** window.
- A note let go near another note or a screen edge snaps into place, and a resized one takes the width or height of a note beside it.

## How to use

- **New note:** **+** at the bottom left of a note, or Ctrl+N (Cmd+N on Mac), or **New note** in the tray (menu bar) menu.
- **New focus:** in **All notes**, **+** then **New focus**, or **New focus** in the tray menu; **+** in a Focus makes another. Type one task on each line, then press the check in its header (or Esc). The pencil goes back to editing, where `[x]` marks a task done. Press **play** on a task to start its clock and click the dial to pause it. Click a task's circle to mark it done (a short chime sounds), and a done task's checkmark to run it again.
- **New reminder:** in **All notes**, **+** then **New reminder**, or **New reminder** in the tray menu. Write one item on each line, or press **Add reminder** and fill in the form. A line that starts with a time in brackets rings:

  | You type | It rings |
  |---|---|
  | `[3pm] Call Sam` | at the next 3 PM, and each day until you tick it |
  | `[1/15 3pm] Renew passport` | once, on 15 January (the app adds the year) |
  | `[Tue Thu 3pm] Standup` | every Tuesday and Thursday |
  | `[weekday 3pm] Stretch` | Monday to Friday |
  | `[daily 9am] Pills` | every day |
  | `[1st 9am] Pay rent` | every month on the 1st |
  | `[yearly 1/15] Mum's birthday` | every year, at 9:00 |

  The chip under an item says how it was read, and **not read** means it will not ring; click a chip to change it. A ringing to-do stays marked until you tick it, a repeating one until you click its repeat sign. It rings with its window closed (the window opens and comes to the front, unless switched off in Settings), but not when DeskNotes is quit, and never on the iPhone. Every computer rings by its own clock. Write it at least 5 minutes ahead if you use more than one computer, because the others check for changes only every 5 minutes while no device is in use.
- **Colour:** the **palette** button in a note's header, then pick one. Every computer shows it.
- **Checkbox:** type `[ ]` and a space at the start of a line (or after `-` or `1.`). Click the box, or press Ctrl+Enter (Cmd+Enter on Mac), to tick or untick it. Enter starts the next one; Enter on an empty one ends the list.
- **Lists:** Tab and Shift+Tab indent and outdent a list line.
- **Show all:** right-click the tray (menu bar) icon → **Show all** brings every note to the front. A left click does the same, or hides them all if they are all showing and pinned.
- **Pin:** the pin button turns staying on top on or off for one note.
- **Close:** **−** puts a note away without deleting it. Open it again from **All notes**, which opens with the app; hide it with its **−** and bring it back from the tray.
- **Delete:** the **palette** button → **Delete…** in the note, or point at its card in **All notes** and click the bin. A note with no text is deleted at once; any other asks first. The first note, labelled **Main**, cannot be deleted. To restore a deleted note, use **Show deleted** on the web page.
- **Normal size:** double-click the header of a note (not a button) to give back its normal size when the system has made it fill the screen. On a Mac a drag to the top edge does that, and a note has no title bar to undo it.

## Capture the screen

The **camera** button in the **All notes** header (not shown in Settings) takes a still picture of the screen that All notes is on. With **All notes** in front, **Cmd+Ctrl+S** (Mac) or **Ctrl+Shift+S** (Windows) does the same.

1. **All notes** hides and the screen goes dim. The mouse keeps its cross cursor, with two thin red lines running from it to the screen's edges. Drag over the area you want; **Esc**, a right click, a very small drag or leaving the window cancels.
2. The area opens in an editor window, in front of the other windows. Tools (with their keys): **Select** (V), **Arrow** (A), **Rectangle** (R) and **Text** (T), six colours, three text sizes, and the **line width** and **dashes** of arrows and rectangles (what you pick is remembered for next time). Point at an arrow's line, a rectangle's edge or a text and it lights up; click to select it, drag to move it, drag a corner or an end to resize it. Hold **Alt** (Option on a Mac) to draw over a mark instead. **Delete** removes the selected mark. Hover over any button to see its name and shortcut.
3. **Copy** (Ctrl/Cmd+C) puts the picture with its marks on the clipboard; **Save…** (Ctrl/Cmd+S) writes a PNG, by default `DeskNotes 2026-12-17 14.30.png` in Pictures. Undo is Ctrl/Cmd+Z. **Esc**, the **×** and Ctrl/Cmd+W close the editor; if there are marks you have not copied or saved, it asks first.

**Privacy.** The picture stays on this computer: it is kept in memory only, never sent to Andy or anywhere else, and never written to a file unless you press **Save…**. Only the area you choose is kept; the rest of the screen is dropped as soon as you let go. Nothing about the picture is logged.

**Limits.** One screen at a time (the one All notes is on); no capture of a single window, no timer, and a saved PNG cannot be opened in the editor again. Copy-protected video may come out black, which is the system's rule.

**Mac: the Screen Recording permission.** macOS lets an app see other windows only with this permission. Without it the system gives no error, only an empty picture, so DeskNotes asks first:

1. Click the camera. macOS asks whether DeskNotes may record the screen; no picture is taken yet. (If it was refused before, **All notes** says what to do and shows an **Open System Settings** button.)
2. In **System Settings → Privacy & Security → Screen & System Audio Recording**, switch **DeskNotes** on.
3. **Quit DeskNotes from the tray (menu bar) menu and open it again.** macOS lets only a newly started app use the permission. Then click the camera again.

Because the app is not signed with a paid certificate, macOS may ask again after an update, as it does for the keychain: switch **DeskNotes** off and on again in the same list, then quit and open the app.

On Windows nothing is asked.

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

Open them with the gear button in the **All notes** window: start at login (off by default), the three settings of Focus (task time, characters in a task, tasks in a Focus), whether a ringing reminder comes to the front, Andy address and token (**Connect** once you have typed one), the version and a link to the releases. The back arrow or Esc returns to the list.

## Shortcuts

| Keys (Windows / Mac) | Does |
|---|---|
| Ctrl / Cmd with + or − | Bigger or smaller text |
| Ctrl / Cmd with 0 | Default text size |
| Ctrl / Cmd with N | New note |
| Ctrl / Cmd with W | Close (put away) the note |
| Ctrl / Cmd with Enter | Tick or untick the checkbox on the line |
| Cmd+Ctrl+S (Mac) / Ctrl+Shift+S (Windows) | In All notes: capture the screen |

In the capture editor: V, A, R, T choose a tool; Ctrl / Cmd with C copies, S saves, Z undoes (with Shift, redoes), W closes; Esc lets go of a mark, then closes; Delete removes the selected mark.

**Open backups**, at the bottom of Settings, opens the page where replaced text can be restored.

## Upgrading

The app does not update itself. Open **Releases** from the foot of Settings, download the newest installer, **Quit** the app from the tray and run the installer. Your notes, token and settings are kept. The same warnings appear as at the first install.

Up to version 0.1.0 the app was called Sticky Note. DeskNotes installs beside it instead of replacing it: uninstall Sticky Note, install DeskNotes and connect again.

## Versions and releases

Versions are `MAJOR.MINOR.PATCH`, set in `package.json` only. A version tag makes CI publish both installers; the rules and steps are in the [technical design](docs/02-technical-design.md#10-versions-build-and-release).

## iPhone

No app to install. Open `https://andy-service-production.up.railway.app/sticky` in Safari, sign in, then use Share → **Add to Home Screen**. The page lists your notes, and a tap on a `[ ]` box ticks it. A Focus shows there as plain text, with its limit of 3 tasks of 30 characters and no clock. A Reminder shows as plain text too and does not ring. You will be asked to sign in again every 7 days, and the page cannot be opened without a signal.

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
