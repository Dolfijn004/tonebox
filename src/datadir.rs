//! Where Tonebox keeps its settings, logs, caches and handoff files.
//!
//! Without `TONEBOX_DATA_DIR`, the paths are the same as upstream: `%APPDATA%\tonebox` for
//! settings and logs, `%LOCALAPPDATA%\tonebox` for caches, and `%LOCALAPPDATA%\tonebox\link-runtime`
//! for shared links. With `TONEBOX_DATA_DIR` set, everything lives below that one folder instead,
//! and the app runs in an isolated dev mode (see `isolated`). The fork's `run-dev.cmd` sets it to
//! `<repo>\dev-data`, so the normal Tonebox and its data stay untouched.

use std::path::PathBuf;

/// The folder named by `TONEBOX_DATA_DIR`, if it is set and not empty.
pub fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os("TONEBOX_DATA_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// True when this process runs from its own data folder (the local dev build).
pub fn isolated() -> bool {
    data_dir_override().is_some()
}

/// Settings, custom.css/js, AGENTS.md, logs, crash log and log-reporter.json.
pub fn config_dir() -> PathBuf {
    data_dir_override().unwrap_or_else(|| dirs::config_dir().unwrap_or_default().join("tonebox"))
}

/// Files Tonebox rebuilds by itself: session.json, covers, wordlyrics and update downloads.
pub fn cache_dir() -> PathBuf {
    match data_dir_override() {
        Some(base) => base.join("cache"),
        None => dirs::cache_dir().unwrap_or_default().join("tonebox"),
    }
}

/// Where the shared-link handoff between Tonebox processes lives. A dev build gets its own
/// folder, so it can never hand a link to (or take one from) the normal app.
pub fn link_runtime_dir() -> Option<PathBuf> {
    match data_dir_override() {
        Some(base) => Some(base.join("link-runtime")),
        None => dirs::data_local_dir().map(|base| base.join("tonebox").join("link-runtime")),
    }
}
