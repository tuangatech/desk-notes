# Sticky Note: Functional Spec

**Status:** draft for review, build started (window, tray, connection and sync) · **Owner:** Tuan · **Last updated:** 2026-12-10

Related: [technical design](02-technical-design.md) · [Andy sticky spec](10-sticky-note.md) (the server and its API)

---

## 1. What it is

One plain-text note, always at hand on the owner's Windows laptop, Mac and iPhone. The note lives in Andy (on Railway). This repo builds the Windows and Mac app that shows it. The iPhone uses Andy's existing web page.

## 2. Goals

1. The note stays visible on top of other windows while working.
2. Typing is saved without a Save button, and appears on the other devices within about 30 seconds.
3. Typed text is never lost: not when offline, during an Andy deploy, on a crash, or when two devices edit at once.
4. The access token is never stored in a file, a log or the repo.

## 3. Platforms

| Device | How the note is used | Built in this repo |
|---|---|---|
| Windows laptop | Desktop app | Yes |
| Mac laptop | Desktop app | Yes |
| iPhone | Andy's `/sticky` page in Safari (section 9) | No |

## 4. Scope

**Version 1:** the sticky window, plain-text editing with list helpers, autosave, sync, offline use, conflict notice, Settings page, updates from inside the app, text size, note colour, tray / menu-bar icon, pin on top, start at login, one running instance.

**Later, only if wanted:** dark mode, opacity, automatic three-way merge, tickable `[ ]` checkboxes.

**Not planned:** several notes, titles, markdown or rich text, real-time push, history browsing in the app, a native iOS app.

## 5. User flows

### 5.1 First run
1. The app opens the Settings page. The Andy address is filled in with `https://andy-service-production.up.railway.app`.
2. The owner pastes the token and presses **Connect**.
3. The app tests it against the server.
   - Accepted: the token is saved in the system keychain, Settings closes and the note appears.
   - Rejected: "Token rejected". Nothing is saved.
   - No answer: "Can't reach the server". Nothing is saved.
   - Locked out after wrong tokens: "Locked after wrong tries", with the minutes to wait.
   - Any other answer: "No note at that address". Nothing is saved.

The note cannot be edited until the first connection has succeeded, so an empty app can never replace the existing note (see 5.7).

### 5.2 Daily use
Type in the window. The status line shows "Unsaved changes", then "Saved · just now". Changes made elsewhere appear by themselves within 30 seconds, or as soon as the window is clicked.

### 5.3 Offline, or Andy is restarting
The app keeps working. The status line shows "Not saved, retrying…". The text is saved on the laptop and sent when the server answers again, including after the app or laptop has been restarted.

### 5.4 Two devices edit at once
The last save wins. The text it replaced is kept in Andy as a backup. The app shows "Another device changed this note. Its text was kept as backup #N." Clicking it opens that backup in the browser, where **Restore** brings it back.

### 5.5 Token rejected later
Syncing stops (the app does not keep retrying, which would lock the API). The status line shows "Signed out, check token". The text stays on the laptop, and editing still works. Entering a working token resumes syncing.

### 5.6 Closing and quitting
Closing the window hides it; the app keeps running in the tray. **Quit** saves one last time (waiting about 2 seconds at most) and exits. Anything not sent goes out at the next start.

### 5.7 When the note can be edited

The app keeps a copy of the note on each laptop and shows it whenever it exists. Editing is blocked only when no connection is set up.

| Situation | What is shown | Editable |
|---|---|---|
| Never connected (no copy yet) | Settings page | No |
| Connected, but offline or Andy is restarting | Local copy | Yes |
| Token rejected later | Local copy and "Signed out, check token" | Yes; sent once the token is fixed |
| The saved token cannot be read from the keychain | Local copy and "Not connected" | No |

### 5.8 Changing the server

In Settings, change the address, enter the token for it and press **Connect**. If the new address does not accept it, the old connection stays. If it does, the old local copy is set aside (a file in the app data folder) and the new server's note is shown. Settings warns first when there is unsent text. This is only needed if Andy's address changes, or for testing against a local copy.

### 5.9 Updating

The app looks for a new version when it starts and once a day. When there is one, the status line and Settings show "Update 1.1.0 available". Pressing **Update and restart** saves the note, downloads the new version, installs it and starts it again. Nothing is installed without that click. The first install is done by hand ([README](../README.md)).

## 6. Requirements

### 6.1 Window
| ID | Requirement |
|---|---|
| W1 | Small frameless window, about 320 × 360, resizable, minimum 240 × 200, paper look (pale blue unless another colour is chosen), system font at 14 px |
| W2 | A header bar to drag the window: the title **Tuan's Note** on the left; **colour** (⋯), **pin**, **settings** (gear) and **hide** buttons on the right, in that order. The text is in the middle, and a status line at the bottom, which is always there. Both are a shade darker than the note, with a thin line between them and the text. On the Settings page the header shows a back arrow and the title **Settings**, with only **hide** on the right |
| W11 | **⋯** opens a strip of seven colours under the header: yellow, green, pink, purple, blue (default), gray and charcoal. Picking one colours the note, with a darker shade for the header and status line; charcoal has light text. The choice is remembered on this computer only. The strip closes after a pick, on Esc or on a click elsewhere |
| W3 | Stays on top of normal windows. The pin button turns this off and on; the choice is remembered |
| W4 | Position and size are remembered across restarts |
| W5 | Tray / menu-bar icon: click shows or hides (with pin off it only brings the note to the front); menu has Show, Pin on top, Open backups, Settings, Quit |
| W6 | Starting the app a second time shows the running window |
| W7 | "Start at login" setting, off by default |
| W10 | **Open backups** opens Andy's `/sticky` page in the browser, where replaced text can be restored. Unavailable without a connection |
| W8 | App icon: a folded blue note on a pale-blue tile ([design/app-icon.svg](../design/app-icon.svg)). Shown in the Dock on macOS |

### 6.2 Editing
| ID | Requirement |
|---|---|
| E1 | Plain text only. Any Unicode, including emoji and Vietnamese |
| E2 | Lists continue on Enter, end on an empty item, and indent with Tab / Shift+Tab, with the same rules as the web page ([section 8](10-sticky-note.md)) |
| E3 | Vietnamese Telex and other input methods are not disturbed |
| E4 | Undo works step by step, including after a list helper |
| E5 | Limit of 100 000 characters. Over it, the app says so and keeps the text on the laptop |
| E6 | Text size: Ctrl (Cmd on Mac) with + or − changes it, 0 resets it. From 10 to 28 px, default 14, remembered on each laptop |

### 6.3 Saving and syncing
| ID | Requirement |
|---|---|
| S1 | Every change is written to the laptop immediately |
| S2 | Sent to Andy after 1 second without typing, at least every 10 seconds while typing, and at once when the window loses focus, is hidden or closes |
| S3 | Checks for changes every 30 seconds and when the window is focused or shown |
| S4 | Text arriving from the server never replaces unsent typing |
| S5 | The cursor stays in place when a newer text is shown |
| S6 | A late reply from the server never puts older text back on screen |
| S7 | A change made on another device is not skipped when local typing is undone |

### 6.4 Settings page

Opens in the same window, from the gear button or the tray menu. From the top: **General**, with switches that take effect as they are changed; **Andy connection**, with the state of the connection (Connected, Can't reach the server, Signed out, Locked for now or Not connected) and the address and token, which take effect with **Connect**; and the version.

| Setting | Default |
|---|---|
| Start at login | off |
| Always on top | on |
| Andy address (the app adds `/api/sticky`) | `https://andy-service-production.up.railway.app` |
| Token (`STICKY_API_TOKEN`), with **Connect** | empty |
| Version, with **Check for updates** and **Update and restart** | |

| ID | Requirement |
|---|---|
| C1 | Address and token are entered together. Only `https` addresses are accepted (plus `http://127.0.0.1` for local testing) |
| C2 | The saved token is never shown again. The page shows "Token saved in your keychain" |
| C3 | **Connect** is available once a token is typed. The back arrow (or Esc) returns to the note and discards a typed token. No field has the focus when the page opens. There is no disconnect button: connecting again replaces the saved token, and removing it is done in the system keychain ([README](../README.md)) |
| C4 | Start at login |
| C5 | Always on top is one setting, shared with the header pin and the tray menu |

### 6.5 Updates and versions
| ID | Requirement |
|---|---|
| U1 | Versions are `MAJOR.MINOR.PATCH` and shown in Settings (rules in the [technical design](02-technical-design.md#10-versions-build-and-release)) |
| U2 | Only a newer version, signed with the owner's update key, is installed |
| U3 | The note is saved on the laptop before an update is installed; settings, token and note are kept |
| U4 | A failed or offline check changes nothing and does not interrupt typing |

## 7. Status messages

| Situation | Message |
|---|---|
| Typing, not yet sent | Unsaved changes |
| Sent | Saved · just now; after a minute, Saved |
| Newer text shown | Updated |
| Offline, deploy, timeout, server error or "not found" (404), with unsent text | Not saved, retrying… |
| The same with nothing to send | Can't reach the server |
| Another device's text was replaced | Another device changed this note. Its text was kept as backup #N |
| Locked out after wrong tokens | Locked, trying again later |
| Token rejected | Signed out, check token |
| No connection set up | Not connected |
| Over the length limit | Too long to save (limit 100 000 characters) |
| Server refused the save for another reason | Can't save: app problem |
| Local copy was damaged at start | Local copy was damaged and set aside |
| Local copy cannot be opened (read only until restart) | Can't read the local copy |
| Writing to the laptop fails | Not saved on this computer, retrying… |
| A newer version exists | Update 1.1.0 available |
| Downloading or installing failed | Update failed, try again later |

## 8. Privacy and safety

- The token is held in Windows Credential Manager or the macOS Keychain, and sent only to the server address it was saved with.
- The note's text is kept unencrypted in the app's data folder on each laptop (and, as already accepted, on the server and in its backups).
- The note text appears in no log.
- Updates are downloaded from a public repository that holds only installers. They contain no token and no note text; the server address is visible in them.
- There is no end-to-end encryption: the text travels over HTTPS, but Andy and Railway can read it. Findings and actions are in the [security review](02-technical-design.md#14-security-review).

## 9. iPhone

Nothing is built here.

1. In Safari, open `https://andy-service-production.up.railway.app/sticky` and sign in.
2. Share → **Add to Home Screen** for a one-tap icon.

Limits today:
- Sign in again every 7 days.
- The page cannot be opened without a signal (typing on an already open page is kept and sent later).
- Two sync bugs found by reading the page's code, not yet reproduced: a late reply can put old text back, and a change from another device can be missed until the next one. The fix belongs in the Andy repo.

## 10. Known limits

- **Windows virtual desktops:** the app cannot put itself on all of them. It may be possible by hand from Task View (not tested).
- **Fullscreen:** the window does not appear over a fullscreen macOS app or an exclusive-fullscreen game.
- **Unsigned app:** Windows and macOS warn the first time it is opened.
- **Deleted text:** clearing or overwriting the note leaves no backup unless two devices clashed.

## 11. Acceptance checklist

To be run on both Windows and Mac.

- [ ] Stays above a normal window; comes back in the same place after a restart.
- [ ] Killing the app while typing loses nothing.
- [ ] With the server stopped: type, restart the app, start the server; the text arrives.
- [ ] A change made on the web page appears within 30 seconds.
- [ ] Editing on two devices at once gives the notice and a backup.
- [ ] A wrong token shows "Token rejected" and does not retry.
- [ ] Offline, the local copy can be edited.
- [ ] The pin button, tray menu and Settings always agree on Always on top.
- [ ] Text size changes with the keys and is the same after a restart.
- [ ] **Open backups** opens the page in the browser.
- [ ] An installed older version updates itself, keeping the note, the token and the settings.
- [ ] The token is found in the keychain and in no file or log.
- [ ] Bullets, numbering and Tab behave like the web page; Vietnamese Telex types correctly.

## 12. Decisions

Confirmed with the owner on 2026-12-10.

| Question | Decision |
|---|---|
| Editing without a connection | Blocked only when no connection is set up (5.7) |
| Settings | A Settings page with address, token, start at login and always on top (6.4, 5.8) |
| Icon | Sample A, the folded note; Dock icon shown on macOS |
| Start at login | Off until turned on |
| Updates | From inside the app, on a click; installers in a separate public repository |
| Extra features in version 1 | Text size, Open backups |
| Show/hide shortcut | None (removed by the owner after trying step 6) |
| Disconnect button | None |
