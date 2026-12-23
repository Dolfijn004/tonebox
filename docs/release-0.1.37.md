## ToneBox 0.1.37

### Responsive theme layout
- The mcloud floating player stays centered in the entire ToneBox window even as the library and queue panels are opened, closed or resized. Its floating console, track information, seek bar, credits and original visual identity are retained. The whole-window alignment is a deliberate native adaptation, whereas the source theme centers the capsule beside the library.
- The shared Home + Search group now measures the actual space occupied by the right-side controls. Optional Scripts and Update buttons no longer overlap Search in narrow windows. On wide screens, or whenever the available space permits, the group stays on the window axis.
- Flow and StarryNight retain their distinctive side-docked layouts.

### Verification
- 23 Marketplace theme families at 800, 960, 1440 and 1920 point window widths, with four sidebar combinations (368 native layouts using fictional music). The mcloud capsule is exactly centered in all sixteen cases. The native source tests also cover the narrow toolbar with both Scripts and Update present.
- The Windows release ships an optimized per-user setup executable and a SHA-256 companion. Linux remains available from the tagged source using the existing install-linux.sh. This patch does not change Spotify's playback rules, account handling or user settings.
