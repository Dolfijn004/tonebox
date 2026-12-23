# Play links

Publish the included static index unmodified at https://tovie.it.com/tonebox/play/ using the existing site deployment. No backend or analytics is required. Canonical example for testing the route shape: https://tovie.it.com/tonebox/play/#track=0123456789ABCDEFGHIJKL (fixture ID, not real playable music). Check the portable page with node web/play-link/check.cjs.

Native activation: tonebox://play/track/<22 ASCII base62 characters>. Packaged Windows installs register HKCU/Software/Classes/tonebox; Linux desktop installs declare x-scheme-handler/tonebox. Neither handler takes over spotify:, HTTP or HTTPS. Windows shortcuts and the normal Linux menu entry still work without an argument. An existing handler owned by another app is kept. Browser and OS app chooser settings remain the user's choice.

An already-running player accepts a bounded local handoff over IPv4 loopback, using a fresh per-launch secret from its OS random source in a per-user data folder. The descriptor contains a port and proof values, **not** audio, playback IDs or account credentials. Neither the native feature nor the page records incoming plays. Accepting a play request does not opt a person into Discord sharing.

Playback is requested through the user's existing Spicetify player. A fresh exact matching playback event is required for confirmation. Paused/buffering tracks and non-matching/late events do not count. Refusal or bounded timeout opens only the canonical Spotify HTTPS track. An active advertisement is left alone. There is no synchronized listen-along, plan bypass, device detection by the website, or arbitrary URL/command forwarding.

QA: cargo test --locked; cargo test --locked --manifest-path installer/Cargo.toml; node --test docs/test-shared-play.cjs docs/test-discord-bridge.cjs; node web/play-link/check.cjs; bash -n install-linux.sh && bash docs/test-linux-link.sh. Windows tests use disposable HKCU keys and a real ShellExecute call to a hidden synthetic URI fixture, not the live tonebox: protocol. Unit/bridge simulations and the two-process native handoff are not a claim that someone else's live Spotify or Discord session played a test song.

Reference: [Microsoft URI activation](https://learn.microsoft.com/en-us/windows/apps/develop/launch/handle-uri-activation), [XDG desktop entries](https://specifications.freedesktop.org/desktop-entry/latest/), [Spotify IDs and URIs](https://developer.spotify.com/documentation/web-api/concepts/spotify-uris-ids).
