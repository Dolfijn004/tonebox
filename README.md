# Tonebox

<p align="center">
  <img src="assets/tonebox-512.png" alt="Tonebox Logo" width="112" />
</p>

A light, fast desktop music player for **Windows** and **Linux**, written in Rust (`eframe` / `egui`). Tonebox is the native window you use; your music still plays through **Spotify's own desktop app**, signed in with **your own account**. Tonebox keeps that app hidden and lean in the background and controls it seamlessly via Spicetify.

> Tonebox is not made by or affiliated with Spotify. Everything Spotify does stays as it is: your account, your library, and (on a free account) its ads, which play as usual.

**Full step-by-step install guide for Windows & Linux:** [INSTALLATION.md](INSTALLATION.md)

---

## Highlights

- **[Discord Rich Presence](docs/discord-rich-presence.md)** (opt-in): show a public track, artists, album, cover or Spotify portrait, and a live timer. Friends can open the song in Spotify or get ToneBox from GitHub. Requires Discord desktop and a configured ToneBox application ID.

- **Ultra-Light Footprint**: ~14 MB RAM and ~1–3% CPU for Tonebox itself, while keeping Spotify's hidden background engine trimmed and undrawn (~32–37 MB RAM instead of hundreds of MB).
- **Spicetify Themes & Extensions**: Reads your Spicetify themes (colors, fonts, `user.css`), supports live theme switching, and keeps Spicetify extensions running inside Spotify's engine. The **Extensions** page groups every known extension by what it needs, explains each one in English, and shows its real state: a name Spotify or the Marketplace lists without a file shows **Install** instead of a dead row, and an installed extension has **Remove**. Tonebox runs `spicetify apply` itself after such a change, and after a Tonebox update when Spotify's Spicetify patch is stale or broken. Spotify uses the change the next time it starts; Tonebox does not restart it by itself. WebNowPlaying gets Tonebox's own small adapter, because the one Spicetify ships retries in a tight loop and seeks to the wrong place. A Marketplace extension such as an adblocker is installed only when you press Install yourself.
- **Built-in log reporter (Craft Anything's Logging, `0.1.4+`)**: Tonebox writes a rotating runtime log (`%APPDATA%\tonebox\tonebox.log`, or `~/.config/tonebox/tonebox.log` on Linux) and a crash log (`tonebox-crash.log`) next to it. In the top bar, the bug icon opens **Send Logs & Report Issue**, which collects the runtime log, your settings, your Spicetify config and Windows' own crash events, removes private data (user names, tokens, e-mail addresses, IP addresses), and sends one GitHub Issue that an AI agent can work from (`tonebox-issue-v1`). Its **Inspect Logs** tab and **Open log file** button open the runtime log directly.
- **Lyrics (`0.1.5+`)**: A microphone button appears in the player bar, between the repeat button and the queue and volume controls, only when Spotify can show lyrics: a lyrics extension is enabled in Spicetify's config and its file is really there, or the account is Premium. It opens the lyrics of the song that plays, read from Spotify's own lyrics service. When nothing plays, or Spotify has no lyrics for that song, the page says so in one line; otherwise the button is not shown at all.
- **Custom CSS & JavaScript (`</>` button)**: Built-in editor for your own styles and scripts stored in `%APPDATA%\tonebox` (Windows) or `~/.config/tonebox` (Linux), with an AI-agent guide in [AGENTS.md](AGENTS.md).
- **Playlist tools & recommendations**: Playlists show a **Recommended for this playlist** section at the bottom with a short reason per song and **Add to queue** / **Add to playlist** actions. It uses Spotify's playlist suggestions, artist overlap, song length and optional audio analysis (tempo and honest loudness/key proxies), and tells you when audio data was missing. Playlists also have sort and filter controls, a name prompt, duplicate, and a page menu; queue rows support drag reorder and Clear queue.
- **Built-in GitHub Releases Updater (`v0.1.1+`)**: Checks `GekkeTovie/tonebox` Releases on startup (or manually under **Spicetify → Tonebox updates**), verifies the companion `.sha256` checksum, and launches the official **`Tonebox-Setup-<version>.exe`** installer so all your settings, themes, and scripts are preserved.
- **TovieIT | Social Rejects Launcher Support**: Can also be installed, updated, and launched directly from the [TovieIT | Social Rejects Launcher](https://github.com/GekkeTovie/tovieit-social-rejects-launcher) (which always invokes the official Tonebox Setup installer).
- **Zero-Admin Windows Installer & Uninstaller**: Custom Rust GUI installer (`installer/`) with silent scripting support (`--silent`, `--no-desktop`, `--uninstall`) and proper **Windows Settings → Apps** registration.

---

## Measured Resource Usage

Measured on Windows 11 while a song plays, as a share of one CPU core:

| Process | Tonebox window open | Tonebox minimized |
|---|---|---|
| **Tonebox** | ~3% CPU, ~14 MB RAM | ~1% CPU, ~14 MB RAM |
| **Spotify engine (all processes)** | ~5–8% CPU, ~37 MB RAM | ~5% CPU, ~32 MB RAM |

---

## Requirements

- **OS**: Windows 10/11 (64-bit), or Linux x86-64 (X11/Wayland, built from source via `install-linux.sh`)
- **Spotify Account**: Tonebox plays through your own Spotify account
- **Spotify Desktop App & [Spicetify](https://spicetify.app)**: Tonebox reads and controls the player through Spicetify. On Windows, `Tonebox-Setup` installs Spotify's normal desktop app (the Microsoft Store version cannot be patched), Spicetify, its patch on Spotify and the Spicetify Marketplace before Tonebox first opens. Tonebox does the same by itself if it is started without that setup, and skips whatever is already there.

---

## Installation

### Windows (Recommended)
1. Download **`Tonebox-Setup-<version>.exe`** (and optionally its `.sha256` file) from [GitHub Releases](https://github.com/GekkeTovie/tonebox/releases/latest) — or install directly via the [TovieIT | Social Rejects Launcher](https://github.com/GekkeTovie/tovieit-social-rejects-launcher).
2. Run `Tonebox-Setup-<version>.exe`. Because the installer isn't code-signed yet, Windows SmartScreen may show *"Windows protected your PC"* — choose **More info → Run anyway** (you can verify SHA-256 first with `Get-FileHash .\Tonebox-Setup-<version>.exe -Algorithm SHA256`).
3. Choose whether to add a Desktop shortcut (a Start Menu shortcut is always created) and click **Install**. Installs per-user into `%LOCALAPPDATA%\Programs\Tonebox` with no admin prompt.

### Updating & Uninstalling (Windows)
- **Automatic in-app update**: When a newer GitHub release is available, Tonebox shows an **Update** pill in the top bar (and in **Spicetify → Tonebox updates**). Clicking **Download & Run Setup** downloads the new installer, verifies SHA-256, shows a short "Updating Tonebox…" notice, then runs the installer silently in the background and restarts Tonebox by itself while keeping your settings. The player starts again automatically; if the first start fails, Tonebox repairs Spicetify or restarts the engine once.
- **Manual update**: Download and run a newer `Tonebox-Setup-<version>.exe` over the existing install.
- **Uninstall**: **Settings → Apps → Installed apps → Tonebox → Uninstall** (asks whether to keep `%APPDATA%\tonebox` settings; Spotify and Spicetify stay untouched).
- **Scripted / silent install**:
  ```powershell
  Tonebox-Setup-<version>.exe --silent                 # Start-menu + desktop shortcut
  Tonebox-Setup-<version>.exe --silent --no-desktop    # Start-menu shortcut only
  "%LOCALAPPDATA%\Programs\Tonebox\Uninstall Tonebox.exe" --uninstall --silent
  ```

### Linux (Build from Source)
Download the release source archive (or `git clone https://github.com/GekkeTovie/tonebox.git`) and run:
```bash
bash install-linux.sh
```
See [INSTALLATION.md](INSTALLATION.md#linux) for Arch, Debian/Ubuntu, Fedora, and openSUSE details.

---

## Make It Yours (Themes, Custom CSS & JS)

- Open **Make it yours → Browse Marketplace themes** for native layouts and 114 original colour schemes. The searchable offline snapshot distinguishes 23 local matches (including one palette-only) from 253 source-only listings. Spotify web HTML/JS is not executed. See the [complete compatibility matrix and original credits](themes/marketplace/CATALOG.md).

- Tonebox automatically follows your active Spicetify theme or lets you pick any installed theme & scheme inside Tonebox.
- Click the **`</>`** icon in the top bar to edit custom CSS and JavaScript stored in `%APPDATA%\tonebox` (`~/.config/tonebox` on Linux).
- Want an AI agent to craft a custom theme or script? Point it at [`AGENTS.md`](AGENTS.md) (a copy is also placed in your settings folder).

---

## Building from Source

Requires [Rust](https://rustup.rs) (edition 2024) with the MSVC toolchain on Windows:

```powershell
# Run unit tests (updater SemVer/SHA-256, custom CSS/JS, font fallback)
cargo test

# Build Tonebox binary (target\release\tonebox.exe)
cargo build --release

# Build Tonebox + self-contained Windows Setup installer (dist\Tonebox-Setup-<version>.exe + .sha256)
powershell -ExecutionPolicy Bypass -File build-installer.ps1
```

### Useful CLI Flags & Environment Variables
- `--screenshot <file.png>` — captures the window and exits cleanly
- `--size <WxH>` — sets the initial window size (used with `--screenshot`)
- `--open <spotify:uri>` — opens a Spotify page directly
- `--page <spicetify|extensions|search|customize|report|lyrics|stats|settings|queue|spotify:uri>` — opens directly on a specific view (`logs` and `spotify:` URIs are also accepted)
- `--search <text>` — starts on the search page with that query
- `--panel` — opens the **Make it yours** panel at start
- `--panel-scroll <n>` — starts the panel list `n` rows down (used with `--screenshot`)
- `TONEBOX_TRACE=1` — prints startup timing trace
- `TONEBOX_THEME=<id>` — draws one built-in theme without saving it
- `TONEBOX_NO_CAP=1` — disables the engine memory cap
- `TONEBOX_NO_MINIMIZE=1` — prevents keeping the hidden Spotify window minimized
- `TONEBOX_SHOT_POPOUT=WxH` — photographs the small lyrics window instead of the main window (`--screenshot`)
- `TONEBOX_SHOT_FRAME=<n>` — photographs frame `n` (`--screenshot`)
- `TONEBOX_FRAME_LOG=<file>` — writes per-frame timing for the lyrics page
- Installer preview: `Tonebox-Setup.exe --screenshot page.png --page welcome|working|done|failed`

---

## Sending logs to GitHub

The bug icon in the top bar opens the reporter. It needs a GitHub login once; it uses the first one it finds:

1. `github_token` in `%APPDATA%\tonebox\log-reporter.json` (Windows) or `~/.config/tonebox/log-reporter.json` (Linux).
2. The GitHub CLI: run `gh auth login` once, and Tonebox reuses that login (this is what this PC uses).
3. A relay URL in the same file (`relay_url`, and `relay_secret`) for a machine without a login.
4. Otherwise it opens a pre-filled GitHub form in your browser.

That file also holds `repo` (default `GekkeTovie/tonebox`), `mode` (`auto`, `gh`, `token`, `relay` or `browser`) and `labels_csv`. Keep the token out of this repository: it is read from that file at run time and is never built into the program.

## Project Structure

- `src/main.rs` & `src/app.rs` — Window lifecycle, app state, event pump, shortcuts and update dialog. `src/recommend.rs` holds the explainable playlist recommendation scoring and tests.
- `src/app/*.rs` — Native views: `home`, `library`, `collection` (playlists, albums, artists, Liked Songs and search), `player_bar`, `lyrics`, `audio` (Spotify settings), `equalizer`, `extensions`, `spicetify_page`, `customize`, `panel` (Make it yours) and `dialogs`.
- `src/lyrics.rs`, `src/lyrics_view.rs` & `src/wordlyrics.rs` — Lyrics gating, Spotify lyrics, the lyrics view and pop-out window, and optional word timing from Better Lyrics or Karalyr with a local cache.
- `src/logger.rs` & `src/report/{mod,build,collect,redact,submit,ui}.rs` — Rotating runtime and crash logger, privacy filter, issue builder and the Report page behind the bug icon.
- `src/updater.rs` — Built-in GitHub Releases update checker with pure-Rust SHA-256 verification and Tonebox Setup launcher.
- `src/bridge.rs` & `src/bridge.js` — WebSocket/CDP control bridge to Spotify's background engine.
- `src/engine.rs` — Background engine launch, window hiding, memory trimming, and watchdog.
- `src/spicetify.rs` & `src/custom.rs` — Spicetify setup, theme and extension loader, and custom CSS/JS engine.
- `src/extensions.rs` & `src/app/extensions.rs` — Extension catalog, install/remove/update state and the Extensions page.
- `src/timers.rs`, `src/abloop.rs`, `src/mini.rs`, `src/stats.rs` & `src/fullscreen.rs` — Sleep timer and song reminder, A–B loop, always-on-top mini player, listening figures and full-screen Now Playing.
- `src/ui_kit.rs` & `src/themes/` — Shared widgets and built-in colour schemes (dark, light, colourful) with readability checks.
- `shared/player_setup.rs` — Spotify, Spicetify and Marketplace detection and setup shared by the app and the installer.
- `installer/` (`installer/src/`) — Standalone Rust + egui Windows installer/uninstaller (`tonebox-setup`).
- `install-linux.sh` — Interactive/scriptable Linux source builder & desktop installer.

---

## Contributors

- **GekkeTovie** ([@GekkeTovie](https://github.com/GekkeTovie)) — creator and maintainer of Tonebox.
- **Dolfijn004** ([@Dolfijn004](https://github.com/Dolfijn004)) — the single Spotify-style top bar and the logo that scales with the bar height.

## License

Licensed under the [MIT License](LICENSE).

### Spicetify Marketplace themes
Use the **Themes** screen for the offline official collection and a searchable community catalog. Original colours, native layout/component ports, and source-only listings are distinguished; no remote theme script is automatically executed. See the [coverage, credits and original sources](themes/marketplace/CATALOG.md).
