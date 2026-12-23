# Local dev setup (fork)

This fork can run alongside the normal installed Tonebox without touching its data, its single-instance
lock, or its Spotify engine.

## Paths

| What | Normal build | Dev build (`TONEBOX_DATA_DIR` set) |
| --- | --- | --- |
| Settings, `custom.css`, `custom.js`, `AGENTS.md`, `equalizer.json`, logs, `log-reporter.json` | `%APPDATA%\tonebox` | `%TONEBOX_DATA_DIR%` (e.g. `<repo>\dev-data`) |
| `session.json`, covers, wordlyrics, update downloads | `%LOCALAPPDATA%\tonebox` | `%TONEBOX_DATA_DIR%\cache` |
| Shared-link handoff | `%LOCALAPPDATA%\tonebox\link-runtime` | `%TONEBOX_DATA_DIR%\link-runtime` |
| `setup.log` | `%APPDATA%\tonebox\setup.log` | `%TONEBOX_DATA_DIR%\setup.log` |

Without `TONEBOX_DATA_DIR`, every path and behavior is the same as upstream.

## Single instance

- Normal build: named mutex `Local\ToneboxSingleInstance` (unchanged).
- Dev build: `Local\ToneboxSingleInstance-<hash of TONEBOX_DATA_DIR>`. It only blocks a second copy
  with the same data folder. It does not focus another Tonebox window.

## Engine and bridge

When `TONEBOX_DATA_DIR` is set, the dev build is deliberately UI-only:

- No Spotify engine start (`boot_engine`, `start_spotify`, engine start/recovery/restart).
- No engine stop (`engine::quit`, `engine::stop_unconnected`), no closing of orphaned engines.
- No watchdog, no window hiding/showing/parking, no lean mode or memory trimming.
- No bridge connection to port 9222 (`Bridge::start_isolated`), so it cannot send commands to a
  running normal Tonebox engine or Spotify.
- No player setup, no Spicetify commands, and no update installer launch.

This keeps a running normal Tonebox and Spotify fully untouched. The dev build cannot play music
through Spotify in this mode; the normal app remains the way to test live playback.

## Commands

```bat
run-dev.cmd                           :: build if needed, then start with dev-data
run-dev.cmd --screenshot shot.png     :: screenshot mode, data stays in dev-data
```

The script sets `TONEBOX_DATA_DIR=<repo>\dev-data`, creates that folder and runs
`target\release\tonebox.exe`.
