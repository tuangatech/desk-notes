# Changelog

## Unreleased

- **Easier to resize on a Mac.** A note and **My desk** show the resize pointer along every edge and at every corner, and a drag there resizes (the system gave only a hair-thin strip, and the pointer showed only now and then). The recording frame shows the pointer too (the system gave its windows none, so the app sets it), and its side strips are now 6 px wide (4) with deeper grips; the recorded area is the same.
- **Screen recording, first step.** A film button in **My desk**, next to the camera, hides My desk and opens a frame: a header with **Screen recorder** and an **x**, a bar below, and a coloured border at each side; the middle is clear, clicks go through it, and that is what is recorded. Drag the header to move the frame, or an edge or corner to resize it (460 px wide at least). **Record** waits 1 second, the frame turns red and the bar counts the time (60 seconds at most) and shows about how big the GIF will be; **Stop** makes the GIF and the Save dialog opens (**Cancel** throws it away). The pointer is in the GIF. Choose **FPS** (5, 8, 10, 15) and **quality** (Low, Medium, High) in the bar before pressing Record; they are remembered, with the size of the frame. **Pause** holds the recording (the border turns amber and the time stands still) and **Resume** goes on into the same GIF, with none of the paused time in it; the 60 seconds count recorded time only, and the last moment before Pause or Stop (the pointer on its way to the button) is cut. The frame can be dragged to **another screen** (it may lie across two while dragged and drops onto one), and **moved while paused**: Resume then goes on from the new place into the same GIF. The Save dialog starts with `Screen-Record-2026-12-21-12-07.gif`. A nearly full disk no longer loses a recording: it stops with 300 MB left, saves what it has and says so, and Record is refused with less than 500 MB free; quitting during a recording leaves no temporary file. GIF only for now; MP4 comes in a later step. On a Mac the Screen Recording permission of the capture is used.
- **My desk: + Note at the bottom left**, in place of **+ New** in the header, which now holds only the tools (capture, settings, hide). There is **no pattern** on any paper now: the dots of a Focus and the ruled lines of a Reminders are gone, from the windows and from the rows. Their play and bell signs say which is which, and the header of a Focus window and of a Reminders window starts with the same sign. In the editing view of a Reminders a thin divider is drawn under each item.
- A card or row in **My desk** changes colour as soon as a colour is picked for its note; it waited for the next check with Andy.
- **The app is now Desktop Toolkit** (it was DeskNotes). On Windows the installer closes and uninstalls DeskNotes and keeps the notes, the token, the settings and start at login; a taskbar pin has to be made again. On a Mac, quit DeskNotes, drag Desktop Toolkit into Applications and move DeskNotes to the Trash. A saved screen picture is now named `Desktop Toolkit …png`.
- **+ Focus** and **+ Reminder**, one button to add at the bottom left of those two windows. **+ Focus** opens a one-line box: type the task, then **Save** or Enter. What is left in it is saved when the window is closed, the app quits or you press the pencil; **Cancel** or Escape drops it. **+ Reminder** opens the form that was **Add reminder**. Ctrl+N (Cmd+N) does the same in those windows. A new Focus or Reminders opens as its list, no longer in the editing view. A long list now stays where it was scrolled to when a task is ticked.
- **My desk, with one Focus and one Reminders.** The **All notes** window is now **My desk**. Focus and Reminders are two rows that are always at its top, each with the line it is at and its count (an empty one is its name alone), and **+ New** makes a note with one click. There is one Focus and one list of Reminders, the same on every computer and on the web page: a click on their row, or **Focus** and **Reminders** in the tray menu, opens them, and they are not deleted from the app (one deleted on the web page stays open, empty, until something is typed). If you had several, the row takes the one changed last; the others stay as cards that can be deleted. The one in a row offers no **Delete** in its window either. Their windows have no **+**.
- **A Focus takes any number of tasks.** The limit of 3 (or 4, or 5) and the **Tasks in a Focus** setting are gone; the characters in a task stay limited. Above 8 tasks the header and the card show the count only. The web page on the iPhone has no limit either.
- **Clear done**, at the bottom right of a Focus and of a Reminders window, removes the ticked lines, with **Undo** for 8 seconds. A ticked repeating reminder stays, as it is only switched off.
- **Reminders**, a third kind of note, beside Note and Focus. It is a list, one item on each line, with no limit on their number or length; an item that starts with a time (`[14:30] Call Sam`) rings at that time. It can also ring on a **date** (`[1/15 3pm]`), or **repeat**: days of the week (`[Tue Thu 3pm]`), `[weekday 3pm]`, `[daily 9am]`, a day of the month (`[1st 9am]`) or `[yearly 1/15]`. A chip under the words says how the line was read, **not read** marks one that was not, and the app writes the year into a date typed without one. A date missed while the app was not running rings when it next looks. **+ Reminder** opens a small form that writes the line for you, and a click on a chip opens it again to change that line. A Reminder also rings with its **window closed**: at its time the window opens and comes to the front (**Settings > Reminders**, **Come to front when it rings**, switches that off). A one-time reminder is **ticked by itself once it has rung**, on every computer, and the chime of a done task follows its ring. The header and the row say how many are open: **2 reminders**. DeskNotes must be running. **Reminders typed into a Focus no longer ring**: a Focus has timed tasks only now, so move them into a Reminder. Needs an Andy that knows the kind (spec v1.7); an older version of the app shows a Reminder as a plain note.
- **Clipboard history.** Switch it on in **Settings**, with the switch beside **Clipboard history** (off at first). The app then remembers the last **12 texts** you copy, in any program: in memory only, never saved, logged or sent anywhere, and forgotten when you switch it off or quit. Copies a program marks as secret (a password manager's) and blank ones are left out. **Ctrl+Cmd+V** opens a small window next to where you are typing, on that screen: pick with Up/Down and Enter, the keys 1 to 9, or the mouse, and the text is pasted for you. Pasting needs the **Accessibility** permission (macOS asks once; without it the text is only put on the clipboard for you to paste with Cmd+V). **Clear** forgets the list. **Hotkey** and **Paste when picked** can be changed in Settings. A **star** on a text (or Cmd+D, Ctrl+D on Windows) makes it a **favorite**: the **Favorites** tab (Tab, Left and Right switch) lists up to 12 in the order they were starred, and they are the one thing that is **saved**, in plain text on this computer, until you unstar them or use **Clear favorites** in Settings. The window shows 8 rows and scrolls past them. Also on **Windows**, with **Alt+Shift+V** (Windows has its own history on Win+V too).
- **Capture from the keyboard.** Cmd+Ctrl+S on a Mac or Ctrl+Shift+S on Windows takes the picture, as the camera button does, from **My desk**, its **Settings** and any Note, Focus or Reminders window. In Settings and in a note's window nothing is hidden, so that window is in the picture. It does nothing while a question is open. The camera's hint names the keys. In Settings, the buttons that were too narrow for **Clear 2 saved** (and the hotkey) are wider.

## 0.6.0 (2026-12-17)

- **Capture the screen.** A camera button in **All notes** freezes the screen: drag over an area (a cross of thin red lines helps to see its corner) and it opens in an editor, in front of the other windows. Mark it with **arrows**, **rectangles** and **text** in six colours; choose the **line width** (3) and **dashes** (solid, dash, dash dot), which are remembered; point at a mark to light it up, click to select it, drag to move it or its corners and ends to resize it, hold Alt (Option) to draw over a mark. Arrows and rectangles have a soft shadow, and text a thin contrasting outline. **Copy** puts the picture on the clipboard and **Save…** writes a PNG; neither it nor its marks are sent anywhere or logged. Undo and redo, V A R T keys, and a hint with the shortcut on every button. Closing with marks not yet copied or saved asks first, also with Esc. **On a Mac, macOS asks once for the Screen Recording permission**; allow DeskNotes in System Settings, then quit and open it again (README). One screen at a time.
- **Characters in a task** (Settings, Focus) now offers 30, 40 and 50 and starts at 40; it offered 20, 30 and 40 and started at 30. A computer that had chosen 30 or 40 keeps it; one that had chosen 20 goes to 40. A new Focus takes 40 characters in a task until the choice is read.
- A reminder in a Focus is no longer a timed task: it has a bell and its time, and **no play button or clock**. It glows for 10 seconds after it rings (it glowed far longer) and its time stays filled until you tick it. On a ticked reminder the checkmark asks **Remind again?** and starts no clock.
- A reminder's time is read more forgivingly: `[ 21:25] Sleep`, `[21:25]Sleep` and `[21.25] Sleep` work, and so do 12-hour times, `[9:30pm]` or `[9:30 PM]` (the chip shows 21:30).

## 0.5.1 (2026-12-16)

- **Reminders in a Focus.** A task that starts with a time, `[14:30] Call Sam` (24 hours), is a reminder. At that time on each computer where the Focus is open, a friendly music-box ring sounds, the window comes in front of the others and the task glows until you tick it; a reminder still open rings again the next day. A time that passed up to 10 minutes ago rings when the computer wakes or the app starts. The card in **All notes** names the words, not the time. Write a reminder at least 5 minutes ahead if you use more than one computer.
- On a Mac, a note or All notes that the system made fill the screen (a drag to the top edge) can be given its normal size back: **double-click its header**. It goes back to the size and place it had before, or to the usual size if it has none on record. A window of ordinary size is left alone, and a double-click on a button is still the button's.

## 0.5.0 (2026-12-15)

- The **+** (new note) button moves from the title bar, where it sat beside the palette button, to the **bottom left** of a Note and of a Focus. It sits in a strip of its own under the text, so it never covers a line, and it shows faintly while the note is in use and fully when the pointer is on it or it has the keyboard focus. Ctrl+N (Cmd+N) and Tab from the note still reach it.
- While you use no other device, the app checks Andy for changes every **5 minutes**, not every 30 seconds; while you do, still every 30 seconds. A click on a window still checks at once. The first change from a device that was quiet can take up to 5 minutes to show by itself.

## 0.4.0 (2026-12-13)

- On Windows, the list of installed apps names **Tuan Tran** as the publisher, not **andy**.
- **All notes**: the card of a Focus names the task you are on, with how many are done, not the first line with its `[x]`.
- A note's **⋯** button is now a **palette**; its menu is the same.
- Deleting an empty note no longer asks first.
- **All notes** shows a new note's card from the first letter typed and keeps it. Before, the card went away for up to 30 s once the note was saved.
- **Settings**: **Andy connection** moved to the bottom. While connected it shows only its heading and **Connected**; click it for the address and token.
- **Focus** plays a short chime when a task is done: when its clock reaches zero, or when you click its circle.
- **All notes**: the **+** button is now a soft **+ New** pill, the date stands at the same place on every card, and **Main** moved to the card's bottom right corner.
- On a Mac, **All notes** now shows at once while macOS asks whether the app may use the keychain, and the notes open when it is answered. Before, no window showed until then.

## 0.3.0 (2026-12-12)

- The first line of a note is a heading, bold and bigger, as in Notes on a Mac. The text itself is unchanged.
- **Focus**, a second kind of note for a very short task list: **New focus** in the tray and in All notes, at most 3 tasks of 30 characters, on dotted paper. The task with the clock stands at the top with a large dial and bigger text, the others are a list under it. **+** in a Focus makes another Focus. Needs Andy v1.4.
- Each task of a Focus has a countdown clock of 20 minutes: press play, click the clock to pause. One clock runs at a time, its window stays on top, and at zero the task is marked done. Click the checkmark of a done task to run it again.
- **Settings** has three choices for Focus: task time (10 to 30 minutes), characters in a task (20 to 40) and tasks in a Focus (3 to 5).
- The **⋯** menu of a note and the **+** menu of All notes are small cards with icons, no longer strips across the window. Card titles in All notes are bigger.
- A cleaner note window: no header or status bar, a thin scrollbar, and a status line only when there is something to say. A pinned note keeps a faint pin while it is not in use.
- The tray menu is shorter: **Show all**, **New note**, **All notes**, **Quit**. Settings is behind the gear in All notes, and **Open backups** is a button at the bottom of Settings. **Pin on top** for every note at once is gone; each note keeps its own pin button.
- Checkboxes: type `[ ]` at the start of a line (or after a bullet or number), then click the box or press Ctrl+Enter (Cmd+Enter on a Mac) to tick it. Enter starts the next line with an empty box.
- Several notes, one window each. A **+** button and Ctrl+N make a new note; **All notes** (tray, or the ⋯ menu) lists them with their colours, opens one, or deletes one. Closing a note's window puts it away; it stays in All notes. A note made on another computer appears in All notes, and no window opens for it by itself. Each note has its own colour, pin and place. A note deleted on another computer closes here. Up to 20 notes. A note let go within 12 px of another note or a screen edge snaps into place, and a resized note takes the width or height of a note nearby when it is within 12 px, or lines its dragged side up with an edge. Settings moved into the All notes window. Needs Andy v1.3.
- The note's colour is now shared through Andy: a colour picked on one computer shows on the other within about 30 seconds. A computer that has not picked one takes Andy's. Needs Andy v1.3.
- If the keychain refuses to give the token (macOS asks for permission), the app asks once and shows "Not connected", instead of asking again every 30 seconds. Connect again in Settings, or restart, to recover.
- Changing the pin, the colour or the text size no longer waits for the disk on the thread that draws the windows, so a slow disk cannot make the windows stutter.
- **Show all** in the tray now brings every note forward, including an unpinned one under other windows.
- On a Mac a note that was not 320 × 360 came back lower than it was left, a little more at every start. It now opens where it was.
- **All notes** opens at the start, the first time in the bottom right above the taskbar or the Dock. It shows each note as a card in its own colour, with when it was last saved and a dot when it is open. Deleting a note asks inside its card; the main note, which cannot be deleted, is labelled **Main** and is always first.

## 0.2.0 (2026-12-11)

- Renamed from Sticky Note to **DeskNotes**. It installs as a new app: uninstall Sticky Note, then connect to Andy again.

## 0.1.0 (2026-12-11)

- A small note window that stays on top, with a tray icon (click to show or hide, right-click for the menu).
- The window comes back in the same place and size.
- Starting the app again shows the running window.
- Pale-blue note, titled "Tuan's Note".
- Type in the note: every change is saved on the computer at once and is still there after a restart.
- Settings page (gear button or tray menu): connect to Andy with its address and token. The token is kept in the system keychain.
- Once connected the note from Andy is shown. The note can only be edited while connected.
- A slightly bluer, brighter paper colour.
- Syncing: typing is sent after a second's pause, and changes made elsewhere appear within 30 seconds or when the window is clicked. Offline typing is sent later; if it replaces another device's text, that text is kept as a backup and the app says so.
- New app icon: a blue note on pale blue.
- The header and the status line are a shade darker than the note, with thin lines between.
- A save answered with "not found" or a timeout is tried again until it gets through.
- Lists: Enter starts the next bullet or number and ends the list on an empty one; Tab and Shift+Tab indent and outdent.
- Pin button, tray item and Settings switch for always on top.
- Text size with Ctrl or Cmd and +, - or 0.
- Start at login, off unless turned on.
- **Open backups** in the tray menu, and a click on the conflict notice opens its backup.
- Settings page with General and Andy connection groups, switches, the connection's state, the version and a back arrow.
- Note colour: seven to choose from with the ⋯ button, including a charcoal one with light text.
- New pin and gear icons.
- Installers for Windows and Mac in the repository's releases, with a **Releases** link in Settings.
