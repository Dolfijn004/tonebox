# Made For You in ToneBox

Home → **Made For You** is available under All and Music. Discover Weekly and All mixes are Spotify's listener-aware links, not hardcoded copies of another person's lists. The links open Spotify for whichever account is signed into the destination. Release Radar, Daily Mixes and other available mixes are in that hub.

- Browse saved lists to open actual playlist metadata in ToneBox. Only entries flagged personalized by Spotify are called personalized. A separate group shows saved playlists with a verified Spotify creator identifier. Names, including localized names, are displayed as returned; a playlist merely titled “Discover Weekly” or owned by somebody named “Spotify” is not treated as an official mix. Additional library pages load when requested.
- For a list not in the library, use Spotify's **Share → Copy link**, then paste it under **Browse saved lists → Open in ToneBox**. Full Spotify playlist URLs (including localized share links) and Spotify playlist URIs are accepted.
- On a playlist page, **Pin to ToneBox Home** explicitly bookmarks its link and name only on this device for the current Spotify account. Remove it with **Remove ToneBox pin**. No Spotify follow, save, change, clone or playback occurs. Up to 24 local links per account; logging into a different account never selects those pins.
- The existing Spotify client's catalogue response decides what can be shown. If it returns a track list, ToneBox renders it normally. If it withholds it, ToneBox keeps any available title/cover and shows **Open playlist on Spotify**, not “0 songs” or invented recommendations. A truly empty, successful response is different. Clicking a link to Spotify does not promise that Spotify will permit access to a private, retired or otherwise inaccessible list.

There is no general public Spotify API for enumerating all of a listener's unsaved generated mixes. ToneBox neither scrapes Spotify Home nor uses access tokens, guessed playlist IDs, other accounts, or alternate track endpoints to fill the gap. This change uses no new platform services or permissions. Library metadata and opened page state refresh on demand, first-page data is shared with the existing library read, and a provider Retry-After blocks further reads within that account until due. Explicit pins are local settings; the shelf itself isn't persisted.

## Reference & offline verification

- [Spotify: discovery playlists and the official personalized entry links](https://newsroom.spotify.com/2026-07-10/discovery-playlists-release-radar-control-updates/)
- [Spotify: playlist metadata versus item access](https://developer.spotify.com/personal/documentation/web-api/concepts/playlists)
- [Spotify: changes to access in December 2026](https://developer.spotify.com/personal/documentation/web-api/references/changes/december-2026)
- [Spicetify: Platform compatibility depends on installed Spotify version](https://spicetify.app/docs/development/api-wrapper/methods/platform)

Run `node --test docs/test-personal-playlists.cjs` for the real helper in an isolated synthetic Spotify client, and `cargo test --locked --bin tonebox` for native UI / state regression tests. `TONEBOX_PERSONAL_PREVIEW` optionally writes a synthetic screenshot during the native Home-to-collection test. No signed-in sessions, account changes, playback or downloads of music are required.
