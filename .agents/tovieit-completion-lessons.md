# TovieIT completion lessons

## 2026-12-14 — Tonebox 0.1.24 (engine card + readable player bar)

- **Trigger:** a release was asked for in this repo while another session was working in the same
  folder. `git status` showed uncommitted work for 0.1.23, `Cargo.toml` was already bumped, a
  `cargo` build was running, and the installed exe was 0.1.23.
- **Next time:** before bumping the version, building the installer, or releasing, check for a
  parallel session: `git status`, the newest file times in `src/`, running `cargo`/`rustc`, and the
  installed exe's version. If any of them show work in flight, stop and ask; do not release a mix
  of half-finished work under a version number someone else is using.
- **Check:** the release waited, then shipped as 0.1.24 with both changes in one commit
  (`86850f9`), `cargo test` 123 passed, and the installed exe reported 0.1.24.

## 2026-12-15 — Tonebox buttons: check main and the old layout first

- **Trigger:** a request says a button must come back or be visible (the Logs button, device and song buttons), while `main` already has a similar button (the bug icon opens the reporter; a device button sits next to Lyrics).
- **Next time:** check the button's history with `git log -S` and read the old bar before editing, then ask one concrete question with the current spots. That changed the plan here: keep the bug icon and add a text **Logs** button beside it, and add a second device button on the right of the player bar while keeping the one next to Lyrics.
- **Check:** `git show c67e2d1^:src/app.rs` gave the old right-hand order; `cargo test --quiet` 145 passed after each commit (`62ac60a`, `8b2dbcc`, `bd02daf`). The new buttons were not checked live in the app.

## 2026-12-15 — Tonebox player bar: anchor the button and pixel-snap thin icons

- **Trigger:** a player-bar button must sit on the scrubber midpoint, or a tiny filled icon looks uneven at a theme zoom (here 0.9 made the pause bars 2 px and 3 px wide).
- **Next time:** anchor the single button's rect on the reference (`center.center().x`) and build the left and right button groups around it, not the whole controls row; keep a pure fit test at narrow widths. For icons made of thin rects, snap the bars to whole device pixels with `Painter::pixels_per_point()` and use zero corner radius.
- **Check:** `cargo test --quiet` 146 passed after each commit (`8081991`, `1fa1010`); screenshots at 1792 px and 800 px show the play button over the scrubber midpoint. The fixed pause glyph was verified by geometry and the existing pixel inspection, not a live playing screenshot.

## 2026-12-15 — Tonebox top bar and player bar button moves

- **Trigger:** a request moves a button in the top bar (Logs/Extras) or removes one from the centred player bar row.
- **Next time:** `top_bar` uses `Layout::right_to_left`, so source order is visual right-to-left: the Extras block goes before `panel::toggle_button` to sit on its right, and Logs goes after it to sit on its left. When removing a control from the player bar row, also update `controls_right_extent` / `bar_fit` so the centred fit stays correct.
- **Check:** commits `1240615`, `3e58c18`, `06c88a0`, `6d26b9b`; `cargo test --quiet` 146 passed; the top bar order and icon geometry were verified by code and tests, not a live screenshot because the open app was left untouched.

## 2026-12-15 — Tonebox: release build faalt op de draaiende eigen exe

- **Trigger:** `cargo build --release` stopt met `error: failed to remove file ...\target\release\tonebox.exe` (`os error 5`, toegang geweigerd) terwijl de bron wel compileert.
- **Wat er mis ging:** de oude Tonebox (pid 28888) draaide vanuit `target\release` en hield `tonebox.exe` vast; de build was niet kapot. De eerste build liep daardoor pas aan het einde van het linken vast. Een tweede build werd door de command-timeout tijdens het linken afgebroken.
- **Volgende keer:** sluit vóór `cargo build --release` eerst de draaiende Tonebox uit `target\release` (eerst `CloseMainWindow`, anders `Stop-Process`), en start de nieuwe exe pas na de build. Draai lange release builds als achtergrondtaak en poll het logbestand, niet met een vaste wachttijd.
- **Bewijs:** na sluiten van pid 28888 gaf `cargo build --release` exit 0 (3m27s), nieuwe `target/release/tonebox.exe` om 22:14; gestart als pid 2900, venster `Tonebox`, `Responding: True`; `cargo test` 146/146 groen.

## 2026-12-16 — Tonebox extension audit: repeated Spicetify patch after `spicetify apply`

- **Trigger:** a `spicetify apply` leaves Spotify's page blank with a duplicate declaration such as
  `Identifier 'spicetifyApp0' has already been declared`.
- **Next time:** inspect `%APPDATA%\Spotify\Apps\xpui\xpui-modules.js` (also
  `xpui-snapshot.js` and `xpui.js`) for more than one `spicetifyAppN=` declaration; one declaration
  plus references such as `<spicetifyApp0` is normal. A repeated patch is repaired safely with
  `spicetify restore`, `backup`, then `apply` while Spotify is closed. Check the files after every
  apply and keep a disk fault visible even when the old page still answers.
- **Check:** `scan_duplicate_apps` / `patch_problems` tests in `src/spicetify.rs`; the live
  `xpui-modules.js` on this PC has one `spicetifyApp0=` declaration; `cargo test --quiet` 150
  passed, release build exit 0, new app running as pid 50792.

## 2026-12-16 — Tonebox: hoge private commit door alle covers vooruit te laden

- **Trigger:** Tonebox' private commit groeit met tientallen MB's na het openen van lange
  playlists of een grote bibliotheek; op Windows is het grootste deel AMD-drivergeheugen voor
  covertextures (ongeveer 0,6 MB per cover, mosaic-covers gebruiken vier textures).
- **Next time:** laad covers alleen voor rijen dicht bij de viewport (`ui.clip_rect()` +
  prefetch-marge) in zowel `track_table` als de zijbalk, en houd de LRU-cache hard begrensd
  (`Images::sweep` direct na nieuwe covers, zonder wachttijd). Zet `KEEP_COVERS` niet onder het
  aantal textures dat de Home-pagina zelf tegelijk gebruikt (mosaic-cards): 64 veroorzaakte
  ontbrekende zijbalkstukjes, 120 houdt alles compleet.
- **Check:** `cargo test --quiet` 150 passed, `cargo build --release` exit 0; live gemeten op
  dezelfde reeks (vers → favorieten + scroll → Discover Weekly → Liked Songs): oud 276,2 →
  368,7 MB (+92,5 MB), nieuw 201,3 → 217,2 MB (+15,9 MB); screenshots tonen volledige covers
  en geladen rijen na scrollen.

## 2026-12-17 — Tonebox: Spicetify apply/repair after an update strands the engine

- **Trigger:** after a Tonebox update the engine shows `Spotify is still starting` / `NoPage`, and
  `Repair Spicetify` fails with an empty message (`spicetify restore failed:`), with several
  `Spotify.exe` processes left next to each other and CDP 9222 unreachable.
- **Cause:** (1) `boot_engine` started Spotify before the post-update `spicetify apply` finished, so
  Spotify loaded a page Spicetify was rewriting. (2) Tonebox ran `spicetify restore/backup/apply`
  without `-n`; Spicetify's CLI then restarts Spotify itself (visible, without Tonebox's debug
  port), next to the engine Tonebox starts again. (3) Tonebox passed `-q`; Spicetify's quiet mode
  sets `os.Stdout = nil`, discards the log and disables pterm, so even `utils.Fatal` exits 1 with
  zero bytes on both streams. (4) `run_cli_wait` set `cli_out` without waking egui, so the result
  waited for the next mouse move.
- **Next time:** keep Spicetify runs closed-Spotify with `-n`, never `-q` when the error text is
  needed (read the last ANSI-stripped line, fall back to the exit status), stop a repair chain at
  its first failed step, wait until `Spotify.exe` is gone, and request a repaint while `cli_busy`.
- **Check:** `cli_args`, `cli_failure_reason`, `update_apply_pending` tests; `cargo test` 154
  passed, installer `cargo test` 6 passed, `cargo build --release` exit 0; PR #10 fixes issue #9.
  The repaired flow was verified by code, local CLI behaviour and tests, not on a live updated PC.

## 2026-12-18 — Tonebox: right-click menu on the playing bar and coming up rows

- **Trigger:** right-click on the song in the playing bar opens nothing, or a song row in
  Tonebox ignores the right-click near its remove button.
- **Cause:** the playing bar draws its song block with bare `ui.interact` calls (no context
  menu), and a row's `resp.context_menu` only covers the row itself: child buttons on the row's
  end and the 16 px gutter swallow the click. The queue row menu also lacked `Play` and
  `Copy song link`, which song tables had.
- **Next time:** keep one `song_menu` builder for tables, queue rows and the playing bar, and
  attach it with `Response::container_context_menu` on the row or block container (a
  hover-only `ui.interact` over the block works too) so child widgets cannot swallow it. A
  temporary headless UI check with `TonApp::new` writes to the real `%APPDATA%\tonebox` log and
  cache; remove those test lines or isolate the paths before committing.
- **Check:** `cargo test` 154 passed; headless egui frames showed the menu opening on the
  playing bar (title, artists, heart, info area) and queue row body/remove strip/gutter, outside
  click closing it, and Play next / Add to queue / Copy song link acting; the menu on the Next
  in queue card opens on its visible part. Live app and Spotify were not run.

## 2026-12-18 — Tonebox 0.1.31 release: merge, bump, installer, asset check

- **Trigger:** a fix PR is approved and Merlijn asks to publish the next Tonebox release.
- **Next time:** merge the PR on GitHub, pull `main`, bump only the root `tonebox` package in
  `Cargo.toml` and `Cargo.lock`, commit `chore(release): <version>` and push; the repo has no
  `docs/release-<version>.md` for recent versions, so put the English changelog in the release
  notes. Run `build-installer.ps1` (it writes `dist\Tonebox-Setup-<version>.exe` and
  `.sha256`), then `gh release create v<version> --target main` with both files and the notes.
  Pull the tag or check `git ls-remote` locally, and download both assets with `curl` to confirm
  HTTP 200, equal size and the same SHA-256 as `dist`.
- **Check:** PR #11 merged (`c39e4dc`), `b688891` is `chore(release): 0.1.31`, `cargo test` 154
  passed, installer build exit 0, both v0.1.31 assets downloaded (HTTP 200) and the exe hash
  matched `4d63bc7d…44eb`.

## 2026-12-18 — Tonebox audit fixes: live check on the release binary without touching the install

- **Trigger:** a Tonebox change must be checked in the real app with the real Spotify engine
  while the installed version is older than `target/release/tonebox.exe`.
- **Next time:** back up `%APPDATA%\tonebox\settings.json`, set `last_version` to the build's
  version and `auto_start` as needed, start the release exe, and restore the backup afterwards.
  With an older `last_version` the start runs the real post-update `spicetify apply` path and
  closes Spotify. A hidden engine can take ~25 s to reach `player ready`; right-click checks on
  the playing bar need the engine's window rect for screen coordinates. `--screenshot` allows
  sizes below the 800x600 window minimum.
- **Check:** v0.1.31 build after the audit fixes (`7edbbd6`): 160 tests passed; startup log
  Connected + player ready; live bar menu showed Go to album and opened the album page; the
  connect card and theme origin text were checked in new 1440 px screenshots; settings restored
  (`last_version: 0.1.29`, `auto_start: false`), no Tonebox/Spotify process left.

## 2026-12-18 — Tonebox 0.1.32: Extensions page overflow at 1440 px

- **Trigger:** the Extensions page at 1440 px clips the header subtitle, cuts off the
  "Hide it again" pill and lets card text slide under the switch and Update/Remove buttons.
- **Cause:** the header's fixed `set_max_width(640.0)` inside a horizontal row made the
  ScrollArea content wider than the panel, so the wrapped pill row never wrapped and the
  cards were laid out against the wrong width. The card text column also reserved only
  `inner_w - 260` while the action pills need about 240 px plus the dot and spacing.
- **Next time:** keep the header width at `(inner_w - 96).min(640)` so the Themes pill fits,
  reserve about 290 px for the row actions, and use `horizontal_wrapped` for the title line.
  Check with `--screenshot <file> --size 1440x900 --page extensions` (set `last_version` to
  the build version first, restore settings after).
- **Check:** 0.1.32 (`b728f15`): `cargo test` 165 passed (updater download path against a
  local HTTP server, dialog-cleanup helper, layout-independent tests); release build and
  installer build exit 0; 1440 px screenshot shows the wrapped subtitle, wrapped pills and
  clear card rows; v0.1.32 assets downloaded over HTTP 200 with matching SHA-256.

## 2026-12-18 — Tonebox setup downloads: verify without the GitHub API

- **Trigger:** `shared/player_setup.rs` must fetch the latest Spicetify or Marketplace release
  and check the download before installing it.
- **Next time:** resolve the tag from `https://github.com/<owner>/<repo>/releases/latest`
  (GitHub redirects; no API rate limit), then read the published `sha256:` digest from
  `https://github.com/<owner>/<repo>/releases/expanded_assets/<tag>` and compare it with
  `Get-FileHash` before unpacking. For `SpotifySetup.exe`, use `Get-AuthenticodeSignature`
  and require `Valid` plus signer `Spotify AB`. Have each PowerShell script print
  `TONEBOX:<plain reason>` on failure, log the raw output to `%APPDATA%\tonebox\setup.log`,
  and return only the plain line to the installer.
- **Check:** the three `player_setup` scripts parsed and ran in a temp
  `LOCALAPPDATA`/`APPDATA`/`TEMP` (Spotify download + signature, Spicetify zip + hash,
  Marketplace zip + hash, bad URL gave `TONEBOX:` and exit 1); `tonebox-setup --check`
  reported the player ready; 169 tests passed.

## 2026-12-18 — Tonebox 0.1.33 release: build script outlives the sync timeout

- **Trigger:** you publish a Tonebox release and run `build-installer.ps1` (release build plus
  installer build) in a normal terminal call.
- **Next time:** run the script as a background command with its output in a log file. The
  full release build can pass the ~300 s limit of a sync call, and the killed build leaves
  the old `target/release/tonebox.exe` and installer in place. In this release the second run
  finished in about 60 s because the incremental build was already warm. After the build,
  check `dist/Tonebox-Setup-<version>.exe` and its `.sha256` from the log, then verify the
  live asset with `curl` (HTTP 200, same size and SHA-256), the release metadata and the
  exe's `FileVersion`/`ProductVersion`.
- **Check:** 0.1.33 (`b9ef858`): `cargo test` 169 passed, build script log ended with
  `BUILD_EXIT=0` and SHA-256 `7A3E83B1…0E54`; both v0.1.33 assets returned HTTP 200 with the
  same size (18,437,120 bytes) and hash; installer and app exe reported version 0.1.33; no
  AI attribution in the release body.

## 2026-12-19 — Tonebox collection Save pill: ownership and no remove path

- **Trigger:** a collection page (playlist, album or artist) shows a Save/Saved pill; an own
  playlist must not get a path that takes it out of Your Library.
- **Next time:** read `own` from the playlist page data (`src/bridge.js` playlist metadata), not
  only from the Your Library card: that card disappears once the playlist is unfollowed. Own
  playlists get a non-clickable `Saved` status in the library and only `Save` when outside; other
  people's playlists, albums and artists keep the toggle. Keep `libAdd`/`libRemove`
  membership-only (never delete a playlist), show a click at once in a pending `LibraryToggle`,
  roll back on a matching `Evt::LibraryEditFailed`, and confirm against the next `Evt::Library`.
- **Check:** `cargo test --quiet` 173 passed, including `an_own_playlist_has_no_remove_action`,
  `saving_an_own_playlist_keeps_it_and_does_not_remove_it` and
  `a_refused_library_write_rolls_back_to_the_state_spotify_still_has`; `node --check
  src/bridge.js` and `cargo check` exit 0. Not live-tested in the app.

## 2026-12-19 — Tonebox bridge: test internal Spotify calls against the real bridge.js

- **Trigger:** a feature depends on an undocumented Spicetify/Spotify internal call
  (`playlistextender`, `getAudioData`, queue internals) and live calls on the user's account are
  not allowed.
- **Next time:** keep parsing, feature detection and caching in `src/bridge.js`, run
  `node --check`, and exercise the real file in Node with a mocked `Spicetify` (primary shape,
  fallback, cache hit) before wiring the UI. Report live endpoint shape and rate limits as
  unverified. `getAudioData` returns audio-analysis data (tempo, loudness, key), not
  valence/danceability/energy, so score with labelled proxies.
- **Check:** mocked Node test printed `BRIDGE_REC_TEST_OK` (primary + fallback + audio cache),
  `node --check src/bridge.js` exit 0,   `cargo test --quiet` 203 passed, `cargo check --quiet`
  exit 0; live Spotify was not called.

## 2026-12-20 — Tonebox 0.1.34: live update-to-music measurement

- **Trigger:** an update needs to be checked live after a report of extra manual restarts, and the
  old Tonebox/Spotify engine is still running when the installer starts.
- **Next time:** back up `%APPDATA%\tonebox\settings.json`, launch the built installer with the same
  arguments as the updater (`--silent --launch` in a windowless launch), and measure from that
  launch to the new engine's first live CDP state and playback. Ignore the old engine's CDP target
  id so its page cannot count as the new start. Afterward restore the user's settings (keep the
  new `last_version`), test a real cold start and play/pause, and confirm only one Tonebox process
  and no installer/Spotify window remain.
- **Check:** 0.1.34 live update from installed 0.1.33: new version logged `player ready` 5 s after
  start, fast path skipped `spicetify apply`; CDP ready at 11.2 s and music playing at 14.1 s from
  installer launch; cold start reached player ready in 5.4 s and played in 8.9 s; `cargo test`
  206 passed, installer `cargo test` 9 passed; `settings.json` restored with `auto_start: false`.

## 2026-12-22 — Tonebox 0.1.34 release: the update click runs in the OLD version

- **Trigger:** a release fixes how Tonebox launches its downloaded setup (`--silent --launch`), and the next release must be tested by clicking **Download & Run Setup** in the previously installed version.
- **Next time:** the updater code that runs is the one in the installed old version. 0.1.33 launched the new setup with no arguments, so the new setup would open its window. Make the new setup handle the old caller (check whether its parent process is `Tonebox.exe`, then update silently and reopen) before publishing, and test the real click from the released old setup (`dist/Tonebox-Setup-<old>.exe --silent`), not from a fixed build. Turn the update check on in the UI (`Make it yours` → `Check now`) when `auto_check_updates` is false, and time the click with a script that records UTC before and after the mouse press so the start time is exact.
- **Check:** 0.1.33 → v0.1.34 live click: setup silent, new Tonebox started 4.3 s after the click, `player ready` at 9.5 s, one Tonebox process, no setup/Spotify window; installer tests 10 passed, cargo test 206 passed; both release assets HTTP 200 with matching size and SHA-256.

