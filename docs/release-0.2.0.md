## ToneBox 0.2.0 — Made For You in Your Library

### Find and keep your playlists in the ordinary sidebar
- Discover Weekly starts as a clearly marked, removable Spotify shortcut. The Made For You hub brings together Release Radar, Daily Mixes and other Spotify-generated playlists without guessing someone else's playlist ID.
- Add a real Spotify playlist share link or URI to Your Library, then use the regular Playlists filter, A–Z/recents/creator sorting and Pin/Unpin menu. The expanded and compact sidebar share the same order. Local links stay after unpinning, and the same Spotify playlist ID never produces a second row when it is also in the saved library.
- Local pins and links are retained on this device for the identified Spotify account. An existing local pin list is assigned to the first established Spotify identity. Nothing is written to Spotify merely by adding or pinning a local link. An account switch resets the live list.
- Spotify remains the authority for access to real playlist metadata and tracks. When it cannot provide the track list, ToneBox retains available metadata, explains the limitation and offers Open playlist on Spotify rather than an invented empty playlist. The browser may use a different Spotify login. No hidden alternative endpoint or additional Spotify permission is introduced.
- Load more library items or refresh explicitly. A bookmarked URI is not a frozen weekly snapshot; reopening after fifteen minutes checks the provider again. Rate-limited account reads respect Retry-After.

### Compatibility and verification
- Keeps the native Windows titlebar fixes, marketplace themes, custom CSS stylesheets (#15), Discord presence and current shared listen links from main.
- 287 Rust player tests passed, including actual native sidebar clicks at 800, 1280 and 1920 px in both expanded and compact modes. 23 JavaScript bridge/track-link checks passed, including simulated account changes, metadata-only responses, 403/404/429 and linked-account isolation. Tests use fictional data without a real listening account or playback.
- Windows users receive the standard optimized per-user setup with a SHA-256 companion. Linux remains available from the tagged source using install-linux.sh.

See [the workflow guide](personal-playlists.md) for the distinction between an official Spotify shortcut and an actual linked playlist.
