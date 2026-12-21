# FL Studio parity matrix

FL Studio UI and interaction behaviour compared with FeatherDAW, panel by panel. Every FL row cites the Image-Line online manual (fetched 2026-12-11). Each citation links its manual URL; [Sources](#sources) lists them all. A row marked "unverified" means the fetched manual text did not state the behaviour.

Columns:

- FL: gesture -> result, as the manual states it.
- Src: manual page and anchor.
- FeatherDAW: current behaviour with `file:line`, or "missing" when no handler was found.
- Gap: none, partial or missing.
- Pri: P0 (core FL workflow), P1 (frequent), P2 (nice to have).

Keys are written Windows style (Ctrl, Alt). On macOS FeatherDAW maps Ctrl to Cmd through `studio_ui::primary_shortcut!`.

## Manual conflict on clip double-click

Two manual pages disagree about double-clicking a Pattern Clip:

- [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) and [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm) say double-click opens the Piano roll (or Channel Rack / Event Editor, per the Playlist menu "Edit patterns in" setting). Alt+double-click opens the opposite editor. The clip menu entry "Edit pattern" opens the Piano roll if the pattern has content, else the Channel Rack [pl-clipmenu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ClipMenus).
- [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) lists "Double Left-click on clip/pattern: Open properties".

This matrix treats [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) as authoritative, because it is the dedicated section and names the setting that controls it. The fetched text does not say which "Edit patterns in" mode is the default. Double-clicking a clip's title bar opens Channel Settings [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting).

## Playlist

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| PL1 | Double-click Pattern Clip -> open its pattern in Piano roll (or Channel Rack / Event Editor per "Edit patterns in") | [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) | Double-click opens the pattern per "Edit patterns in": `crates/editors/src/shared/types/editor/pointer.rs:30`, `crates/state/src/workspace_state/state.rs:250` | none | P0 |
| PL2 | Alt+double-click Pattern Clip -> open the other editor (Channel Rack when Piano roll is default) | [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) | Alt+double-click opens the other editor: `crates/editors/src/shared/types/editor/pointer.rs:30` (`alternate`) | none | P0 |
| PL3 | "Edit patterns in" setting: Automatic, Channel rack, Piano roll, Piano roll or event editor, plus "Scroll to position" | [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) | Menu `crates/editors/src/shared/header.rs:381` with Automatic, Channel rack, Piano roll and a "Scroll to position" toggle; piano roll reveal `crates/editors/src/shared/types/editor.rs:249`. No event editor exists, so that choice is absent; the setting lasts for the session | partial | P1 |
| PL4 | Double-click clip title bar -> Channel Settings | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | Double-click an audio clip's title bar, or its menu's Channel settings, opens the channel's settings: `crates/editors/src/shared/types/editor/pointer.rs:256`, `crates/editors/src/shared/types/editor/arrangement.rs:437`. Pattern clips open their pattern (PL1) | none | P1 |
| PL5 | Clip menu icon at clip top-left: Preview, Select source, Edit pattern, Rename and recolor, Make unique, Select all similar, Delete, Chop | [pl-clipmenu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ClipMenus) | Top-left icon opens the menu `crates/editors/src/shared/types/editor/pointer.rs:230`, items `crates/editors/src/shared/types/editor/arrangement.rs:574`; Chop (bar, beat, step) `arrangement.rs:103`, core `crates/core/src/edit/chop.rs:94`, MCP `chop_clips`; Preview `arrangement.rs:171`, Stop ends it | none | P0 |
| PL6 | Draw tool (P): left-click adds selected clip, drag repositions before release | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | Draw tool, key P: `crates/editors/src/playlist/actions.rs:6`, place-and-drag `pointer.rs:205` | none | P0 |
| PL7 | Paint tool (B): click-drag paints multiple clips | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | Brush mode: `actions.rs:7`, `pointer.rs:193` | none | P1 |
| PL8 | Delete (D), Mute (T), Slice (C), Select (E), Zoom (Z) tools | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | `actions.rs:8`-`actions.rs:12`, toolbar `crates/editors/src/shared/header.rs:26` | none | P1 |
| PL9 | Slip edit tool (S): slide clip content inside fixed start/end | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | Slip tool (S): `crates/editors/src/shared/header.rs:45`, test `crates/editors/src/shared/types/editor/arrangement_tests.rs:252` | none | P1 |
| PL10 | Play selected tool (Y): click clip to play it | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | missing | missing | P2 |
| PL11 | Right-click clip -> delete; right-drag deletes many | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | Right button maps to Delete brush: `pointer.rs:171` | none | P0 |
| PL12 | Ctrl+drag -> rectangle select; Ctrl+Shift adds to selection | [pl-editing](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Editing) | `pointer.rs:170`, shift keeps base selection `pointer.rs:178` | none | P0 |
| PL13 | Shift+drag selection -> copy (clone) | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | `pointer.rs:250` (`clone: event.modifiers.shift`) | none | P1 |
| PL14 | Resize clip: Shift+drag start/end in Draw/Paint; resize from left needs "Allow resizing from the left" | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | Drag either edge in Draw or Paint, the start edge included: `crates/editors/src/shared/resize.rs:24`, `crates/editors/src/shared/types/editor/pointer.rs:376` | none | P1 |
| PL15 | Alt held -> bypass snap | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | `pointer.rs:204` passes `event.modifiers.alt` to snapping | none | P1 |
| PL16 | Middle-drag -> pan view | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | `pointer.rs:108` | none | P1 |
| PL17 | Ctrl+wheel -> zoom at cursor | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | `pointer.rs:352` | none | P1 |
| PL18 | PgUp/PgDn zoom; Shift+0 center; Shift+1..3 quick zoom; Shift+4 show all; Shift+5 zoom selection | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | `actions.rs:28`-`actions.rs:35` | none | P2 |
| PL19 | Ctrl+Right-drag zoom to area; Ctrl+Right-click unzoom; Ctrl+Shift+Right-click zoom to clip | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | missing | missing | P2 |
| PL20 | Click ruler -> move play position | [pl-timeline](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_TimeLine) | `pointer.rs:118` | none | P0 |
| PL21 | Ctrl+drag ruler -> timeline selection (plays as loop, renders as section); double-click ruler clears it | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | Ctrl+drag ruler sets it, double-click clears: `crates/editors/src/shared/types/editor/arrangement.rs:477`; song playback loops over it `crates/engine/src/renderer/renderer/commands.rs:196`; export can render just it `crates/app/src/components/workspace/export.rs:147` | none | P1 |
| PL22 | Time markers: Alt+T add, right-click marker menu (loop, skip, pause, time signature, rename) | [pl-timeline](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_TimeLine) | missing | missing | P1 |
| PL23 | Ctrl+B duplicate selection right; Ctrl+C/X/V; Ctrl+A select all; Ctrl+D deselect | [pl-menu-edit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu) | `actions.rs:14`-`actions.rs:19` | none | P0 |
| PL24 | Del -> delete selection | [pl-menu-edit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu) | `actions.rs:13` | none | P0 |
| PL25 | Shift+arrows -> move selection by snap / track | [pl-menu-edit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu) | `actions.rs:20`-`actions.rs:23` | none | P1 |
| PL26 | Alt+M / Alt+Shift+M mute / unmute selection; Shift+I invert | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | `actions.rs:24`-`actions.rs:26` | none | P2 |
| PL27 | Home -> playhead to song start | [pl-timeline](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_TimeLine) | `actions.rs:27` | none | P1 |
| PL28 | Ctrl+Up/Down change selected track | [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm) | `actions.rs:36`-`actions.rs:37` | none | P2 |
| PL29 | Ctrl+G merge selected clips; Shift+Ctrl+G merge similar | [pl-merge](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#merge_clips) | missing | missing | P2 |
| PL30 | Shift+Ctrl+V / Shift+V+drag -> make clip unique | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | Ctrl+Shift+V: `crates/editors/src/playlist/actions.rs:40`; clip menu Make unique | none | P1 |
| PL31 | Shift+G group clips, Alt+G ungroup | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | missing | missing | P2 |
| PL32 | Ctrl+Ins / Ctrl+Del insert / delete space by timeline selection | [pl-playwithtime](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#playwithtime) | missing | missing | P2 |
| PL33 | Shift+Q quick quantize clip starts | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | missing | missing | P2 |
| PL34 | Alt+Right-click clip -> audition | [pl-clipedit](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting) | missing | missing | P2 |
| PL35 | Track header mute icon: click mute; Ctrl+click or right-click solo; Shift+click lock | [pl-muteswitch](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#MuteSwitch) | Click mutes, Ctrl+click or right-click solos, Shift+click locks (ringed LED; solos skip it): `crates/editors/src/shared/types/editor/pointer.rs:436`, core `crates/core/src/edit/build.rs:167`, MCP `solo_playlist_track` and `mute_locked` | none | P1 |
| PL36 | Track header right-click menu: rename/color/icon, auto name, track mode, group with above, insert/delete/clone track | [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm) | Track menu: rename and color, Change icon, Auto name, Group with above track, track mode, insert, clone, delete: `crates/editors/src/shared/types/editor/arrangement.rs:892`; core `crates/core/src/edit/build.rs:216`; header icon and group indent `crates/editors/src/shared/types/drawing.rs:265`; Alt+click mutes, Alt+right-click solos the group; MCP `auto_name_playlist_track`, `icon`/`grouped` settings | none | P1 |
| PL37 | Drag track divider -> resize track height | [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm) | missing | missing | P2 |
| PL38 | Shift+wheel on track area -> reorder tracks | [sc-playlist](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist) | missing | missing | P2 |
| PL39 | Drop instrument/audio on track header -> Instrument/Audio track (Track Mode) | [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm) | Audio file drop onto playlist creates clip: `crates/editors/src/playlist/interaction.rs:37`; no track-mode linking | partial | P2 |
| PL40 | Picker panel (Alt+P): click to select then click playlist to place, or drag; filter tabs Patterns/Audio/Automation | [pl-picker](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_picker_panel) | Picker `crates/editors/src/playlist/pattern_picker.rs:153`, Alt+P `crates/editors/src/playlist/actions.rs:42` | none | P0 |
| PL41 | Picker right-click pattern menu (rename, transpose, render, delete); Shift+click rename | [pl-picker](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_picker_panel) | Right-click menu: Rename, Transpose (octave or semitone either way), Delete `crates/editors/src/playlist/pattern_picker.rs:188`; Shift+click renames `:161`; MCP `transpose_pattern`. No render item: bouncing to a picker-only audio clip is not built (use `bounce_pattern` or the clip menu's Consolidate) | partial | P1 |
| PL42 | Project Picker (Ctrl+F8) | [pl-projectpicker](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ProjectPicker) | missing | missing | P2 |
| PL43 | Arrangements dropdown on Playlist title bar (clone, rename, delete, merge) | [pl-arrangements](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#arrangements) | missing | missing | P2 |
| PL44 | Clip focus tabs (Audio / Automation / Pattern) bring a type to the top of stacks | [pl-focus](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#General_Clips) | missing | missing | P2 |
| PL45 | Middle-click+Right-click -> context tool menu | [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) | missing | missing | P2 |
| PL46 | Performance mode (Ctrl+P) | [pl-editin](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn) | missing (Ctrl+P is count-in globally, `crates/app/src/keymap/keymap.rs:17`) | missing | P2 |

### Playlist visual

FL title bar, left to right: Playlist menu arrow, Snap selector, tool icons (Draw, Paint, Delete, Mute, Slip, Slice, Select, Zoom, Play selected), Play/Pause, Arrangements dropdown, Clip Source menu. Below the title bar sits the Clip focus selector with three tabs (Audio, Automation, Pattern), each with option toggles under it (Show fades and Stretch for audio; Step and Slide for automation; Note / Chan / Pat color mode for patterns), plus a "+" icon to add instrument or audio tracks [pl-toolbar](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons) [pl-focus](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#General_Clips). Each clip has a menu icon in its top-left corner and a title bar with its name [pl-clipmenu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ClipMenus) [pl-patterns](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_patterns.htm). Track headers show a name, color square, optional icon, a mute/solo icon, and Track Mode icons for audio or instrument tracks [pl-tracks](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm). The scroll bar can carry a mini playlist preview [pl-view](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu).

FeatherDAW title bar: menu triangle (snap submenu, time ruler toggle, show all), magnet snap menu, seven tool buttons, "Playlist" label, "Time" ruler button (`crates/editors/src/shared/header.rs:256`). Missing against FL: Slip and Play-selected tool icons, Play/Pause icon, Arrangements dropdown, Clip Source menu, Clip focus tabs and their option toggles, the "+" track icon, per-clip menu icon, track color square and icon, track-mode icons, mini preview on the scroll bar.

## Channel rack and step sequencer

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| CR1 | Left-click channel button -> open/close Channel Settings and plugin UI | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 9) | Click selects and opens Channel Settings or the plugin; the modal closes on a second click outside: `crates/panels/src/channel_rack/channel_row.rs:218` | none | P0 |
| CR2 | Right-click channel button -> Channel Operations menu (Piano roll, Graph editor, Rename/recolor/icon, Clone, Delete, Fill each 2/4/8 steps, Cut/Copy/Paste, Burn MIDI) | [cr-rightclick](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channel_rightclickmenu) | Channel menu incl. Random color and Change icon: `crates/panels/src/channel_rack/channel_menu.rs:166`, `:177`. Burn MIDI is not in the current manual's channel menu | none | P0 |
| CR3 | Channel button menu "Piano roll" -> open the channel's Piano roll | [cr-rightclick](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channel_rightclickmenu) | Channel menu Piano roll: `crates/panels/src/channel_rack/channel_menu.rs:115` | none | P0 |
| CR4 | Rename channel via the channel menu rename item (name dialog: F2 random color, F3 last color) | [cr-rightclick](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channel_rightclickmenu) | Inline rename with F2 random color, F3 last color: `crates/panels/src/channel_rack/channel_row.rs:165`, `crates/panels/src/channel_rack/channel_menu.rs:58` | none | P1 |
| CR5 | Ctrl+left-click channel button -> preview channel sound | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 9) | Ctrl+click previews on mouse down: `crates/panels/src/channel_rack/channel_row.rs:211` | none | P1 |
| CR6 | Alt+click channel button -> open plugin without closing others | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 9) | missing | missing | P2 |
| CR7 | Mini piano-roll preview: left-click shows/hides Piano roll; right-click opens it centered on clicked notes | [cr-prpreview](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_pianorollpreview) | Left-click toggles the piano roll; right-click opens it at the clicked time: `crates/panels/src/channel_rack/step_grid.rs:117`, `crates/editors/src/shared/types/editor.rs:249` | none | P0 |
| CR8 | Step left-click on, right-click off, drag paints | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 13) | `step_grid.rs:118`-`:135` | none | P0 |
| CR9 | Graph editor (Ctrl+K): per-step Note, Velocity, Release, Fine pitch, Pan, Mod X/Y, Shift; Ctrl scales all, right-drag ramps, Alt+click resets | [cr-graph](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_grapheditor) | Cmd/Ctrl+K graph lane for velocity, pan, release, Mod X, Mod Y and fine pitch; drag sets, Ctrl+drag scales every bar, right-drag draws a ramp, Alt+click resets: `crates/panels/src/channel_rack/graph.rs`. MCP sets the same note fields with `write_notes`. No note or shift lanes: a step is a note on the lane key and the step grid, so a per-step key or offset would turn the lane into piano roll notes | partial | P1 |
| CR10 | Mute LED: click mute; Ctrl+click or Alt+click solo; right-click menu "Solo"; Shift+click lock | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 12) | Click mutes, Ctrl/Alt+click solos, Shift+click locks (solos skip it; ring on the LED): `crates/panels/src/channel_rack/channel_row.rs:129`; right-click menu with Solo and Lock state `channel_row.rs:674`; MCP `mute_locked` channel setting. Alt+click solos rather than muting a filter group: FeatherDAW has no channel filter groups | none | P1 |
| CR11 | Channel selector: left-click select/focus; right-click toggle; right-drag multi-select; double-click select all | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 10) | Left `channel_row.rs:344`, right toggle `channel_row.rs:351`; no right-drag, no double-click select all | partial | P2 |
| CR12 | Pan and volume knobs per channel | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (sections 7, 8) | `channel_row.rs:375` knobs with automation context actions | none | P1 |
| CR13 | Mixer track selector: drag vertically to route (Alt+M shows/hides) | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 14) | LCD drag routes: `channel_row.rs:127`, `:134`; always shown, no Alt+M | partial | P2 |
| CR14 | Pattern length control: drag, 1 to 512 steps or Auto | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 4) | LCD drag/step: `crates/panels/src/channel_rack/header.rs:68`; no Auto | partial | P2 |
| CR15 | Global swing knob | [cr-swing](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_swingmix) | Rack header swing knob: `crates/panels/src/channel_rack/header.rs:67`; per-channel Swing mix in channel settings | none | P1 |
| CR16 | Display filter groups (PgUp/PgDn cycle, right-click add/rename/delete) | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (filter groups) | Stub dropdown with only "All": `header.rs:56`-`:66` | partial | P2 |
| CR17 | Channel options menu: Add one, Clone (Alt+C), Delete (Alt+Del), Move up/down (Alt+arrows), Sort, Group, Color, Zip, Assign to free mixer track (Ctrl+L) | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 1) | Menu `header.rs:83`: add sampler, clone, delete, move, route, copy/cut/paste/shift steps. No sort, group, color, zip, transpose, swing macros | partial | P1 |
| CR18 | Alt+C clone, Alt+Del delete, Alt+Up/Down move, Ctrl+L route | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | `crates/panels/src/channel_rack/actions.rs:29`-`:37` | none | P1 |
| CR19 | Up/Down select channel; 1..0 mute first 10; Ctrl+1..0 solo | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | `actions.rs:27`-`:28`, `actions.rs:78`-`:80` | none | P2 |
| CR20 | Ctrl+C/X/V copy steps; Shift+Ctrl+Left/Right shift steps; Ctrl+Enter focus Playlist | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | `actions.rs:38`-`:62` | none | P2 |
| CR21 | Alt+G group, Alt+Z zip, Alt+U unzip, Alt+M mixer selectors | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | missing | missing | P2 |
| CR22 | Shift+wheel over channel -> move channel up/down | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | Shift+wheel changes the selected channel instead: `crates/panels/src/channel_rack/component.rs:171`-`:182` | partial | P2 |
| CR23 | Shift+wheel on rack title bar -> change pattern | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | missing | missing | P2 |
| CR24 | Looping controls (loop icon, per-channel Bar/Beat/Step) | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (section 5) | missing | missing | P2 |
| CR25 | Red channel button for missing sample/plugin | [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm) (red buttons) | missing | missing | P2 |
| CR26 | Drag sample onto channel -> load it | [br-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent) | `channel_row.rs:197` | none | P1 |

### Channel rack visual

FL title bar: Channel options menu arrow, display filter selector, global swing knob, pattern length, loop icon, Graph editor and Step/Piano roll view switches, Loop Starter icon [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm). Each row, left to right: mute LED, pan knob, volume knob, mixer track selector, channel button (with instrument-track or audio-track icon on its left, lock icon when bound to a controller), channel selector LED with activity light, then steps or the mini piano-roll preview [cr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm). A "+" button below the rows adds plugins (section 15).

FeatherDAW title bar: options menu arrow, "All" filter dropdown, pattern length LCD (`header.rs:41`). Rows have mute LED, pan knob, volume knob, mixer track LCD, channel name button with an instrument/sample glyph, selector LED (`channel_row.rs`). Missing against FL: swing knob, loop icon, Graph editor and view switches, track-mode icons on channel buttons, lock icon, red missing-content state.

## Piano roll

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| PR1 | Draw (P): click adds note, drag repositions; right-click deletes | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | `crates/editors/src/piano_roll/actions.rs:6`, `pointer.rs:205`, right delete `pointer.rs:171` | none | P0 |
| PR2 | Paint (B), Delete (D), Mute (T), Slice (C), Select (E), Zoom (Z) | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | `actions.rs:7`-`actions.rs:12` | none | P1 |
| PR3 | Paint drum sequencer mode (N) | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | missing | missing | P2 |
| PR4 | Interpolate (I) in event editor | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | missing | missing | P2 |
| PR5 | Play selected / scrub tool (Y) | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | missing | missing | P2 |
| PR6 | Double-click note -> Note Properties dialog: PAN, VEL, REL, MODX, MODY, Slide, Porta, Color, Time, Duration; applies to whole selection | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (Note Properties Dialog) | Note Properties dialog with every field, applied to the selection: `crates/editors/src/piano_roll/note_properties.rs:13` | none | P1 |
| PR7 | Ctrl+click / Ctrl+drag select; Ctrl+Shift add | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | `pointer.rs:170` | none | P0 |
| PR8 | Shift+drag selection -> copy | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | `pointer.rs:250` | none | P1 |
| PR9 | Resize from note end with double-arrow cursor | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | Right-edge resize: `pointer.rs:245` | none | P0 |
| PR10 | Shift+arrows nudge by snap; Alt+arrows nudge by pixel/tick | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | `actions.rs:20`-`:23`, `actions.rs:38`-`:39` | none | P2 |
| PR11 | Ctrl+Up/Down transpose selection one octave | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | `actions.rs:36`-`:37` | none | P1 |
| PR12 | Alt+wheel over note -> change selected note property; Ctrl+Alt+wheel fine | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (mouse-wheel property) | Alt+wheel changes velocity only: `pointer.rs:360` | partial | P2 |
| PR13 | Click preview keyboard -> preview note | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | `pointer.rs:286` | none | P1 |
| PR14 | Ctrl+click keyboard -> select all notes of that pitch | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | missing | missing | P2 |
| PR15 | Event editor lane with target selector (velocity, pan, release, Mod X/Y, pitch, automation); Shift+F cycles | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | Lane targets velocity, pan, release, Mod X, Mod Y and fine pitch `crates/editors/src/piano_roll/lane_target.rs:11`, chosen from the header menu or cycled with Shift+F (`actions.rs:49`); MCP writes the same fields through `write_notes`. No automation target: patterns hold no channel automation events | partial | P1 |
| PR16 | Shift+Enter flip separator (show/hide event editor) | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | `actions.rs:46` | none | P2 |
| PR17 | Ghost notes from other channels in the pattern; Alt+V toggle; ghost panel picks channels | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (Ghost Notes) | Same-pattern ghosts drawn: `crates/editors/src/shared/types/drawing.rs:488`; Alt+V toggles (`crates/editors/src/piano_roll/actions.rs:56`); the piano roll menu's "Ghost channels" submenu picks which channels show (`crates/editors/src/shared/header.rs`), kept in `WorkspaceState::ghost_notes` for the session; double right-click on a ghost switches channel; MCP `set_ghost_notes` and `ghost_notes` in `describe_ui` | none | P1 |
| PR18 | Double right-click ghost note -> switch to that channel | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (Ghost Notes) | Double right-click ghost switches channel: `crates/editors/src/shared/types/editor/pointer.rs:216` | none | P1 |
| PR19 | Target channel dropdown in title bar; mouse-wheel over it changes channel | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | Dropdown and wheel stepping: `crates/editors/src/shared/header.rs:177`-`:210` | none | P1 |
| PR20 | G / K select channel above / below; H / J above / below with notes | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | G/K `actions.rs:43`-`:44`; H/J missing | partial | P2 |
| PR21 | Slide toggle (S) and Portamento toggle (O) per note | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (slides) | Slide (S) and Portamento (O) toggles `crates/editors/src/piano_roll/actions.rs:47`-`:48`; playback glides `crates/engine/src/voice/rules.rs:169` | none | P1 |
| PR22 | Note color groups (16 colors, map to MIDI channels) | [pr-colorgroups](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#Pianoroll_ColorGroups) | missing | missing | P2 |
| PR23 | Snap to scale (left-click toggle, right-click choose scale and root) | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | Scale menu: `header.rs:225`; toggle Alt+S `actions.rs:52` | partial | P2 |
| PR24 | Chord stamp tool | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | `header.rs:233` | none | P2 |
| PR25 | Ctrl+G glue, Ctrl+U quick chop, Ctrl+L quick legato, Shift+Q quantize starts | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | `actions.rs:49`, `:48`, `:42`, `:41` | none | P2 |
| PR25b | Quick quantize: Ctrl+Q on Windows, Cmd+Opt+Q on Mac | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | Bound as primary+Alt+Q (`actions.rs:40`): matches on macOS, is Ctrl+Alt+Q on Windows/Linux | partial | P2 |
| PR26 | Alt+S Strum tool; Alt+G ungroup | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | Alt+S strums (`crates/editors/src/piano_roll/actions.rs:57`), Shift+G groups and Alt+G ungroups (`:58`, `:59`; Alt+Shift+G groups while the typing keyboard is on, where Shift+G selects the channel above); clicking a grouped note selects the group `crates/editors/src/shared/types/editor/edits.rs`; FLP import keeps groups; MCP `group` on `write_notes` and `get_pattern` | none | P1 |
| PR27 | Alt+R Randomize tool | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | Alt+R humanize: `actions.rs:50` | partial | P2 |
| PR28 | Shift+6 fit notes horizontally | [sc-pianoroll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll) | `actions.rs:45` | none | P2 |
| PR29 | Ctrl+drag ruler / double-click ruler -> select time range | [pr-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using) | missing (ruler click sets position, `pointer.rs:118`) | missing | P2 |
| PR30 | Right-click Tools icon -> Chord Progression; middle-click -> Riff Machine | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | missing | missing | P2 |
| PR31 | Selection stretch handle; Right-Shift+drag stretches | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) (stretch handle) | missing | missing | P2 |
| PR32 | Middle-drag pan | [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm) | `pointer.rs:108` | none | P1 |

### Piano roll visual

FL title bar: Tools menu, Snap, Snap to scale (note icon), Chord stamp, Draw, Paint, Paint drum, Delete, Mute, Interpolate, Slice, Select, Zoom, Play selected, Play/Pause, target Channel dropdown, event editor target selector, Portamento toggle, Slide toggle, note color selector, ghost note menu icon [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm). Left edge has the preview keyboard; a draggable splitter separates the event editor; the ghost channel panel can sit at the upper right [pr](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm). Notes show slide triangles and portamento flags.

FeatherDAW title bar: menu triangle (notes, scale, chord, snap submenus), wrench, magnet, scale note, chord stamp, ghost toggle, tool buttons, "Piano roll - <channel>" caret menu (`crates/editors/src/shared/header.rs:163`). Missing against FL: Paint drum tool, Interpolate tool, Play-selected tool, Play/Pause, event editor target selector, Slide toggle, Portamento toggle, color group selector, ghost channel panel, splitter handle with right-click reset.

## Mixer

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| MX1 | Mute switch: click mute, right-click solo | [mx-mute](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MuteSwitch) | `crates/panels/src/mixer/strip.rs:294`-`:299` | none | P0 |
| MX2 | Ctrl+click or Alt+click solo; Ctrl+right-click unmute all; Shift+click lock; Alt+click solo with routed tracks | [mx-mute](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MuteSwitch) | missing | missing | P2 |
| MX3 | Rename track: F2, middle-click, or right-click "Rename / color" | [mx-inserts](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MixerInsertTracks) | F2 `crates/panels/src/mixer/actions.rs:24`, middle-click `crates/panels/src/mixer/strip.rs:282`, right-click menu `crates/panels/src/mixer/strip.rs:289` | none | P1 |
| MX4 | S solo current track | [sc-mixer](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_mixer) | `actions.rs:23` | none | P2 |
| MX5 | Ctrl+L link selected channels to selected mixer track | [sc-mixer](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_mixer) | `actions.rs:25` | none | P1 |
| MX6 | Alt+Left/Right or Shift+wheel move track | [mx-inserts](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MixerInsertTracks) | Alt+arrows `actions.rs:26`-`:27`; no Shift+wheel | partial | P2 |
| MX7 | Ctrl+A select all tracks; Ctrl+Shift+click multi-select | [sc-mixer](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_mixer) | Ctrl+A `actions.rs:28`; Ctrl+Shift+click not found | partial | P2 |
| MX8 | Send switch: click on destination to send from selected track; becomes level knob | [mx-send](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#TrackSendSwitch) | `strip.rs:305` send switch; send rows with level knob `crates/panels/src/mixer/sends.rs:157` | none | P1 |
| MX9 | Effect slot: click name opens plugin; slot arrow menu (Replace, Delete, Move up/down, Rename, presets) | [mx-effects](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Effects) [mx-fxmenu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#mixer_fxslot_menu) | Name click opens editor `crates/panels/src/mixer/effects.rs:168`; slot menu `effects.rs:101` with open, remove, move | partial | P1 |
| MX10 | Drag effect to reorder; Shift+wheel over slot moves it | [mx-effects](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Effects) | Menu move only: `effects.rs:207` | partial | P2 |
| MX11 | FX slot wet mix knob and mute LED | [mx-effects](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Effects) | Mix knob and enable LED: `effects.rs:174`, `effects.rs:184` | none | P2 |
| MX12 | 25 effect slots per track | [mx-effects](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Effects) | 10 slots: `MAX_EFFECT_SLOTS` in `crates/core/src/config.rs:19` | partial | P2 |
| MX13 | Track FX master switch (click bypass all, right-click open all UIs) | [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm) | missing | missing | P2 |
| MX14 | Pan knob and level fader (post-FX) | [mx-pan](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#mixer_pan) [mx-faders](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#LevelFaders) | `crates/panels/src/mixer/strip/controls.rs:28`, `:64` | none | P0 |
| MX15 | Stereo separation knob | [mx-faders](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#LevelFaders) | missing | missing | P2 |
| MX16 | Invert phase, swap L/R | [mx-phase](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Mixer_Phase) [mx-swap](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Mixer_StereoSwap) | missing | missing | P2 |
| MX17 | Record arm switch per track | [mx-arm](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#ArmTrackRecording) | missing in mixer strip (recording lives in `crates/app/src/components/workspace/recording.rs`) | missing | P2 |
| MX18 | Audio input/output selectors per track | [mx-in](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#AudioInput) [mx-out](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#AudioOutput) | missing in mixer strip | missing | P2 |
| MX19 | Track inspector (FX panel, EQ) show/hide | [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm) | Effect column per selected track: `effects.rs:30`; no EQ | partial | P2 |
| MX20 | Mixer menu (rename, link, routing, view, PDC) | [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm) | Menu with rename, solo, link, move, select all: `crates/panels/src/mixer/header.rs:42` | partial | P2 |
| MX21 | Add insert track icon (right-click: add one / multiple / from state) | [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm) | missing | missing | P2 |
| MX22 | Meter-wave view (Alt+W) | [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm) | missing | missing | P2 |

### Mixer visual

FL header icons: Mixer menu, multi-touch toggle, meter-wave view, extra track properties, track inspector toggle, add insert track [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm). Per track: phase invert and swap icons, FX master switch, track delay, record arm, peak meters, mute LED, pan, stereo separation, fader, send switch or send level, input/output selectors. The Current track (C) sits beside Master. Layout menu offers eight sizes from Compact to Extra large [mx](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm).

FeatherDAW: single menu arrow in the header (`header.rs:42`). Strips have number cell, name, meter, pan knob, fader, mute LED, send switch, route control (`strip.rs:115`). Missing against FL: the multi-touch, meter-wave, extra-properties, inspector, add-track header icons; phase, swap, FX master, track delay, arm, stereo separation, input/output; the Current track; layout sizes.

## Browser

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| BR1 | Click audio file -> preview (5 s unless "Full sample preview") | [br-menu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu) | Click previews: `crates/panels/src/browser/tree_row.rs:128` | none | P1 |
| BR2 | Shift+Up/Down step through items with preview, send to selected channel | [br-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent) | `crates/panels/src/browser/actions.rs:27`-`:28` | none | P1 |
| BR3 | Enter -> replace selected channel with item | [sc-browser](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_browser) | Enter loads audio into selected channel: `actions.rs:33`, `crates/panels/src/browser/rows.rs:255` | none | P1 |
| BR4 | Drag sample to Playlist (audio clip) or channel / mixer | [br-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent) | Playlist `crates/editors/src/playlist/interaction.rs:37`, channel `crates/panels/src/channel_rack/channel_row.rs:197`, mixer strip routes a new channel `crates/panels/src/mixer/component.rs:217` | none | P0 |
| BR5 | Ctrl+F search, F3 next match | [br](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm) | `actions.rs:26`, `actions.rs:35` | none | P2 |
| BR6 | Ctrl+Up collapse all | [br-menu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu) | `actions.rs:34` | none | P2 |
| BR7 | Backspace / Shift+Backspace navigation history | [sc-browser](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_browser) | missing | missing | P2 |
| BR8 | Tabs: All, Current project, Plugin database, Sounds, Starred; tab right-click menu | [br](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm) | Tabs All, Project, Plugins, Presets, Starred: `crates/panels/src/browser/types.rs:40`; no tab menu | partial | P2 |
| BR9 | Favorite (star) content | [br-menu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu) | Star toggle on files: `tree_row.rs:135` | none | P2 |
| BR10 | Double-click / right-click Open a .flp project | [br-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent) | Double-click opens `.osp` and `.flp`: `tree_row.rs:109`; `.flp` imports as an untitled project (`crates/project/src/io/flp`, [flp-import.md](flp-import.md)) | partial | P1 |
| BR11 | Right-click file/folder menu (send to channel, open in new tab, delete, shell menu) | [br-menu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu) | missing | missing | P2 |
| BR12 | Middle-click loads content on selected channel | [br-menu](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu) | missing | missing | P2 |
| BR13 | Docking left/right by dragging header word "Browser" | [br-using](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent) | missing (no dock logic found in `crates/app/src/components/workspace` or `crates/ui/src/floating_panel`; panels float) | missing | P2 |

### Browser visual

FL top bar: Browser menu, collapse structure, refresh, search field; user-editable tabs with icon or text; inline waveform and preview player at the bottom; extra-search folders in green font [br](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm). FeatherDAW: tab row and tree with glyph per row plus star toggle (`tree_row.rs`). Missing against FL: refresh icon, tab rename/icon menu, preview player panel, green extra-folder styling.

## Toolbar and main window

| # | FL | Src | FeatherDAW | Gap | Pri |
|---|---|---|---|---|---|
| TB1 | F5 Playlist, F6 Channel rack, F7 Piano roll, F9 Mixer, Alt+F8 Browser | [sc-windows](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_windows) [menu-view](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_view.htm) | `crates/app/src/keymap/config.rs:64`-`:70`, browser key `keymap.rs:69` | none | P0 |
| TB2 | F8 Plugin picker | [sc-windows](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_windows) | Toolbar button disabled: `crates/panels/src/toolbar/component.rs:152` | missing | P1 |
| TB3 | F10 MIDI settings, F11 song info, F12 close all, Esc close, Tab cycle, Enter max/min Playlist, F1 help | [sc-windows](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_windows) | `config.rs:15`, `:17`, `:78`, `:76`, `:80`, `:74`, `:84` | none | P1 |
| TB4 | Space play/stop; Ctrl+Space pause; L Pat/Song; R record | [sc-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_transport) [tb-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) | `config.rs:11`, `:13`, `:19`, `keymap.rs:45` | none | P0 |
| TB5 | Right-click Stop -> "Remember seek time"; double-click Stop -> panic | [tb-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) | missing | missing | P2 |
| TB6 | Ctrl+M metronome; Ctrl+P count-in; Ctrl+H panic; Ctrl+T typing keyboard; Backspace toggle snap | [sc-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_transport) | `config.rs:21`, `keymap.rs:17`, `config.rs:24`, `:30`, `:52` | none | P1 |
| TB7 | Ctrl+E step edit, Ctrl+B blend recording, Ctrl+I wait for input | [sc-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_transport) | Disabled buttons: `component.rs:99`, `:101`, `:102` | missing | P2 |
| TB8 | Pattern selector: click shows pattern; right-click lists all patterns; numpad +/- next/prev | [tb-pattern](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | Dropdown list `crates/panels/src/toolbar/pattern_selector.rs:55`; next/prev on `=`/`-` and numpad `+`/`-`: `crates/app/src/keymap/config.rs:56` | none | P1 |
| TB9 | F4 next empty pattern with naming dialog; Ctrl+F4 without naming; Shift+F4 first empty | [tb-pattern](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | F4 named, Ctrl+F4, Shift+F4: `crates/app/src/keymap/keymap.rs:95`-`:96` | none | P0 |
| TB10 | F2 rename/recolor pattern (repeat cycles colors) | [tb-pattern](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | F2 opens the rename dialog; F2 again cycles the pattern color: `crates/app/src/components/dialogs/component.rs:93`, `crates/app/src/components/workspace/patterns.rs:221` | none | P1 |
| TB11 | Shift+Ctrl+C clone, Shift+Ctrl+Del delete, Shift+Ctrl+Ins insert, Shift+Ctrl+Up/Down move pattern | [sc-numpad](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_numberpad) | Clone, insert, move, delete: `crates/app/src/keymap/keymap.rs:34`, `:97`, `:98`, `:106` | none | P1 |
| TB12 | Pattern options: Select in playlist, Split by channel, Transpose, Set time signature, Render as audio clip | [tb-pattern](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | Menu: next, previous, clone, rename (`pattern_selector.rs:47`) | partial | P2 |
| TB13 | Numpad 1..9 select pattern | [sc-numpad](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_numberpad) | missing | missing | P2 |
| TB14 | Tempo LCD drag; right-click presets, Tap, Half speed; fine-tune digits | [tb-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) [tb-tap](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#tap) | Tempo digits with drag and "Create automation" menu: `crates/panels/src/toolbar/tempo.rs:86`, `:148`; no tap, presets, half speed | partial | P2 |
| TB15 | Song position display; click and drag to move | [tb-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) | Time panel click toggles bars/time: `crates/panels/src/toolbar/transport.rs:129`; drag not found | partial | P2 |
| TB16 | Global Snap selector (used when local snap = Main) | [tb-snap](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#recordingoptions_panel) | `crates/panels/src/toolbar/snap_selector.rs:15` | none | P1 |
| TB17 | Hint bar shows hover description and value during adjustment | [tb-hint](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#HintBar) | Hint view in toolbar: `component.rs:130`; hint bar crate `crates/panels/src/hint_bar` | partial | P2 |
| TB18 | Ctrl+Z undo/redo toggle; Ctrl+Alt+Z undo step-by-step | [sc-global](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm) | Ctrl+Z undo, Ctrl+Alt+Z undo step, Ctrl+Shift+Z redo: `config.rs:32`-`:36` | partial | P2 |
| TB19 | Ctrl+S, Ctrl+Shift+S, Ctrl+N save new version, Ctrl+O, Ctrl+R export wav, Alt+0..9 recent | [sc-file](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_file) | `config.rs:38`-`:49` | none | P1 |
| TB20 | Ctrl+Shift+M export MIDI; Ctrl+Shift+R export mp3 | [sc-file](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_file) | missing | missing | P2 |
| TB21 | Ctrl+K open Graph editor (rack context) | [sc-rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack) | Ctrl+K is command palette globally: `config.rs:82` | partial | P2 |
| TB22 | Drag content over Playlist / Channel Rack / Piano roll buttons brings window to front | [tb](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | missing | missing | P2 |
| TB23 | Ctrl+F11 hide toolbar; right-click toolbar -> edit / presets | [tb](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) | missing | missing | P2 |
| TB24 | CPU panel double-click -> Plugin Performance Monitor | [tb](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) (CPU panel) | CPU graph display only: `transport.rs:219` | partial | P2 |
| TB25 | Multilink to controllers (Ctrl+J) | [tb-multilink](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#multi-links) | missing | missing | P2 |
| TB26 | Right-click any control > Link to controller: Remote control settings with Auto detect, Chan, Ctrl, mapping formula (Linear, Inverted, Log, Inverted log), Accept | [link-rc](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#Remote_Control) | Dialog `crates/panels/src/link_dialog/mod.rs`, menu entry `crates/panels/src/automation_menu/mod.rs`; channel and mixer volume/pan, sends, plugin params, tempo and transport buttons. CC, note (Hold mode) and pitch bend sources, min/max range, pickup | partial: no port, Omni-follows-selection, note Latch/Inc/Stay, user formulas or smoothing | P1 |
| TB27 | Tools > Last tweaked > Link to controller | [link](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm) [menu-tools](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm#link) | Tools menu `crates/state/src/menu/config.rs`, `crates/panels/src/link_dialog/mod.rs` `open_last_tweaked` | none | P1 |
| TB28 | Global links kept between projects; project links on the same control override them | [link-global](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#genericlink) | `AppSettings.controller_links`, `studio_core::active_links`; "Accept as global" in the dialog; Tools > Controller links lists, edits and removes both | partial: no focus-roving or volatile links | P2 |
| TB29 | Incremental (relative) mapping for endless encoders | [link-rc](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#Remote_Control) | Two's complement, sign-magnitude and offset-64 codes: `crates/core/src/project/link.rs` `relative_ticks` | partial: fixed 1/128 step, no 2x/4x or 1/10 step variants | P2 |
| TB30 | Controller moves record as automation when the record filter takes automation | [link](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm) | `crates/state/src/project_store/store/controllers.rs` `move_link` feeds `capture_automation` | none | P1 |
| TB31 | MIDI settings > Pickup (takeover mode) | [midi-settings](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_midi.htm) | Per link, `LinkMotion::next_position` | partial: per link, not one global switch | P2 |

### Toolbar visual

FL toolbar panels: menu bar (File, Edit, Add, Patterns, View, Options, Tools, Help), title and hint bar with sync indicator, transport (Pat/Song, Play, Stop, Record), tempo with fine digits and tap, song position, monitor volume and master pitch, global snap, multilink, time panel, pattern panel, output oscilloscope with peak meter, CPU/memory panel, chord panel, shortcut icons (Arrange, Auto scroll, Grouping, Quick tweak, Edison, Plugin and Project picker, Metronome, Blend, Count-in, Loop record, One-click record, Render, Save as, Step edit, Typing keyboard) [tb](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm) [tb-transport](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) [tb-pattern](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm).

FeatherDAW toolbar (`crates/panels/src/toolbar/component.rs:91`-`:152`): menu bar, metronome, wait-for-input (disabled), count-in, step edit (disabled), blend (disabled), typing keyboard, time panel, monitor, CPU, undo, save, render, hint, transport, tempo, time signature, snap selector, pattern selector, window buttons (Playlist, Channel rack, Piano roll, Browser, Mixer), plugin picker (disabled). Missing against FL: tap tempo, master pitch, multilink, output scope, chord panel, auto scroll, grouping, Edison, project picker, loop record icon, one-click record icon, toolbar edit mode.

## Open P0/P1 gaps, ranked

Every P0 row is closed. These P1 rows are still open or partial:

1. PR15: event lane has no automation target.
2. CR9: graph editor has no note or shift lanes.
3. PL22: time markers (Alt+T) for skip, pause and time signature.
4. TB2: F8 plugin picker.
5. PL3: "Edit patterns in" has no event editor target yet.
6. PL41: picker menu has no Render item.

## Sources

- link: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm
- link-rc: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#Remote_Control
- link-global: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#genericlink
- menu-tools: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm#link
- midi-settings: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_midi.htm
- pl-tracks: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm
- pl-toolbar: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_ToolbarIcons
- pl-arrangements: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#arrangements
- pl-muteswitch: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#MuteSwitch
- pl-timeline: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_TimeLine
- pl-focus: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#General_Clips
- pl-picker: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_picker_panel
- pl-projectpicker: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ProjectPicker
- pl-editing: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Editing
- pl-clipedit: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Clipediting
- pl-playwithtime: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#playwithtime
- pl-clipmenu: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#ClipMenus
- pl-menu-edit: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu
- pl-merge: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#merge_clips
- pl-view: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#Playlist_Menu
- pl-editin: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#EditIn
- pl-patterns: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_patterns.htm
- cr: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm
- cr-rightclick: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channel_rightclickmenu
- cr-graph: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_grapheditor
- cr-prpreview: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_pianorollpreview
- cr-swing: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm#channelrack_swingmix
- pr: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm
- pr-using: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#pianoroll_using
- pr-colorgroups: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm#Pianoroll_ColorGroups
- mx: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm
- mx-inserts: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MixerInsertTracks
- mx-mute: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#MuteSwitch
- mx-send: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#TrackSendSwitch
- mx-effects: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Effects
- mx-fxmenu: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#mixer_fxslot_menu
- mx-pan: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#mixer_pan
- mx-faders: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#LevelFaders
- mx-phase: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Mixer_Phase
- mx-swap: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#Mixer_StereoSwap
- mx-arm: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#ArmTrackRecording
- mx-in: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#AudioInput
- mx-out: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#AudioOutput
- br: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm
- br-menu: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#Browser_Menu
- br-using: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm#UsingBrowserContent
- tb: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm
- tb-hint: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#HintBar
- tb-transport: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport
- tb-tap: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#tap
- tb-snap: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#recordingoptions_panel
- tb-multilink: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#multi-links
- tb-pattern: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm
- menu-view: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_view.htm
- sc-global: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm
- sc-file: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_file
- sc-numpad: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_numberpad
- sc-rack: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_channelrack
- sc-transport: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_transport
- sc-windows: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_windows
- sc-mixer: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_mixer
- sc-playlist: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_playlist
- sc-pianoroll: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_pianoroll
- sc-browser: https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm#shortcuts_browser
