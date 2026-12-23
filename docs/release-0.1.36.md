## ToneBox 0.1.36 · Play this track

- Select **Play this track** on a friend's Discord activity. The link tries ToneBox on their device. A running ToneBox receives the track instead of launching a second player. Spotify's normal player and account rules still apply. This is not a synchronized listening session.
- No ToneBox? The web page also offers **Open in Spotify**. A browser may ask permission, suppress app launches or keep focus: explicit buttons remain available even when automatic fallback cannot detect that situation.
- Windows setup registers only ToneBox's own per-user URL scheme (not Spotify's). Linux desktop installation adds the equivalent handler without replacing another one. Existing listening-sharing preferences are preserved.
- Shared links carry only a track ID. The canonical URL keeps it **after #**, outside the request to the web server. The native handoff never stores track history. No account tokens, tracking scripts or public playback controls were added.
