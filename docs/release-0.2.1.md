## ToneBox 0.2.1 — Personal playlists and a cleaner, quieter player

### Your real playlists, without repeated setup
- On startup the existing signed-in Spotify client supplies the real library rows. The first page is available immediately, with subsequent pages loaded incrementally in the background. Recent playlist contexts are included when the client actually provides them. No track requests are made for each playlist during discovery.
- Existing playlist rows open directly; matching URIs are deduplicated and separate identical-title lists have visible identifiers. The linked Discover Weekly replaces the generic shortcut rather than creating a duplicate. Existing pins, sort and manually linked playlists stay intact.
- A generic Discover Weekly source can still be chosen once when Spotify has not exposed the real URI or multiple matches are ambiguous. Explicitly opened recent-only playlists can be remembered locally. No invented playlist or automatic Spotify library changes.
- Linked Discover Weekly temporarily caches up to 100 real track metadata rows in memory for 15 minutes; account switches, logout, reconnect and restart discard that transient state. Spotify remains the authority for access and playback. The initial local 0.2.1 candidate displayed a genuine linked Discover Weekly list on a real Free account; the new discovery and menu refinements are being checked in a separate combined test build. Individual unavailable playlists keep an explicit Spotify fallback. No guarantee that every playlist can be read on Free.

### Cleaner menus and Windows background tasks
- Fixes a startup recovery gap reported in #16: the existing Spotify bridge worker retries temporary first-page library failures and delayed account identity with bounded backoff, without a new process or pop-up. Account changes discard stale responses; denial and rate-limit responses do not trigger automatic retries.
- Open on Spotify and Pin/Unpin now live in the playlist's right-click or More menu; a visible fallback remains only when track access fails.
- Context menus use small native theme-aware icons. Menu-only Alt+P pins/unpins, Alt+O opens the official playlist link, and Alt+C copies it. Destructive actions have no accelerator.
- Noninteractive Windows helper processes use a shared no-console launcher. Explicit links open the registered browser without a command shell. Native console probes verify the child is invisible; the original reported laptop flash was not independently traced.

The prior Windows titlebar fixes, marketplace themes, custom stylesheets, Discord presence and shared listening links are retained. The [playlist workflow guide](personal-playlists.md) explains the access limitations. Windows gets an optimized per-user setup with its SHA-256 companion when published; Linux remains available from source.
