# FL visual QA

A visual pass over every panel after the FL parity PRs (#13 to #20). Each panel was captured from a debug build on macOS with the Night drive demo (`assets/demo/night-drive.osp`) loaded, in a 1440x932 window. Panels were opened over MCP live mode (`show_panel`, `open_piano_roll`) and by clicking. The layout notes compare each capture with the "visual" sections of `docs/fl-parity.md`.

Screenshots in `assets/screenshots/` are refreshed from this pass. `assets/screenshots/qa/` keeps the captures that show a problem.

## Fixed in this pass

| Panel | Problem | Fix | Evidence |
| --- | --- | --- | --- |
| Playlist, piano roll | Zoomed out, the bar numbers in the ruler ran into each other ("2829303132"). | Bar labels skip to every 2, 4, 8... bars so they stay 28 px apart, as FL thins its ruler. `bar_label_stride` in `crates/editors/src/shared/snap.rs`. | before: `qa/playlist-ruler-before.png`, after: `playlist.png` |
| Knob editor | Parameter names wrap to one or two lines, so the value under each knob sat at a different height across a row ("Saw" vs "0.00" in row 1). | Every name reserves two 16 px lines. | before: `qa/knob-editor-before.png`, after: `knob-editor.png` |
| Browser | The search placeholder was cut mid-word, ending in "proje". | Shorter placeholder: "Search the browser". | `browser.png` |

## Deferred

These need changes outside the layout-only scope of this pass, or are FL layout gaps rather than breakage.

| Panel | Problem | Why deferred | Evidence |
| --- | --- | --- | --- |
| Mixer | With an insert selected, the send triangles under each strip and the "No sends" line in the insert column are cut off at the bottom of the default mixer window. The strip is a few pixels taller than the 360 px default panel since the tools row and the stereo separation knob were added. | The default size is `DEFAULT_PANELS` in `crates/core/src/config.rs`. | `qa/mixer-sends-clipped.png` |
| Mixer | Maximized, the strips keep their fixed height and leave the lower half of the window empty. FL stretches the faders. | Needs a flexible fader height, which is more than a config change. | `qa/mixer-maximized.png` |
| Mixer | The output selector of an insert reads "To 0" instead of naming Master. | Label change, not a layout fix. | `mixer.png` |
| Mixer | The strip context menu lists colour names with no swatches. | Menu content, not layout. | not kept |
| Channel rack | The default 640x320 rack shows 8 of 13 demo channels and 21 of 32 steps. Both scroll, but there is no visible scroll bar. | Default size lives in `crates/core/src/config.rs`. `channel-rack.png` uses the maximized rack. | `channel-rack.png` |
| Channel rack | The channel settings popup (click a sampler channel's name) shows pan, volume, mixer track and root key controls with no labels, beside the sample name. FL's channel settings window has tabs and a waveform. | New UI, not a fix. | `qa/sampler-settings.png` |
| Channel rack | Right-clicking a channel name opens the menu while the name button's tooltip is still drawn over its top items. It clears as soon as the pointer moves. | Tooltip and menu layering in the UI kit. | not kept |
| Playlist, piano roll | A new editor opens at about 345 px per bar, so the playlist shows 3 bars. FL opens much further out. | `INITIAL_SCALE` is shared by both editors and is a behaviour change. | not kept |
| Piano roll | Velocity bars are plain lines without FL's round head, and notes carry no name label. | Drawing features. | `piano-roll.png` |
| Toolbar | Tempo shows as two boxes ("140." and "000") where FL has one "140.000" display. | Known layout choice. | `playlist.png` |
| Hint bar | The first-run hint is cut off ("F1 lists the shortcuts. On Mac laptops, hold fn..."). | The hint bar width is set by the toolbar layout in the app crate. | not kept |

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
