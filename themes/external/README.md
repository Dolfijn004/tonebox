# Native Marketplace ports: instrument panels and desktops

Three independent projects, five selectable native presets. Search matches the complete repository and card title rather than the title alone: another “Frutiger Aero” and unrelated Pic-studio listings are not these ports. Every renderer is Rust/egui. A Marketplace entry is not permission to load its JavaScript into Spotify.

| Original creator and immutable source | Native user-facing behavior | Deliberate differences and boundaries |
|---|---|---|
| [Winamp Classic · Afonso Amaro](https://github.com/afonsoamaro/spicetify-winamp-classic/tree/fb95ec5dbbe2b7eaaeaf051dc437d1ecacad94bd) | Beveled, striped window captions; black playlist; recessed digital elapsed clock (vector seven-segment digits); title marquee when the track text overflows; transport keys, playback scrubber and volume fader. | No simulated spectrum advertised as audio data. ToneBox does not expose a licensed sample stream. Native fallback font instead of redistributing Silkscreen. No original player logos, bitmaps or extension script. |
| [PioneerVFD · William Starks / adainstarks](https://github.com/adainstarks/PioneerVFD/tree/5f738353d8a54716cdc87d70e423ffa8e1bedbbd) | Silver chassis, dark phosphor display, original dot-matrix ridge scene, digital timer, live track metadata, chrome key caps and a large real drag/keyboard volume dial. | The animation is original landscape artwork, **not** audio analysis, a genuine Pioneer OEL clip or a screen capture. No native capture helper, OEM assets, brand badges, equalizer presets or theme JavaScript. Dark window surround rather than medium chrome beneath cyan text preserves readability. |
| [Frutiger Aero · SrPictus](https://github.com/SrPictus/Pic-studio/tree/7fc733b8b281304dd9f8e6fd984810c1c8d0c976/themes/frutiger-aero) | Three schemes: Classic, Bliss and Teal. Window captions, inset borders, integrated desktop taskbar, Start menu connected to real navigation, glossy play/pause orb, seek/volume, current title and a UTC tray clock. Native pool caustics with goldfish and a duck, or an original green hill/sun landscape for Bliss. | The upstream includes photographs with separate attributions and terms. None of its photographs, logos, sound files, JS or wallpapers are shipped here. Native windows are not independently draggable OS windows. No unrelated same-name theme is included. |

The default player still handles advertisements, full-screen and narrow window fallbacks. “Controls…” opens the normal player bar with the original device/queue/shuffle/lyrics features. Animations stop when the player is paused, buffering, minimized or the platform asks for less motion; the scrubber and real elapsed time remain usable. Use left/right on the seek/volume rails, and arrows or vertical dragging on the VFD dial.

## Sources and licenses

The pinned upstream MIT notices are included alongside this document, one per project. These notices do not extend to third-party media and do not imply endorsement. Artwork is generated locally by the egui renderer, with no external requests during drawing. The fictional cover is generated entirely in the offline test; no original account or Spotify playback data was used.

## Integration contract

- Add `pub mod external;` to `src/themes/mod.rs`; include `external::THEMES` in the picker and consult `external::shape(name)` before fallback. The marketplace index can use `external::match_listing(repo,title)` and `external::credit(name)`.
- Add `mod external;` in `src/app.rs`.
- After any standard root background paint: `self.external_backdrop(ui, full);`. It is a no-op except on the three Aero presets.
- Use `self.external_height().unwrap_or(normal_height)` on the normal non-fullscreen bottom panel; use `if !self.external_player(ui) { self.player_bar(ui); }` **at that call site only**, not inside `player_bar`. The latter remains callable independently from the full-controls window.
- Wrap existing panel contents with `self.external_panel(ui, "Media Library", |app,ui| app.library_panel(ui))` (likewise `Media Browser` / `main_view`, `Play Queue / Now Playing` / `right_panel`). Non-matching skins are transparent pass-throughs.
- On the integration branch's existing synthetic capture harness add Winamp Classic, PioneerVFD and the 3 Frutiger schemes to the opt-in frame table. The images here are native frames, not a reconstruction in a browser. Real login/playback and installation are not claimed.

## Offline evidence

The images in `previews/` are egui meshes from the production workspace with an entirely fictional queue and a locally generated cover. The fixture rasterizes clipping, embedded fonts and textures; it is not evidence of live playback or a GPU-driver test. The 1366×800 captures show Classic Aero, PioneerVFD and Winamp; the 960×640 captures show the Bliss and Teal Aero variants. Native input checks exercise transport, restricted seeking, reopening the complete controls, narrow widths and advertisement fallback.
