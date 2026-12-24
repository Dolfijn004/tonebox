## ToneBox 0.2.1 - Open Discover Weekly inside ToneBox

### Native weekly discovery, with a real source
- In 0.2.0 the built-in Discover Weekly shortcut opened Spotify's format page on both Free and Premium. It now opens a native ToneBox page instead.
- Choose your actual personalized list from the signed-in Spotify library, or copy its real Spotify Share link once. A title alone never determines which account's list to open. You can change or forget the local association without changing Spotify's library.
- Your selected playlist opens in the ordinary sidebar, including compact and Marketplace-theme layouts. When Spotify supplies playlist items, the native table displays their real order. The original Spotify link stays available.
- ToneBox keeps at most 100 playlist items in memory for up to 15 minutes. While the native page is open the list refreshes after expiry; reopen or choose Refresh to request current data. Account switches, logout, reconnect, changing the source and restart clear cached items. Only the selected URI is stored locally for the identified account.

### Access and privacy
- The existing Spotify client remains the authority for playlist access, song availability, playback and ads. ToneBox uses the same existing read regardless of Free or Premium, introduces no new permissions, and honours denied access and Retry-After. If the provider doesn't expose the list, the page explains why rather than pretending it is empty or assembling a different list. An explicit link to the original Spotify playlist remains available.
- The update does not enable unsupported playback or guarantee every personalized playlist can be read on Free. Actual Free/Premium account availability has not been validated; the test data is fictional.

### Verification
- Existing sidebar, Marketplace themes, Windows window controls, custom scripts, Discord presence and shared track links remain supported.
- All 291 native Rust player tests and 31 JavaScript bridge/provenance checks pass, covering native sidebar/source selection, ordered metadata, bounded caching, expiration, account changes, denied access and stale responses. No real account data, audio download or playback is required for verification.
- Windows receives the optimized per-user setup with its SHA-256 companion when published. Linux remains available from source using install-linux.sh.

See the [workflow guide](personal-playlists.md) for exact steps and access limitations.
