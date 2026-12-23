## ToneBox 0.1.38

### One Spotify-style top bar
- The title bar and toolbar are one 64 px panel: the ToneBox logo and back/forward on the left; Home and the round search field centered on the window axis; connection dot, sliders, library, report, code, avatar and the window buttons on the right. Below 900 px width the report icon hides so Home and Search stay centered and wide enough.
- The logo scales with the bar height: 28 px in a 64 px bar, centered vertically, with a 14 px left margin and a 10 px gap before back/forward. The Terminal theme's shell button moves clear of the wider logo.
- Colours come only from existing theme tokens. The merged bar is painted with `sidebar` / `.Root__top-container`, so marketplace themes, Spicetify themes and own `custom.css` keep working. `AGENTS.md` and the Customize reference explain this.
- The native Windows title-bar drag and resize fix from #12 is included (first shipped in 0.1.37): title-bar presses and all eight resize grips send native move/size messages, double press maximizes or restores, and other platforms keep the motion-gated drag path.

### Verification
- 267 player tests pass, including the logo scaling check at 1280, 800 and 48 px bar heights and the 23 marketplace themes at four window widths. 14 installer tests, 9 bridge JS tests, the web play-link checks and the Linux link-handler and marketplace provenance fixtures pass.
- Windows release ships an optimized per-user setup executable and a SHA-256 companion. Linux remains available from the tagged source using the existing `install-linux.sh`. No changes to Spotify's playback rules, account handling or user settings.
