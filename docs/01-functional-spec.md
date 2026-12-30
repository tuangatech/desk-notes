# Desktop Toolkit: Functional Spec

**Status:** build steps 1 to 7 done, v0.8.0 released on 2026-12-28; v0.3.0 installed and tried on a Mac (connect, snapping, window places, the editor, Focus, All notes; a few Mac checks are open, technical design section 13); several notes, snapping and size snapping built (section 13); Focus: built (section 14); the two-speed timer (6.3) built, released in 0.5.0; screen capture with an image editor (section 15) built and released in 0.6.0; clipboard history (section 16) built, released in 0.7.0; a third kind of note, Reminder (section 17), built, released in 0.7.0, not tried on a Mac · **Owner:** Tuan · **Last updated:** 2026-12-27 **Section 18: no limit on tasks and 12 clipboard texts, one Focus, one Reminders, My desk, the add buttons and the name Desktop Toolkit are released in 0.7.0; screen recording (section 19) is released in 0.7.0 too. Sections 1 to 17 say how it is to be.**

Related: [technical design](02-technical-design.md) · [Andy sticky spec](03-andy-spec.md) (the server and its API)

---

## 1. What it is

The app is **Desktop Toolkit**; up to 0.6.0 it was called **DeskNotes** (18.1).

One plain-text note, always at hand on the owner's Windows laptop, Mac and iPhone. The note lives in Andy (on Railway). This repo builds the Windows and Mac app that shows it. The iPhone uses Andy's existing web page.

## 2. Goals

1. The note stays visible on top of other windows while working.
2. Typing is saved without a Save button, and appears on the other devices within about 30 seconds while more than one is in use, otherwise within 5 minutes or at a click (6.3).
3. Typed text is never lost: not when offline, during an Andy deploy, on a crash, or when two devices edit at once.
4. The access token is never stored in a file, a log or the repo.

## 3. Platforms

| Device | How the note is used | Built in this repo |
|---|---|---|
| Windows laptop | Desktop app | Yes |
| Mac laptop | Desktop app | Yes |
| iPhone | Andy's `/sticky` page in Safari (section 9) | No |

## 4. Scope

**Implemented:**

- A small frameless note window, always on top (pin on or off), with a tray / menu-bar icon.
- Plain-text editing with list helpers (bullets, numbers, checkboxes, Tab), and adjustable text size.
- Autosave, sync with Andy (6.3), offline use, and a conflict notice with backups.
- Several notes, each in its own window, up to 20, with a **My desk** window to list, open and delete them ([section 13](#13-multiple-notes)).
- Note colours, including a dark one (charcoal), shared between computers through Andy.
- Snapping: a note let go near another note or a screen edge moves into place ([13.2](#132-note-window)). Checked on Windows and, by hand, on a Mac.
- Size snapping: a resized note takes the width or height of a note nearby, or lines its edge up ([13.2](#132-note-window)). Built for both; tried with a real mouse on a Mac, on Windows only with pretend drags.
- A Settings page: Andy address and token, start at login, the two settings of Focus (14.5), version and a link to releases.
- Start at login, one running instance, and upgrades by running a newer installer.

**Focus**, a very short task list with a countdown clock ([section 14](#14-focus)).

**Screen capture** from My desk, with an image editor for arrows, rectangles and text: designed, not built ([section 15](#15-screen-capture)).

**Next:** the Mac checks still open ([technical design, section 13](02-technical-design.md#13-not-yet-verified)).

**Later, only if wanted:** opacity, automatic three-way merge.

**Not planned:** a title field, markdown or rich text, real-time push, history browsing in the app, a native iOS app.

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
Type in the window. It is saved by itself; nothing is said while that works. Changes made elsewhere appear by themselves (6.3), or as soon as the window is clicked.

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

### 5.9 Upgrading

Settings shows the version and a **Releases** link, which opens the repository's releases page in the browser. To upgrade, download the installer there, **Quit** the app and run it. The app looks for a new version and says so on My desk (section 20); it does not download or install it. The first install is done the same way ([README](../README.md)).

## 6. Requirements

### 6.1 Window
| ID | Requirement |
|---|---|
| W1 | Small frameless window, about 320 × 360, resizable, minimum 240 × 200, paper look (pale blue unless another colour is chosen), system font at 14 px |
| W2 | The top of the window drags it, and holds the buttons (13.2). There is no bar: the note's colour runs from edge to edge. The text is under it. A status line shows at the bottom only when there is something to say: not for **Saved**, **Unsaved changes** or **Updated**. A long note has a thin scrollbar. On the Settings page the header shows a back arrow and the title **Settings**, with only **hide** on the right |
| W11 | The **palette** button opens a small menu under it, with seven round colours in a row: yellow, green, pink, purple, blue (default), gray and charcoal. Picking one colours the note; charcoal has light text. The choice is saved in Andy, so every computer shows the same colour: a pick shows on the other computer at its next check (6.3). Offline, it is kept and sent later; the last pick to reach Andy wins. A computer that has never picked one shows Andy's colour, and if Andy has none yet, the first computer's colour is sent. An older Andy that cannot store colours leaves each computer with its own. A ring marks the one in use. The menu closes after a pick, on Esc or on a click elsewhere |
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
| E2 | Lists continue on Enter, end on an empty item, and indent with Tab / Shift+Tab, with the same rules as the web page ([section 8](03-andy-spec.md)) |
| E3 | Vietnamese Telex and other input methods are not disturbed |
| E7 | Checkboxes: a line that starts with `[ ]` or `[x]` (alone, or after a bullet or number) can be ticked and unticked with a click on the box, or Ctrl (Cmd on Mac) with Enter. The note stays plain text: ticking writes `x` between the brackets. The cursor does not move, undo takes a tick back, and nothing is ticked in a note that cannot be edited |
| E4 | Undo works step by step, including after a list helper |
| E8 | The first line of a Note is its heading: bold, and 6 px bigger than the rest, on every row it wraps to. It is a look, not a mark in the text: the note stays one plain text, which is selected, copied, undone and saved as before, and whichever line is first has the heading. A Focus has none. The web page on the iPhone shows plain text |
| E5 | Limit of 100 000 characters. Over it, the app says so and keeps the text on the laptop |
| E6 | Text size: Ctrl (Cmd on Mac) with + or − changes it, 0 resets it. From 10 to 28 px, default 14, remembered on each laptop |

### 6.3 Saving and syncing
| ID | Requirement |
|---|---|
| S1 | Every change is written to the laptop immediately |
| S2 | Sent to Andy after 1 second without typing, at least every 10 seconds while typing, and at once when the window loses focus, is hidden or closes |
| S3 | Fetches changes at start, when a window is clicked, and on a timer: every 30 seconds if another device is in use, otherwise every 5 minutes (below) |
| S4 | Text arriving from the server never replaces unsent typing |
| S5 | The cursor stays in place when a newer text is shown |
| S6 | A late reply from the server never puts older text back on screen |
| S7 | A change made on another device is not skipped when local typing is undone |

**When the app fetches**

| When | What is asked for |
|---|---|
| The app starts | The list of notes, and each open note |
| A note window becomes active (a click, Alt+Tab) | That note, and the list |
| **My desk** becomes active | The list, then every open note that changed |
| A closed note is opened | That note |
| The network comes back | Each open note |
| The timer, below | The list, then every open note that changed |

- The list carries every note's title and time, not its text. The text of a closed note is fetched when it is opened.
- Only what changed is downloaded: otherwise the server answers "not changed".
- A list asked for less than 5 seconds ago is not asked for again.
- A note with unsent typing sends it first, and nothing that arrives replaces it. The text it replaces on the server is kept as a backup.
- The timer runs while the app runs, with every window hidden too.
- Nothing is asked while the app is quit, the computer sleeps, no connection is set up, the token is rejected, or a lockout is running.

**How often the timer runs**

*Built on 2026-12-14, released in 0.5.0.* 0.4.0 and older check every 30 seconds.

A change can only come from another device, and only while someone is using it. So the server, not the app, decides the interval, and says it in `X-Poll-Seconds`:

| Another device was in use in the last 10 minutes | The timer runs |
|---|---|
| yes | every **30 seconds** |
| no | every **5 minutes** |

**In use** means that a window has just become active, or a note was saved. A computer that only runs, or sits locked with a window in front, does not count.

- The app sends `X-Client`, a random id it made once, with every request, and `X-Active: 1` from the time one of its windows becomes active until a request has got through. A save, colour change or delete counts by itself; one made by an older app counts as another device.
- "Another device" is any other `X-Client`: a second computer, or the web page on a phone.
- One computer used alone therefore asks every 5 minutes, and at once on a start or a click.
- The first change from a device that was quiet can take up to 5 minutes to show on another, unless you click a window there.
- The app holds any value between 15 and 3600 seconds, and uses **30** when the header is missing or wrong, so a server without this feature behaves as before. It also checks again within 30 seconds after a request has failed.

The community version uses the same rules ([server spec, 9.1 and 9.2](10-server-specs.md#91-when-the-app-fetches)).

### 6.4 Settings page

Opens in the same window, from the gear button. From the top: **General**, with switches that take effect as they are changed; **Focus** ([14.5](#145-settings)); **Andy connection**; then **Open backups** and the version. **Andy connection** always shows the state of the connection (Connected, Can't reach the server, Signed out, Locked for now or Not connected). Its address and token, which take effect with **Connect**, are folded away while a token is saved and not rejected: a click on the heading shows or hides them. When the state is Not connected for want of a token, or Signed out, they show by themselves. Each time Settings is opened they start folded again.

| Setting | Default |
|---|---|
| Start at login | off |
| Always on top | on |
| Andy address (the app adds `/api/sticky`) | `https://andy-service-production.up.railway.app` |
| Token (`STICKY_API_TOKEN`), with **Connect** | empty |
| Version, with a **Releases** link | |

| ID | Requirement |
|---|---|
| C1 | Address and token are entered together. Only `https` addresses are accepted (plus `http://127.0.0.1` for local testing) |
| C2 | The saved token is never shown again. The page shows "Token saved in your keychain" |
| C3 | **Connect** is available once a token is typed. The back arrow (or Esc) returns to the note and discards a typed token. No field has the focus when the page opens. There is no disconnect button: connecting again replaces the saved token, and removing it is done in the system keychain ([README](../README.md)) |
| C4 | Start at login |
| C5 | Always on top is one setting, shared with the header pin and the tray menu |

### 6.5 Versions and upgrades

| ID | Requirement |
|---|---|
| U1 | Versions are `MAJOR.MINOR.PATCH` and shown in Settings (rules in the [technical design](02-technical-design.md#10-versions-build-and-release)) |
| U2 | **Releases** in Settings opens the repository's releases page |
| U3 | Installing a newer version keeps the note, the token and the settings |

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

## 8. Privacy and safety

- The token is held in Windows Credential Manager or the macOS Keychain, and sent only to the server address it was saved with.
- The note's text is kept unencrypted in the app's data folder on each laptop (and, as already accepted, on the server and in its backups).
- The note text appears in no log.
- The app downloads no new versions by itself. It asks GitHub which release is the newest (section 20). Installers are in the releases of its public GitHub repository.
- There is no end-to-end encryption: the text travels over HTTPS, but Andy and Railway can read it. Findings and actions are in the [security review](02-technical-design.md#14-security-review).

## 9. iPhone

Nothing is built here.

1. In Safari, open `https://andy-service-production.up.railway.app/sticky` and sign in.
2. Share → **Add to Home Screen** for a one-tap icon.

A tap on a `[ ]` box ticks or unticks it, without opening the keyboard ([Andy's spec](03-andy-spec.md), section 8).

Limits today:
- Sign in again every 7 days.
- The page cannot be opened without a signal (typing on an already open page is kept and sent later).
- Two sync bugs found by reading the page's code, not yet reproduced: a late reply can put old text back, and a change from another device can be missed until the next one. The fix belongs in the Andy repo.

## 10. Known limits

- **Windows virtual desktops:** the app cannot put itself on all of them. It may be possible by hand from Task View (not tested).
- **Fullscreen:** the window does not appear over a fullscreen macOS app or an exclusive-fullscreen game.
- **Unsigned app:** Windows and macOS warn the first time it is opened.
- **Deleted text:** Andy keeps replaced text as backups after a large removal and about hourly while text changes ([Andy spec, section 5](03-andy-spec.md)). A small change soon after a backup is not kept.

## 11. Acceptance checklist

To be run on both Windows and Mac.

- [ ] Stays above a normal window; comes back in the same place after a restart.
- [ ] Killing the app while typing loses nothing.
- [ ] With the server stopped: type, restart the app, start the server; the text arrives.
- [ ] A change made on the web page appears at once on a click, and by itself within 5 minutes (30 seconds while the web page stays in use).
- [ ] Editing on two devices at once gives the notice and a backup.
- [ ] A wrong token shows "Token rejected" and does not retry.
- [ ] Offline, the local copy can be edited.
- [ ] The pin button always shows whether the note is on top.
- [ ] Text size changes with the keys and is the same after a restart.
- [ ] A colour picked on one computer shows on the other at its next check, or at a click; one picked offline arrives later.
- [ ] **Open backups**, at the bottom of Settings, opens the page in the browser.
- [ ] In Settings, **Andy connection** is the last section. Connected, it shows only its heading and **Connected** until clicked; without a token, or signed out, its fields show by themselves.
- [ ] A newer version installed over an older one keeps the note, the token and the settings.
- [ ] The token is found in the keychain and in no file or log.
- [ ] Bullets, numbering and Tab behave like the web page; Vietnamese Telex types correctly, in the first line too.
- [ ] The first line of a Note is a heading; a line put above it takes the heading over.
- [ ] A click on `[ ]` ticks it and a second click unticks it, also in a long, scrolled note and after changing the text size; Enter after a checkbox line starts an unticked one.

## 12. Decisions

Confirmed with the owner on 2026-12-10.

| Question | Decision |
|---|---|
| Editing without a connection | Blocked only when no connection is set up (5.7) |
| Settings | A Settings page with address, token, start at login and always on top (6.4, 5.8) |
| Icon | Sample A, the folded note; Dock icon shown on macOS |
| Start at login | Off until turned on |
| Upgrades | By hand: download the installer from this repository's releases and run it. No updater in the app and no second repository, as there is one user and releases are rare. From 2026-12-27 My desk says when a new version is out (section 20) |
| Extra features in version 1 | Text size, Open backups |
| Show/hide shortcut | None (removed by the owner after trying step 6) |
| Disconnect button | None |
| Several notes | One window for each note (section 13) |
| Name | **DeskNotes** (repository and package `desk-notes`), renamed from Sticky Note on 2026-12-11 because Windows listed it beside Microsoft's Sticky Notes. Andy's own names (`/api/sticky`, `/sticky`, `STICKY_API_TOKEN`) are unchanged |
| Colour and pin with several notes | Each note has its own. The colour is saved in Andy and is the same on every computer; the pin is remembered on each computer |
| Settings with several notes | In one **My desk** window, not on each note |
| Snapping | When a note is let go, not while dragging; snapped notes move on their own (13.2) |
| Size snapping | When a resized note is let go; sizes are taken from visible notes nearby, not from ones across the screen (13.2) |

## 13. Multiple notes

Sections 1 to 12 describe the app with one note. This section says what changes. It needs [section 13 of the Andy spec](03-andy-spec.md#13-multiple-notes-v12), which Andy has built (v1.2) and the live server runs. Sharing colours needs [section 13.7 of the Andy spec](03-andy-spec.md#137-colour-per-note-v13) (v1.3), which Andy has built and the live server runs; against an older Andy, colours stay on each computer. How the app will be built: [technical design, section 15](02-technical-design.md#15-multiple-notes).

### 13.1 Notes

- At most 20, each in its own window. There is no title field: a note is named by its first non-blank line.
- The note that exists today is the **main** note. It cannot be deleted.
- A note is **open** (on the desktop) or **closed** (put away, still listed in **My desk**).

### 13.2 Note window

The header has **palette**, **pin** and **−** on the right. It has no title and no gear. The first line of a Note is its heading (E8). The buttons show only on the window in use (focused, or under the pointer); a pinned note keeps a faint pin otherwise. **+** is not in the header, so that it is not hit by mistake beside the palette: it floats at the bottom left, a round 26 px button in a 32 px strip of its own under the text, so it covers nothing and the last line scrolls clear of it. It is faint (half strength) while the window is in use, solid under the pointer or with the keyboard focus, and not shown otherwise. Tab from the note reaches it, and Ctrl+N (Cmd+N) does the same. The window's name in the taskbar and Alt+Tab is the note's first line, or "New note" while it is empty. A Focus and a Reminder window have no **+** (18.3), and are named "Focus" and "Reminders" while empty.

| Control | Does |
|---|---|
| **+** | Opens a new note beside this one, blue and pinned |
| **Palette** | A small menu: the seven colours, then **My desk** and **Delete…** (not on the main note, nor on what stands in the Focus or Reminders row, 18.3), each with an icon. **Delete…** asks in its own row, with **Delete** and **Keep**; an empty note is deleted without asking |
| **Pin** | Keeps this note on top |
| **−** | Closes this note |

- The colour belongs to the note: it is saved in Andy and is the same on every computer.
- Place, size, pin and open or closed are remembered for each note, on that computer only. Text size is one setting for all notes.
- Ctrl (Cmd on Mac) + N opens a new note. Ctrl/Cmd + W and Alt+F4 close the note.
- Each note has its own status line, with the messages of section 7.
- Nothing is sent for a new note until something is typed. Closing one that is still empty discards it.
- With 20 notes, **+** says so and opens nothing.

**Snapping.** A note let go within 12 px of another note on screen moves into place. Nothing moves while it is being dragged. Pixels are counted at 100 % scaling.

| Let go near | Result |
|---|---|
| The left or right side of a note | The sides touch. The tops line up if within 12 px, otherwise the bottoms if those are |
| The top or bottom of a note | They touch. The left sides line up if within 12 px, otherwise the right sides if those are |
| An edge of the screen | The note meets the edge, clear of the taskbar, menu bar or Dock |

- Only the dragged note moves. Snapped notes are not tied together: dragging one later moves only that one.
- Hidden and closed notes do not count.
- To leave a gap, let go more than 12 px away.

**Normal size back.** A frameless window has no title bar, so the system can make a note fill the screen (on a Mac, a drag to the top edge) with no way to undo it. A **double-click on the header** (not on a button) gives it its normal size back: the size and place it had before, when they were noted at rest for a moment, else 320 × 360 for a note (340 × 420 for My desk) from the window's corner, always on the screen. It acts only on a window that is 90 % or more of the screen's free width or height, which covers the whole screen and its halves; any other window, a large one made by hand included, is left alone. Quarters of the screen are not covered: the window can be resized by its edges.

**Resizing by the edges.** Any edge or corner of a note or My desk can be dragged. On a Mac the page draws its own grips (5 px along the edges, 10 px squares at the corners) so that the resize pointer shows and the edge is easy to hit; Windows uses the system's border. The window never gets smaller than 240 × 200.

**Size snapping.** A note let go after a resize adjusts the sides that were dragged, by at most 12 px. The others stay where they are. Nothing changes while it is being dragged.

| Dragged side comes within 12 px of | Result |
|---|---|
| The width of a note nearby (left or right side), or its height (top or bottom) | The note gets the same width, or height |
| An edge of a note nearby | The side lines up with that edge, or touches it |
| An edge of the screen | The side meets it |

- **Nearby** means within 48 px, both across and down; touching and overlapping count. A note further away gives nothing, however close its size.
- The closest of these wins; a size wins a tie. A corner is two sides, each on its own.
- A note is never made smaller than 240 × 200.
- Each note keeps its size on that computer, as before. New notes still open at 320 × 360.
- There is no key to turn it off: a note cannot be left within 12 px of the size of a neighbour.

### 13.3 My desk

Open from the start, and from the palette's menu or the tray once hidden. It does not wait for the keychain: if macOS asks first whether the app may use it, My desk is there with its cards, and the notes open after the answer. Its header has the title **My desk**, the gear and **hide**, nothing else; its footer (18.11) has **+ Note** at the left, which makes a Note with no menu, and **Capture**, **Record** and **Clipboard history** at the right. **Focus** and **Reminders** are two rows of their own at the top (18.2); the menu entries that open it keep the name **My desk**. It stays above the notes while open. The first time, it stands in the bottom right of the main screen, just above the taskbar or the Dock; after that, where it was last left, unless that place is on no screen now (a screen taken away or arranged again): it then opens in the same corner. After a restart on Windows the window-state plugin may not restore such a place at all, and the window then opens at the top left of a screen (seen at 190, 190); the bottom right is where a window moved off screen while the app runs is brought back to.

- One card for each note: the main note first, then the others, newest change first. The card is in the note's colour, one line high (18.11): its first line, and at the right when Andy last stored the text, a dot when the note is open on screen, and **Not saved** when it has unsent text (before 2026-12-22 the card had two rows and the time under the title). The time is the time for today, else the date, with the year when it is not this one; nothing for a note Andy does not have yet. With unsent text it is still the time of the last save. The window itself, Settings included, is white, whatever the notes' colours: a gray note would be lost on a grey page.
- A note's card is headed by its first line. A **Focus** card names the task the Focus is at, without its box: the one whose clock runs or is paused, else the first not done, else **All done**; its count is the **tag** of 18.11 (the tasks still open). This needs the whole text on this computer: a Focus never opened here, or changed elsewhere since, shows its first task instead, struck through if ticked, with no tag.
- Clicking a card opens the note, or brings it forward. A card under the pointer also shows **Delete** (a bin) in its top right corner, except the main note's: Andy does not delete that one. That card is labelled **Main**, in its bottom right corner, where it takes no room from the title. **Delete** first asks inside the card, with **Delete** and **Cancel** (Escape cancels); an empty note is deleted at once. The question is part of the page: a web view's own pop-up is cut off in a window this narrow, and macOS shows none. With no answer from the server, the note stays and the window says so.
- The gear shows the Settings page in this window, with a back arrow. It is the page of 6.4 without **Always on top**, with an **Open backups** button at the bottom (unavailable without a connection).
- At first run this window opens on Settings, and the main note opens once connected.

### 13.4 Tray, start and quit

- **Left click:** if every open note is visible and pinned, hides them all; otherwise brings them all forward. This does not close them. With no note open, it opens the one closed last.
- **Menu:** Show all (every open note and My desk; a note, a Focus or the Reminders put away with its window's **Hide** (−) button opens again too, owner 2026-12-23), My desk, a divider, Quit. A note, a Focus and the Reminders are made or opened from **My desk** (owner, 2026-12-21). Settings is behind the gear in **My desk**, **Open backups** is at the bottom of Settings, and each note has its own pin button.
- **Start:** **My desk** opens, and the open notes come back. Starting the app a second time brings the notes forward.
- **Quit:** every note is saved on the laptop and tries to send, waiting about 2 seconds at most in total.

### 13.5 Notes across devices

- A note made on another device appears in **My desk**. No window opens by itself.
- A colour picked on one computer shows on the others at their next check (6.3). Offline, it is kept and sent later, and the last colour to reach Andy wins. Recolouring does not move a note up the list or cause a conflict notice.
- A note deleted on another device closes here and leaves the list. If it has unsent text here, the text is sent and the note comes back. It stays deleted if that text is what the server already had, or if the note was deleted forever and all that is unsent is clearing it.
- The conflict notice belongs to the note it happened in.
- "Signed out" and "Locked" apply to every note at once.
- A note never opened on this computer cannot be opened while offline.
- If a 21st note is made (offline, say), it stays on the laptop with "Not saved: 20 notes already" and is sent after one is deleted.
- **Open backups** (in Settings) opens the web page's list of notes.

### 13.6 Delete

- Asks first, unless the note is empty: no text at all, or only spaces and empty lines. A note whose text has not arrived yet is not taken for empty. A deleted note can be restored on the web page (**Show deleted**), unless 20 notes exist. **Delete forever** is on the web page only.
- Unsent text is sent before the note is deleted, so a restored note has it.
- Needs a connection ("Can't delete while offline"), except for a note that was never sent.

### 13.7 Changing the server

Connecting to another address closes the note windows, sets aside every local copy and opens the new server's main note. Settings warns first when any note has unsent text. A new token for the same address leaves the notes as they are.

### 13.8 Moving from one note

At the first start of the new version the existing note is the main note, with its place, size, colour, pin and any unsent text. Nothing has to be done by hand. If Andy holds no colour for it yet, this computer's colour is sent; otherwise Andy's is shown.

### 13.9 What this replaces

W2 (header), W3 and W11 (pin and colour become per note, and the colour is shared between computers), W5 (tray), 5.6 (closing), 6.4 (Settings moves to **My desk**) and C5 (the Always on top switch goes).

### 13.10 Privacy

- A note's first line is its window's name, so it can be seen in the taskbar, in Alt+Tab, when sharing the screen, and by other programs.
- A note deleted elsewhere is kept on this computer as a set-aside file, even after **Delete forever**.

### 13.11 Acceptance checklist

- [ ] Three open notes come back after **Quit** with their place, size, colour and pin.
- [ ] Typing in one note never changes another.
- [ ] A note closed right after typing still sends its text.
- [ ] With the server stopped: type in two notes, quit, start the server and the app; both arrive.
- [ ] A rejected token with several notes open is tried once, with no lockout.
- [ ] A note made on the web appears in **My desk** within 5 minutes, at once on a click there, and no window opens.
- [ ] A colour picked on one computer shows on the other at its next check, or at a click; one picked offline arrives later.
- [ ] A note deleted on the web closes here; one with unsent text comes back.
- [ ] A note deleted here can be restored on the web.
- [ ] The existing note survives the update with its text, place and colour.
- [ ] Two notes let go close together snap side by side and stacked, with no visible gap, and stay there after **Quit**.
- [ ] Snapping works at 100 % and a larger scaling, and on a second screen.
- [ ] A note resized to within 12 px of the width or height of one beside it takes exactly that size; the side not dragged does not move, and the size is still there after **Quit**.
- [ ] A note resized far from any other keeps the size it was let go at.
- [ ] On a Mac, a note and My desk show the resize pointer along every edge and at every corner (5 px in), and a drag there resizes, down to 240 × 200, with the top and left edges moving the right way; the camera, the buttons and the text near the edge still work. The recording frame shows the pointer on its sides, header, bar and corners.
- [ ] A note dragged to the top edge of a Mac screen fills it; a double-click on its header gives back the size and place it had. The same in My desk. A double-click on a note of ordinary size changes nothing.

### 13.12 Chosen while writing, confirmed on 2026-12-11

- Text size stays one setting for all notes.
- The tray menu has no list of notes; **My desk** is the list.
- A note never opened on this computer cannot be opened offline (13.5).
- A note's first line names its window (13.10).
- Local copies of notes deleted elsewhere are kept, not erased (13.10).

## 14. Focus

**Designed on 2026-12-12 and built: Andy's part and the app's.** There are two kinds of note. A **Note** is what sections 1 to 13 describe. A **Focus** is a very short task list with a countdown clock. The kind is chosen when the note is made and never changes. The main note is always a Note.

A third kind, **Reminder**, is apart ([section 17](#17-reminder)). A Focus has no reminders: what 14.2, 14.8 and 14.9 say about them is how it was up to 0.6.0.

### 14.1 Making one

- There is one Focus (18.3). It is opened by its row in **My desk**, and is made the first time it is opened.
- In its window the one button that adds is **+ Focus**, at the bottom left (18.4). Ctrl+N (Cmd+N on a Mac) does the same.
- Its row in **My desk** has a play sign and the word **Focus**, on plain paper (18.9). It counts towards the limit of 20.

### 14.2 Tasks

- Each line with something left after its indentation, bullet or number, and checkbox is one task, shown as one card without them. A line holding only a marker, such as the empty `[ ] ` that Enter adds, is not a task.
- A Focus holds **any number of tasks** (until 0.6.0: 3, or 4 or 5 by a setting) of at most **40 characters** each (30 or 50 by a setting, 14.5). Indentation, bullets, numbers and checkboxes do not count towards the 40; spaces at the end of a line do. An accented Vietnamese letter or a simple emoji counts as 1 (an emoji built from several, such as a family, counts as more). A list longer than the window scrolls.
- Typing stops at the limit, and a longer paste is cut there. Text already over it (typed on a computer with a higher limit) is shown in full and never cut: it can be shortened or ticked, but a long line cannot grow. Undo is not blocked.
- A task that is **done** has a ticked box at the start of its line, after its bullet or number if it has one (`[x] Stretch`).
- A task that starts with a time, `[14:30] Call Sam`, is a **reminder** (14.9). Its time counts towards the characters of the task, as the rest of the text does.

### 14.3 Two views

```
 Showing                            Editing
+----------------------------+    +----------------------------+
| === 1 of 3 done            |    | Editing             v  ... |
|  ( || )  Finish 3 stories  |    | Finish infra change        |
|          12:40 left        |    | Finish 3 stories           |
|----------------------------|    | Reply to Sam               |
| (v) Finish infra change    |    |                            |
| ( ) Reply to Sam        >  |    | 12 / 40                    |
+----------------------------+    +----------------------------+
```

- **Showing** (the normal view): the task whose clock runs or is paused is at the top, with a large dial and its name in bigger text. The others are the rows of a list under it, in the order of the text: a circle on the left, **play** on the right. With no clock, the list takes the whole window.
- The header shows how far the Focus has got (**1 of 3 done**, with a mark for each task while there are 8 or fewer). Its buttons appear when the window is in use, as in a Note; **+ Focus** is at the bottom left (18.4). There is no status line while nothing is wrong: **Saved** and **Unsaved changes** are not shown.
- **Editing:** the lines as plain text, with done tasks as `[x]` and the length of the current line. It is for changing and removing tasks; a new one is added with **+ Focus**.
- The **pencil** in the header goes to editing; the **check** there, or Escape, goes back. An empty Focus opens in the showing view. **+ Focus** and **pin** are not shown while editing.

**Colour.** A Focus picks its colour with the palette button from the same seven as a Note, shared between computers in the same way. Its paper is a light shade of that colour, with **no pattern** (the dots it had at first were taken away on 2026-12-19, 18.9); the play sign at the start of its header says it is a Focus. A Focus window has no header or status bar of a darker shade: the paper runs from edge to edge. The clock and the marks take a deep shade of the note's colour.

| Task | Looks like | A click |
|---|---|---|
| Waiting | A row: circle, text, **play** | Play starts the clock; the circle marks the task done |
| Running | At the top: a dial whose ring fills clockwise from the top as time passes, the name in text 6 points bigger than the other notes', the time left under it | The dial pauses |
| Paused | The same, the ring gray with a play sign, and **Paused** before the time | The dial goes on |
| Stopped part way | A row with the time left before **play** | Play goes on from there |
| Done | A row: filled circle with a checkmark, text struck through | The circle asks "Run this again?" with **OK** and **Cancel**, inside the row. **OK** removes the tick and starts a new clock |

### 14.4 The clock

- It counts down from the task time (14.5).
- **One clock at a time.** Starting another task stops the running one, which keeps the time it has left.
- In the last tenth of the time the clock turns red. At zero the task is marked done.
- **Chime:** a short, wooden-sounding chime of two rising notes (about a second) sounds when a task is marked done here, by the clock reaching zero or by a click on its circle. A one-time reminder has it after its ring (17.6). A tick typed in editing, or one that arrives from another device, is silent. There is no setting for it: the computer's volume, or its mute for the app, is what quiets it.
- While a clock is running its window is always on top. When it is paused, done or stopped, the pin setting applies again. The pin setting itself is not changed.
- Closing the window or quitting pauses the clock. While the computer sleeps the time keeps running.

### 14.5 Settings

In **Settings**, under **Focus**. Kept on each computer and taken by open windows at once. A new task time applies to tasks not yet started. Lowering a limit never cuts text.

| Setting | Choices | Default |
|---|---|---|
| Task time | 10, 15, 20 or 30 minutes | 20 |
| Characters in a task | 30, 40 or 50 | 40 |

### 14.6 Andy, the iPhone and other computers

- Andy stores the kind of each note, so every computer shows a Focus as a Focus. It takes the kind when the note is made and never changes it ([Andy spec 13.8](03-andy-spec.md#138-focus-notes-v14); built).
- The tasks are the note's text, so they sync like any note, and so does **done**.
- Clocks and the settings of 14.5 are kept on each computer only.
- The iPhone page labels a Focus and stops at 30 characters a task (fixed there, whatever the desktop setting is; a longer task typed on a computer is shown whole and is not cut), with any number of tasks (Andy is to be changed: it stops at 3 today). It shows plain text. A tap on `[x]` unticks a done task. An open task has no box to tap. It has no clock.

### 14.7 Tray menu

**Show all, My desk, Quit**, with a divider above Quit (13.4; since 2026-12-21). Its look and the words since 2026-12-27 are in section 21.

- **Settings** is reached with the gear in **My desk**.
- **Open backups** becomes a button at the bottom of Settings.
- **Pin on top** for all notes is removed: each note has its own pin button.

### 14.8 Acceptance checklist

- [ ] Opening **Focus** the first time makes it, and it is the same Focus on the other computer.
- [ ] A Focus has its light paper, with no pattern, in both views and on its card in **My desk**, in each of the seven colours, with text that is easy to read; its window's header starts with the play sign (18.9).
- [ ] Typing and pasting stop at 40 characters (the default), with Vietnamese Telex too; longer text from elsewhere is not cut. A tenth task can be added.
- [ ] **Characters in a task** offers 30, 40 and 50 and starts at 40; a copy that had 20 saved starts at 40 again.
- [ ] Each line is one card; bullets and numbers are not shown on it.
- [ ] Play, pause by clicking the clock, and go on: the time left is right.
- [ ] Starting a second task stops the first, which keeps its time.
- [ ] A chime sounds at zero, and on a click that marks a task done.
- [ ] At zero the card turns gray with a checkmark, and the text on the iPhone shows `[x]`.
- [ ] The checkmark asks first; **Cancel** changes nothing, **OK** starts again.
- [ ] A new task time applies to tasks not yet started.
- [ ] An unpinned Focus stays on top only while its clock runs.
- [ ] The tray menu has Show all, My desk and Quit, with a divider above Quit, and **Open backups** works from Settings.
- [ ] A task `[HH:MM] words` shows its time as a chip and its words; `[24:00]`, `[14:3]`, `[13:00pm]` and `[0:30am]` stay plain tasks.
- [ ] The forms people type work too: `[ 21:25] Sleep`, `[21:25 ] Sleep`, `[21:25]Sleep` and `[21.25] Sleep` are all a reminder at 21:25.
- [ ] 12-hour times work: `[9:30pm]` and `[9:30 PM]` ring at 21:30 and the chip says 21:30; `[9:30am]` at 09:30; `[12:00am]` at 00:00; `[12:00pm]` at 12:00.
- [ ] A reminder has a bell and its time, and no play button, no clock and no place at the top; a clock that was running on a task made into a reminder stops.
- [ ] At its time, an open reminder rings (a music-box "ding, dong, ding", twice) and its window comes in front of the others, on each computer where that Focus is open. Its row glows for 10 seconds; a one-time reminder has the done chime after the ring and is then ticked by the app, a repeating one keeps its chip filled until its sign is clicked.
- [ ] Ticking the reminder, on either computer, ends the filled chip; it does not ring again that day.
- [ ] A one-time reminder that rang is ticked, without a line through it, on every computer; it does not ring again the next day. With no network it is ticked once the network is back. On a ticked one the checkmark asks **Remind again?**; yes takes the tick off and starts no clock, and it rings at its next time, not at once.
- [ ] A reminder whose time passed 10 minutes ago or less rings when the computer wakes, or when the app starts; an older one does not.
- [ ] The card of the Focus in **My desk** names the words of a reminder, without the time.

### 14.9 Reminders

**Designed and built on 2026-12-16; replaced by [section 17](#17-reminder) on 2026-12-19.** Kept for the sound, the window coming in front and the glow, which section 17 takes over. A task could be a reminder: it started with a time, and the words followed.

```
[14:30] Call Sam
[9:05] Take the pills
```

- **The time** is `[H:MM]` or `[HH:MM]`, from `0:00` to `23:59`, after the bullet, number and checkbox if the line has them, and the words follow. It is read forgivingly, because a time that is not read would never ring and say nothing: spaces inside the brackets (`[ 21:25 ]`), a dot for the colon (`[21.25]`) and no space before the words (`[21:25]Sleep`) are all fine. A 12-hour time works with `am` or `pm` in any case, with or without a space before it (`[9:30pm]`, `[9:30 PM]`, `[9:30 a.m.]`): the hour is 1 to 12, 12 am is midnight and 12 pm is noon. The chip always shows the time in 24 hours (`21:30`), which also tells the person how it was read. The text is never rewritten. Anything else (`[24:00]`, `[14:3]`, `[13:00pm]`, `[9pm]`, a time in the middle of the words) is an ordinary task. With no words the reminder is called "Reminder".
- **The card** shows the words, as for any task, and the time as a small chip with a bell. The card of the Focus in **My desk** names the words. A reminder is not a timed task: it has **no play button, no clock and no place at the top**, and it never counts down; its time is the chip. A clock that was running on a task which is then edited into a reminder is dropped. A reminder is ticked as any other task, counts in "n of 3 done", and takes one of the tasks of the Focus; its time counts towards its characters (`[14:30] ` is 8 of them).
- **When.** At that time on **each computer's own clock**. The text is the same on every computer, so each computer with that Focus open rings by itself; nothing is sent between them. Computers in different time zones therefore ring at different moments.
- **What happens.** A soft music-box ring sounds: "ding, dong, ding", then once more, softer (about 4 seconds; it is a different sound from the chime of a done task, 14.4, and follows the computer's volume). The Focus window comes in front of the others, also from a minimise. The app does not ask for the keyboard, but the system may give it to a window that comes out of a minimise, so a word being typed elsewhere at that moment can land in the Focus window. The row glows for 10 seconds (five slow breaths) and then rests. The time chip fills in and stays filled until the task is ticked, so a reminder that rang while you were away is still easy to find. It is not ticked by itself: a reminder you did not see must not disappear.
- **Ending it.** A tick, here or on another computer, ends it everywhere (the tick reaches the other computers like any change). A one-time reminder is ticked by the app once it has rung (17.6). On a ticked reminder the checkmark asks **Remind again?** (not "Run this again?"): yes takes the tick off and starts no clock. What this computer rang for is kept, so a reminder taken back within 10 minutes of its time does not ring at once; it rings at its next time.
- **Missed.** A time that passed 10 minutes ago or less rings when this computer finds it: when it wakes from sleep, when the window is shown or clicked, when the app starts, or when the text arrives from another computer. An older one stays quiet and rings at its next time. A reminder typed with a time that has just passed (10 minutes or less) rings once when the editing is done.
- **Limits of what it is.** It is a nudge, not an alarm. It rings only while the app is running on that computer, the Focus window is open there (the windows kept open come back at the start) and the sound is not muted. A reminder that is not open on a computer does not ring there. Other computers get a change within 5 minutes when none is in use (15.5), so a reminder should be written at least 5 minutes ahead. The iPhone page shows the text only. A web view may keep sound quiet until the window has been clicked or a key pressed in it since the app started.
- **Not built:** dates, a snooze, an hour without minutes (`[9pm]`), several times in one task, a ring for a Focus that is not open, a hint for a task that looks like a time but is not read as one.

## 15. Screen capture

**Designed on 2026-12-17; numbers added on 2026-12-28.** A button in **My desk** takes a picture of part of the screen and opens it in a small image editor, where it can be marked up with arrows, rectangles, text and numbers, then copied or saved. Owner's choices, 2026-12-17: the result can only be copied or saved (a note is plain text and Andy keeps no images); the pointer is an arrow; the picture is never uploaded.

### 15.1 Taking a picture

1. **Capture** (a camera icon, blue) in the footer of **My desk**, at the right (18.11; until 2026-12-22 it was in the header, between the title and the gear). It is not on a note's window. The keys **Cmd+Ctrl+S** (Mac) or **Ctrl+Shift+S** (Windows) do the same while any window of the app is in front: My desk, its Settings, or a Note, a Focus or a Reminders; they do nothing while a capture is going on or while the question about deleting a note is open. (Ctrl+Alt is avoided: on some keyboards it is AltGr, which types letters.) The button's hint names the keys. They are not global: the app must be in front. Where there is no room for a message (a note's window), a refusal such as the missing Mac permission shows in that window's status line.
2. **My desk** hides, so that it is not in the picture; the notes stay where they are, so a note can be captured. A capture started with the keys from **Settings** or from a note's window hides nothing, so that the page being looked at is what is photographed.
3. **Every screen** goes still and dim (changed on 2026-12-24; it was only the screen My desk was on): a frozen picture of each, the size of the screen, with a thin hint at the top of each, **Drag to choose an area. Esc cancels.** Nothing on the screen moves meanwhile. The mouse keeps the system's cross cursor, and two thin red lines run from it to the edges of the screen, so that the corner of the area can be seen before the drag starts. The lines go when the drag starts.
4. The user drags a rectangle. While dragging, the chosen area is clear and the rest stays dim, with its size in pixels beside it. Letting go opens the editor on that area. A drag smaller than 8 × 8 px, or **Esc**, a click outside a drag, or the picture's window losing focus, cancels, and **My desk** comes back.
5. The picture is the screen as it was at the click on **Capture**, not as it is at the end of the drag. The mouse pointer is not in it.

The area is chosen on any one of the screens and must be inside it (no area across two screens); the window that has the focus is on the screen **My desk** (or the note whose keys started the capture) was on, and a click on another screen's picture takes the focus there. **Esc** cancels on all of them, and so does the focus leaving them all. On a Retina or scaled screen the picture has the screen's real pixels (a 400 × 300 point area on a Retina screen is 800 × 600 px).

### 15.2 The editor

A window of its own, in front, sized to the picture (at most 80 % of the screen; larger pictures are shown smaller, and saved at their real size). The header drags it and holds **Copy**, **Save…** and **Close**. A strip of tools sits under the header. There can be several at once.

| Tool | Does |
|---|---|
| **Select** (V) | Click a mark, anywhere on it (a rectangle's middle too), to select it; drag it to move it; drag a handle to resize it (an arrow's ends, a rectangle's corners); **Delete** or Backspace removes it. Esc deselects |
| **Arrow** (A) | Drag from the tail to the point. The head is at the end of the drag. A drag shorter than 8 px makes none |
| **Rectangle** (R) | Drag a corner to the opposite one. An outline of the colour with a fill of the same colour at about 20 %, so what is under it still shows |
| **Text** (T) | Click to put a box there and type; Enter starts a new line; a click elsewhere, or Esc, ends it. A box with no text is dropped. A click on a text mark edits it again |
| **Number** (N) | Click to drop a circle with a number: the first is **1**, the next **2**, and so on, for the steps of a guide. A circle of the colour with a ring and the number in white (on yellow and white the number is dark, and the ring of a white circle is light gray), 22, 28 or 40 points across by the size chosen. It moves, recolours, resizes by the sizes and deletes like any mark. The numbers always run from 1 in the order the circles were dropped, so deleting one renumbers those after it, and moving one does not change its number. A circle stays whole on the picture: dropped or dragged past an edge, it stops there |

- **Pointing at a mark:** with any tool, the mark under the mouse lights up in light grey when pressing there would take hold of it: an arrow's line and ends, a rectangle's edge and corners, a text's box, a number's circle (not the middle of a rectangle, so a rectangle can be drawn inside another). A click selects it, a drag moves it, a drag from a handle resizes it. Holding **Alt** (Option on a Mac) draws instead, even over a mark. Moving the mouse over a mark never selects it by itself.
- **Hints:** a button shows its name and its shortcut at once when the mouse rests on it ("Arrow (A)", "Copy the picture (⌘C)" on a Mac, "(Ctrl+C)" on Windows). One key chooses a tool: V, A, R, T, N.
- **Line width** and **Dashes** (two drop-down lists after the text sizes, their choices drawn as lines): three widths (thin, medium, thick; medium is the start) and three dash styles (solid, the start; dash; dash dot). They change the selected arrow or rectangle, or the next one if none is selected; text has no line. The last choice of each is kept for the next picture, the next time the app runs as well.
- **Shadow:** every mark has a soft dark shadow (a little below it), so that a mark of the picture's own colour, or a white one, still shows. It is part of the copied and saved picture. A rectangle's fill has none, and nor has text: a shadow muddies letters, so text has instead a thin outline (white around red, green, blue and black, dark around yellow and white), which reads on any picture.
- **Capture** is on the list of notes only; it is hidden while Settings is open.
- **Colour:** red (the start), yellow, green, blue, black and white, in a small row. It changes the selected mark, or the next one if nothing is selected.
- **Size:** small, medium and large, the same way, of a text and of a number. Text is the system font, bold, with no background.
- **Undo and redo:** Ctrl/Cmd + Z, and Shift with it, for every change to the marks. The picture itself is never changed.
- Marks stay editable as long as the editor is open: a mark is never cut into the picture before a copy or a save, and a save closes the editor.
- **Copy** puts the picture with its marks on the clipboard, as an image, and says **Copied** for a moment. **Save…** asks for a place (a Save dialog, starting on the Desktop since 2026-12-25; it started in Pictures before) and a name, which starts as `Capture-261217-1430.png` (the computer's date and time; no spaces), and saves a PNG at the picture's real size. Ctrl/Cmd + C copies when no mark is selected and no text is being typed; Ctrl/Cmd + S saves.
- **After Save…** the editor **closes** (owner, 2026-12-25: a saved picture is done with), and **My desk** comes back with the line of 19.5a: **Saved**, the file's name, **Open** and **Show in folder**, for 15 seconds, the same as after a recording. **Copy** leaves the editor open. Nothing opens by itself. **Cancel** in the dialog keeps the editor open and shows no line. A save that fails says **Couldn't save** in the header and keeps the editor open.
- **Close** (and **Esc** when nothing is selected or being typed, Ctrl/Cmd + W, Alt+F4) ends the window and forgets the picture. If marks were added since the last copy or save, it asks inside the page, "Close this picture and lose its marks?", with **Yes** (red; also the key **Y**) and **No** (the key **N**, or **Esc**). **No** has the focus, so a stray Enter loses nothing. A picture with no marks closes at once.

### 15.3 Permission and errors

- **Windows:** nothing is asked.
- **Mac:** macOS lets an app see other windows only with **Screen Recording** permission. Without it the system gives no error, only a blank picture, so the app asks first (technical design 17.1): the first click on **Capture** shows macOS's own question and takes no picture. Once the user allows it in System Settings, macOS offers to quit and reopen the app, and only the reopened app can capture. If it is refused, or was refused before, or was allowed but the app has not been reopened, **My desk** says **Allow DeskNotes in System Settings, Privacy & Security, Screen Recording, then quit and open it again**, with a button that opens that page. No picture is taken without the permission.
- The app is not signed with a paid certificate, so macOS may ask again after an update, as it does for the keychain. The README says so.
- If the picture cannot be taken for another reason, My desk says **Can't capture the screen**, and nothing else changes.
- A protected video (copy-protected content) may show black; that is the system's rule.

### 15.4 Privacy

- The picture stays on this computer. It is not sent to Andy or anywhere else, and the app never makes a network call for it.
- It is held in memory only. Nothing is written to disk unless **Save…** is used, and the clipboard is the system's. It is dropped when its editor closes or the capture is cancelled. Neither the picture nor its marks nor its text are logged.
- A screen can show other people's information (mail, chats, a bank). The user chooses the area, and only that area is kept; the rest of the frozen picture is dropped as soon as the area is chosen.

### 15.5 Limits

- One area, on one screen; no area across two screens.
- On a Mac, a picture may not show over an app in full screen (the same limit as for the note windows, section 10). Not yet tried.
- No delay timer, no capture of one window, no scrolling capture, no cursor in the picture, no blur or hide-it tool.
- The editor's marks are not saved apart from the picture: a copied or saved PNG cannot be edited again, and the editor cannot open an existing file.

### 15.6 Acceptance checklist

- [ ] The capture keys (Cmd+Ctrl+S, Ctrl+Shift+S) start a capture from My desk, from Settings (which stays in the picture) and from a Note, a Focus and a Reminders window (which stay in the picture).
- [ ] **Capture** in My desk hides it, shows the dimmed screen, and a drag opens the editor on that area, on Windows and on a Mac.
- [ ] **Save…** writes the PNG and closes the editor with no question; My desk comes back (also when it was hidden) with **Saved**, the name, **Open** and **Show in folder** for 15 seconds; **Open** shows the PNG in the system's own viewer, **Show in folder** shows the file in Finder or Explorer; nothing opens by itself. Cancel in the dialog keeps the editor and shows no line. **Copy** leaves the editor open.
- [ ] The picture has the area's real pixels, on a scaled or Retina screen as well as at 100 %, and on a second screen.
- [ ] Every screen is dimmed at once; a drag on any of them opens the editor on that area, with the picture's real pixels; Esc and a click cancel on all; the red lines follow the pointer on each screen.
- [ ] With screens of different scaling, the dimmed picture covers each of them exactly, and an area chosen on each gives that area's pixels.
- [ ] Esc, a click, a tiny drag and a lost focus cancel and bring My desk back.
- [ ] The three widths and three dash styles draw as shown in their lists, change a selected mark, and are still chosen after the app is closed and opened again.
- [ ] Each click with **Number** drops the next number; deleting one renumbers those after it, and Undo brings it back with its old number.
- [ ] Arrow, rectangle, text and number can be added, moved, resized, recoloured, deleted, and undone and redone.
- [ ] **Copy** pastes the marked picture into another program; **Save…** writes a PNG that opens in another program, marks included, at full size.
- [ ] Closing with marks asks first, by the button, by Esc and by Ctrl/Cmd + W; closing a bare picture does not.
- [ ] Two red lines follow the mouse to the screen's edges before a drag, and go when it starts.
- [ ] Each button shows its hint at once, with Cmd on a Mac and Ctrl on Windows; V, A, R, T and N choose the tools.
- [ ] With the Arrow tool, pointing at an existing mark lights it, a drag moves it, and Alt draws over it.
- [ ] Mac, no permission yet: macOS asks once; after a refusal, My desk says what to do and no blank picture is made. After the permission is given and the app restarted, it works.
- [ ] No picture is found in the app's data folder, the logs, or the network traffic.

**Where the checklist stands (2026-12-17).**
- **Mac, walked through by the owner:** every item above except the second screen passes: the button, the cancels (Esc, right click, a click, a tiny drag, another app), the real pixels on a Retina screen, hints and the V A R T keys, the marks with move, resize, recolour, delete, undo and redo, line width and dashes (kept after a restart), the guide lines, pointing and Alt, Copy and paste, Save…, the question on closing by the × and Esc and Ctrl/Cmd + W (none on a bare picture), and no Capture button in Settings. The permission was also refused and given again (the test app with its own identity): with it off, the camera gave the message and the **Open System Settings** button, no dimmed screen and no picture; with it on again and the app reopened, the capture worked.
- **Mac, no picture left behind (checked by the Mac session after those runs):** the test app's data folders (Application Support, Caches, WebKit) hold 22 small files, the largest 366 KB (a WebKit statistics log), with no image file by name and no PNG, JPEG, GIF or WebP signature inside any of them; no image file was made in the temp folders; the app's log is empty; and the capture code has no network client and prints only error text. The network traffic itself was **not** watched: that is read from the code, not measured.
- **Windows, walked through by the Windows session (2026-12-17, a Windows 11 test copy at 150 % scaling, one screen, driven by synthetic mouse input and, for Alt, the real key):** the button and its hiding in Settings; the picker over the whole screen with the red guide lines following the pointer; a drag of 400 x 300 points is 600 x 450 px, in either direction; Esc, a right click and a tiny drag cancel, and My desk comes back; the editor opens in front with the keyboard; the Ctrl hints (Ctrl+C, Ctrl+S, Ctrl+Z, Ctrl+Shift+Z) stay inside the window; V A R T choose a tool and are typed as text while typing; arrow, rectangle and text; move, resize by a corner, recolour, delete, undo and redo; line width and dashes (the lists open over the picture, Esc closes only the list, the choice survives a restart); Copy puts an opaque picture with its marks on the clipboard; Save… opens in Pictures with `DeskNotes 2026-12-17 14.30.png` and writes a valid PNG with the marks; closing with unsaved marks asks, a bare picture closes at once, Esc asks as the X does; no pointer is in the picture; no image file in the app's data folder, the log or the traffic to Andy.
- **Not tried on Windows:** the picker cancelling when it loses the focus (Windows would not hand the focus to another window to the test); a screen left of the main one (negative coordinates); the dashes and shadow by eye at 150 %; Alt held over a mark to draw (only the key reaching the page was seen); Alt+F4; a name with a `:`; Copy pasted into Paint, Word or a chat; the Save dialog in front of the editor beyond the window list.
- **Not tried anywhere:** a second screen or a 1080p screen; the picker over a full-screen app; what an update does to the permission in the installed app.

### 15.7 Chosen while writing (to be confirmed by the owner)

- The rectangle is an outline with a light fill, not an outline only.
- The notes stay visible while capturing; only My desk hides.
- Every screen is offered at once (2026-12-24, the owner's request: the recorder's frame can be moved to any screen, and Capture could not); the owner had tried only the screen My desk is on with three screens and kept that on 2026-12-17.
- Six colours and three text sizes, not a free choice.
- The editor starts with the **Arrow** tool and red. After a mark is drawn the tool stays and nothing is selected; **Select** is for changing marks.
- The editor window stays in front of other windows, as **My desk** does.
- Pointing lights a mark but a click selects it: selecting by hover alone would change the wrong mark on the way to the colours.
- Blur or hide-it, numbered steps, freehand drawing and a delay timer are left for later.

---

## 16. Clipboard history

**Designed on 2026-12-18; built for a Mac and for Windows (Windows not yet tried by hand).** The app remembers the last texts the user copied, in any program, and a hotkey shows them in a small window to pick one from. Owner's choices, 2026-12-18: the last 12 texts (5 at first; raised on 2026-12-19); **Ctrl+Cmd+V** on a Mac (Cmd+Shift+V is "Paste and Match Style" in many programs, and a global hotkey would take it from all of them), **Alt+Shift+V** on Windows (Win+V is the system's own list, and Ctrl+Alt alone is AltGr on many keyboards; Alt+Shift alone switches the keyboard layout, but not with a letter pressed too), both changeable; pick with the mouse or with Up/Down and Enter. **Favorites (16.7) were designed and built on 2026-12-19 (not yet tried by hand); where 16.1 to 16.5 differ, 16.7 wins.**

### 16.1 What is remembered

- Plain text only: no pictures, files or rich text. The last **12** texts, newest first. Copying a text that is already in the list moves it to the top, so no text appears twice.
- Not remembered: a copy that is empty or only spaces, a text longer than 64 KB, and a copy that the program marked as secret (a password manager's: on a Mac `org.nspasteboard.ConcealedType`, `TransientType` or `AutoGeneratedType`; on Windows the formats `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory` set to 0).
- The list is **on at first** (from 0.7.2; the owner's choice on 2026-12-25: until then it was off until switched on, because it records everything copied). The choice is saved: a computer where it was switched off stays off. Switching it off forgets the list at once. Quitting the app forgets it too.

### 16.2 The window

1. The **hotkey** (Ctrl+Cmd+V on a Mac, Alt+Shift+V on Windows), in any program, shows a small frameless window **on the screen where the user is typing, next to the caret or the text box** (under it, or above it when there is no room), kept inside the screen. Where the program does not say (on a Mac, no Accessibility permission; on Windows, a program that does not use the system's caret, as many browsers and editors do not), it is in the middle of that program's window, and failing that beside the mouse pointer. The same keys again, **Esc**, or a click anywhere else close it.
2. It has a title bar with **Clipboard history** and, at the far right, **Clear**. Below it are the texts, newest first, each with its number (1 to 12) and its first two lines. On a screen too short for twelve, the list scrolls, and the chosen text stays in view. The newest, which Cmd+V pastes now, has its number in a **blue circle**. With nothing copied yet the window says so. There is no bar of key hints.
3. The second text is chosen at first (it is the one usually wanted); **Up** and **Down** move, the pointer also chooses, **Enter**, a click or the number key **1** to **9** picks (10 to 12: with the arrows or the mouse).
4. Picking puts that text on the clipboard (it becomes the newest), closes the window, gives the focus back to the program that had it and **pastes it there** (the app presses Cmd+V, on Windows Ctrl+V) unless **Paste when picked** is switched off in Settings. On a Mac this needs the **Accessibility** permission (System Settings, Privacy & Security): macOS asks once per run of the app when it is missing, and until it is given a pick only puts the text on the clipboard, for the user to paste with Cmd+V. Esc and a click elsewhere paste nothing. On Windows no permission is asked; a program running as administrator does not take pasted keys from this one, and the text is then only on the clipboard.

### 16.3 Settings

**Settings** has a section **Clipboard history**, absent on a system without it. Its heading has the **switch** at the right, **on** at first, with **Remember what I copy** under it. The heading folds and unfolds the rest (it is folded at first, like the Andy connection; the switch does not fold it): the **Favorites** row and a line saying that only favorites are saved on this computer. Switched on, the section opens; switched off, it folds again. While it is on, two more rows show: **Hotkey**, a button that shows the keys; click it, press the new keys (Ctrl, Alt or Cmd with a letter, a digit or F1 to F12) and they are in use at once; Esc leaves it as it was; a combination another program already holds is refused with a message and the old one stays. And **Paste when picked**, on at first. A count other than 12 comes later.

### 16.4 Privacy

- The history is held in memory only: never written to disk, never logged, never sent to Andy or anywhere else, and the window's page asks for it only while it is open. **Favorites (16.7) are the one exception: they are saved on this computer.**
- Only text is read, and only while the list is on.

### 16.5 Limits

- Windows also has its own history on **Win+V**; this one is the app's own, 12 texts, with the hotkey above.
- The window does not show over an app in full screen. Not yet tried.
- No search, pictures, files, formatting or sync between computers.

### 16.6 Acceptance checklist

- [ ] On at first (a new install, or a settings file without the choice): a copy is remembered and Ctrl+Cmd+V opens the list. Switched off in Settings it remembers nothing, Ctrl+Cmd+V does nothing, and it stays off after a restart and after installing a newer version.
- [ ] Copying in other programs fills the list in order; a repeated copy moves to the top; spaces only and secret copies are not added.
- [ ] The hotkey opens the window next to the caret or text box, on the screen the user is working on (also with three screens), inside it; the same keys, Esc and a click elsewhere close it.
- [ ] Up/Down, Enter, 1 to 9, the mouse and a click pick; the text is pasted into the program that had the focus, with the Accessibility permission, and is only on the clipboard without it.
- [ ] **Clear** and switching off empty the list.
- [ ] The hotkey can be changed in Settings and the new one works at once; the old one no longer does; one that another program holds is refused; **Paste when picked** off puts the text on the clipboard only.
- [ ] Windows: the same, with Alt+Shift+V (also: it does not switch the keyboard layout); the window opens on the screen being worked on (also at 125 % and 150 % on a second screen), under the caret where the program uses the system's, else in the middle of its window; a copy from a password manager (KeePass, 1Password, the Windows credential dialogs) is not listed.
- [ ] No macOS question about the clipboard appears; no text is found in the logs, and none in the data folder except the favorites file (16.7).

### 16.7 Favorites

**Designed on 2026-12-19, built the same day, not yet tried by hand.** Owner's choices: a star on each text, two tabs, a window that shows 8 rows.

- **Star.** Each row has a star at the far right, over the end of the text (which fades under it). Empty: click to make the text a **favorite**; it turns **gold**. Click again to undo. The empty star shows on the pointed or chosen row only; a gold one always. A click on the star does not pick the row. **Cmd+D** (Windows: **Ctrl+D**) stars or unstars the chosen row. A text is a favorite by its exact text, so a favorite copied again stays one.
- **Tabs.** The title bar has **History** and **Favorites** in place of the title, and **Clear** at the far right. **Tab**, **Left** and **Right** switch; it always opens on History. In Favorites the first row is chosen (the "second row" rule is for History, where row 1 is on the clipboard already). Up/Down, Enter, 1 to 9, the mouse and Esc work as in 16.2. Nothing starred: the tab says so.
- **Order and number.** Newest star first and **stable**: copying again does not move a favorite, so the keys 1 to 9 always mean the same text. At most **12**; a 13th star is refused with a short message in the window. A favorite stays when it leaves the 12 of History.
- **Pick.** As in 16.2 point 4. A picked favorite also moves to the top of History if the same text is there; it is not added if it is not.
- **Clear** empties the **History** only, and is hidden on the Favorites tab. A favorite is removed by its gold star, or all of them by **Clear favorites** in Settings (asks first).
- **Saved.** Favorites are written in plain text to `favorites.json` in the app's data folder (atomic, like `buffer.json`), because a favorite that is gone at quit is no use. They stay when the history is switched off or the app quits; they are never logged or sent anywhere. A secret copy (16.1) is never listed, so it cannot be starred; a password copied by hand can, and would be saved in plain text, which the Settings line says.
- **Settings.** In the **Clipboard history** section, a line says only favorites are saved on this computer, in plain text, and a row **Favorites** shows their number with **Clear favorites**. It shows also while the history is off.
- **The window.** It is as high as 8 rows, the title bar included, and not higher: with more texts the list scrolls under a **thin scroll bar**, the chosen row stays in view, and the height does not change between tabs (it follows the longer list, up to 8 rows).
- **Checklist.** [ ] A star turns gold on a click and on Cmd+D / Ctrl+D, and a click on it does not paste. [ ] Favorites lists them in star order, also after copying one again. [ ] They are still there after quitting and starting the app, and after switching the history off and on. [ ] Clear does not remove them; **Clear favorites** does, after a question. [ ] A 13th star is refused. [ ] With more than 8 texts the list scrolls with a thin bar and the window height is the same on both tabs. [ ] Tab, Left and Right switch the tabs; Favorites starts on row 1. [ ] Windows: the same, with Ctrl+D.

## 17. Reminder

**Designed and built on 2026-12-19, tried on Windows, not on a Mac; released in 0.7.0.** A third kind of note beside Note and Focus: a list of things to be reminded of. Owner's requests, 2026-12-19: the three kinds are apart, a Focus and a Reminder each hold several items, **+ New** offers all three, a reminder can repeat, and a form can write it for people who do not remember how to type it.

It replaces what section 14 says about reminders (14.2, 14.9 and their items in 14.8), and every list of two kinds becomes a list of three.

### 17.1 Making one

- There is one list of **Reminders** (18.3), opened by its row in **My desk**, and made the first time it is opened.
- The tray menu is **Show all, My desk, Quit** (13.4).
- In its window the one button that adds is **+ Reminder**, at the bottom left (17.5). Ctrl+N (Cmd+N on a Mac) does the same.
- The kind never changes. It counts towards the limit of 20.

### 17.2 Items

- Each line with something left after its indentation, bullet or number, and checkbox is one item, as a task of a Focus is (14.2).
- No limit on the number of items or their length. A list longer than the window scrolls.
- An item that starts with a schedule in brackets, `[3pm] Call Sam`, **rings** (17.3). With no words it is called "Reminder".
- An item without one is a plain item: it can be ticked and never rings.

### 17.3 The schedule

| Typed | Which sort | Rings |
|---|---|---|
| `[3pm] Call Sam` | one-time | once, at the next 3 PM |
| `[1/15 3pm] Renew passport` | one-time | once, on that date |
| `[Fri 3pm] Send timesheet` | repeats | every Friday |
| `[Tue Thu 3pm] Standup` | repeats | every Tuesday and Thursday |
| `[weekday 3pm] Stretch` | repeats | Monday to Friday (holidays are not known) |
| `[daily 9am] Pills` | repeats | every day |
| `[1st 9am] Pay rent` | repeats | every month on the 1st |
| `[yearly 1/15] Mum's birthday` | repeats | every year |

**A time or a date rings once. A day of the week, `weekday`, `daily`, a day of the month or `yearly` repeats.** So `[Fri 3pm]` is every Friday; this Friday only is written with its date.

It is read forgivingly, because a schedule that is not read never rings:

- **Time:** `3pm`, `3:30pm`, `3 PM`, `3 p.m.`, `15:00`, `15.00`. An hour without minutes needs am or pm. A schedule with a day and no time rings at 9:00.
- **Date:** month first, `1/15` or `Jan 15`, with or without a year (`1/15/2027`, `Jan 15 2027`).
- **Days:** short or full names (`Tue`, `Tuesday`), one or more. `weekday` or `weekdays`; `daily` or `day`.
- **Day of the month:** `1st` to `31st`. In a month without that day, its last day.
- Capitals, extra spaces and commas do not matter, `and`, `at` and `every` are ignored, and the time may come before or after the day.

**The year.** A date typed without a year gets one when the editing is done, or when the list arrives from another device: that of the next time it falls (a time passed 10 minutes ago or less is still now). The line then says which year was meant, and a missed one stays in view. This is the only change the app makes to typed text.

**Not read.** A bracket with a digit, a day name, `daily` or `weekday` that cannot be read, `[Thr 3pm]`, leaves a plain item marked **not read**. Any other bracket is just part of the words.

### 17.4 The window

The two views of a Focus (14.3), with no clock.

- **Showing:** the items as rows, in the order of the text. A row has its circle, its words and, under them, a chip with a bell that says how the schedule was read: `15:00`, `Jan 15 15:00`, `every Tue, Thu 15:00`, `every weekday 15:00`, `every day 09:00`, `monthly on the 1st 09:00`, `yearly Jan 15 09:00`. A date of another year shows its year. There is no play button, no dial and nothing at the top.
- **A repeating item** has a repeat sign in place of the circle: there is nothing to tick. `[x]` typed in front of it switches it off; it is then struck through, and its circle asks **Remind again?** to switch it on.
- The header says how many items are open, **2 reminders**, with no mark for each: a repeating item is one of them until it is switched off, a ticked item is not, and nothing is said of ticked ones (owner, 2026-12-20). With none open, it says nothing.
- **Editing:** the lines as plain text, without the counts of a Focus. An empty one opens in the showing view.
- **Paper:** the light shade of the note's colour that a Focus uses, with no pattern (the ruled lines it had at first were taken away on 2026-12-19). The header of its window starts with a bell (18.9), so the three kinds are told apart.

### 17.5 The form

**+ Reminder**, at the bottom left of the showing view, opens a form inside the window. It only writes a line of text, so anything it makes can also be typed.

```
What   [ Standup                 ]
       ( ) Once    (*) Repeat
Repeat [ Chosen days           v ]
        M  [T]  W  [T]  F  S  S
At     [ 3:00 PM ]

Writes: [Tue Thu 3pm] Standup
                  [Cancel] [Add]
```

- **Once:** a date (today at first) and a time (the next whole hour at first). With the date cleared it is a time only, `[3pm]`.
- **Repeat:** every day, weekdays, chosen days, monthly (a day of the month) or yearly (a date), and a time (the same field as for Once, so the next whole hour at first).
- **Writes** shows the line as it will be, which teaches the syntax.
- **Add** puts the line at the end. Enter adds, Escape cancels.
- A click on a row's chip opens the same form filled in. **Save** rewrites that line, keeping its bullet and box.
- It is the only button that adds: a Reminder window has no **+** for a new note.

### 17.6 Ringing

The sound, the window coming in front and the glow of the row are those of 14.9.

- **A one-time reminder** that rang is **ticked by the app**: the tick says it has rung, not that anything was done. There is no line through it. The app is the reminder, so ringing is its job done: the chime of 14.4 follows the ring, 3 seconds in, after its last "ding" (owner, 2026-12-20). A repeating one has the ring only. The tick is in the text, so it reaches every computer, and one that was asleep does not ring it. Before writing it the app asks Andy for the latest text, so that it does not write over a change from another device; with no network it waits, the chip filled, and tries again each minute.
- **Ticking by hand.** The circle ticks an item before it rings, with the chime of 14.4. On a ticked item with a schedule it asks **Remind again?**; one without is unticked at once. Taking the tick off a date that has passed does not ring it: change its time with a click on its chip, which takes the tick off too.
- **A repeating item** that rang keeps its chip filled until its repeat sign is clicked, on that computer only, or until it rings again.
- **Missed** (the computer slept, or the app was not running):

| Sort | A missed one |
|---|---|
| A time only | rings if it passed 10 minutes ago or less; else at its next time |
| Repeating | rings when the app next looks, until the end of that day, if this computer knew of it before its time |
| A date | rings once on each computer when the app next looks, however late. A day or more late, its chip says **Missed** |

- A reminder just typed, added or received, whose time has passed, rings only if that was 10 minutes ago or less (a date: whatever it says above).

**With its window closed.** A Reminder rings whether its window is open or not: at its time the window opens and comes in front. This is every Reminder, also one never opened on this computer. To stop one, tick it, switch it off or delete it. The app must still be running: **Start at login** helps (6.4). With the app quit, nothing rings, and the iPhone never does.

A Reminder is on top when pinned, and for the moment it rings.

### 17.7 What a Focus becomes

A Focus has timed tasks only. A time in brackets is part of the task's text: the task has **play**, a clock and no bell, and nothing rings.

**Reminders typed into a Focus stop ringing with this change, with no message.** Move them by hand into a Reminder.

### 17.8 My desk

The row of **Reminders** (18.2) names one item: the first that has rung and is still open, else the one whose time comes next, else the first plain item not done. Beside it, **when it rings**, short whatever the schedule is (owner, 2026-12-23: **every weekday 10:00** pushed the count tag off a narrow window): the next time, or for one that has rung and is still open the time it rang for. On that day it is the time, **10:00**; in the six days after, the day and the time, **Mon 10:00**; else the date, **Jan 5**, with the year when it is not this one. A date a day or more gone is **Missed Dec 17**. How it repeats is said by the chip in the Reminders window only. My desk says the time again as each minute passes. Under it, the count of 17.4. Without the whole text on this computer it names the first item, if that is open. With nothing open the row is its name alone.

### 17.9 Settings

In **Settings**, under **Reminders**, kept on each computer:

| Setting | Choices | Default |
|---|---|---|
| Come to front when it rings | on, off | on |

Off: it sounds and glows where it is, and a closed window opens behind the others. The sound follows the computer's volume, and a day with no time is 9:00, with no setting for either. The two settings of 14.5 are of a Focus only.

### 17.10 Andy, the iPhone and other computers

- Andy must store the kind `reminder`. It refuses it today, so a new Reminder would stay **Not saved**: Andy is updated first. The database does not change, and Andy does not read the schedules.
- The iPhone page shows the text and can make a Reminder. It has no form and does not ring.
- A computer with an older app shows a Reminder as a plain note, which does not ring. Update both.
- Andy's own Reminders (with their Telegram messages) are another thing, and these do not appear there. Use those for a date that must reach the phone.

### 17.11 Acceptance checklist

- [ ] Opening **Reminders** the first time makes the list, and it is the same list on the other computer.
- [ ] **+ Reminder** and Ctrl+N open the form; the window has no other button that adds.
- [ ] A Reminder holds more than 5 items and items of more than 50 characters; the list scrolls.
- [ ] Every line of the table in 17.3 is read as it says, shows that in its chip and rings at its time; `[Thr 3pm]` says **not read** and `[draft]` does not.
- [ ] A date without a year gets one after editing, the same on both computers, with no conflict notice.
- [ ] A repeating item has nothing to tick; its repeat sign clears a ring; `[x]` switches it off.
- [ ] The form writes each sort, and its line reads back as chosen; a click on a chip changes that line only.
- [ ] A closed Reminder rings at its time and its window opens, also one never opened on this computer.
- [ ] A dated reminder missed overnight rings when the app next runs; a missed weekly one rings only that day.
- [ ] A reminder added after its time of day does not ring at once.
- [ ] The setting keeps the window from coming in front.
- [ ] A Focus task `[14:30] Call Sam` has a play button and a clock, shows its text as written, and does not ring.
- [ ] The paper of a Reminder is told apart from a Note and a Focus in all seven colours, with text that is easy to read.
- [ ] The card in **My desk** names the item of 17.8.
- [ ] The iPhone page makes a Reminder and shows its text.

### 17.12 Chosen while writing (to be confirmed by the owner)

- Every Reminder rings on every computer once its window can be closed, also one never opened there.
- The rules for a missed reminder (17.6).
- Dates are month first; a short month uses its last day.
- When a bracket is marked **not read**.
- Items keep the order of the text; they are not sorted by time.
- The header counts the open items, without a mark for each.
- (Taken away on 2026-12-19, 18.9: the ruled lines as the paper of a Reminder.)
- The form starts at the next whole hour, and an empty date writes a time only.
- A ticked item without a schedule is unticked with no question.
- What the card names (17.8).

Not built: every other week, the first Monday of a month, "in 20 minutes", "tomorrow", day names in other languages, a snooze, more than one time in an item.

---

## 18. My desk, one Focus, one Reminders, Desktop Toolkit

**Designed on 2026-12-19. Built, released in 0.7.0: all of this section.** Owner's choices: one Focus and one list of Reminders in place of any number of each; no limit on the number of tasks; a task added from the showing view; one add button in each of those two windows; 12 clipboard texts; the **All notes** window called **My desk**; the app called **Desktop Toolkit**.

### 18.1 The name

- The app is **Desktop Toolkit**: window titles, the tray icon's tooltip (followed by the version number, such as **Desktop Toolkit 0.7.1**), the installer, the Start menu, the name a saved screen picture starts with, and the README.
- What it keeps: the settings, the saved token, the local copies and the web page. Nothing has to be connected or typed again.
- After installing the new version there is one app, not the old one beside it. On Windows the installer removes DeskNotes and keeps start at login; on a Mac the owner removes the old app by hand, and start at login moves over when the new one first starts. Tried on Windows with throwaway names, not on a Mac.
- A Windows tool called **Desktop Toolkit** is listed in the Microsoft Store. It does not stop the app being installed from this repository; it would matter for a Store listing or a public launch.

### 18.2 My desk

![My desk](../design/mockups/my-desk.png)

*A drawing made from the app's styles, not a screenshot of a built app; so are the pictures below.*

- The window that was **All notes**. Its header has **My desk**, the gear and hide; **+ Note** (which makes a Note at once, with no menu) is at the bottom left of the footer, with the three tools at the right (18.11).
- At the top, two rows that are always there, also before anything is in them: **Focus** with a play sign, then **Reminders** with a bell. Each has its colour on a plain paper (18.9), and stays in place while the notes under it scroll.
- On the same line as each name (18.11): for Focus the task it is at (13.3); for Reminders the item and time of 17.8; and a **count tag** with the number of items still open (replacing **1 of 7** and **2 reminders**, 2026-12-22). With nothing open, a light grey check in the tag's place; the dot and **Not saved** stand beside the name.
- A dot when the window is open on screen, and **Not saved** when it has unsent text, as on a card.
- A click opens the window. There is no **Delete** on these two rows.
- Under them, the notes, as in 13.3.

### 18.3 One Focus, one Reminders

- There is one of each, the same on every computer. It is made the first time it is opened. It counts towards the limit of 20; with 20 notes and none of it yet, opening says so.
- It cannot be deleted from the app: empty it with the pencil. Its window's menu has no **Delete…**. If it is deleted on the web page, its window stays, empty, its row says there is nothing, and the next task typed brings it back. The window then says that another device changed it, and the notice opens the backup with the old list.
- **Focus and Reminder notes made before this.** While there is no Focus of the fixed id (technical design 20.1), the row takes the one changed last, as Andy's page does, so that the phone and the computers open the same one. The same for Reminders. One that fills a row is not deleted from the app either: neither its row nor its window offers **Delete** (owner, 2026-12-20). The others stay as ordinary cards, with **Delete**, until the owner deletes them. Nothing is merged or deleted by the app.
- **New note** is the only thing that can be made any number of times. **+** in a Note window makes a Note, as now.
- The tray menu is **Show all, My desk, Quit** (13.4).

### 18.4 Adding a task or a reminder

Each of the two windows has one button that adds, at the bottom left. The pencil stays, for changing and removing lines.

![Focus: the list, and a task being added](../design/mockups/focus.png)

**+ Focus** shows a one-line box at the bottom, with **Save** and **Cancel**.

- **Save**, or Enter, adds the task at the end of the list and closes the box. An empty box adds nothing. **Cancel**, or Escape, closes it and drops what was typed.
- The box takes at most the characters of 14.5; a longer paste is cut there.
- Closing the window, quitting or pressing the pencil with words in the box saves them first: typed text is never lost.
- Not offered while the note cannot be edited.
- The list is scrolled to the task added. Ticking one keeps the list where it was.

![Reminders: the list, and the form](../design/mockups/reminders.png)

**+ Reminder** opens the form of 17.5, which keeps its **Cancel** and **Add**.

### 18.5 No limit on tasks

- A Focus takes any number of tasks. **Tasks in a Focus** leaves Settings. The characters in a task stay limited (14.5).
- The header counts **1 of 7 done**, with a mark for each task while there are 8 or fewer. Above 8 there is only the count, such as **4 of 25 done** in the header and **4 of 25** on the row in **My desk** and on a card: a bar of 25 pieces would be slivers. The app does this already, and Andy's page follows the same rule.
- Done tasks stay until they are removed with the pencil.
- The web page stops at 3 tasks until Andy is changed. Until then a longer list is shown whole there, and no task can be added on the iPhone once there are 3.

### 18.6 Clipboard history

12 texts in place of 5 (section 16). The number keys pick the first nine.

### 18.7 Acceptance checklist

- [ ] **My desk** has **Focus** and **Reminders** at the top, also on a new account, and **+ Note** at the bottom left makes a Note in one click.
- [ ] Opening each the first time makes it; the other computer opens the same one, also when both made it while offline.
- [ ] A computer with an older Focus shows it in the **Focus** row; a second one stays a card and can be deleted.
- [ ] Neither row offers Delete, nor does the window of what stands in it, the fixed two or an older one; a Focus window and a Reminder window have one add button each.
- [ ] **+ Focus**: type, Enter, the task is there and reaches the other computer; Escape drops it; closing the window with words in the box keeps them.
- [ ] **Clear done** removes the ticked lines of a Focus or of the Reminders, a ticked repeating reminder excepted; **Undo** puts them back within 8 seconds, on every computer.
- [ ] A Focus of 12 tasks scrolls, ticks and runs a clock on any of them, and shows its count with no marks, in the window and in **My desk**.
- [ ] The twelfth copied text is in the list, the thirteenth pushes out the oldest; the window fits the screen.
- [ ] The update to **Desktop Toolkit** keeps the connection, the notes and the settings, and leaves one app installed.
- [ ] **My desk** is compact (18.11): its header holds only the title, the gear and hide; Focus, Reminders and each note are one line of 40 px; the footer has **+ Note** at the left and **Capture**, **Record** and **Clipboard history** at the right; Focus and Reminders show a count tag of the open items, or a light grey check with none; the window with two notes is about a third lower than before.
- [ ] **Clipboard history** in the footer opens the list beside the pointer when it is on; with it off, **My desk** says to switch it on in Settings; a pick puts the text on the clipboard.
- [ ] The add buttons of **My desk**, a Note, a Focus and a Reminders window are one style (18.11).

### 18.8 Chosen while writing (to be confirmed by the owner)

- The row and the tray say **Reminders**, the window's button **+ Reminder**.
- Ctrl+N in these two windows does what their button does.
- The two cannot be deleted.
- Which existing Focus the row takes (18.3): changed on building to the rule of Andy's page.
- Words left in the **+ Focus** box are saved when the window is closed.
- The number keys stop at 9.

Not asked for and not in: reminders sorted by time. A **Clear done** button came later (18.10).

### 18.9 The footer, plain rows and signs in the windows

**Designed and built on 2026-12-19, not yet tried on a Mac or Windows.** Owner's choices: the header of **My desk** is for tools; the two rows are told apart by their sign, and there is no pattern on any paper.

- **+ Note.** The button leaves the header and stands at the **bottom left** of **My desk**, in a slim footer under the list (a hairline above it, the plus sign and the word **Note**, no pill). It makes a Note, as **+ New** did. Disabled, with the hint "20 notes already", at 20 notes. Hidden on the Settings page, as the old button was. The status line stays above the footer.
- **No patterns.** The rows of **Focus** and **Reminders**, and the **windows** of a Focus and a Reminders, have their colour only: no dots and no ruled lines anywhere. The sign (play, bell) and the name say which is which. The papers keep their light shades (the Focus papers of the technical design, 16.2); a Note's own colour is unchanged. In the **editing view of a Reminders** each item has a **thin divider** under it, so that one that wraps over two lines is still one item (below).
- **A divider between items.** In the editing view of a Reminders a thin line (the text's colour at a low strength, a little in from each side) is drawn under each item, that is, under each line of the text that is not blank, except the last. It is at the item's end, not at each wrapped row, and it scrolls with the text. It is not a pattern of the paper: it follows the text. Nothing is drawn in the showing view, which has its own rows.
- **Signs in the windows.** The header of a Focus window and of a Reminder window starts, at the left, with the same small sign as its row (a play, a bell, each in the accent colour of the window or card: blue, ochre, green, pink, purple or slate, and lavender on charcoal), before the progress bar of a Focus (**1 of 3**) or the "Editing" title. It is not a button and does not take the mouse, so the header still drags the window.
- The drawing in 18.2 (`design/mockups/my-desk.png`) still shows the old header and the dotted rows (and the Focus and Reminders windows with their patterns), and is not redrawn.

### 18.10 Clear done

Asked for by the owner on 2026-12-20, now that rung reminders tick themselves and a Focus has no limit.

- A Focus and a Reminders window have **Clear done** at the **bottom right**, across from the button that adds. It is there while the list is shown, can be changed, and has a ticked line to remove.
- It removes those lines from the text, on every computer. It asks nothing first. In its place **2 cleared** and **Undo** stay for 8 seconds.
- **Undo** puts the text back as it was. It goes earlier if the text changes in any other way (a task added, a change from another device), so that it cannot take that change away.
- In the Reminders, a ticked **repeating** item stays: its tick means switched off, not finished.
- Nothing is cleared by itself.
- After **Undo** is gone, the lines are only in Andy's backups, and a small change may have none (7).



### 18.11 A compact My desk (2026-12-22)

Asked for by the owner on 2026-12-22: the window stays on top, so it should take little of the screen. Chosen from three drawings (design A, then made compact); the colours of the tool buttons and a light grey check for nothing open were chosen by the owner.

- **Header, 40 px.** The title **My desk** (16 px, bold) at the left, then the gear and **hide** (28 px buttons, 18 px icons) at the right: Settings and the window's own control together, nothing else. **Capture** and **Record** leave it.
- **One line each, 40 px.** The **Focus** row, the **Reminders** row and each note card are one line high, 6 px apart, 6 px from the sides, with 8 px inside at each side and 6 px between the parts (10, 14 and 8 px until 2026-12-23; the footer's sides are 6 px too). **Focus:** its sign on a 24 px square, **Focus**, the task it is at (cut with an ellipsis when it is long), then the count tag. **Reminders:** the same with the item and its time. **A note:** its first line (one line, cut), and at the right the time, the dot, **Not saved** and **Main**. A small label **Notes** (11 px) stands above the cards. Hovering a card that can be deleted puts the bin where its time was.
- **The count tag.** The number of items **still open**: for Focus the tasks not done, for Reminders the open items (a repeating one counts until it is switched off, as in 17.4). It is a white pill, 20 px high, **2** and nothing more; the old **0 of 2**, the marks and **2 reminders** are gone. With **none open**, no tag: a **light grey check** in its place; an empty list has the same. A Focus or Reminders of which this computer has only the first line (never opened here, or changed elsewhere since) shows no tag and no check, as it cannot count.
- **Footer, 47 px.** A hairline, then **+ Note** at the left (a pill, 28 px high: a plus and the word) and at the right three buttons of 34 px with 20 px icons drawn in a thin line (stroke 1.2 of 24: about 1 px, sharp on a Retina screen, a little soft on a screen of normal sharpness), each on a pale colour of its own (softened on 2026-12-23: the first colours were too strong): **Capture** (the camera, blue), **Record** (the film strip, coral) and **Clipboard history** (a clipboard, teal). Their hints and keys are unchanged (Cmd+Ctrl+S or Ctrl+Shift+S for the capture). The footer is hidden on the Settings page, as before.
- **Clipboard history from the footer.** The button opens the list of 16.2 beside the mouse pointer, or closes it. It works when the history is on; with it off the window says **Clipboard history is off. Switch it on in Settings.** and it is not switched on from here. A pick works as with the hotkey: the program that had the focus before My desk (the last one the app saw with it) gets it back and the text is pasted there, unless **Paste when picked** is off or no program was seen; the window opens beside the pointer, not beside that program's caret.
- **One add button.** **+ Note** in **My desk**, **+ Focus** in a Focus window, **+ Reminder** in a Reminders window and the **+** of a Note window are one style: a pill 28 px high, a plus 15 px and the same soft fill (the window's own colour a little darker) and shadow. The first three carry their word; the Note window's has the plus alone (a 28 px circle, faint until the window is in use, hint **New note**), so that it stays out of the text.
- **Default size.** A new My desk is 340 × 360 (it was 340 × 420); the size already kept is not changed: drag the window lower.
- **Not in:** a Clipboard button in a note's window, other colours for the tools, a setting for the density.

### 18.12 Reminders, quieter (2026-12-25)

Asked for by the owner: the time tag, the check and **+ Reminder** took the strong colour of the note, and need not. The colour of the note stays on the **paper and the header**; what stands on the white sheet is gray, and the colour comes back only where something needs the eye. A designer's pass, not a change of what the window does.

- **The tag** (the bell and the time or how often) is **a line of quiet text with no pill** (the text colour at 70 %, 12 px, normal weight), its bell lined up with the words above. A pill of the note's colour was first made gray, and then taken away (the owner, 2026-12-25: the tags were still the loudest thing in the window). The pill shows only **under the pointer**, pale gray: a click on it still opens the form (17.5).
- **A reminder that has rung and is still open** is told by two small signs in the colour of the note: **its bell** and, for a repeating item, **its repeat sign** (until it is clicked, 17.6). Its words and its time stay as they are. It was a solid fill with white text. Its row still glows for ten seconds after it rings (17.6).
- **The circle and the repeat sign** are gray (the circle's edge turns to the note's colour under the pointer). **A ticked item** has a calm gray disc with a white check, not a disc of the note's colour; its words and its tag are light gray and its tag has no pill, so it recedes. The tag of a ticked item lines up under its words.
- **Rows** have 9 px above and below (7 px until now), 4 px between the words and the tag, and thinner gray dividers.
- **The add buttons** are a **white pill with a hairline**, in place of a fill of the note's colour with a shadow; under the pointer or with the keyboard focus the pill turns solid white and has a light shadow. Asked for by the owner on 2026-12-25 for all four, so that they are one style as 18.11 says: **+ Reminder**, **+ Focus**, **+ Note** in My desk and the **+** of a Note window (a white circle, faint while the window is in use, as before). Size, place and text are as in 18.11 (28 px high, 12 px text).
- **Not changed:** the header, the paper, the rows of a Focus and of My desk, the form (17.5), the glow, the sounds.
- **Checklist.** [ ] In a Reminders window of each of the seven colours, the tags of waiting reminders are plain gray text with a gray bell, and the circle and repeat sign are gray. [ ] A reminder that has rung and is open has a bell and a repeat sign in the note's colour and no pill; ticking or clicking its sign puts them back to gray. [ ] The pill shows under the pointer and a click on the tag opens the form. [ ] A ticked item is a gray disc with a check and light gray words, with no coloured disc. [ ] **+ Reminder**, **+ Focus**, **+ Note** and the **+** of a Note are white and hairline-edged, and legible on every colour, charcoal and My desk's white too; hovering makes them solid white.  [ ] Two reminders ringing together glow apart as before (17.6). [ ] The rows of a Focus window and the cards of My desk look as before.

## 19. Screen recording

**Designed on 2026-12-20; steps R2 (the frame, FPS and quality, Record and Stop, the GIF saved from the Save dialog), R3 (the rest of the errors and the clean-up) and the MP4 on a Mac and on Windows (R4, technical design 21.15) are built; the rest of the checklist is not tried (technical design 21.7). The computer's sound in an MP4 (19.2a, designed on 2026-12-29) is built, not released; its rows of the checklist were tried on Windows on 2026-12-29, not by ear, and **not on a Mac** (technical design 21.17).** A button in **My desk** opens a small frame that is placed over what is to be recorded; **Record** films that area and **Stop** ends it, and the result is a **GIF** (later also an **MP4**) that is saved to a file. Owner's choices, 2026-12-20: the frame has a header and a bottom bar (the bar holds size, frames per second, format, quality and Record); the film is at most 60 seconds (an MP4 2 minutes, and it may be of a whole screen, since 2026-12-29); Record waits 1 second; the frames per second are chosen before recording, 8 at first; GIF first, MP4 after it.

### 19.1 The frame

1. **Screen recording** (a film-strip icon, coral) in the footer of **My desk**, next to the camera (18.11). It hides **My desk** and opens the frame; closing the frame or saving brings **My desk** back. The keys **Cmd+Ctrl+R** (Mac) or **Ctrl+Shift+R** (Windows) do the same while **My desk** is in front (as the capture keys of 15.1 do, with R in place of S; Ctrl+Alt is avoided for the same reason); they do nothing in Settings, where the button is not shown, in a note's window, while a capture or recording is going on or while the question about deleting a note is open. They are not global. The button's hint is **Record the screen (⌃⌘R)** on a Mac and **Record the screen (Ctrl+Shift+R)** on Windows.
2. The frame is **a thin border with a header and a bottom bar**; between them the **clear area** is what is recorded, and the apps behind it keep working (clicks go through). The header says **Screen recorder** and has a close button (**x**) at the far right; **Esc** closes it too (2026-12-28; not while recording, paused or saving): from when it opens, and, on Windows, again after a click on any part of the frame (a click into another app gives that app the keyboard; on a Mac only until then); a drag on the header moves the frame, and a drag on an edge or a corner resizes it. The frame is always on top. It can be **dragged to another screen**: while it is dragged it may lie across two screens, and when it is dropped it goes entirely onto the screen that holds most of it (with the same size in logical pixels on a screen of another scale). What is recorded is always one screen.
3. The **header** shows, at its right, **one number: the size of the pictures in the file** (**1280 × 720**; it changes while the frame is resized; changed on 2026-12-28, it showed the area and the file's size after an arrow). On a Mac's sharp screen the file has more pixels than the area has points, and above the limit of the quality it has fewer; the pointer on it says the clear area. When the file is the area's size, within the pixel a side that Windows leaves off for the frame and the one that makes an MP4's size even, the area is shown. The bottom bar shows, from the left, the **format**, then **FPS** (a GIF 5, 8, 10 or 15; an MP4 8, 10, 15 or 30; 8 at first; a rate that the other format lacks becomes the nearest one that it has, so 30 in a GIF is 15) and the **quality** (Low, Medium, High; Medium at first) as rows of buttons with the chosen one lit, and **Record** at the right. The **format** is **GIF**, and **MP4** where the computer can make one: a Mac and Windows; elsewhere, or on a Windows N edition without its media pack, a label **GIF**. It comes first because it decides which rates are offered. A **second row** holds the **Shape** of the frame: **Free**, **1:1**, **4:3** or **3:2** (16:9 was taken out on 2026-12-28), and, for an MP4, **Full screen** (19.1a), each with a small picture of it before its label (Free has a box with a small square on each corner; Free at first). The bar is 80 px high (it was 48, one row). Under a clear area narrower than 500 px the quality goes to a row of its own and the bar is 114 px high; below about 370 px the rows lose their names and **Record** stands beside the quality, and the header loses its title to make room for the sizes. The choices are kept for next time. An MP4 also has **Sound** (19.2a), after **Shape** in the second row; under a clear area narrower than 560 px **Full screen** shows its icon alone there to make room. On a computer that can record sound, a clear area narrower than 500 px has a bar of 146 px, with **Sound** on a row of its own beside **Record** (the height is the same for a GIF, so the frame does not move when the format changes).
4. **The header, the border and the bar are outside the clear area and are never in the picture.** Nothing the app draws is in the recording but what is meant: the mouse pointer (below).
5. The clear area is at least 240 px wide (360 on a screen scaled to 150 %; it was 480) and 100 px high. The size is kept for the next time; the place is not.

### 19.1a Full screen (2026-12-29)

The frame's header and bar need room round the area, so the frame cannot cover a whole screen. **Full screen** records all of one screen.

1. It is the last **Shape**, offered **for an MP4 only**: a GIF of a whole screen is big and, at 1000 px wide at most, its text is hard to read. Choosing **GIF** while it is chosen goes back to **Free**. It is kept for the next time, as the other shapes are.
2. The frame gives way to a **panel**: the header over the bar, with no clear area, in the middle of the screen the frame was on. A **border** runs along the edges of that screen, blue before **Record** and red from it (amber while paused), so that it is plain which screen will be, or is being, recorded. Clicks go through the border.
3. With **two or more screens** the panel has a **Screen** row: a button for each, numbered **from the left** (the upper one first where one is over the other), and beside them the chosen screen's size in pixels (**2560 × 1600**). Choosing a number moves the panel and the border to that screen; dragging the panel by its header to another screen does the same. The numbers need not be those of the system's display settings. The header's size stays that of the pictures in the file.
4. From **Record** on the panel is gone and a **small control** is at the bottom of the screen, in the middle: the time, about how big the file will be, **Pause** or **Resume**, and **Stop**. It can be dragged by its grip, also to another screen; the recorded screen does not change after **Record**.
5. **Nothing of the panel, the control or the border is in the file.** On a Mac the app's other windows, such as notes, are left out of recordings too (they always were); on Windows a note on the screen is in the picture.
6. **Ctrl+Shift+R** (Windows) or **Cmd+Ctrl+R** (Mac) also **stops** a recording of a whole screen, also while another program has the keyboard: a program in full screen may cover the control. They are taken only while such a recording runs; a program that uses the same keys does not get them then. If another program holds them already, only the control stops.

### 19.2 Recording

1. **Record** starts after **1 second**, so that the mouse can leave the button; the bar says **Starting...** and loses a dot every quarter of a second (**Starting..**, **Starting.**, **Starting**), so that the wait can be seen. The frame turns **red**, its handles go, the header says **Recording**, and the close button, FPS, format and quality cannot be changed. The frame can no longer be moved or resized.
2. While recording the bar shows the **time** (**00:07** of **01:00** for a GIF, **02:00** for an MP4), about how big the file will be (**≈ 240 KB**, counted from the part of each picture that changes, so a still screen adds almost nothing, though it starts at the whole first picture; it is a guide, right for a busy picture and high, up to several times, for a flat or still one; the number of frames is not shown, because FPS is only a ceiling and the screen sends a frame only when it changes), **Pause** and **Stop** at the right. There are no keys, but for a whole screen (19.1a).
3a. **Pause** holds the recording: nothing is filmed, the border turns **amber**, the header says **Paused**, and the time and size stand still. The bar then has **Resume** (where Pause was) and **Stop**. **Resume** goes on at once, with no wait, into the same recording, from what the screen shows then; the picture does not jump, and the time that was paused is not in the GIF. A recording can be paused and resumed as often as wanted. While paused the frame can be **moved**, also to another screen, and **Resume** then goes on from the new place into the same recording (the GIF goes from the old place to the new one at that moment, with no gap); it cannot be resized or closed, and FPS, size and quality stay as they were: every picture of one GIF is of one size. The longest time (**60 seconds** for a GIF, **2 minutes** for an MP4) is of recorded time: the time paused does not count. A pause has no time limit. **Stop** works while paused. The last **0.4 second** before a click on **Pause** or **Stop** is left out (up to half of a short stretch), because the pointer is on its way to the button then.
3. **Stop** or the **longest time** ends the recording; the bar says **Saving…** with a progress line while the file is made (a few seconds). Then the system **Save** dialog opens with a name like that of a saved picture (`Record-261221-1207.gif`, the computer's date and time; no spaces). **Cancel** in it throws the recording away; nothing is kept anywhere else. Afterwards the frame closes and **My desk** comes back.
4. Quitting the app while recording throws the recording away. A recording is never uploaded, and nothing of it is logged.
5. **The mouse pointer** is in the recording, drawn as an arrow, on both systems. There are no keys and no clicks shown. A GIF has no sound; an MP4 has the computer's sound when **Sound** is on (19.2a).

### 19.2a The computer's sound (designed 2026-12-29; built; a whole recording not tried on a Mac)

1. For an **MP4** the bar has **Sound**: **Off** or **On**. **Off** at first, since the sound can hold a meeting or the noise of a message that was not meant to be kept. It is kept for the next time, chosen before **Record** and not changed after it. A GIF does not show it; going to GIF and back keeps the choice. It is there for every shape, **Full screen** too.
2. What is recorded is **what the computer plays**, all of it, whatever program plays it and wherever the frame is: the area chooses the picture, not the sound. **No microphone.** The app's own chimes and rings are recorded if they sound.
3. **Pause** holds the sound as it holds the picture: none of the paused time is in the file, nor the last 0.4 second before the click. Where nothing plays there is silence, and sound and picture stay together to the end.
4. The sound is **stereo AAC at 128 kbit/s**, whatever the quality: about 1 MB a minute, counted in the bar's size.
5. It is taken from the output that is the system's default at **Record**. If that output goes away, or another is chosen during the recording, the rest may be silent; the picture goes on.
6. If the sound cannot be taken at **Record**, the bar says **Couldn't record the computer's sound** and nothing starts: **OK** beside the message brings the choices back, and the user turns **Sound** off to record without it.
7. **Sound** is shown only where it can be had: Windows, and a Mac with macOS 13 or later. On a Mac it needs no permission beyond the Screen Recording one of the picture (to be confirmed, technical design 21.17).

### 19.3 What the file is

- **GIF, compression.** Always on, at every quality, with nothing lost to the eye: a frame holds **only the part that changed** since the one before (the rest is left transparent); **one palette** is made for the whole recording, so that colours do not flicker; a frame that is the same as the one before (give or take colour noise) is not stored, and the one before is shown for longer; **no dithering** at any quality (measured in R1: it made the file 35 to 40 % bigger and put a dotted texture on flat colours). The picture loops.
- **GIF, quality.** **Quality** only sets how much is given up for a smaller file: **Low** 64 colours, **Medium** 128, **High** 256. **The picture keeps the area's own size unless the area is wider than the quality's limit:** 640 px at Low, 1000 px at Medium and High; only then is it made smaller, to that width (2026-12-28; before, Low and Medium also took half and three quarters of every area). It does not turn the compression off. **The colours are the screen's:** a screen of a wider gamut than sRGB (a Mac's built-in screen) gives its pixels in Display P3, which a GIF cannot say, so they are turned into sRGB before the palette is made (without it a green of 0, 200, 0 came out as 90, 197, 58); a picture is made smaller with a sharp filter (CatmullRom, not the soft Triangle), and the palette is made with NeuQuant's most careful setting.
- **MP4** (built on a Mac and on Windows, 19.6): H.264, made by the computer's own encoder, the same area and frame rate, the computer's sound if **Sound** is on (19.2a), and **much smaller than the GIF** (about a quarter on a test of a scrolling page; a recording with video in it will be bigger). **Quality** sets the widest picture that is kept (Low 960 px, Medium 1280, High 2560; a narrower area keeps its own size) and how much the encoder may spend. On a Mac it is given a bitrate (Low 0.03, Medium 0.06, High 0.12 bits for each pixel of each frame, a ceiling that a still screen stays well under). On Windows it is given a quality for every picture (50, 65 and 80 out of 100), so a fast-scrolling screen stays readable and makes a larger file than the size shown in the bar. **High is the best an MP4 can be:** it keeps the screen's own pixels (a 1200 × 800 point area on a Retina screen is 2400 × 1600 px in the file, not 1280 wide), a picture is made smaller with a sharper filter than a GIF's, and the file says which colours it holds (the sRGB colours of a screen, read with the BT.709 matrix), so that a player shows them as they were on the screen; without that, a player picked a matrix by the picture's size, and a grey 128 came out as 139. A picture wider than the quality's limit is scaled to that width, and its width and height are made even (H.264 needs that), so an area of 501 × 301 px is 500 × 300 px in the file. A frame that is the same as the one before is not stored, and the one before is shown for longer, as in a GIF. It does not loop. The Save dialog starts with `Record-….mp4`.
- On a Retina or scaled screen the area is recorded in the screen's real pixels, then made smaller as above.

### 19.4 Permission and errors

- On a Mac the **Screen Recording** permission is the one of the capture (15.3): without it the button says what to do, as the camera does.
- If the picture cannot be taken, or the file cannot be written, the frame says so in its bar and nothing is saved. The message stands in place of the choices: **OK** takes it away (2026-12-29), **Record** tries again. **A disk that fills up** does not lose the recording: while it records, the app looks at the free space once a second, and when less than **300 MB** is left it **stops as if Stop was pressed**, makes the GIF of what it has and opens the Save dialog; the bar and the dialog's title say **Disk nearly full: stopped at 00:41.** **Record** is refused with less than **500 MB** free ("There is not enough room on the disk to record: 500 MB must be free."). If a write fails all the same, a recording with some frames ends the same way; with none, the bar says **The disk is full.** The temporary file is the part that grows (technical design 21.3: about 0.6 GB for a minute at Medium, 1 GB at High, more at 15 FPS).
- Only one recording or capture at a time: the camera and the film button do nothing while the other is going on.

### 19.5 Acceptance checklist

- [ ] The button opens the frame with its header, thin border and bottom bar; the clear area lets clicks through to the apps behind it; **x** closes it and brings **My desk** back.
- [ ] The frame can be moved by its header and resized by its edges and corners, down to its smallest size; the size in px follows.
- [ ] The record keys (Cmd+Ctrl+R, Ctrl+Shift+R) open the frame from My desk, as the film button does; they do nothing in Settings, in a note's window or while a capture or recording is going on; the button's hint names them.
- [ ] **FPS**, format and quality are chosen before **Record** and cannot be changed after it.
- [ ] **Pause** turns the border amber and freezes the time and size; **Resume** goes on at once and the GIF has no gap or jump at the join, and none of the paused time; a few pauses in one recording work; the longest time counts recorded time only; **Stop** works while paused; the pointer's walk to the button is not at the end of a stretch.
- [ ] **Record** waits 1 second, and the bar's **Starting...** loses its dots one by one in that time; the recording shows time and the approximate size, and **Stop** ends it; 60 seconds end a GIF by itself and 2 minutes an MP4.
- [ ] **Full screen** is offered with MP4 only; choosing it shows the panel and a blue border on the screen's edges, and **GIF** brings back the frame. **Record** turns the border red and the panel into the small control; **Pause**, **Resume**, **Stop** and the drag of the control work; the file is the whole screen and has no panel, control or border in it, on Windows and on a Mac (there also over the menu bar).
- [ ] With two or more screens, also of different scaling: the Screen row numbers them from the left, a number moves the panel and the border and shows that screen's size, the panel dragged over does the same, the panel, the border and the small control are whole and of the same size on each, and the file is of the chosen screen. Dragged with the mouse from one screen to another, the panel, the control and the frame stay under the pointer.
- [ ] Ctrl+Shift+R (Mac: Cmd+Ctrl+R) stops a full-screen recording while another program has the keyboard, and is that program's own again afterwards; **Esc** just after Full screen is chosen closes the recorder.
- [ ] The saved GIF shows only the clear area (no header, bar or border), with the pointer, and the right speed for the chosen FPS; Low, Medium and High differ in size and look; it has no flicker of colours and no traces of earlier frames, and a recording of a still screen is small.
- [ ] A Retina or 150 % screen gives the right area; an area wider than 1000 px is scaled.

- [ ] **Sizes:** an area narrower than the quality's limit is saved at its own size (less the pixel a side on Windows, made even for an MP4), and the header shows no arrow; a wider one is saved at the limit (GIF 640 at Low, else 1000; MP4 960, 1280, 2560), and the header shows that size.
- [ ] **The colours of a GIF are those of the screen**, as for an MP4 (below): on a Mac's built-in screen a chart of pure red, green, blue, a skin tone and a mid grey, recorded as a GIF at High, is not duller than on the screen.
- [ ] **MP4 at High keeps the screen's pixels** (up to 2560 px wide; Medium stops at 1280, Low at 960): on a Retina screen the file's size is twice the area's size in points, and small text is as sharp in the MP4 as on the screen, sharper than in a Medium one.
- [ ] **The colours of an MP4 are those of the screen**, on a Mac and on Windows: a chart of pure red, green, blue, a skin tone and a mid grey, recorded and played in the system's own player, shows the same colours as on the screen (a grey of 128 is not lighter; red, green and orange are not duller).
- [ ] A nearly full disk ends the recording with the notice, keeps what was recorded and saves it; with almost no room Record is refused, and nothing is left in the temporary folder after either.
- [ ] **Cancel** in the Save dialog keeps nothing; quitting during a recording keeps nothing; no temporary file is left behind.
- [ ] Without the Mac permission the button says what to do.
- [ ] The frame can be dragged to another screen and, when dropped, lies entirely on one; the recording is of that screen; the same while paused (Resume goes on from the new place); a screen of another scale keeps the size in logical pixels.
- [ ] **Esc** just after the frame opens closes it and brings **My desk** back; after a click into another app it goes to that app, and after a click back on the frame (Windows) it closes the frame again; **Record** leaves the app under the frame active, with no click on it needed; during a recording it does nothing.
- [ ] At the smallest width the bar has three rows with nothing cut off, also while recording and when it says an error; the header shows both sizes.
- [ ] **Shape:** choosing 4:3, 3:2 or 1:1 sets the frame to that ratio at once, keeping its width and its top left corner (made smaller if it would not fit the screen); dragging a side sets the other one, dragging a corner follows the longer move, and the far side stays where it was; it stops at the screen and at the smallest width (240 px); **Free** lets every edge move on its own again. The choice and the size are remembered.
- [ ] The Save dialog starts with `Record-yymmdd-hhmm.gif` (`.mp4` when the format is MP4). It and the capture's Save dialog open on the Desktop (Pictures when there is none), on a Mac and on Windows.
- [ ] **MP4** (Mac): the bar offers GIF and MP4 and remembers the choice; an MP4 of the same area plays in QuickTime and in a browser, shows only the clear area and the pointer, has the right length (pauses are not in it) and is smaller than the GIF of the same recording; the bar says **Making the MP4…** while it is made; Cancel keeps nothing; the bar still fits at the smallest frame width.
- [ ] **MP4** (Windows): the bar offers GIF and MP4 and remembers the choice; an MP4 plays in a browser (Edge, Movies & TV), shows only the clear area, has the right length (a pause is not in it) and is smaller than the GIF of the same recording; Cancel keeps nothing; the bar still fits at the smallest frame. A Windows N edition without the Media Feature Pack shows only a **GIF** label (not tried: no such computer).
- [ ] **Sound** (19.2a): **Off** at first, shown for MP4 only, remembered, locked while recording; the bar fits at every frame width, also with **Full screen**.
- [ ] With Sound on, an MP4 of a playing video has its sound, in the system's player and in a browser, on Windows and on a Mac; with it off the file has no sound track.
- [ ] A clip that flashes and beeps at once stays together at the start and after 2 minutes, also after a pause; a stretch with nothing playing is silent and the sound after it is in place.
- [ ] The paused time is not heard; the microphone is not heard; a GIF is as before.
- [ ] A Mac older than macOS 13 shows no Sound and records as before (not tried: no such computer).
- [ ] Windows and Mac both; a second screen.

### 19.5a After saving (2026-12-25)

The same line follows a saved capture (15.2) and a saved recording. For a recording the frame closes after the Save dialog, as before, and **My desk** comes back with a line at the bottom: **Saved Record-….mp4**, then **Open** and **Show in folder**, for 15 seconds. **Open** opens the file in the program the system has for that type (a GIF, an MP4); **Show in folder** shows it in Finder or Explorer. Nothing opens by itself. A move or deletion in the meantime gives **The file is not there any more**. **Cancel** in the dialog shows nothing. The line is under the list, so with Settings open it is seen on returning to the list, if the time has not ended. The recording bar is not kept open for this: the frame would stay over the screen, and the file is the point.

- [ ] After a GIF and after an MP4 is saved, My desk shows **Saved**, the name, **Open** and **Show in folder** for 15 seconds (on the list; with Settings open they are there when it is left within the time); **Open** plays the file in the system's program (a Mac: Preview or QuickTime Player; Windows: its own), **Show in folder** selects it in Finder or Explorer; a file deleted first gives the message.

### 19.6 Chosen while writing (to be confirmed by the owner)

- The film is **60 seconds at most** for a GIF, with no setting for it; the owner first asked for none and then chose 60. An **MP4** may be **2 minutes** (owner, 2026-12-29), its file being much smaller. The temporary file while recording is the same for both (19.4), so a long recording of a large area takes as much room as before, for twice as long.
- **MP4** is built after the GIF, in its own step (technical design 21.7 and 21.15). The computer's own encoder is used (Media Foundation on Windows, AVFoundation on a Mac), not a codec of our own: no codec is shipped, so the installer grows by almost nothing, and the H.264 patent licence is the system's. A computer without the encoder (a Windows N edition without its media pack) shows the format as **GIF** only: the app tries to write a small clip once to find out.
- FPS 5, 8, 10 and 15 for a GIF; 8, 10, 15 and 30 for an MP4 (5 saves an MP4 almost nothing, and 30 is smooth for scrolling and video; owner, 2026-12-21). The pictures wait in a temporary file, each packed without loss (LZ4): at 30 frames a second and 1280 px a minute of text, windows and scrolling pages takes about 1 GB, and a minute of constant change over the whole area, as in a full-screen video, up to about 5 GB (a still screen keeps almost none); when the room runs out the recording stops with the notice of 19.4. Medium quality at first; the quality table of 19.3 (numbers to be tried and changed once step R1 has measured real recordings).
- **A big area at High** (2026-12-23): an MP4 at High keeps up to 2560 px of width, so an area wider than 1280 points on a Retina screen is still shrunk, and shrinking is slow: measured on a Mac, 1400 × 800 points at 30 FPS filmed about 14 frames a second (Medium filmed 28). A smaller area at High, or Medium, films at the full rate. The recording's timing stays right at any rate.
- The GIF compression of 19.3 is not a setting. A tool that compresses a GIF by losing detail (lossy LZW, as `gifsicle --lossy` does) and the `imagequant` library (GPL-3.0, and the project has no licence file yet) are not used.
- **The border is two lines**: a solid grey line round the whole frame (header, strips and bar), and, inside it round the clear area, a 5 px line that is blue (red while recording). The strips at the sides, 6 px wide (4 until 2026-12-21: too hard to hit), are what you drag, with the header and the bar's outer 8 px and the corners; the header and the bar are as wide as the strips and the area together. No transparency is used, because a transparent window on a Mac needs a private API.
- **Shape**: only landscape ratios and square are offered. The word was chosen over "Ratio" and "Aspect" as plainer; the hover text says "the shape of the frame: free, or one ratio of width to height". Other ratios (21:9, 2:1) can be added to the list in `Shape` and `SHAPES`.
- No trimming, no editing, no microphone, no sound in a GIF, no choice of which output or program is heard, no volume setting, no clicks or keys shown, no global keyboard shortcut (the keys of 19.1 work only while My desk is in front, but for stopping a full-screen recording), no delay setting, no choice of screen other than the one the frame is on or, for Full screen, the one picked.
- The recording is held in a temporary file while it runs and made into the GIF or MP4 at **Stop**, so a long one at a large size takes a few seconds to save.

## 20. A new version is out (2026-12-27)

The owner asked that My desk show when there is an update.

- **The line** sits at the foot of My desk's list, above the footer: **Version 0.7.4 is out**, **Get it** and a **×**. It is there only when a newer version is out, and stays until closed. It is not on the Settings page.
- **Get it** opens that version's release page in the browser. Installing is as before (5.9).
- **×** hides the line until a still newer version is out, also after a restart.
- **When it looks:** each time the app starts, then 24 hours after the last answer. While running, the app looks at the clock once an hour, so after the computer has slept it asks within an hour of waking. With no answer (offline) it tries again an hour later and shows nothing.
- **Only when this computer can have it:** the release must already hold the installer for this system (`-setup.exe` or `.dmg`), as the Mac one can arrive hours after the Windows one.
- **No switch** (owner, 2026-12-27): it always looks. GitHub sees the computer's IP address, as with any web request; no token, version or note is sent.

- [ ] With a newer release out, the line shows within a few seconds of starting; **Get it** opens its page.
- [ ] After **×** it stays away, also after a restart.
- [ ] On the newest version, and offline, there is no line.

## 21. The tray menu's look (2026-12-27)

The owner asked for the look of the tray menu of their 2ndDesktop app: a rounded card with room around the items, an icon beside each, thin dividers and a gray first line, in light and dark.

- **Items:** **Desktop Toolkit** and the version (gray, not a choice), a divider, **Show all**, **My desk**, a divider, **Quit Desktop Toolkit** (it was **Quit**). What they do is as before (13.4, 14.7).
- **Windows:** the system's menu cannot look like this, so the app draws its own on a right click of the tray icon. It opens at the pointer, above it where the taskbar is at the bottom, always whole on the screen. It goes away with a choice, **Esc**, or a click anywhere else. **Up**, **Down**, **Home** and **End** move, **Enter** chooses. It follows the system's light or dark setting for apps.
- **Mac:** the system's menu, which is already rounded and follows light and dark, with the same items and icons.

- [ ] A right click on the tray icon opens the menu beside the pointer, in the theme of the system; a left click still shows or hides the notes.
- [ ] Each item does its work and the menu goes away; **Esc** and a click elsewhere close it with nothing done.
- [ ] With the taskbar on any edge, and on a second screen of another scale, the menu is whole on the screen and sharp.
- [ ] On a Mac the icons are readable in light and in dark.
