# Discord · Now playing

ToneBox shares nothing by default. In **Make it yours** (the sliders in the top bar), scroll to **Discord · Now playing** and turn on **Share on Discord**. Open the installed Discord desktop client and allow activity sharing in its own privacy settings. The browser-only Discord client cannot receive desktop IPC.

With a public Spotify track playing, friends get a **Listening** card with the actual title, artists, album, original cover (when available), track progress, **Play this track**, and **Download ToneBox**. The first button tries to play the track in ToneBox, with an explicit Spotify fallback; it does not start a synchronized listening party. The second opens the project's [latest GitHub release](https://github.com/GekkeTovie/tonebox/releases/latest). Discord receives the current metadata and can fetch the public artwork URL when it renders your card; nothing is sent to ToneBox servers. Visibility follows your Discord settings. Your own Discord profile may hide both buttons; verify with another consenting viewer. Discord determines the actual layout and image availability.

**Use my Spotify portrait** is a second, independent opt-in. The portrait replaces the cover rather than placing an overlay over Spotify artwork. ToneBox uses only the signed-in listener's already available public Spotify CDN portrait. If it is unavailable the cover stays. No username, email, Spotify credentials, playlist context, playback history, or local file path is sent. Paused/buffering playback, ads, local files, private sessions and unknown privacy status clear the music card. If the bridge stops producing live states, the worker expires its last card. Discord's own game detection is separate: disabling this integration doesn't change your Discord preferences.

## App identity

Official builds include ToneBox's public **Discord Application ID** `1585278778547118163` (override at build time with `TONEBOX_DISCORD_APP_ID`). Developers can override it locally under **Discord application ID** in the panel. This must be the ToneBox application from the [Developer Portal](https://discord.com/developers/applications); never paste a bot token or client secret. The portal name and icon control the application's branding. No bot, redirect URL, token or OAuth flow is needed for the local presence. The clean square `assets/tonebox-512.png` is suitable for the application icon.

## Verification

- `cargo test --locked --bin tonebox`: includes card construction, seek/timing, opt-in and fail-closed checks, frame parsing, a synthetic Windows named-pipe / Unix-domain socket server and real handshake, ping/pong, set/ack and clear. No live activity is published.
- `node --test docs/test-discord-bridge.cjs`: runs the real bundled bridge against a controlled Spotify fixture and tests consent, private session events, unsubscribe and stale callbacks.
- With both desktop clients open and a valid ID, start a public track, seek, change track, pause, resume, toggle Private Session, turn off sharing and restart Discord. With a consenting second viewer, check that the art, both links and timer match; without a second viewer, do not report the buttons as visually verified.

Source: [Discord desktop RPC](https://docs.discord.com/developers/topics/rpc), [Discord Rich Presence](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence), [Spotify visual design guidelines](https://developer.spotify.com/documentation/design).
