## ToneBox 0.2.2 — Playlist covers, Edit details and full release dates

### Liked Songs playlist picker (#17)
- The `+` beside the playing song still saves it to Liked Songs and now shows the same "Added to Liked Songs" notice as the other save actions.
- For an already liked song, the green check opens a playlist menu in the player bar instead of removing the song from Liked Songs at once. The menu lists every playlist you can add to, with its cover and name: a check marks playlists that already hold the song, a click adds or removes the song, and the menu stays open so several playlists can be picked in one go. "New playlist" and "Remove from your Liked Songs" stay available.
- The menu closes on a click outside or when the playing song changes. Playlist rows show the single cover or Spotify's 2x2 collage, with a neutral library mark when there is no cover. A failed playlist check shows "Couldn't check your playlists" with "Try again".

### Full release dates on albums and artist releases (#18)
- Album pages and artist releases, including the discography browser, show the full release date Spotify provides (day, month and year) instead of only the year. When Spotify supplies only a month and year, or only a year, the display falls back to that precision.
- Existing album and artist metadata is normalised in the Spotify bridge and formatted in the collection header; no new API calls are added.

### Playlist covers and Edit details (#19)
- Own editable playlists can have a custom cover. The playlist page menu offers **Change image**, and the cover hover overlay keeps **Choose photo** as a quick upload route. Images are prepared as JPEG locally and uploaded through Spotify's PlaylistAPI, with clear notices for invalid files, ownership, refusals and rate limits.
- **Remove photo** clears a custom cover. The sidebar thumbnail and the open playlist page follow without reloading the whole library.
- Opening a playlist resyncs its metadata, cover and track list through the existing client read path. Refreshed artwork swaps in when ready, so the old cover stays visible until the new image is loaded. Track changes are detected even when the song count is unchanged. Sidebar playlist names, covers and permissions follow the refreshed metadata.
- Clicking the cover of an own editable playlist opens a Spotify-style **Edit details** dialog: name, optional description, **Make private/Make public**, **Change photo**, **Remove photo** when a custom photo exists, **Save**, **Cancel**, close and English photo and licence text. Values are prefilled; Save sends only changed fields; Cancel or close changes nothing; failures show a clear notice and resync if a partial save occurred.
- **Rename** is replaced by **Edit details** in the playlist header, playlist card and sidebar menus for own editable playlists, and the old standalone Rename dialog is removed. **Change image** and **Remove photo** moved from the right-click menus into the Edit details dialog; the hover **Choose photo** and the cover click remain.
- The dialog uses existing theme colours and adapts to narrow windows. Sidebar editability prefers the metadata permission, and pending sidebar edit requests are cleared on account changes, navigation and explicit dialog opens so a late response cannot overwrite a draft.

### Startup fix
- A `--open` or `--page` start route and its loading page are kept when the first live Spotify identity matches the cached session. A real account switch still leaves the old page and goes Home.

### Playlist suggestion guards
- A late playlist suggestion reply for an older track list is ignored, so it cannot replace the suggestions for the song that is playing now.
- Spotify's playlist extender call now has a 4 second timeout. When it does not answer, ToneBox says the suggestions did not respond instead of showing an empty list.
- Failed suggestion lookups are not cached. The suggestions panel shows **Try again**, which asks Spotify again.
- When Spotify's audio analysis lacks tempo, loudness or mode, ToneBox no longer fills in neutral values. The suggestion basis leaves that song's audio out instead of claiming measurements that do not exist.

### Verification
- 329 Rust player tests passed. 54 JavaScript bridge and play-link checks passed.
- Windows ships the optimized per-user setup executable with a SHA-256 companion. Linux remains available from the tagged source with `install-linux.sh`.
