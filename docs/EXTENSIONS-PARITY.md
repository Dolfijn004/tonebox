# Spicetify extensions and what Tonebox does itself

Tonebox shows a native window and keeps Spotify hidden. A Spicetify extension is JavaScript in
Spotify's hidden page, so its own buttons and panels can never be seen in Tonebox. That is why the
useful ones are rebuilt inside Tonebox itself, in Rust, next to the rest of the app.

This page lists the extensions that are really used, and where each one stands in Tonebox.

## How to read the state

| State | Meaning |
| --- | --- |
| `native` | Tonebox already did this before this round, as its own screen or control. |
| `now` | Added in this round, as a Tonebox feature. |
| `plugin` | Still runs as a Spicetify extension inside the hidden engine. There is no Tonebox screen for it, and none is needed. |
| `skipped` | Not in Tonebox, with the reason in the row. |

## The extensions

### Playing and the queue

| Extension | What it does | In Tonebox |
| --- | --- | --- |
| Quick Queue (`quickQueue`, ohitstom) | Adds a track to the queue with one click. | `native` — "Play next" and "Add to queue" in the song menu and on the queue rows. |
| Queue Time (`QueueTime`, Theblockbuster1) | Shows how much time is left in the queue. | `skipped` — the queue shows each song's length; a running total is a small job for a later round. |
| Queue All (legacy `queueAll.js`) | Adds a whole Spotify carousel to the queue. | `skipped` — Tonebox has no Spotify home carousels to put that button on. |
| Shuffle+ (`shuffle+.js`) | Shuffles with no bias at all. | `skipped` — it takes the queue over completely. Spotify's own shuffle stays the shuffle, so free accounts keep their limits. |
| Trash Bin (`trashbin.js`) | Skips a song or artist for good. | `skipped` — it changes what Spotify plays and needs its own stored block list and a page. Worth a later round. |
| Christian Spotify (`autoSkipExplicit.js`) | Skips songs with an explicit label. | `skipped` — Spotify's own "Allow explicit content" setting does this. Tonebox marks explicit rows with an E tag. |
| Auto Skip Videos (`autoSkipVideo.js`) | Skips video and canvas tracks that cannot play. | `plugin` — a small engine-side fix with nothing to show in the window. The Extensions page offers it. |
| adblockify (`adblock.js`) | Blocks ads and pretends the account is Premium. | `skipped` — it breaks Spotify's terms. Tonebox does not ship it and never turns it on. |
| AI Band Blocker (`ai_band_blocker.js`) | Skips artists that are listed as AI-made. | `plugin` — the list is maintained elsewhere; Tonebox offers the extension but does not carry it. |

### The screen and the look

| Extension | What it does | In Tonebox |
| --- | --- | --- |
| Full App Display (`fullAppDisplay.js`) | A full-window cover and title screen. | `native` — the Now Playing view is that screen. |
| immersive View (`immersiveView`, ohitstom) | Hides the library and the side panels. | `native` — the library and the right panel toggle, and the library has a narrow form. |
| LibX-Reborn (sanoojes) | Puts the old sidebar and top search bar back. | `native` — Tonebox is built in that layout. |
| npv Ambience (`npvAmbience`, ohitstom) | A colour glow behind the cover. | `native` — Cover glow, in Settings. |
| TOVIE PRISM (`tovie-prism.js`) | Cover glow and effects inside Spotify's window. | `native` — the same cover glow, inside Tonebox. |
| Playback bar waveform (`playback-bar-waveform`, Konsl) | Draws a waveform into the player bar. | `skipped` — a waveform needs the audio samples, and Tonebox has no access to the audio stream. |
| Side Hide (`Side Hide`, bojanraic) | Hides the now playing and friend activity panels. | `native` — the panels toggle; Tonebox has no friend activity panel at all. |
| TOVIE LEAN (`tovie-lean.js`) | Keeps Spotify's hidden page calm and small. | `native` — the Lean engine mode. |

### Time, study and sessions

| Extension | What it does | In Tonebox |
| --- | --- | --- |
| Sleep Timer (community, in the Spicetify Marketplace) | Pauses playback after a chosen time. | `now` — Make it yours, Extras, Sleep timer: 15, 30, 45 or 60 minutes, or the end of the song that plays. |
| Loopy Loop (`loopyLoop.js`) | Marks a start and an end on the progress bar and repeats that part. | `now` — Make it yours, Extras, Loop, or Alt+A and Alt+B; the part shows in the accent colour on the progress line. |
| Sesh-Stats (bojanraic) | Listening figures for the session. | `now` — the Your listening page: saved songs, saved hours, artists, and the songs played lately. Genre spread is not included. |

### Words

| Extension | What it does | In Tonebox |
| --- | --- | --- |
| Pop-up Lyrics (`popupLyrics.js`) | Shows the lyrics of the song in a pop-up. | `native` — the lyrics page, and a lyrics window of its own with word timing from `src/wordlyrics.rs`. |

### Windows, lists and outside tools

| Extension | What it does | In Tonebox |
| --- | --- | --- |
| Bookmark (`bookmark.js`) | Saves a page, a song, or a moment in a song for later. | `skipped` — it needs its own saved list and a page to browse it. A later round. |
| New Release (legacy `newRelease.js`) | Collects new releases from the artists you follow. | `skipped` — one release lookup per followed artist is a subsystem of its own. Tonebox has no release list in its own window; that list exists only in Spotify's own window, which stays hidden unless the person presses "Show Spotify's window". |
| DJ Mode (legacy `djMode.js`) | A guest queue with the controls hidden. | `skipped` — a party mode is a different product, not a player function. |
| Web Now Playing (`webnowplaying.js`) | Sends playback to Rainmeter and lets it press the buttons. | `plugin` — Tonebox carries its own working adapter (`extensions/webnowplaying.js`). |
| YT-Video (bojanraic) | Finds and plays the YouTube video of a track. | `skipped` — it needs a YouTube API key and a video player, which is outside a music player. |
| Song Stats (`Song-Stats`, rxri) | Shows the audio features of a song. | `skipped` — the hidden client does not hand out the audio features here, so there is nothing to show. |

One more thing this round added has no extension behind it: the **mini player**, a small window that
stays on top with the cover, the song and the three buttons. Nothing in the Marketplace does that for
Spotify's desktop client, because a Spicetify extension can only draw inside Spotify's own window.

## What this round added

- **Sleep timer** — `src/timers.rs`, in the Extras section of Make it yours. The countdown shows
  there while it runs, and the sliders icon in the top bar turns to the accent colour.
- **Song reminder** — the same file. A song that plays can be set to start again in 5, 15, 30 or 60
  minutes, for a person who wants to be pulled back to it.
- **A–B loop** — `src/abloop.rs`. Alt+A marks the start, Alt+B the end, Alt+X clears it. The marked
  part is drawn on the progress line, and the player goes back to A when it passes B.
- **Mini player** — `src/mini.rs`. A small window that stays on top: cover, song, artists, a
  progress line that can be dragged, back, play or pause, forward, and the heart.
- **Your listening** — `src/stats.rs`. Liked songs, saved hours, artists in there, and the songs
  played lately, with the artists behind the figures.

Every one of these presses only the player's own buttons, through `src/bridge.js`, the same way the
rest of Tonebox does. None of them touches Spotify's settings, skips an ad, or keeps its own copy of
the music.

## Audio settings and what was deliberately skipped

- **Audio settings are not skipped.** Streaming and download quality, volume normalisation,
  crossfade and a six-band equaliser with presets are written into Spotify's own `prefs` file by
  `src/app/audio.rs` and `src/app/equalizer.rs`. Spotify reads them at its next start, so Tonebox
  never holds the audio stream. Tonebox's own equaliser presets live in
  `%APPDATA%\tonebox\equalizer.json` (`~/.config/tonebox/equalizer.json` on Linux).
- **Ad blockers.** They break Spotify's terms of use. Tonebox offers a Marketplace extension only
  when the person presses Install, and says what it changes.
- **New releases, bookmarks and a block list.** Each one is a small subsystem: its own stored list,
  its own page, and its own refresh. They are worth a round of their own, not a corner of another.
- **A true shuffle.** Replacing the queue would also replace the limits Spotify sets for a free
  account.

## Choosing the next one

A function belongs in Tonebox when all four are true:

1. The person uses it while listening, not while setting something up once.
2. It needs only what the player already reports: what plays, where it is, and the two lists the app
   already reads.
3. It fits one small file of logic plus a place in the window that already exists.
4. It presses the player's own buttons instead of working around them.

If a function fails the second or the fourth, it stays a Spicetify extension, or it is not built.

## Where the work lives

| Part | File |
| --- | --- |
| Sleep timer and reminder | `src/timers.rs` |
| A–B loop | `src/abloop.rs` |
| Mini player | `src/mini.rs` |
| Listening figures | `src/stats.rs` |
| The window and the menus that call them | `src/app.rs` (`fn extras_menu`, `fn mini_window`, `fn loop_tick`, `fn stats_page`) |
| The player's own buttons | `src/bridge.js`, `src/bridge.rs` |
| The Extensions page and its list | `src/extensions.rs`, `docs/EXTENSIONS.md` |

## Sources

- Spicetify's own extension documentation, the default and legacy extensions:
  <https://spicetify.app/docs/advanced-usage/extensions>
- The Spicetify Marketplace repository: <https://github.com/spicetify/marketplace>
- rxri's extension collection (adblockify, Song Stats): <https://github.com/rxri/spicetify-extensions>
- Community extension collections and round-ups that name what people install, such as immersive
  View, npv Ambience, Quick Queue, Queue Time, Side Hide and Sesh-Stats (ohitstom, Theblockbuster1,
  Konsl and bojanraic collections), and the "best Spicetify extensions" articles.
- This PC's own Spicetify folder and Marketplace record, which is what `src/extensions.rs` reads.
