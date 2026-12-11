# FL visual QA

A visual pass over every panel after the FL parity PRs (#13 to #20). Each panel was captured from a debug build on macOS with the Night drive demo (`assets/demo/night-drive.osp`) loaded, in a 1440x932 window. Panels were opened over MCP live mode (`show_panel`, `open_piano_roll`) and by clicking. The layout notes compare each capture with the "visual" sections of `docs/fl-parity.md`.

Screenshots in `assets/screenshots/` are refreshed from this pass. `assets/screenshots/qa/` keeps the captures that show a problem.

## Fixed

| Panel | Problem | Fix | Evidence |
| --- | --- | --- | --- |
| Playlist, piano roll | Zoomed out, the bar numbers in the ruler ran into each other ("2829303132"). | Bar labels skip to every 2, 4, 8... bars so they stay 28 px apart, as FL thins its ruler. `bar_label_stride` in `crates/editors/src/shared/snap.rs`. | before: `qa/playlist-ruler-before.png`, after: `playlist.png` |
| Knob editor | Parameter names wrap to one or two lines, so the value under each knob sat at a different height across a row ("Saw" vs "0.00" in row 1). | Every name reserves two 16 px lines. | before: `qa/knob-editor-before.png`, after: `knob-editor.png` |
| Browser | The search placeholder was cut mid-word, ending in "proje". | Shorter placeholder: "Search the browser". | `browser.png` |
| Mixer | With an insert selected, the send triangles and the "No sends" line were cut off at the bottom of the default 360 px mixer. | Default mixer height is 400 px (`DEFAULT_PANELS` in `crates/core/src/config.rs`, and the demo's saved layout). | before: `qa/mixer-sends-clipped.png`, after: `qa/mixer-sends-after.png` |
| Mixer | Maximized, the strips kept their fixed height and left the lower half empty. | The mixer measures its strip area and stretches every fader to fill it (`Mixer::fit_faders`), never below the theme fader height. | before: `qa/mixer-maximized.png`, after: `qa/mixer-maximized-after.png` |
| Mixer | The output selector read "To 0" instead of naming Master. | It shows the target track's name, and falls back to "To n" for an unnamed track. | before: `mixer.png`, after: `qa/mixer-sends-after.png` |
| Channel rack | The default 640x320 rack showed 8 of 13 demo channels and 21 of 32 steps. | Default rack is 900x500 (config and demo layout), which fits all 13 channels and 32 steps. | before: `qa/first-run-before.png` (template rack at 640x320), `channel-rack.png` (maximized), after: `qa/channel-rack-default-after.png` |
| Channel rack | The channel settings popup showed pan, volume, mixer track and root key with no labels. | Each control has its name under it (Pan, Volume, Track, Root key), and the labels use the readable muted text color. | before: `qa/sampler-settings.png`, after: `qa/sampler-settings-after.png` |
| Playlist, piano roll | A new editor opened at about 345 px per bar, so the playlist showed 3 bars. | Each editor has its own starting zoom: the playlist opens at about 58 px per bar (16 bars), the piano roll at about 173 px per bar (4 bars). | before: `qa/first-run-before.png` (3-bar playlist), after: `qa/channel-rack-default-after.png` (playlist), `qa/piano-roll-zoom-after.png` |
| Piano roll | Velocity bars were plain lines, and notes carried no name. | Bars end in a round head; notes at least 26 px wide show their key name ("C4", "G#3"), matching the keyboard labels. | before: `piano-roll.png`, after: `qa/piano-roll-velocity-after.png`, `qa/piano-roll-labels-after.png` |
| Hint bar | The first-run hint was cut off ("...hold fn..."). | The hint wraps to a second line in a smaller size instead of being cut. | before: `qa/first-run-before.png`, after: `qa/hint-bar-after.png` |

## Deferred

These need changes outside the panel crates, or could not be checked on screen in the second pass.

| Panel | Problem | Why deferred | Evidence |
| --- | --- | --- | --- |
| Mixer | The strip context menu lists colour names with no swatches. | A context menu cannot be opened from a capture script, so a change could not be checked on screen. | not kept |
| Channel rack | Right-clicking a channel name opens the menu while the name button's tooltip is still drawn over its top items. It clears as soon as the pointer moves. | Tooltip and menu layering in the UI kit. | not kept |
| Toolbar | Tempo shows as two boxes ("140." and "000") where FL has one "140.000" display. | Known layout choice. | `playlist.png` |

## Checked and fine

- Piano roll title bar: lane dropdown, Porta, Slide, colour swatch and ghost icon fit with no overlap. The lane dropdown lists Velocity, Pan, Release, Mod X and Mod Y.
- Mixer strip at 56 px: the phase, swap and FX toggles fit, and so do the mute LED and both knobs (pan, stereo separation). The knobs nearly touch but do not overlap. Long names such as "Insert 10" end in an ellipsis.
- Mixer effect slot menu (Open editor, Replace, Rename, Move up, Move down, Remove effect).
- Channel rack menu, graph editor (velocity bars under the selected channel) and swing knob.
- Playlist clip menu (from the clip's corner triangle) and track header menu.
- Browser tree with nested folders and sample rows with star toggles.
- Toolbar: pattern/song toggle glyphs, transport, time signature, the snap selector, the pattern selector and window buttons.

## Capturing

GPUI stops drawing while the display sleeps, so a capture from a sleeping display shows the last frame drawn. Wake the display first (`caffeinate -u -t 1`), bring the app to the front, then capture the window with `screencapture -x -o -l <window id>`.

On a locked session the window counts as occluded, so GPUI draws only its first frame and later changes (MCP `show_panel`, clicks) never reach the screen. The second pass worked around this locally, without committing it: a `[patch.crates-io]` copy of `gpui-fast-macos` that ignores the occlusion state, and one launch per layout with `openstudio <project.osp>`, where the project's saved `panels` set what is open and where.
