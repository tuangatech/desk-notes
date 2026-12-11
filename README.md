# Sticky Note

<img src="design/app-icon.png" alt="Sticky Note icon" width="96">

One plain-text note that stays on top of your windows and stays the same on your Windows laptop, Mac and iPhone. The note is stored in [Andy](docs/10-sticky-note.md); this repo is the Windows and Mac app.

> **Status: being built.** The window, the tray icon, connecting to Andy, syncing the note, the list keys, pinning, text size, start at login, note colour and Open backups work on Windows. The release workflow is written but no release has been made yet. The features and install steps below describe how version 1 is designed to work.

## What it does

- A small sticky window, pinned on top, with a tray / menu-bar icon.
- Saves by itself while you type and syncs within about 30 seconds.
- Keeps working offline and sends your text later.
- If two devices edit at once, the replaced text is kept as a backup you can restore.
- Bullets and numbered lists continue on Enter.
- The text size is adjustable.

## Install on Windows (once released)

You don't need Node or Rust to install or run the app.

1. Signed in to GitHub, download the `-setup.exe` file from this repository's **Releases** page.
2. Run it. If SmartScreen appears, choose **More info**, then **Run anyway**.
3. It installs for your user only; no administrator rights are needed.

## Install on Mac (once released)

No Node or Rust needed here either.

1. Download the `.dmg` file from the same page, open it and drag the app to **Applications**.
2. Open the app once. macOS will refuse; choose **Done**.
3. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**, then **Open**.
4. If the Keychain asks for permission, choose **Always Allow**.

The warnings appear because the app is not signed with a paid certificate. Only install builds from this repository's releases.

## Connect it to your note

On first run the Settings page opens. Enter:

- **Server:** `https://andy-service-production.up.railway.app` (filled in already)
- **Token:** the value of `STICKY_API_TOKEN` from Railway

The token is saved in Windows Credential Manager or the macOS Keychain. Never put it in a file in this repo, and never share it in a chat or an issue.

If the token is rejected, check it before trying again: 5 wrong tries lock your connection out for 15 minutes.

The app has no disconnect button. To take the token off a computer, delete the `andy.sticky-note` entry in Windows Credential Manager (under Generic Credentials), or the `sticky-note` item in Keychain Access on a Mac, then quit and start the app. Changing `STICKY_API_TOKEN` in Railway shuts out every copy at once.

## Settings

Open them with the gear button or from the tray menu: start at login (off by default), always on top (on by default), Andy address and token (**Connect** once you have typed one), the version and a link to the releases. The back arrow or Esc returns to the note.

**⋯** in the header changes the note's colour. It is remembered on that computer.

## Shortcuts

| Keys (Windows / Mac) | Does |
|---|---|
| Ctrl / Cmd with + or − | Bigger or smaller text |
| Ctrl / Cmd with 0 | Default text size |

**Open backups** in the tray menu opens the page where replaced text can be restored.

## Upgrading

The app does not update itself. Open **Releases** from the foot of Settings, download the newest installer, **Quit** the app from the tray and run the installer. Your note, token and settings are kept. The same warnings appear as at the first install.

## Versions and releases

Versions are `MAJOR.MINOR.PATCH`, set in `package.json` only. To release: update `CHANGELOG.md`, run `npm version patch` (or `minor`, `major`) and push with `git push --follow-tags`. CI builds both installers and publishes them as a release in this repository. Details are in the [technical design](docs/02-technical-design.md#10-versions-build-and-release).

## iPhone

No app to install. Open `https://andy-service-production.up.railway.app/sticky` in Safari, sign in, then use Share → **Add to Home Screen**. You will be asked to sign in again every 7 days, and the page cannot be opened without a signal.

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

To run the Rust tests:

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Each system can only build its own installer. A GitHub Actions check builds and tests on both at each push to `main`; a version tag starts the release workflow, which builds both installers.

## Technical solution

| Part | Choice |
|---|---|
| App framework | Tauri 2 |
| UI | TypeScript with plain Vite |
| Native side | Rust: HTTPS calls, keychain, local files, tray |
| Server | Andy's `/api/sticky` (already running) |
| Sync | Polls every 30 s; last save wins, with backups |

The UI never talks to the network and never reads the saved token; the Rust side does both.

## Documents

- [Functional spec](docs/01-functional-spec.md): what the app does and how to check it
- [Technical design](docs/02-technical-design.md): architecture, sync rules, security, build plan
- [Andy sticky spec](docs/10-sticky-note.md): the server and API
