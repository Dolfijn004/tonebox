# ToneBox Spotify feature and QoL audit — 19 December 2026

Second audit for **GekkeTovie** / `GekkeTovie/tonebox`. This report looks **beyond the 35 gaps** already listed in `docs/architectuur-en-spotify-gaten-20261218.md`. It checks what Spotify desktop users expect, what ToneBox still misses, and which gaps Spotify's API or rules truly block.

Everything in this report is based on source reading, the working tree on 19 December 2026, and public documentation / reverse-engineered endpoint notes. No Spotify-mutating action was pressed. No live click test was done for this audit.

## 1. What changed since the 18 December report

The 19 December wave closed or changed several old rows. They are **not** counted again as new gaps here.

| Old ID | Old report finding | Current state after 19 Dec wave |
| --- | --- | --- |
| C4 | No library sort control | **Present** (`src/app/library.rs:46` `library_rows`, menu at `:124`) |
| C5 | No pin/unpin action | **Partial**: local pin/unpin in `settings.lib_pinned`; not synced to Spotify (`src/app/library.rs:220`) |
| C7 | New playlist has no name prompt / create button | **Present**: create button + name dialog (`src/app/library.rs:90`, `src/app/dialogs.rs:155`) |
| C15 | No playlist duplicate | **Present** on the playlist page menu (`src/app/collection.rs:150`, `src/bridge.js:367`); not yet on library row menu |
| E5 | No search/filter inside a playlist | **Present** for playlist/album/Liked Songs (`src/app/collection.rs:193`); client-side over loaded tracks |
| D3 | No right-click on album/artist/playlist cards | **Present** via shared `card_menu` (`src/app.rs:2320`, `src/app/home.rs:160`) |
| D5 | Only copy-link share | **Partial**: Share submenu now has Copy link + Copy embed code for cards and songs (`src/app.rs:116`, `:2435`); no OS share sheet / QR |
| C21 | Home chips ignore clicks | **Partial**: All / Music / Podcasts filter cards now (`src/app/home.rs:31`); Home is still built from Your Library only |
| Right-click on playing bar | Reported missing on "Pressure" (MIESS) | **Present in source and frame test** (`src/app/player_bar.rs:579`, commit `0faf322`); old installed v0.1.29 does not contain it |

Other fixes already in the tree: helper version matches Rust (`src/bridge.rs` helper test), title/meta overlap and own-playlist Saved pill from the 18 Dec round remain fixed. In the later 19 Dec wave the playlist recommendation section shipped with pure scoring tests, a frame/click test and a mocked bridge parser test; queue drag reorder/clear (old B6/B7) shipped with frame tests; playlist/album/Liked Songs sorting and album/artist page menus shipped with unit tests. Old gaps still open from the 18 Dec report include playlist drag reorder (C14), playlist details/collab (C10/C16), larger paging/caps (C25), podcast search/show pages (E3/F1), full search paging (E4), downloads/offline (G1/G2), autoplay (I5), profile (I6), other settings (I7), notifications (I8), friends/Jam (K1/K2), radio (L1), and general multi-select (L2).

## 2. API and metadata reality check

This table decides the "API limit / honesty note" column in the matrix. Several Trusted-Web-API features are simply closed to new apps, while Spotify's own hidden web player still exposes internal interfaces through Spicetify. Internal interfaces are undocumented and can change or throttle (`429`).

| Capability | What is actually reachable from ToneBox now | Limit / honesty note | Source |
| --- | --- | --- | --- |
| Playlist metadata, tracks, artist, album, search | Spicetify `Platform.PlaylistAPI`, `LibraryAPI`, `GraphQL.Request` persisted queries (`getAlbum`, `queryArtistOverview`, `searchModalResults`) | Internal/undocumented. ToneBox caps library 300, Liked Songs 1000, playlist 1000, search 30, recent 50, queue 40 (`src/bridge.js:6-33`, `:75-200`). | `src/bridge.js` |
| Recommended songs under a playlist | `POST https://spclient.wg.spotify.com/playlistextender/extendp/` with JSON `{playlistURI, trackSkipIDs, numResults}` through `Spicetify.CosmosAsync` | This is Spotify's own "recommended songs under playlist" service, but it is **not a documented Web API endpoint**. Response shape is not documented; parser must be defensive. It uses Spotify's own playlist model, which covers genre/tempo/feel implicitly. `numResults` and `trackSkipIDs` are from reverse-engineered client code. | [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py), [SpotAPI recommendation docs](https://deepwiki.com/Aran404/SpotAPI/8.3-playlist-operations) |
| Radio / similar queue | `https://spclient.wg.spotify.com/inspiredby-mix/v2/seed_to_playlist/{seed}?response-format=json` | Internal endpoint used by librespot for track radio; no public guarantee, seed support depends on seed type. | [librespot spclient.rs](https://github.com/librespot-org/librespot/blob/dev/core/src/spclient.rs), [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py) |
| Audio tempo, key, loudness | `Spicetify.getAudioData(uri)` → `spclient.wg.spotify.com/audio-attributes/v1/audio-analysis/{id}?format=json` | Unauthenticated internal audio analysis. Gives `track.tempo`, `tempo_confidence`, `key`, `mode`, `loudness`, sections/beats. **No valence / danceability / energy field**; energy/mood must be honest proxies (loudness → energy, major/minor → brightness). Not every track has data. One request per track; must sample and cache. | [Spicetify getAudioData docs](https://spicetify.app/docs/development/api-wrapper/functions/get-audio-data), [Spicetify helpers.js](https://github.com/spicetify/cli/blob/main/src/jsHelper/spicetifyWrapper/helpers.js) |
| Web API `/recommendations`, `/audio-features`, `/audio-analysis`, `/artists/{id}/related-artists` | Closed to new Web API apps since 27 Nov 2024; existing extended-mode apps unaffected | ToneBox has **no OAuth Web API app** and should not depend on these. New apps receive 403/restricted. Do not promise feature values from these endpoints. | [Spotify Web API change notice](https://developer.spotify.com/blog/2024-11-27-changes-to-the-web-api), [Get Recommendations ref](https://developer.spotify.com/documentation/web-api/reference/get-recommendations), [Audio Features ref](https://developer.spotify.com/documentation/web-api/reference/get-audio-features) |
| `CosmosAsync` for internal / Web API URLs | Works in the hidden page with the user token | Undocumented wrapper; can return `429`; Spotify changes internal responses without notice. Use feature detection, try/catch, timeouts, caching. | [Spicetify CosmosAsync docs](http://spicetify.co/docs/development/api-wrapper/methods/cosmos-async), [429 issue](https://github.com/spicetify/cli/issues/3670) |
| Genres / mood / "vibe" per track | No track-object genre field in the platform playlist data; artist GraphQL overview used by ToneBox shows profile, stats and discography, not a clean genre list | Genre fit must come from Spotify's recommendation service or be inferred from artists/albums. Label metadata fallback as lower confidence; do not pretend a genre label exists. | `src/bridge.js:109-160` |
| Downloads / offline mode / local files / Canvas / video | No public API to start downloads, toggle offline, import local files, or fetch Canvas/video | Desktop Spotify Premium and DRM control these. Internal endpoints are undocumented and not safe to build a promise on. Mark as API-limited/out of scope unless tested carefully. | [Spotify Web API reference](https://developer.spotify.com/documentation/web-api/), ToneBox `AGENTS.md` |
| Ads | Spotify plays ads on free accounts; ToneBox leaves them alone | Blocking/skipping ads is forbidden by `AGENTS.md` and Spotify's terms. This is not a gap to implement. | `AGENTS.md` |
| Playback speed, skip silence, smart shuffle, private session, account editing | No documented `PlayerAPI` method or stable prefs key in ToneBox today | Treat as unverified/API-limited until a readable endpoint and safe test exist. Do not ship a button that only looks real. | `src/bridge.js:296-387` |

### 2.1 Recommendation design notes for this round

The planned "Recommended for this playlist" section uses this chain:

1. **Primary source**: call `playlistextender/extendp` for the playlist URI with `numResults: 20`, parse several possible response envelopes (`tracks`, `recommendedTracks`, `recommendations`, `items`, `results`) defensively, and normalise track fields. Filter out tracks already in the playlist.
2. **Fallback source**: if the primary service fails or returns no usable tracks, fetch top tracks of up to three artists already in the playlist via the existing `artist(uri)` GraphQL loader (`src/bridge.js:126`). This keeps the section useful and truthful even without the internal endpoint.
3. **Explainable score (Rust, pure and testable)**:
   - + base score for Spotify's playlist-specific recommendation (or a lower base for artist fallback);
   - + artist affinity when the candidate artist is already in the playlist;
   - + tempo fit, energy fit and mood/brightness fit when both sides have audio analysis;
   - + song-length fit against the playlist average;
   - cap at 8 suggestions, at most 2 per primary artist, sorted by score.
4. **Reasons shown per row**: short phrases such as "More from MIESS, already in this playlist", "Tempo close to the playlist (~124 BPM)", "Similar energy to the playlist", "Similar mood/brightness (major/minor key)", "Song length close to the playlist average", or "Spotify recommends it for this playlist". Every row gets at least one reason.
5. **Reliability label in the section header**:
   - **with audio**: at least two analysed playlist tracks and analysed candidates; "Based on tempo, energy and mood from Spotify's audio analysis, plus artists in this playlist."
   - **without audio**: "Spotify's playlist suggestions, ranked by artists and song length. Tempo and mood were not available, so those are estimated." or the artist-fallback wording.
   - Tempo is real audio-analysis tempo; **energy is a loudness proxy** and **mood is a major/minor-key proxy**, not Spotify's deprecated valence/danceability values. Not all tracks have analysis; coverage is reported honestly in tests/UI.
6. **Performance and caching**: send only up to 4 sampled playlist track URIs and top 3 artist URIs to the engine; analyse audio for the sample plus at most 8 candidates with timeouts and small concurrency; cache audio results in the page (`Map`) and cache the finished suggestion set per playlist fingerprint in ToneBox. A changed track list (after add/remove) changes the fingerprint and refreshes the section. Scoring itself is O(n) over the playlist once; no per-frame requests.
7. **Actions**: "Add to queue" sends the existing `queue` command; "Add to playlist" uses existing `addTo` (check duplicates prompt preserved) for the current editable playlist, or the editable-playlists submenu for other playlists; new playlist naming uses the existing `self.new_playlist` dialog.

## 3. New gap matrix (beyond the old 35)

Status values: **Present**, **Partial**, **Missing**. Priority: P1 daily-use or parity blocker, P2 useful next, P3 later/niche. Effort: S small (hours), M medium (a day or more), L large subsystem. Rows about old IDs are explicitly marked and are not counted as new gaps.

| ID | Area | Function | Where in Spotify | ToneBox status | Priority | Effort | Needed data or API | Source/evidence | API limit / honesty note |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| N01 | Playlist | Recommended songs under a playlist based on the playlist's genre/tempo/feel | Playlist page bottom "Recommended" | Partial | P1 | M | `playlistextender/extendp`, fallback artist top tracks, `getAudioData` | design notes §2.1; `src/bridge.js`; [SpotAPI](https://deepwiki.com/Aran404/SpotAPI/8.3-playlist-operations) | Internal endpoint; response undocumented; audio features partial and proxy only |
| N02 | Playlist | Short visible reason per recommendation | Recommendation row | Partial | P1 | S | Candidate metadata + playlist aggregates + optional audio analysis | design notes §2.1 | Reason is heuristic; no direct genre label from track API |
| N03 | Playlist | Add recommended song to this playlist | Recommendation row / playlist menu | Partial | P1 | S | Existing `PlaylistAPI.add` via `addTo` | `src/app.rs:1138`, `src/bridge.js:339` | Needs own or collaborative edit rights |
| N04 | Playlist | Add recommended song to queue | Recommendation row | Partial | P1 | S | Existing `addToQueue` command | `src/bridge.js:313` | Works through Spotify engine; queue cap old C25 applies to display |
| N05 | Playlist | Refresh / dismiss / "not interested" suggestions | Playlist recommendations menu | Missing | P2 | M | `trackSkipIDs` for refresh; no documented feedback endpoint | SpotAPI request shape; `src/bridge.js` | No official dismiss/feedback API; local dismiss/refresh only honest |
| N06 | Playlist | Add all recommendations at once | Recommendation section menu | Missing | P3 | S | Batched `addTo` in chunks; duplicate filtering | `src/bridge.js:339`, `src/app/collection.rs:150` | Easy client-side; respect Spotify batch limits |
| N07 | Playlist | Sort playlist tracks (title, artist, album, date added, duration, asc/desc) | Playlist header / column headers | Partial | P2 | M | Client-side sort over loaded tracks; full paging needed for >1000 | `src/app/collection.rs` sorting menu + `sort_collection_tracks` | Sort menu shipped this round; client-side only and old C25 cap still limits large playlists |
| N08 | Playlist | Sort/filter Liked Songs and albums the same way | Liked Songs / album page | Partial | P2 | S | Client-side sort; filter already exists | `src/app/collection.rs` filter + sort menu | Filter and sort menu now present; 1000-row cap old C25 still limits exact sorting |
| N09 | Playlist | Hide / unhide a song in a playlist | Playlist row context menu | Missing | P3 | M | Internal playlist row visibility mutation | `src/app.rs:2398` menu; no bridge op | Undocumented/internal; unverified; risky write |
| N10 | Playlist | Show follower count, total play count, last updated | Playlist header/meta | Missing | P3 | S | Playlist metadata / GraphQL playlist fields | `src/bridge.js:109` `playlist()` | Field names vary by client version; read-only, low risk |
| N11 | Playlist | Playlist radio from this playlist | Playlist header `•••` / context menu | Missing | P2 | M | `inspiredby-mix/v2/seed_to_playlist/{playlist}` or playlist recs as context | [librespot spclient](https://github.com/librespot-org/librespot/blob/dev/core/src/spclient.rs) | Internal; seed support for playlist not verified |
| N12 | Playlist | Smart Shuffle / Enhance playlist | Playlist shuffle toggle | Missing | P2 | L | Internal PlayerAPI Smart Shuffle state | `src/bridge.js:310` `shuffle` only toggles on/off | Undocumented; risky; no documented API |
| N13 | Playlist | More like this / similar playlists | Playlist page / context menu | Missing | P3 | M | Spotify internal browse/recommendations | no current bridge call | Internal; no public endpoint |
| N14 | Playlist | Drag reorder tracks inside playlist | Playlist row drag handle | Missing (old C14) | P1 | L | Playlist row revision move mutation | old report C14; no bridge op | Reference old gap; lossless move mutation unverified earlier |
| N15 | Playlist | Multi-select tracks / range selection and bulk actions | Ctrl/Shift click rows | Missing (old L2) | P2 | M | Local selection state; existing batch ops | `src/app.rs:445` placeholder field; `src/app/collection.rs:359` | Reference old L2; not counted as new |
| N16 | Playlist | Edit playlist description and cover | Playlist page `•••` | Missing (old C10) | P2 | M | `PlaylistAPI.updateDetails`, image upload | old report C10; `src/bridge.js:327` rename only | Reference old gap; cover upload endpoint extra work |
| N17 | Radio | Track radio from a song | Song context menu | Missing | P2 | M | `inspiredby-mix/v2/seed_to_playlist/{spotify:track:...}` | [librespot `get_radio_for_track`](https://github.com/librespot-org/librespot/blob/dev/core/src/spclient.rs) | Internal, undocumented; play returned context/playlist |
| N18 | Radio | Artist radio from an artist | Artist page `•••` | Missing | P2 | M | Same seed endpoint with artist URI | SpotAPI routes / librespot | Seed type not fully verified |
| N19 | Radio | Album radio | Album page `•••` | Missing | P3 | M | Same seed endpoint with album URI | SpotAPI routes | Seed type unverified; do not ship without test |
| N20 | Radio | Smart Shuffle autoplay extras | Shuffle state + queue | Missing | P2 | L | Internal Smart Shuffle / recommendations queue injection | `src/bridge.js:270-326` | Undocumented; overlaps old I5 autoplay |
| N21 | Recommendations | Discover Weekly / Release Radar / Daily Mixes as browsable pages | Home / Search | Partial | P2 | M | Library cards exist if followed; editorial browse loader absent | `src/bridge.js:100` library; old C21/C22 | Only playlists already in library; no editorial feed API |
| N22 | Recommendations | New releases from followed artists | Home / "New releases" shelf | Missing | P2 | M | Followed artist list + `artist()` discography/GraphQL release data | `src/bridge.js:126`; `docs/EXTENSIONS-PARITY.md:66` | No official release feed; fan-out per artist, cache needed |
| N23 | Recommendations | "More by artist" / similar albums on album page | Album page | Missing | P2 | S | `artist(uri)` already returns related releases | `src/bridge.js:126-160`; `src/app/collection.rs:219` | No public related-albums endpoint; reuse artist data |
| N24 | Recommendations | Recommendation feedback / taste profile controls | Home / recommendations | Missing | P3 | M | No documented feedback endpoint; local "not interested" only | none in bridge | API-limited; do not fake Spotify taste edits |
| N25 | Recommendations | Radio-style endless queue after context ends | Autoplay/queue | Missing | P2 | M | Internal autoplay context endpoint (`get_autoplay_context` in librespot) | [librespot spclient deepwiki](https://deepwiki.com/librespot-org/librespot/7.2-spclient-api) | Overlaps old I5; internal API unstable |
| N26 | Search | Search suggestions / autocomplete while typing | Search bar dropdown | Missing | P2 | S | Extra GraphQL search while typing or internal suggest endpoint | `src/app.rs:1650`; `src/bridge.js:162` | Debounced extra requests; no public autocomplete endpoint |
| N27 | Search | Recent search history with clear | Search page | Missing | P2 | S | Local settings list; optionally SearchAPI history | `src/app.rs` search fields | Local storage is safe; Spotify history sync undocumented |
| N28 | Search | Filters/sort within results (duration, year, explicit) | Search result filters | Missing | P3 | M | Client-side filter of loaded result items | `src/app/collection.rs:349` | Only top 30 loaded (old E4); needs paging first |
| N29 | Search | Search users / profiles | Search | Missing | P3 | S | `searchModalResults` may include user items; currently ignored | `src/bridge.js:173-192` | Field availability per Spotify version uncertain |
| N30 | Search | Search by lyrics | Search page | Missing | P3 | L | External lyrics search service; no Spotify API | none | No Spotify lyrics search API; external/privacy cost |
| N31 | Search | Play all / shuffle top search results | Search result header | Missing | P2 | S | `play()` with search context/URIs; paging needed for full set | `src/bridge.js:286`, `:280` | Only loaded 30 results; clear wording needed |
| N32 | Search | Recent searches in top bar before typing | Search field focus | Missing | P3 | S | Local history | `src/app.rs:1650` | Local UI; low risk |
| N33 | Library | Pin/unpin synced with Spotify account | Library row menu | Partial | P2 | S | Local `lib_pinned` works; write-back API unverified | `src/app/library.rs:220`; `src/app.rs:201` | Local-only pins are honest; Spotify sync undocumented |
| N34 | Library | Sort direction toggle and manual pin ordering | Library sort menu | Partial | P3 | S | Local settings sort + pinned list order | `src/app/library.rs:46` | Local only; no API needed |
| N35 | Library | Liked Songs sorting/filtering beyond current filter | Liked Songs page | Partial | P2 | S | Client-side sort over loaded tracks | `src/app/collection.rs:193` | Filter present; sort absent; old C25 cap |
| N36 | Library | Your Episodes / saved shows collection management | Library / Your Episodes | Missing | P2 | M | LibraryAPI item types + episode GraphQL loader | `src/bridge.js:100-107` lists library cards only | Episode list endpoints need verification |
| N37 | Library | Duplicate playlist from library row menu | Library row context menu | Missing | P3 | S | Existing `duplicatePlaylist` bridge op | `src/app/library.rs:210`; `src/app/collection.rs:150` | Wiring only; share one helper |
| N38 | Library | Import/export playlist file (M3U/CSV) | Library / playlist menu | Missing | P3 | M | Client-side file read/write + `newPlaylist`/`addTo` | `src/bridge.js:360`, `:339` | Local QoL; Spotify desktop does not expose import/export directly |
| N39 | Library | Library bulk actions beyond old L2 scope | Library selection toolbar | Missing (old L2) | P2 | M | Existing library ops; multi-select UI | old report L2; `src/bridge.js:358` | Reference old gap; no new count |
| N40 | Queue | Remove from queue inside song context menu | Queue row right-click | Missing | P2 | S | Existing `queueRemove` command | `src/app.rs:2398`, `:2536`; `src/bridge.js:323` | Easy wiring; keep hover X as well |
| N41 | Queue | Queue search/filter | Queue panel | Missing | P3 | S | Client-side over loaded queue | `src/app.rs:2482` | Queue cap 40 old C25 |
| N42 | Queue | Queue count and total duration summary | Queue panel header | Missing | P3 | S | Local queue vector | `src/app.rs:2482` | Local only |
| N43 | Queue | Clear recently played history | Queue → Recently played | Missing | P3 | M | No documented clear; local hide only | `src/bridge.js:253`; `src/app.rs:2486` | API-limited; local hide is honest |
| N44 | Queue | Save queue as a playlist | Queue menu | Missing | P3 | M | `newPlaylist` with up to loaded 40 queue URIs | `src/bridge.js:360`, `:270` | Only visible queue items; cap old C25 |
| N45 | Queue | Add whole album/playlist to queue from header | Album/playlist header | Missing | P2 | M | `addToQueue` accepts array; batch long contexts | `src/bridge.js:313`; `src/app/collection.rs:76` | Existing API; memory/time for huge contexts |
| N46 | Queue | Play next for multiple selected tracks | Selection toolbar / context menu | Missing | P2 | M | Multiple `insertIntoQueue` items | `src/bridge.js:315` | Depends on selection old L2 |
| N47 | Queue | "Next in queue" preview list (more than one) | Now Playing panel | Partial | P3 | M | Existing queue data polled every 15 s | `src/app.rs:2286`; `src/bridge.js:270` | One card now; queue cap 40 |
| N48 | Queue | Add episode to queue | Episode context menu | Missing | P3 | M | Episode loader first (old F1); `addToQueue` accepts episode URI | `src/bridge.js:313` | Blocked partly by podcast UI old F1 |
| N49 | Playback | Fullscreen Now Playing without extension gate | Player bar / top bar | Partial | P2 | S | Native fullscreen module exists; gate is in UI | `src/app.rs:633`; `src/fullscreen.rs`; `docs/EXTENSIONS-PARITY.md` | Product choice, not API limit; small UI unlock |
| N50 | Playback | "Playing from" context indicator / open source playlist/album | Player bar / Now Playing | Partial | P2 | S | `PlayerState.ctx` already read from Spotify | `src/bridge.js:86`; `src/app/player_bar.rs` | Local UI; can link to loaded page |
| N51 | Playback | Jump back / recent contexts navigation | Player bar | Missing | P3 | M | PlayHistoryAPI read + `play()` context; no skip-back stack | `src/bridge.js:253`, `:280` | Spotify has history; Tonebox does not track contexts |
| N52 | Playback | Crossfade, normalization, quality controls | Settings | Present | P2 | S | Spotify `prefs` file via audio settings; restart needed | `src/app/audio.rs`; `docs/EXTENSIONS-PARITY.md:93` | Requires Spotify restart; no live audio-stream API |
| N53 | Playback | Six-band equaliser + own presets | Settings / Make it yours | Present | P2 | S | `prefs` + `equalizer.json`; restart needed | `src/app/equalizer.rs`; `docs/EXTENSIONS-PARITY.md:93` | Restart limitation; not real-time |
| N54 | Playback | Playback speed / skip silence / volume boost | Podcasts / books | Missing | P3 | L | Not exposed by `PlayerAPI`; needs audio stream control | `src/bridge.js:296-326`; old F2 | API/architecture limited; old F2 covers speed |
| N55 | Playback | Shuffle by album / alternate shuffle modes | Shuffle controls | Missing | P3 | M | Only boolean `toggleShuffle` known | `src/bridge.js:310` | Undocumented/unverified; no fake option |
| N56 | Playback | Device list, Cast badges, transfer playback | Player bar device menu | Present | P2 | S | `ConnectAPI`, `ConnectTransferAPI` | `src/bridge.js:214-251`; `src/app/player_bar.rs` | Free accounts may be refused; Tonebox shows Spotify error |
| N57 | Playback | Per-device volume / device groups | Device menu | Missing | P3 | M | Connect state may expose volumes; no stable helper | `src/bridge.js:214` | Internal, unstable; optional later |
| N58 | Playback | Listen Along / follow a friend's playback | Social / player | Missing | P3 | L | Internal social Connect endpoints | none in bridge | No public API; API-limited (see old K1/K2 for social) |
| N59 | Playback | Output device picker | Settings / player | Missing | P3 | M | OS audio endpoint; not in Spicetify PlayerAPI | none | Out of scope/OS-level; not a Spotify Web API feature |
| N60 | Playback | Show live tempo/key/loudness stats for current song | Song info / Now Playing | Missing | P3 | M | `Spicetify.getAudioData(uri)` cached | [Spicetify getAudioData](https://spicetify.app/docs/development/api-wrapper/functions/get-audio-data) | Audio analysis coverage partial; heuristic labels required; old extension parity skips Song Stats |
| N61 | Sorting | Click-to-sort track table columns with arrow | Playlist/album/Liked Songs headers | Partial | P2 | M | Client-side sort on loaded tracks | `src/app/collection.rs` sort menu/helper; columns still static | Sort menu shipped; clicking column headers directly and full paging (old C25) remain open |
| N62 | Sorting | Filter by liked, explicit, duration range | Track list filter bar | Missing | P3 | M | Liked state from Liked Songs page; local metadata | `src/app/collection.rs:193` | Liked membership only fully known after Liked Songs load |
| N63 | Sorting | Column chooser / compact density / column resize | Track table header | Missing | P3 | M | Local layout state; widths manual | `src/app/collection.rs:268` | Local UI only; design care needed |
| N64 | Sorting | Narrow table columns threshold polish | Track table width | Partial | P2 | S | Local width thresholds | `src/app/collection.rs:268` (`640`/`900`) | Known live defect old report #3; album column hides at ~580 centre |
| N65 | Sorting | Jump to letter / type-ahead in long lists | Library / playlist | Missing | P3 | S | Client-side list only | `src/app/library.rs`; `src/app/collection.rs` | Needs full list old C25 for large accounts |
| N66 | Sorting | Remember scroll and selection per page | All pages | Partial | P3 | S | egui scroll state/route state | `src/app/collection.rs:31` id salts | Verify per-page scroll persistence; selection resets on route changes |
| N67 | Lyrics | Karaoke word-by-word timing built in | Lyrics page / pop-out | Partial | P2 | M | Third-party Better Lyrics/Karalyr + cache | `src/wordlyrics.rs`; `docs/EXTENSIONS-PARITY.md:59` | Spotify syllables empty so far; external services may fail |
| N68 | Lyrics | Translation / bilingual lyrics | Lyrics page | Missing | P3 | L | External translation API; no Spotify translation endpoint | `src/app/lyrics.rs` | No Spotify API; network/privacy cost |
| N69 | Lyrics | Manual offset / fine sync slider | Lyrics page | Missing | P3 | S | Local timing offset applied to lines | `src/app/lyrics.rs`; `src/lyrics_view.rs` | Local UI; Spotify timing cannot be edited server-side |
| N70 | Lyrics | Font size, line spacing, background controls | Lyrics page / pop-out | Partial | P3 | S | Style follows theme/appearance; no dedicated sliders | `src/app/lyrics.rs:85` `lyrics_style` | Local UI; theme zoom exists |
| N71 | Lyrics | Inline lyrics in Now Playing right panel | Right panel | Missing | P3 | M | Reuse lyrics service + polling | `src/app.rs:2198` right panel | Extra polling; layout space limited |
| N72 | Lyrics | Copy/share lyric snippet | Lyrics page | Missing | P3 | S | Clipboard / embed text | `src/app/lyrics.rs` | Local; respect lyric copyright when sharing |
| N73 | Lyrics | Fullscreen lyrics / theatre mode | Lyrics page | Partial | P3 | M | Lyrics page + pop-out; fullscreen module exists | `src/app/lyrics.rs:240`; `src/fullscreen.rs` | Native fullscreen still extension-gated per N49 |
| N74 | Lyrics | Lyrics search / browse without playing | Search | Missing | P3 | M | Lyrics API requires a track; no public lyrics search | `src/bridge.js:195` | API-limited |
| N75 | Lyrics | Offline cache of line lyrics | Lyrics page | Partial | P3 | M | Word timing has disk cache; line lyrics are refetched | `src/wordlyrics.rs`; `src/bridge.js:195` | Local cache possible; respect Spotify terms |
| N76 | Drag & drop | Drag song row onto queue panel to queue/play next | Queue drop zone | Missing | P2 | M | Existing `DragSongs` payload + queue/playNext cmds | `src/app/collection.rs:296`; `src/app.rs:2482` | Local UI; drop target logic |
| N77 | Drag & drop | Drag song row to Liked Songs to like | Sidebar Liked Songs target | Missing | P2 | M | Existing `DragSongs` + `libAdd` | `src/app/library.rs:76`; `src/bridge.js:358` | Needs clear hover affordance and rollback |
| N78 | Drag & drop | Drag queue row to playlist | Queue row drag | Present | P2 | S | `DragSongs` payload; sidebar playlist drop | `src/app.rs:2536`; `src/app/library.rs` drop handler | Keep intact with queue reorder old B6 |
| N79 | Drag & drop | Drag album/playlist card to library or queue | Cards | Missing | P3 | M | Card drag payload + `libAdd`/queue | `src/app/home.rs:136`; `src/app.rs:2320` | Local UI/API exists |
| N80 | Drag & drop | Drag local files into playlist | Playlist page | Missing | P3 | L | No public local-file import API | none | API/DRM limited; out of scope |
| N81 | Context menus | Album/artist page "more options" menu | Album/artist page header | Present | P2 | S | `PageData` has `ctx`, name; share/edit helpers exist | `src/app/collection.rs` album/artist `•••` menu (Copy link, Share embed, Go to artist) | Present in source with unit tests; not opened live; playlist menu unchanged |
| N82 | Context menus | Add-to-playlist submenu search for many playlists | Song menu submenu | Missing | P3 | S | Filter `editable_playlists()` locally | `src/app.rs:1198` | Local UI; scroll list only today |
| N83 | Context menus | Checkmark on playlists already containing the song | Add-to-playlist submenu | Missing | P3 | M | Contents check per playlist (cached) or known membership | `src/bridge.js:340` check only after pick | Many API calls for large libraries; cache needed |
| N84 | Context menus | Copy Spotify URI / copy track info | Song/card context menu | Missing | P3 | S | Local URI/name/artist strings | `src/app.rs:2398`; `src/bridge.rs:128` | Local only |
| N85 | Context menus | Hide song / block artist / report content | Song/artist menus | Missing | P3 | M | Internal report/block endpoints; no public API | none | API-limited; hide song internal unverified |
| N86 | Context menus | Right-click on Now Playing panel song | Right panel | Missing | P3 | S | Share `song_menu` with right panel row | `src/app.rs:2295` `mini_track`; `:2398` | Local UI; verify right panel uses same helper |
| N87 | Sharing | Copy link + embed code for songs and cards | Share submenu | Present | P2 | S | `ctx.copy_text`, link/embed builders | `src/app.rs:116-150`, `:2320`, `:2435` | Present in source; no OS share yet |
| N88 | Sharing | Native OS share sheet / email / messaging | Context menu / now playing | Missing | P3 | M | Windows share / mailto integration; no Spotify API | `src/app.rs` menus | OS-specific work; Linux fallback needed |
| N89 | Sharing | Copy link at current playback timestamp | Player bar / now playing | Missing | P3 | S | `open.spotify.com/track/{id}?t={seconds}` from state.pos | `src/bridge.rs` link helper; `src/app/player_bar.rs` | Spotify supports timestamp links in web/mobile; local |
| N90 | Sharing | QR code for song/playlist | Share submenu | Missing | P3 | S | Local QR renderer; no Spotify API | none | Needs small dependency or code; offline friendly |
| N91 | Sharing | Share user profile / public playlists | Profile / library | Missing | P3 | M | Profile URI and public link existence; account UI absent | `src/bridge.js:13` display name only | Needs profile page old I6 |
| N92 | Shortcuts | Searchable shortcut cheat sheet | Help overlay | Missing | P2 | S | Existing shortcut list in Make it yours panel | `src/app/panel.rs:399`; `src/app.rs:1713` | Local UI; list exists in settings panel |
| N93 | Shortcuts | Customisable keybindings | Settings | Missing | P3 | M | Store keymap in settings; wire shortcut matcher | `src/app.rs:1713` hardcoded | Local feature; conflict validation needed |
| N94 | Shortcuts | Ctrl+F focuses filter/search in current list | Playlist/library pages | Missing | P2 | S | Existing filter fields; focus flag | `src/app/collection.rs:193`; `src/app/library.rs:109` | Local UI |
| N95 | Shortcuts | Undo playlist add/remove/rename | Edit toast / shortcut | Missing | P3 | M | Reverse ops + audit stack; `removeFrom`/`addTo` | `src/bridge.js:339-356` | API supports reverse ops; need row uid tracking |
| N96 | Shortcuts | Direct page shortcuts (Home, Search, Library, Now Playing) | Keyboard | Partial | P2 | S | Local keymap; some exist (`Ctrl+K`, `Alt+Shift+H/S`) | `src/app.rs:1713-1840` | Add missing direct jumps; verify conflicts |
| N97 | Accessibility | Keyboard focus / screen-reader labels for custom rows | Every custom widget | Partial | P2 | L | AccessKit roles/labels; egui accesskit enabled | `Cargo.toml`; custom-painted rows in `src/app/collection.rs` | Larger UI audit; custom painter hides semantics |
| N98 | Accessibility | High-contrast / colour-blind guidance | Theme / settings | Partial | P3 | M | Palette + custom CSS; no contrast checker | `AGENTS.md`; `src/app.rs` palette | Themes exist; automated contrast warning absent |
| N99 | Accessibility | Reduced motion | Settings/system | Present | P3 | S | Follows OS less-motion setting | `src/app.rs:559` `less_motion` | Present; not a gap |
| N100 | Settings | Offline mode switch | Settings | Missing | P2 | M | Spotify desktop offline preference; no public API | `src/app/audio.rs` prefs path | API-limited; internal prefs/restart only |
| N101 | Settings | Download queue / progress / status | Settings / library | Missing | P2 | M | No public download mutation API | none | API-limited to Spotify desktop Premium |
| N102 | Settings | Auto-download liked songs / playlists | Settings | Missing | P3 | M | No public API | none | API-limited |
| N103 | Settings | Clear cache / storage usage | Settings | Partial | P3 | S | Local cover/lyrics caches; UI absent | `src/images.rs`; `src/wordlyrics.rs` | Local feature; disk cache cleanup possible |
| N104 | Settings | Private session toggle | Account menu | Missing | P2 | M | Internal session state; no public API | none in `src/bridge.js` | API-limited; unverified internal endpoint |
| N105 | Settings | Edit profile (name, photo, country) | Profile | Missing | P3 | M | Account/Web API OAuth; ToneBox has no OAuth | `src/bridge.js:13` | API/auth stack absent; old I6 profile reference |
| N106 | Settings | Switch account / log out / manage account | Account menu | Missing | P3 | M | Spotify client account web flow; no OAuth in app | `src/app.rs` account display | API/out-of-scope; hidden engine owns login |
| N107 | Settings | Notification history/bell for releases and followed artists | Top bar / notifications | Missing | P3 | M | Internal gander/v2 notification endpoints; no public API | [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py) | Undocumented/unstable; beyond old I8 settings |
| N108 | Settings | Optional desktop toast on song change | Settings | Missing | P3 | S | Local OS toast; event already in app | `src/app.rs` state pump; `notify` | Local feature; respect Do Not Disturb |
| N109 | Podcasts | Your Episodes / saved episodes collection | Library | Missing | P2 | M | Episode library collection loader; show/episode GraphQL | `src/bridge.js:100` cards only | Needs endpoint verification; overlaps old F1 |
| N110 | Podcasts | Episode chapters / transcript view | Episode page | Missing | P3 | M | spclient `transcript-read-along/v2/episode/{id}` | [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py) | Internal undocumented; text only, no public API |
| N111 | Podcasts | Mark episode played/unplayed | Episode row/menu | Missing | P3 | S | Internal episode playback state mutation | none in bridge | API-limited/unverified |
| N112 | Podcasts | Save episode to Your Episodes | Episode menu | Missing | P3 | S | `LibraryAPI.add` with episode URI (likely) | `src/bridge.js:358` | Needs UI + live verification on test account |
| N113 | Podcasts | Audiobook chapters / bookmarks | Audiobook page | Missing | P3 | L | Audiobook GraphQL/chapter data; no loader | `src/app/collection.rs:4`; old F3 | Old F3 covers show page; chapters/bookmarks new scope, API unverified |
| N114 | Social | Blend playlist creation | Home / social | Missing | P3 | L | spclient `blend-invitation/v1/generate` | [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py) | Internal endpoint; account/social consent; API-limited |
| N115 | Social | Public user profiles / follow users / public playlists | Search/profile | Missing | P3 | M | `user-profile-view` internal endpoints; Web API needs OAuth | SpotAPI routes | Internal; no OAuth stack in ToneBox |
| N116 | Social | Listen Along (follow friend's playback) | Friend activity/player | Missing | P3 | L | Internal social Connect state | none | API-limited; overlaps old K1/K2 scope, specific subfeature |
| N117 | Queue/History | Full "Recently played" page with more than 50 | Queue / History | Partial | P2 | M | PlayHistoryAPI ignores limit in ToneBox; slice 50 | `src/bridge.js:253`; `src/app.rs:2486` | API returns limited history; pagination unsupported/unknown |
| N118 | QoL | Command palette / quick jump to page or action | Global shortcut | Missing | P3 | M | Local route/search index | `src/app.rs` routes; `:1713` | Local UI; good quality-of-life candidate |
| N119 | QoL | Tray icon / close to tray / start minimised | Window controls | Missing | P3 | M | OS tray integration; careful with hidden Spotify engine | `src/main.rs`; `src/app.rs` settings | Local OS integration; new dependency likely |
| N120 | QoL | Listening stats with tempo/energy distribution | Stats page | Partial | P3 | M | Liked/recent tracks + sampled `getAudioData`; genre absent | `src/stats.rs`; `docs/EXTENSIONS-PARITY.md:53` | Genre spread impossible without genre data; tempo/energy sampling possible, cache needed |
| N121 | QoL | Continue-where-left-off resume points for playlists/albums | Playlist/album Play button | Missing | P3 | L | Spotify "herodotus" resume-point endpoints (internal) | [NTify readme](https://github.com/NTifyApp/NTify-SpotAPI) | Undocumented/internal; out of safe scope for now |
| N122 | QoL | Theme/settings page for zoom/UI scale | Settings | Partial | P3 | S | Custom CSS `--tonebox-zoom`; no simple control | `AGENTS.md`; `src/app/panel.rs` | Local feature; simple slider possible |
| N123 | Playback | Gapless playback toggle | Settings | Missing | P3 | S | Not implemented in `src/app/audio.rs`; possible Spotify prefs key unverified | `src/app/audio.rs` | API-limited/prefs key unverified; needs restart and live check |

## 4. Counts for the new matrix

Counted from the table above by the status column. "Present" rows are non-gaps included as a baseline; "Partial" and "Missing" are new gaps beyond the old 35. Rows explicitly marked as old IDs (N14, N15, N16, N39) are excluded from the new-gap counts.

| Status | Rows |
| --- | --- |
| Present | 7 |
| Partial | 27 |
| Missing | 89 |
| Old IDs referenced (not new) | 4 (all inside Missing) |
| **Total** | **123** |

New gaps beyond the old 35: **112** (27 Partial + 85 Missing after removing the 4 old-ID reference rows). By priority among those 112: **P1 = 4**, **P2 = 37**, **P3 = 71**. The P1 rows are N01–N04, the playlist recommendation feature shipped in this round. Counts are updated after the later 19 Dec wave (N07/N61 now Partial, N81 now Present).

## 5. Top 10 new gaps (not in the old 35)

1. **Playlist sorting and column sort controls** (N07, N08, N61) — P2, effort M. **Shipped in this round (partial):** playlist, album and Liked Songs pages now have a Sort menu (Original order, Title, Artist, Album, Date added, Duration + Ascending/Descending). Clicking table column headers and exact sorting of more than the loaded tracks remain open; the old C25 paging cap is the next honest step.
2. **Queue and list context-menu polish** (N40, N81, N82) — P2, effort S. **Album/artist page menu shipped** (Copy link, Share embed, Go to artist). Still open: "Remove from queue" inside the queue row song menu and a search box in the Add-to-playlist submenu. All use existing commands.
3. **Drag-to-queue and drag-to-Liked-Songs** (N76, N77) — P2, effort M. Rows already carry `DragSongs`; add drop zones on the queue panel and Liked Songs row with hover highlight and clear failure notice. Existing drag-to-playlist stays untouched; queue row-to-row reorder shipped this round (old B6) while keeping `DragSongs`.
4. **Search suggestions and recent searches** (N26, N27, N32) — P2, effort S/M. Store recent searches locally in settings; debounce an internal search for suggestions after two characters. No Spotify write, no OAuth; clearly local history.
5. **Album/artist "more by" and page menu** (N23, N81) — P2, effort S. **Page menu shipped**; "More by artist" shelf on album pages is still open (`artist(uri)` already returns related releases; no new endpoint needed).
6. **Native fullscreen Now Playing without extension gate** (N49) — P2, effort S. The fullscreen module exists; the button is hidden unless Full App Display is installed. Let the native fullscreen work from the player bar for every theme without claiming Spotify's extension is present.
7. **New releases from followed artists** (N22) — P2, effort M. No official release feed exists in the closed Web API, but ToneBox can fan out over followed artists with cached `artist()` GraphQL data, sort releases by date, and show a Home shelf. Needs rate-limit-safe cache and honest "from artists you follow" wording.
8. **Your Episodes / episode basics** (N109, N110, N112) — P2, effort M/L. Spotify's saved episodes, played state, save action and transcript are absent. Some endpoints are internal (`transcript-read-along`), so split into safe read-only steps (save episode via `LibraryAPI`, show transcript with fallback) and mark played-state/speed as API-limited until verified.
9. **Lyrics controls and inline panel** (N67, N69, N70, N71) — P2/P3, effort M. Word timing depends on third-party services and line timing has no offset slider; adding offset/font/line-spacing controls and an optional lyrics block in Now Playing is local UI work. Translation and lyrics search stay API-limited.
10. **Tempo/key/loudness details and stats** (N60, N120) — P3, effort M. `getAudioData` can power an optional "audio details" readout and tempo/energy stats from sampled tracks. It cannot give true valence or full-library genre; use proxies, label them, cache aggressively, and sample to avoid 429s.

Near misses that did **not** make the top 10: offline mode/download queue (API-limited), private session (API-limited), command palette (nice but not Spotify parity), notification bell (internal endpoint), tray icon (OS integration), and Listen Along (social API limited).

## 6. What to do next

1. Playlist recommendation section: verified with pure scoring tests (ranking, reasons, metadata fallback, exclusions, caps, fingerprint), an egui frame/click test (reason visible, Add to queue sends queue, Add to playlist sends addTo), cache/request tests, and a mocked Node bridge test for primary parser + fallback + audio cache. It was **not** tested against a live Spotify account, so real playlistextender response coverage and rate limits still need a live check.
2. Shipped in this round: playlist/album/Liked Songs sort menu, queue drag reorder + Clear queue, album/artist page menus. Still next: "Remove from queue" in the queue context menu, add-to-playlist submenu search, "More by artist" shelf, fullscreen unlock, then local recent searches/suggestions and drag-to-queue/Liked Songs.
3. Add local recent searches + suggestions, then drag-to-queue / drag-to-Liked-Songs with frame tests.
4. Do not build buttons for offline/downloads, private session, smart shuffle, speed/skip-silence, profile editing or ads until a real, read-only-safe endpoint is verified. Mark them as API-limited in product docs.
5. Keep the old 18 Dec gaps visible. They are still needed for parity, especially B6/B7 queue editing, C14 playlist reorder, C25 paging, E3/E4 search completeness, F1 show pages, and G1/G2 downloads/offline filter.

## 7. Sources checked for this audit

- In-repo: `docs/architectuur-en-spotify-gaten-20261218.md`, `README.md`, `AGENTS.md`, `docs/EXTENSIONS-PARITY.md`, `docs/EXTENSIONS.md`.
- In-repo code: `src/app.rs`, `src/app/collection.rs`, `src/app/library.rs`, `src/app/home.rs`, `src/app/dialogs.rs`, `src/app/panel.rs`, `src/app/lyrics.rs`, `src/bridge.rs`, `src/bridge.js`, `src/main.rs`, `src/fullscreen.rs`, `src/stats.rs`, `src/wordlyrics.rs`, `src/app/audio.rs`, `src/app/equalizer.rs`, `src/images.rs`.
- Endpoint/API references:
  - [Spotify Web API changes, 27 Nov 2024](https://developer.spotify.com/blog/2024-11-27-changes-to-the-web-api)
  - [Get Recommendations (deprecated)](https://developer.spotify.com/documentation/web-api/reference/get-recommendations)
  - [Get Audio Features (deprecated)](https://developer.spotify.com/documentation/web-api/reference/get-audio-features)
  - [Spicetify getAudioData](https://spicetify.app/docs/development/api-wrapper/functions/get-audio-data)
  - [Spicetify CosmosAsync](http://spicetify.co/docs/development/api-wrapper/methods/cosmos-async)
  - [Spicetify Platform API warning](http://spicetify.co/docs/development/api-wrapper/methods/platform)
  - [Spicetify getAudioData implementation](https://github.com/spicetify/cli/blob/main/src/jsHelper/spicetifyWrapper/helpers.js)
  - [Spicetify CosmosAsync 429 report](https://github.com/spicetify/cli/issues/3670)
  - [SpotAPI routes](https://raw.githubusercontent.com/Aran404/SpotAPI/main/spotapi/_protocol/routes.py)
  - [SpotAPI playlist operations / playlistextender](https://deepwiki.com/Aran404/SpotAPI/8.3-playlist-operations)
  - [librespot spclient.rs (radio endpoint)](https://github.com/librespot-org/librespot/blob/dev/core/src/spclient.rs)
  - [NTify-SpotAPI feature overview (internal resume/social/playlists)](https://github.com/NTifyApp/NTify-SpotAPI)

Report prepared for **GekkeTovie** as an input to the 19 December 2026 ToneBox implementation round. No source files outside this new document were changed by this audit.
