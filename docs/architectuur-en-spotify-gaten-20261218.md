# Tonebox architecture and Spotify feature gap report — 18 December 2026

A read-only architecture and truth check of Tonebox at commit `29cded5` (v0.1.33), written for GekkeTovie.
No source file was changed. This report is the only new file.

## 1. Scope, sources and method

The repository has no separate requirements document. The truth documents used first were:

- `AGENTS.md`: the guide for themes, extensions and the `Tonebox` script API.
- `README.md` and `INSTALLATION.md`: the product description, install and update promises.
- `docs/EXTENSIONS-PARITY.md` and `docs/EXTENSIONS.md`: what Tonebox does itself against Spicetify extensions.
- `docs/audit-20261218.md`: the earlier audit and its open points.

After reading those, I checked the source at `29cded5` and the release binary v0.1.33 on this PC.
The pstack-router was on. The skills used were:

- **architect**: module map, module boundaries and the owner of each piece of state.
- **how**: the runtime flow from start-up to the bridge, the UI and the Spotify page.
- **why**: commit history behind the truth documents and the drift found in them.
- **interrogate**: challenge each "present" claim before it went in the table. A row is only "wel" when the action exists in code and has a reachable control.
- **blast-radius**: for the open gaps, which modules a change touches and which shared parts it can break.
- **principle-prove-it-works**: every row carries its evidence kind. Code reads, tests and live observations are kept apart.
- **technical-writing**: structure, sentence length and one name per thing.

`architect`, `interrogate`, `ponytail` and `principle-prove-it-works` were already on the account. `how`, `why`, `blast-radius` and `technical-writing` were read and applied from `~/.agents/skills` locally because the account is at its skill limit.

## 2. What was really run

| Check | Result | Evidence kind |
| --- | --- | --- |
| `cargo test --quiet` at `29cded5` | 169 passed, 0 failed, 0 ignored (1.13 s) | test |
| Version of build and installer | `target/release/tonebox.exe` and `dist/Tonebox-Setup-0.1.33.exe` both report FileVersion and ProductVersion 0.1.33 | read only (file metadata) |
| Live start of the v0.1.33 release binary | Log lines: `spicetify apply: done`, `spicetify apply check: Spotify's page patch is clean`, `engine Connected`, `live library`, `player ready`. Spotify ran hidden. The first start read the settings file as an older version, so it ran the normal post-update `spicetify apply` once. It finished clean. | live measured (log) |
| Live screenshots at 1440x900, read by eye | Home, Queue, Your listening, Spotify settings, Extensions, Lyrics (empty state), Liked Songs, playlist "Happy HxH", Search for "hunter", Spicetify, Customize (CSS tab) and the Make it yours panel. | live UI |
| Clean close | Closed Tonebox with `CloseMainWindow`. Tonebox and every Spotify process exited. `settings.json` was restored from the backup (`last_version` 0.1.29, `auto_start` false). Temporary screenshots were deleted. | live measured |
| Git tree | Clean before and after. Only this report is added. | read only |

Not run this round:

- No control that changes Spotify data was pressed: no play, queue edit, playlist edit, like, follow, device transfer, extension toggle, settings write or drag-and-drop.
- Right-click menus and keyboard shortcuts were not opened or pressed. Their rows come from source.
- Installer flows, uninstall, the update installer launch and Linux were not run.
- The live run was at 21:13–21:15 local time. Spotify was started hidden by Tonebox and closed again.

Evidence labels in the tables:

- **live UI**: the page or control was seen in the live v0.1.33 app; it was not pressed.
- **live**: the behaviour was observed in the live run or its log.
- **code**: read in the source at `29cded5`; not exercised live.
- **test**: covered by the test run above.

## 3. Architecture

### 3.1 Picture of the parts

```
Tonebox.exe (eframe/egui, native window)
  main.rs          flags, single-instance guard, watchdog, boot_engine, window
  app.rs           TonApp state, Settings, SessionCache, routes, shortcuts, event pump
    app/*.rs       views: home, library, collection, search, player bar, lyrics,
                   audio/settings, equalizer, extensions, spicetify, customize,
                   panel ("Make it yours"), dialogs
  ui_kit, icons, glyphs, images, themes, lyrics_view   drawing, fonts, covers
        |  Bridge (threads)                         |  child process / CLI
        v                                           v
  bridge.rs  <-- CDP 127.0.0.1:9222 -->  Spotify.exe (hidden page xpui)   engine.rs
             injects bridge.js, window.__tonebox  (Spicetify.Platform,    Player APIs)
        ^                                           ^
        |                                           |  spicetify.exe (config, apply, repair)
  custom.rs (custom.css parser, custom.js runner)   spicetify.rs (theme, scheme, extensions, patch scan)
  extensions.rs + app/extensions.rs (catalog, install, remove, live state)
  timers.rs, abloop.rs, mini.rs, stats.rs, fullscreen.rs, wordlyrics.rs
  lyrics.rs + lyrics_view.rs (gating, lines, jump, pop-out window)
  audio.rs + equalizer.rs (Spotify prefs file, equalizer.json)
  logger.rs + report/* (rotating log, crash log, redaction, GitHub issue)
  updater.rs (GitHub Releases, SHA-256, installer launch)
  shared/player_setup.rs (used by app and installer)
  installer/ (separate Tonebox Setup egui program)
```

### 3.2 Parts, owners and limits

| Part | What it does | State it owns | Key limits and couplings |
| --- | --- | --- | --- |
| `src/main.rs` | Reads flags, guards one Tonebox, starts the watchdog, boots the engine before the window, builds the eframe window (min 800x600 in normal use; smaller allowed for `--screenshot`). | none | `--screenshot` skips engine start and the single-instance guard. |
| `src/app.rs` and `src/app/*.rs` | Draws all native views and bars. Holds the settings, cached session, in-memory pages, queue, lyrics, update state, player setup state, timer and loop state. | `%APPDATA%\tonebox\settings.json` (`Settings`), `%LOCALAPPDATA%\tonebox\session.json` (`SessionCache`), window positions for the lyrics and mini windows. | Right panel is hidden below 1000 px window width. Home and library are built from the library list, not from Spotify's home feed. Track list hides Album and Date added columns when the centre is narrow (`width > 640` / `> 900`). |
| `src/bridge.rs` + `src/bridge.js` | Worker thread connects to Spotify's debugging port, finds the `xpui` page, injects `window.__tonebox` (helper version 15), reads state and sends commands. | Connection state only. | Read-only for queue order. `Cmd` has no reorder, clear or search-in-page command. Fixed list limits in `bridge.js`: library 300, Liked Songs 1000, playlist 1000, search 30, recent 50, queue 40. Edits reload library and pages 400 ms after the call. |
| `src/engine.rs` | Starts the official Spotify app with Spicetify's launch flags, hides its window, applies lean mode, trims memory, runs the watchdog, closes Spotify cleanly on exit if Tonebox started it. | Watchdog atomics only. | Needs Spotify with the Spicetify patch. Windows hides the app; Linux only minimizes it (see `INSTALLATION.md`). |
| `shared/player_setup.rs` | Detects Spotify, Spicetify, patch and Marketplace; installs what is missing. Used by the installer and by Tonebox's connect card. | none | Downloads are verified now (Authenticode for Spotify, published SHA-256 for Spicetify and Marketplace zips). |
| `src/spicetify.rs` | Reads `config-xpui.ini`, Spicetify themes and schemes, extensions, CLI path, launch flags. Scans Spotify's page for repeated Spicetify patch declarations. | none | Theme colours are mapped to Tonebox's `--spice-*` palette; CSS selectors outside the mapped areas are reported as not used. |
| `src/custom.rs` | Parses `custom.css` (colours, fonts, zoom, mapped area backgrounds) and runs `custom.js` in the hidden page with a small `Tonebox` API. | `custom.css`, `custom.js`, `AGENTS.md` copy in `%APPDATA%\tonebox`. | CSS cannot style layout or use gradients, `var()`, `@media`. DOM changes inside Spotify's page stay invisible. |
| `src/extensions.rs` + `src/app/extensions.rs` | Catalog of known extensions, real file state, Marketplace links, install/remove/update, switch state, `spicetify apply` runner. | Spicetify's config and Extensions folders; optional `apply` result notice. | Toggles run `spicetify apply` without closing Spotify, so the running page uses the change at its next start. The `--apply` action path is the same. |
| `src/fullscreen.rs`, `src/lyrics.rs`, `src/lyrics_view.rs`, `src/wordlyrics.rs` | Full-screen Now Playing; lyrics gating and request; synced line drawing; optional word timing from Better Lyrics and Karalyr with a disk cache. | Lyrics cache in `%LOCALAPPDATA%\tonebox\wordlyrics`. | Lyrics button shows only when a lyrics extension file is enabled or the account is Premium. Full-screen button shows only while `fullAppDisplay.js` is enabled. Word times come from third-party services and fall back to line-only timing. |
| `src/app/audio.rs`, `src/app/equalizer.rs` | Spotify settings page and equaliser. Reads and writes Spotify's per-account `prefs` text file in place. | Spotify `prefs`; Tonebox `%APPDATA%\tonebox\equalizer.json` for own presets. | Spotify reads `prefs` at start, so changes need a Spotify restart. Tonebox never holds the audio stream. |
| `src/timers.rs`, `src/abloop.rs`, `src/mini.rs`, `src/stats.rs` | Sleep timer, song reminder, A–B loop, always-on-top mini player, listening figures. | Timers and loop in memory; mini window place in settings; stats built from Liked Songs and recent history. | All work by pressing Spotify's own buttons and reading the two lists it already has. Stats has no genre spread. |
| `src/images.rs`, `src/glyphs.rs`, `src/icons.rs`, `src/ui_kit.rs`, `src/themes/` | Cover download and cache, fallback fonts, icons, widgets, built-in themes. | Cover cache in `%LOCALAPPDATA%\tonebox\covers`. | 120 cover textures kept; album/artist images load only near the viewport. |
| `src/logger.rs`, `src/report/*` | Rotating runtime and crash log; collect, redact and submit a GitHub issue. | `%APPDATA%\tonebox\tonebox.log`, `tonebox-crash.log`, `log-reporter.json`. | Submitting needs a GitHub login or relay; otherwise it opens a pre-filled browser form. |
| `src/updater.rs` | Checks GitHub Releases, verifies the `.sha256`, downloads and starts `Tonebox-Setup-<version>.exe`. | `update_checked_at` and last result in settings; downloaded installer in temp. | Checksum failures stop the install. |
| `installer/` | Standalone Windows installer/uninstaller with setup steps and `--check`, `--silent`, `--uninstall`. | Installed files, shortcuts, registry entry. | Not run in this round. Shares `shared/player_setup.rs` with the app. |

### 3.3 What owns what (truth of state)

- **Spotify owns** the account, library, playlists, queue, playback, ads and Spotify preference values. Tonebox reads them through `bridge.js` and changes them through Spotify's own APIs (`LibraryAPI`, `PlaylistAPI`, `RootlistAPI`, `PlayerAPI`, `ConnectAPI`).
- **Tonebox owns** window and theme settings (`settings.json`), the last-session cache (`session.json`), custom CSS/JS, the extension catalog UI, equaliser presets (`equalizer.json`), timers, the A–B loop, the lyrics and mini window positions, logs and update state.
- **Spicetify owns** the Spotify patch, theme files, its config and its extension list. Tonebox reads and edits those through the CLI and the config file.
- **Spotify's `prefs` file** is the shared edge for quality, normalisation, crossfade and equaliser bands. Tonebox edits it while Spotify may be running; Spotify picks the values up at its next start.

### 3.4 Main runtime flows

1. **Start-up**: `main` runs the single-instance check and `boot_engine`. `boot_engine` waits if an update still needs `spicetify apply`, closes an orphaned Tonebox engine, checks the port and the patch, then launches Spotify hidden with Spicetify's flags. `TonApp::new` starts the bridge worker, loads cached library/state from `session.json` for a fast first frame, starts the theme and optional update check, and starts the word-timing worker.
2. **Bridge loop**: the worker connects over HTTP `/json` and a WebSocket, injects `bridge.js`, then reads `info()`, `state()`, `library()`, `queue()`, `recent()` and pages on demand. Player state is polled every 3 s in idle, after commands, and around track end; queue every 15 s and on track change; lyrics position every 250 ms while a lyrics view is open.
3. **A user action**: a click sends a `Cmd`. `Play` or `Control` calls `window.__tonebox.play()` or `cmd()`. `Edit` calls `cmd()` and then sleeps 400 ms before re-reading the library and the listed pages. Results come back as `Evt` and update `TonApp`.
4. **Spicetify actions**: extension toggles, theme apply, repair and post-update apply run `spicetify.exe` on a thread with `-n` and without `-q`. Repair closes Spotify first and restarts it hidden only when every step succeeded. The page patch is checked after every apply.
5. **Local features**: timers and the A–B loop tick against `PlayerState` and send `Control` commands. The lyrics view and mini player are extra viewports of the same process. Settings edits write `prefs` and ask for a Spotify restart.

## 4. Bible-truth differences

Checked against code at `29cded5` and the live v0.1.33 app.

| # | Where | What the document says | What the code or live app does | Action |
| --- | --- | --- | --- | --- |
| T1 | `README.md:18` | The Extensions page "explains each one in Dutch". | Every catalog entry in `src/extensions.rs` is English, and the live Extensions page is English. `docs/EXTENSIONS.md` is English too. | Correct README to English. |
| T2 | `README.md:18` | After an extension change Tonebox runs `spicetify apply` "so Spotify uses it at once". | The page itself says: "Spotify uses the change the next time it starts; it does not restart by itself" (`src/app/extensions.rs:143`). `run_cli_wait` is called with `close_engine = false` for toggles and installs (`src/app/spicetify_page.rs:378-385`). This matches audit finding H3. | Correct README. |
| T3 | `docs/EXTENSIONS-PARITY.md:95-99` | Crossfade and volume normalisation are skipped, and "An equaliser ... needs the audio stream". | `src/app/audio.rs` and `src/app/equalizer.rs` implement streaming quality, download quality, normalisation, crossfade and a six-band equaliser with presets through Spotify's `prefs` file. The live Spotify settings page shows them. | Update the parity doc. The code route is different from the stated reason. |
| T4 | `docs/EXTENSIONS-PARITY.md:66` | New Release is skipped because "Spotify's own release list already covers it". | Tonebox has no release list in its own UI. Home is built from Your Library only (`src/app/home.rs`). The Spotify release list exists only in Spotify's hidden window, unless the person presses "Show Spotify's window". | State that the function is absent from Tonebox's window. |
| T5 | `README.md:99-103` | CLI list names `--screenshot`, `--page spicetify\|extensions\|search\|customize\|report\|lyrics`, `TONEBOX_TRACE`, `TONEBOX_NO_CAP`, `TONEBOX_NO_MINIMIZE`. | `src/app.rs` and `src/main.rs` also accept `--open <uri>`, `--search <text>`, `--panel`, `--panel-scroll <n>`, `--page stats\|settings\|queue\|<spotify:uri>`, `TONEBOX_THEME`, `TONEBOX_SHOT_POPOUT`, `TONEBOX_SHOT_FRAME`, `TONEBOX_FRAME_LOG`. | Extend the list or name it as a subset. |
| T6 | `README.md:122-128` | Project structure names `src/log_report.rs` and `src/report_ui.rs`, and describes `src/app.rs` as the place for views, the Spicetify page and the update modal. | Those two files do not exist. The reporter lives in `src/report/{mod,build,collect,redact,submit,ui}.rs`. Most views now live in `src/app/*.rs`; the listed structure also omits `timers.rs`, `abloop.rs`, `mini.rs`, `stats.rs`, `fullscreen.rs`, `wordlyrics.rs`, `equalizer.rs`, `ui_kit.rs`, `themes/`, `shared/player_setup.rs` and `installer/src/`. | Refresh the project structure. |
| T7 | `src/app.rs:56`, `src/spicetify.rs:10` | Code comments point to `MECHANICS.md` and a "mechanics sheet". | No `MECHANICS.md` or mechanics sheet exists in the repository or `docs/`. | Remove the reference or add the file. |
| T8 | `docs/EXTENSIONS.md` | Presents a 14-row table without a "historical" label. | The file itself says "State on 10 December 2026, before the Extensions page was rebuilt". `src/extensions.rs` now has 12 known entries, and unknown files get a row from the live Spicetify list and the Marketplace. | Mark it as a historical snapshot. |
| T9 | `src/app.rs:101` | `minimize_spotify` is still a field in `Settings` and in the saved file. | No code reads or writes it apart from serde default/serialisation. | Dead setting; remove in a later cleanup. |

`AGENTS.md` agrees with the code on every point checked: the `Tonebox` object methods and `version: 1` (`src/custom.rs`), the 700 ms UI poll (`bridge.rs`), the 4 s notice (`app.rs`), the 1.5 s theme reload, the CSS forms and zoom range, the accepted-but-unused colour names (`player`, `selected-row`, `button-disabled`, `tab-active`, `misc`, `accent-inactive`, `banner`, `border-active`, `header` have no use in `src`), and the installed copy in `%APPDATA%\tonebox\AGENTS.md` is byte-identical to the repository file. No difference found.

## 5. Feature comparison with base Spotify desktop

### 5.1 How the count works

The list has 77 base functions that a normal Spotify desktop user uses. It is grouped by area. It does not count Tonebox extras (section 6).

- **wel**: the core action is in Tonebox and has a reachable control.
- **half**: the function works only partly or with a notable limit.
- **ontbreekt**: the function is not in Tonebox.

Priority: **P1** daily use or blocks parity, **P2** useful next, **P3** later or niche.
Effort: **S** small (hours), **M** medium (a day or more), **L** large (a subsystem).
Evidence: **live UI** seen in the v0.1.33 live app, **live** observed in the live run or log, **code** read in source only. No Spotify-mutating control was pressed this round.

### 5.2 Playback and player bar

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A1 | Play and pause | Bar, row and context play/pause. | Bar, row play icon, double-click and context menu. | wel | P1 | S | live UI + code |
| A2 | Next and previous track | Bar buttons and shortcuts. | Bar buttons; Ctrl+Right and Ctrl+Left. | wel | P1 | S | live UI + code |
| A3 | Seek | Progress bar and shortcuts. | Draggable bar; Shift+Left/Right 5 s; refuses ads. | wel | P1 | S | live UI + code |
| A4 | Shuffle and repeat | Shuffle, repeat off/all/one. | Both in the bar; Ctrl+S and Ctrl+R. | wel | P1 | S | live UI + code |
| A5 | Volume | Slider, mute, wheel. | Slider, mute button, mouse wheel, Ctrl+Up/Down. | wel | P1 | S | live UI + code |
| A6 | Now playing bar | Cover, title, artists, album link. | Cover, title, artists; click opens album or artist; right-click song menu. | wel | P1 | S | live UI + code |
| A7 | Like the playing song | Heart in the bar and Now Playing view. | Heart/check in the bar and right panel; menu toggles the same. | wel | P1 | S | live UI + code |
| A8 | Playback keyboard shortcuts | Space, next/prev, seek, volume, shuffle, repeat. | All present plus search, new playlist, back/forward, loop, panels. | wel | P2 | S | code |

### 5.3 Queue and right sidebar

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| B1 | See the upcoming queue | Queue list in the right panel. | Queue tab in the right panel with Now playing and "Next up · N". | wel | P1 | S | live UI |
| B2 | Recently played in the queue | "Recently played" tab. | Same tab; reads Spotify's play history (last 50). | wel | P2 | S | live UI + code |
| B3 | Add to queue | Context menu and row menu. | Song menu item "Add to queue"; sends `addToQueue`. | wel | P1 | S | code |
| B4 | Play next | Context menu. | Song menu item "Play next"; inserts before the next queue item. | wel | P1 | S | code |
| B5 | Remove a song from the queue | Remove control on the queue row. | Hover X on a queue row; sends `queueRemove`. | wel | P2 | S | code |
| B6 | Reorder the queue by dragging | Drag rows inside the queue. | No queue reorder. The drag payload only drops onto sidebar playlists. | ontbreekt | P1 | M | live UI + code |
| B7 | Clear the queue | "Clear queue" in the queue menu. | No clear action and no bridge command. | ontbreekt | P2 | S | live UI + code |
| B8 | Play a queue item directly | Click or double-click a queue row. | Double-click plays the item in the current context. | wel | P2 | S | code |
| B9 | Now Playing view | Cover, title, credits/artist card, next in queue. | Right panel with cover, title, heart, Credits card, Next in queue card. | wel | P1 | S | live UI |

### 5.4 Library, playlists, albums and home

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| C1 | Your Library list | Saved playlists, albums, artists, podcasts. | Left panel list with cover, type/owner line, pin marker. | wel | P1 | S | live UI |
| C2 | Filter Your Library by type | Playlists, Albums, Artists, Podcasts chips. | Chips filter the list. Podcasts chip appears only when a show is in the library. | wel | P2 | S | live UI + code |
| C3 | Search in Your Library | Search box filters your items. | Search icon opens a field that matches name and type/owner line. | wel | P2 | S | code |
| C4 | Sort Your Library | Recents, Recently added, Alphabetical, Creator. | No sort control. "Recents" is a static label. | ontbreekt | P2 | M | live UI + code |
| C5 | Pin or unpin library items | Pin/unpin from context menu. | Pin icon is drawn, but there is no pin or unpin action. | ontbreekt | P3 | S | live UI + code |
| C6 | Playlist folders | Expand and collapse folders in the library. | Folders can come back as cards, but opening one calls the playlist loader; no folder view. | ontbreekt | P3 | M | code |
| C7 | Create a playlist with a name | Create button or menu opens a named playlist. | Ctrl+N makes "My Playlist #N" at once; Add to playlist > New playlist names it after the song. No name prompt and no create button. | half | P1 | S | code |
| C8 | Rename your own playlist | Rename in the playlist menu. | Sidebar context menu and playlist page "•••" open a rename dialog. | wel | P2 | S | live UI + code |
| C9 | Delete your own playlist | Delete with confirmation. | Same menus open a confirmation dialog, then delete. | wel | P2 | S | code |
| C10 | Edit playlist details | Change description, cover, name and order. | Only rename exists. No description or cover edit. Description is shown as read-only text. | ontbreekt | P2 | M | live UI + code |
| C11 | Add songs to a playlist | Context menu "Add to playlist". | Song menu submenu with editable playlists, "New playlist", duplicate prompt. | wel | P1 | S | code |
| C12 | Add by dragging a song to a playlist | Drag a row onto a sidebar playlist. | Rows, bar and queue rows carry a drag payload; sidebar playlists accept it. | wel | P1 | S | code |
| C13 | Remove songs from a playlist | Row menu or Delete key. | Row menu item and Delete/Backspace on the selected row. Liked Songs remove too. | wel | P1 | S | code |
| C14 | Reorder songs inside a playlist | Drag rows up and down. | No playlist reorder and no bridge op for it. | ontbreekt | P1 | L | live UI + code |
| C15 | Duplicate a playlist | Context menu "Make a duplicate". | No duplicate action. | ontbreekt | P3 | S | code |
| C16 | Collaborative playlist switch | Toggle collaboration in the playlist menu. | No switch; `canAddTo` playlists are shown as editable for adding and removing. | ontbreekt | P3 | M | code |
| C17 | Album page | Cover, title, artist, year, tracks, Save, more by artist. | Album page with cover/meta, Play, Shuffle, Save and track table. No "More by artist" and no album context menu. | wel | P1 | S | code |
| C18 | Artist page | Top tracks, releases, Follow, play/shuffle. | Artist page with top tracks, Follow, and a "Discography" shelf of up to 12 releases. | wel | P1 | M | code |
| C19 | Artist About, related artists, concerts | About card, fans also like, concerts. | Not loaded and not drawn. | ontbreekt | P3 | M | code |
| C20 | Liked Songs page | Cover, play, shuffle, track list. | Same page with live data, Play, Shuffle and track table. | wel | P1 | S | live UI |
| C21 | Home feed | Personalised shelves, shortcuts, recently played, recommendations. | Shortcut grid plus shelves built only from Your Library ("Made for", Your playlists, Albums you saved, Artists you follow). The All/Music/Podcasts chips look clickable but ignore clicks. | half | P1 | M | live UI + code |
| C22 | Browse: genres, charts, new releases, podcasts | Browse page with Spotify editorial content. | No browse page and no editorial feed. | ontbreekt | P2 | L | code |
| C23 | Liked ("heart") state in track lists | Heart column shows saved state on every row. | No heart column. State is in the player bar, the Now Playing view and the row menu ("Checking Liked Songs…" until known). | ontbreekt | P2 | M | live UI + code |
| C24 | Save album or playlist, follow artist | Save/Follow button and menu. | Save/Following pill on collection pages; Remove/Unfollow in the sidebar context menu. | wel | P1 | S | code |
| C25 | Full coverage of large accounts | Paginated library, unlimited playlist and search results. | Fixed caps: library 300, Liked Songs 1000, playlist 1000, recent 50, queue 40, search 30. | half | P2 | M | code |

### 5.5 Song and item context menus

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| D1 | Song context menu | Play, queue, playlist, like, go to album/artist, share, radio. | Play, Play next, Add to queue, Add to playlist, Liked, Remove from playlist, Go to album, Go to artist, Copy song link, script items. | wel | P1 | S | code (not opened live this round) |
| D2 | Library item context menu | Play, open, share, pin, remove, rename/delete own playlist. | Play, Open, Copy link, Rename/Delete for own playlists, Unfollow/Remove for followed items. | wel | P2 | S | code |
| D3 | Right-click on album/artist cards | Context menu on cards and shelves. | Cards have no context menu; only library rows and song rows do. | ontbreekt | P2 | S | live UI + code |
| D4 | Copy a link | Song, playlist, album, artist. | Song link from menu and Ctrl+C; playlist link in sidebar and playlist "•••"; album/artist link only from the sidebar row. | wel | P2 | S | code |
| D5 | Share menu | Copy link, embed, send through apps. | Only copy link exists. No embed or share sheet. | ontbreekt | P2 | M | live UI + code |

### 5.6 Search

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| E1 | Search as you type | Top search bar with results. | Top bar, 300 ms pause, then Spotify search results. | wel | P1 | S | live UI |
| E2 | Result tabs | All, Songs, Albums, Artists, Playlists, Podcasts. | All, Songs, Albums, Artists, Playlists tabs work. | wel | P2 | S | live UI |
| E3 | Podcasts, episodes and audiobooks in search | Separate result types. | Search asks for tracks, albums, artists and playlists only; audiobooks are excluded. | ontbreekt | P2 | M | live UI + code |
| E4 | See all / more results | "See all" pages with full result lists. | Only the top 30 results exist. All shows 8 songs plus shelves; no see-all or paging. | ontbreekt | P2 | M | live UI + code |
| E5 | Search inside a playlist | Filter field in every playlist. | No playlist filter or search. | ontbreekt | P2 | M | live UI + code |

### 5.7 Podcasts, local files and video

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | Podcast show page and episodes | Show page with episode list and play controls. | No show loader. `Cmd::Open` treats anything other than liked/album/artist as a playlist. | ontbreekt | P2 | L | code |
| F2 | Episode resume, progress and speed | Episode progress, played state, playback speed. | No episode progress or speed control. | ontbreekt | P3 | M | code |
| F3 | Audiobooks | Audiobook browsing and progress. | Not supported; excluded from search. | ontbreekt | P3 | L | code |
| F4 | Local files | Local Files source in the library. | Not supported. | ontbreekt | P3 | L | code |
| F5 | Video and Canvas in Now Playing | Video and Canvas playback in the view. | Not shown; only cover art. | ontbreekt | P3 | M | live UI + code |

### 5.8 Downloads and offline

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| G1 | Download albums, playlists and podcasts | Download toggle on items and a Downloads list. | No download toggle, no Downloads view. Only the quality key is editable. | ontbreekt | P2 | M | live UI + code |
| G2 | Offline mode and downloaded filter | Offline toggle and "Downloaded" filter. | Not present. | ontbreekt | P3 | M | code |
| G3 | Download quality setting | Setting in Spotify's preferences. | Chips on the Spotify settings page write `audio.sync_bitrate_enumeration` into `prefs`. | wel | P2 | S | live UI + code |

### 5.9 Devices

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| H1 | Device list | "Connect to a device" list with local network, Cast badge and active mark. | Panel above the player-bar device button; groups "On this network" and "On other networks"; refreshes every 5 s. | wel | P1 | S | code (not clicked live) |
| H2 | Transfer playback | Pick a device; playback moves there. | Sends a transfer, pulls for this computer, waits for Spotify to confirm and reports refusal in plain words. | wel | P1 | M | code (not clicked live) |

### 5.10 Settings, account and notifications

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| I1 | Streaming quality | Low to Lossless setting. | Chips write `audio.play_bitrate_enumeration` and the non-metered twin; Premium-only tiers are disabled on free accounts. | wel | P1 | S | live UI + code |
| I2 | Volume normalisation | Toggle in settings. | Switch writes `audio.normalize_v2`. Needs a Spotify restart. | wel | P2 | S | code |
| I3 | Crossfade | Toggle and 1–12 s slider. | Switch and slider write `audio.crossfade_v2` and `audio.crossfade.time_v2`. | wel | P2 | S | code |
| I4 | Equaliser | Six bands and presets. | Six bands, six built-in curves, own presets in `equalizer.json`, written to `prefs`; restart needed. | wel | P2 | M | code |
| I5 | Autoplay | "Keep playing similar songs" toggle. | The page explains that Spotify stores it on the account and Tonebox cannot read or change it. No toggle. | ontbreekt | P2 | S | live UI + code |
| I6 | Account and profile | Profile page, switch account, log out. | Avatar initial plus name and plan on hover. No profile page, logout or switch; "Show Spotify's window" is the way to Spotify's own UI. | half | P2 | M | live UI + code |
| I7 | Other app and account settings | Explicit content, language, privacy, notifications, playback options. | Not bundled. Explicit tags are drawn on rows; the rest is only reachable through Spotify's own window. | ontbreekt | P3 | L | code |
| I8 | Notifications / What's new | Bell with product news and offers. | Not present in Tonebox. | ontbreekt | P3 | S | code |

### 5.11 Lyrics

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| J1 | Synced lyrics view | Full lyrics view with current line highlighted. | Lyrics page reads Spotify's colour-lyrics service; line highlight follows the real player position. Empty state seen live on an instrumental track. | wel | P1 | S | live UI + code |
| J2 | Lyrics in its own window | Pop-out / full-screen lyrics. | "Open in a window" opens a resizable second viewport that remembers its place. | wel | P2 | S | code |
| J3 | Click a lyric line to jump | Click a timestamped line to seek there. | Timed lines jump; word timing is added from Better Lyrics or Karalyr when Spotify sends none. | wel | P3 | S | code |

### 5.12 Social and extra track actions

| ID | Function | Spotify desktop | Tonebox now | Status | Priority | Effort | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| K1 | Friend activity | Friend activity panel. | No friend activity panel. | ontbreekt | P3 | M | code |
| K2 | Jam and shared listening | Jam sessions and listening together. | Not present. | ontbreekt | P3 | L | code |
| L1 | Start radio / go to radio | Song, album and artist radio from the context menu. | No radio entry in any menu and no bridge call. | ontbreekt | P2 | M | live UI + code |
| L2 | Multi-select tracks | Shift/Ctrl-click, Ctrl+A, act on many rows. | One selected row only. Keyboard actions work on that single row. | ontbreekt | P2 | M | live UI + code |

### 5.13 Totals

| Area | wel | half | ontbreekt | Total |
| --- | --- | --- | --- | --- |
| A. Playback and player bar | 8 | 0 | 0 | 8 |
| B. Queue and right sidebar | 7 | 0 | 2 | 9 |
| C. Library, playlists, albums and home | 12 | 3 | 10 | 25 |
| D. Song and item context menus | 3 | 0 | 2 | 5 |
| E. Search | 2 | 0 | 3 | 5 |
| F. Podcasts, local files and video | 0 | 0 | 5 | 5 |
| G. Downloads and offline | 1 | 0 | 2 | 3 |
| H. Devices | 2 | 0 | 0 | 2 |
| I. Settings, account and notifications | 4 | 1 | 3 | 8 |
| J. Lyrics | 3 | 0 | 0 | 3 |
| K. Social | 0 | 0 | 2 | 2 |
| L. Extra track actions | 0 | 0 | 2 | 2 |
| **Total** | **42** | **4** | **31** | **77** |

Gaps by priority (half plus ontbreekt): P1 4, P2 17, P3 14. Total 35.

## 6. What Tonebox has that base Spotify desktop does not (not counted)

- Sleep timer (15/30/45/60 min or end of song) and song reminder (5/15/30/60 min).
- A–B loop with Alt+A, Alt+B and Alt+X and marks on the progress line.
- Always-on-top mini player window.
- "Your listening" figures from Liked Songs and recent history.
- Eleven built-in Tonebox themes, theme picker, follow-Spotify-theme and cover glow.
- Custom CSS (colours, fonts, zoom) and custom JS with the `Tonebox` API and a built-in editor.
- Extensions management page with real file state, install/remove/update and the bundled WebNowPlaying and Full App Display adapters.
- Built-in log reporter that collects, redacts and submits a GitHub issue; rotating logs and crash log.
- Built-in GitHub updater with SHA-256 check and installer launch.
- Spotify settings page and equaliser that edit Spotify's own `prefs` file; own equaliser presets.
- Device panel with Google Cast badges and plain-language transfer errors.
- Lyrics pop-out window and optional word timing.

## 7. Live defects and small gaps seen outside the count

| # | What was seen in the live v0.1.33 app | Cause in code | Suggested fix |
| --- | --- | --- | --- |
| 1 | On the Liked Songs and "Happy HxH" pages at 1440x900, the second line of a wrapped title overlaps the meta line ("Gekke Tovie • 26 songs, 55 min"). | Title wraps up to two lines from `img.top() + 62` (`src/app/collection.rs:50`); meta is drawn at `img.bottom() - 4` (`:62`) with no room check. | Move meta below the title block or shorten the title to one line, then test both pages at 1440 and 800. |
| 2 | The own playlist "Happy HxH" shows a "Saved" pill. | `saved = self.library.iter().any(|c| c.uri == data.ctx)` (`src/app/collection.rs:82`) is true for own playlists, and a click sends `libRemove`. | Hide the pill on `own` playlists or show an "Edit" action instead. |
| 3 | At 1440 px with both side panels open, the track table shows only #, Title and length. Album and Date added columns are missing. | Centre width is about 580 px. Album needs `width > 640` and Date added `width > 900` in `track_table`. | Lower the thresholds, offer column toggles, or collapse the album column into the subtitle. |
| 4 | The Home chips All / Music / Podcasts ignore clicks; All always looks selected. | `chip(...)` return value is ignored in `src/app/home.rs:30-32`. | Wire the chips to a filter or draw them as plain labels. |
| 5 | "Recents" in Your Library looks like a sort label but is not a control. | Plain label in `src/app/library.rs:46`. | Make it the sort menu or remove it. |
| 6 | "Your listening" fourth card text clips: "over the last 5…". | Fixed four-column cell with clipped text (`src/stats.rs`). | Use a shorter label or wrap the small line. |

## 8. Answer

Tonebox was checked against 77 base Spotify desktop functions:

- **42 functions are present (wel).**
- **4 functions are half.**
- **31 functions are missing (ontbreekt).**
- **Total gaps: 35** (4 half plus 31 missing). Of those, 4 are P1, 17 are P2 and 14 are P3.

The largest gaps, in order:

1. **Queue editing**: drag to reorder and clear the queue. The queue is read-only apart from removing one item.
2. **Sorting and filtering**: no sort in Your Library, no sort or search in a playlist. The library has only type chips and a name search, and "Recents" is not a control.
3. **Playlist editing**: no reorder inside a playlist, no description or cover edit, no duplicate, no collaboration switch, and no name prompt when creating a playlist.
4. **Library completeness**: no heart column on track rows, no pin/unpin, no folders, no right-click on album/artist cards, no multi-select, no radio.
5. **Search completeness**: no podcasts, episodes or audiobooks, no see-all paging past the top 30, and no search inside a playlist.
6. **Podcasts, audiobooks, local files and video**: no show or episode pages, no episode resume or speed, no local files, no Canvas or video.
7. **Downloads and offline**: only the download-quality key can be set. There is no download action, downloads list or offline mode.
8. **Home and Browse**: Home is built from Your Library with dead filter chips. There is no editorial or recommendation feed and no Browse page.
9. **Account and social**: profile is display-only, and friend activity and Jam are absent.
10. **Smaller gaps**: autoplay toggle, share menu, notifications, "other settings" bundle, and profile page.

Quick wins with small effort: clear queue, playlist name dialog, card context menus, library sort, removing or wiring the Home chips, and the playlist header overlap. Live checks this round were visual: no Spotify data was changed. Every "wel" row that rests on code only, and all controls that change Spotify, still need a click test in a later round.

Report for **GekkeTovie** — `GekkeTovie/tonebox`, 18 December 2026.
