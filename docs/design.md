# Layout specification

Where things go in the FeatherDAW window and how large they are, for a window of 2000x1125 logical pixels. It covers position, size, order and density. It does not cover color or type: every theme, font and text size stays as it is, and so do the shapes of knobs, faders, steps, meters and glyphs.

The measurements come from a reference screenshot with a compact, dense arrangement. Only its layout is followed. No icon, name, logo or picture is taken from it.

How to read the numbers:

- `x` and `y` count from the top left of the window. `rx` and `ry` count from the top left of a floating panel.
- `a-b` is the first and last edge of something, so `5-392` is 387 wide.
- Values are whole pixels. Being 1 px off is fine, being 4 px off is not.

Capture the window with `window_shot` before and after a change. [development.md](development.md#window-captures) has the command.

## Rules

1. No function goes away. If a control has no room at a width, it moves into the panel's menu and stays reachable there.
2. Buttons are icons with a tooltip. Text labels are kept for names, values and menus.
3. A row of tools has one pitch: 34 px in the toolbar, 22 px in a title bar.
4. Controls line up in columns across rows.
5. Sizes used by more than one panel are tokens in `sizes` of `crates/ui/src/theme/config.rs`. Sizes of one panel go in that panel's `config.rs`.
6. If a layout needs a new color to work, leave it out and report it.

## Shared sizes

These are done. Use the token, not a copy of its value.

| Token | Value | Was | Used for |
| --- | --- | --- | --- |
| `toolbar_height` | 84 | 68 | Two 32 px rows, 10 px between them, 5 px above and below |
| `panel_title_height` | 30 | 20 | Title bar of a floating panel |
| `docked_title_height` | 24 | 20 | Title bar of the playlist, and of the browser |
| `title_tool` | 20 | 18 | Tool button in a title bar. With a 2 px gap the pitch is 22 |
| `browser_row_height` | 24 | 20 | Browser row |
| `channel_row_height` | 31 | 32 | Channel rack row |
| `step_width` x `step_height` | 14x20 | 18x26 | Step |
| `piano_key_width` | 74 | 64 | Piano roll keyboard |
| `ruler_height` | 22 | 20 | Playlist and piano roll ruler |
| `track_header_width` | 114 | 140 | Playlist track header with its gutters |
| `track_height_normal` | 54 | 48 | Playlist track |
| `track_height_large` | 108 | 96 | Tall playlist track |

A raised toolbar button is 30x32 (`crates/ui/src/tool_button/config.rs`).

### Floating panel title bar

From left to right:

1. Menu triangle, if the panel sets a menu handler.
2. Title, if it is not empty. It drags the panel.
3. Header view. It gets all the free width, so what it pushes right ends beside the drag area.
4. A 48 px empty drag area.
5. Minimize, maximize and close: 16 px each at a 20 px pitch, the last one ending 6 px from the panel edge.

A panel that wants controls left of its title passes an empty title and draws the title in its header view, as the piano roll and the playlist do. In that case call `set_title` with an empty string in `crates/app/src/components/workspace/panels.rs` and keep any live title text, such as the mixer's track name, in the header view.

### Panels of a new project

`DEFAULT_PANELS` in `crates/core/src/config.rs`, counted from the corner of the desk (the area right of the browser and below the toolbar). They fit the 1440x900 window the app opens with. Saved projects keep their own.

| Panel | x, y | Size | Open |
| --- | --- | --- | --- |
| Browser | docked left | 210 wide | yes |
| Playlist | fills the desk | | yes |
| Channel rack | 12, 532 | 530x254 | yes |
| Piano roll | 546, 60 | 676x620 | no |
| Mixer | 12, 376 | 1206x428 | no |

`window_shot` uses the positions of the reference instead, unless `WINDOW_SHOT_LAYOUT=default` is set.

## Window at 2000x1125

| Region | x | y |
| --- | --- | --- |
| Toolbar | 0-2000 | 0-84 |
| Browser | 0-210 | 84-1125 |
| Gap with the resize handle | 210-218 | 84-1125 |
| Playlist | 218-2000 | 84-1125 |
| Channel rack, floating | 262-792 | 678-932 |
| Piano roll, floating | 1158-1977 | 168-884 |

## Toolbar

Files: `crates/panels/src/toolbar/`.

Row 1 is `y` 5-37 and row 2 is `y` 47-79. Raised buttons are 4 px apart, which gives the 34 px pitch. Groups are 3 to 8 px apart, as the tables have them.

### Row 1

| Item | x | Notes |
| --- | --- | --- |
| Hint panel | 5-392 | Same content as now |
| Pattern/song switch, play, stop | 399-504 | One group. Switch 36 wide, play and stop 33 each |
| Record | 507-537 | On its own, not in the group |
| Tempo | 540-611 | One recess. Whole beats, point and thousandths touch. Both parts still drag and step on their own |
| Metronome | 619-649 | Icon |
| Wait for input | 653-683 | Icon |
| Count-in | 687-717 | Icon |
| Blend recording | 721-751 | Icon |
| Time | 758-888 | One recess, digits at the vertical center, the `B:B:T` label inside it at the top right |
| Output monitor | 895-1015 | |
| CPU and underruns | 1022-1118 | Load at the left, underruns at the right, graph below |
| Undo, redo, save, export | 1125, 1159, 1193, 1227 | Left edges of four icons. The row ends at 1257 |

### Row 2

| Item | x | Notes |
| --- | --- | --- |
| Menu words | 5-392 | Eight words, 7 px apart, from the left. Same width as the hint panel |
| Time signature | 399-483 | Not in the reference. Goes under the transport |
| Tap tempo | 507-537 | Not in the reference. Goes under record, beside the tempo it sets |
| Typing keyboard | 619-649 | Under the metronome |
| Step editing | 653-683 | Under wait for input |
| Snap magnet | 687-717 | Under count-in |
| Snap value | 720-794 | 24 high, caret at the right |
| Pattern menu | 802-818 | A narrow 16x32 arrow |
| Pattern name | 821-921 | 32 high, name at the right end |
| New pattern | 924-944 | A 20 px "+" without a face |
| Playlist, channel rack, piano roll, browser, mixer, performance, plugin picker | 952, 986, 1020, 1054, 1088, 1122, 1156 | Left edges of seven icons, never labelled. The row ends at 1186 |

### What to change

| Now | Target | File |
| --- | --- | --- |
| Menu words in row 1, hint panel in row 2 | The other way round | `component.rs`, `top_row` and `bottom_row` |
| Left column is 250 wide and the menu words are wider than it | 387 for both | `config.rs`, `LEFT_PANEL_WIDTH` |
| Transport, tempo and tap in row 2 | Row 1, tap in row 2 | `component.rs`, `transport.rs`, `tempo.rs` |
| Tempo is two separate recesses, 93 wide | One recess, 71 wide | `tempo.rs` |
| Recording buttons touch (pitch 31) and are one group with step editing and typing keyboard | Pitch 34, split over the two rows in shared columns | `config.rs`, `BUTTON_GAP`; `component.rs` |
| Time digits sit at the top of the row, label outside | Centered, label inside | `transport.rs`, `Position` |
| CPU text sits at the top of its panel | Text at the top, graph along the bottom edge | `transport.rs`, `Cpu` |
| Window buttons show labels in a wide window | Icons only | `component.rs`: `labels_fit` and its call go away |
| Pattern menu button is 30 wide, name is centered | 16 wide, name at the right end | `pattern_selector.rs` |
| Buttons of the pattern and snap selectors are a literal 28 high | `ROW_HEIGHT`, or 24 for the snap value | `pattern_selector.rs`, `snap_selector.rs` |
| 10 px between groups | 3 to 8 px, as in the tables | `config.rs`, `PANEL_GAP` |

Narrow windows: below 1262 the left column shrinks from 387 so that both rows keep their columns and fit, down to 125 in a 1000 wide window. The hint panel and the menus always have the same width. Once the menu words, measured in the font of the window, no longer fit in it (at about 1230 on macOS), one menu button takes their place with the eight menus inside, built from the same `MAIN_MENU` with `fill` in `component/menu.rs`. `both_rows_fit_the_window_and_share_columns` tests the columns and that both rows end inside the toolbar at 1000 wide.

## Browser

Files: `crates/panels/src/browser/`. The split is in `crates/app/src/components/workspace/layout.rs`.

| Item | x | y | Notes |
| --- | --- | --- | --- |
| Title bar | 0-210 | 84-108 | Menu triangle at 12, "Browser" from 26. Collapse, refresh and add folder are 20 px tools at the right, last one ending at 204 |
| Tabs | 4-206 | 110-142 | Five icons of equal width (40), 32 high, never labelled. The active one has the face it has now |
| Tree | 0-210 | 144-1097 | Rows 24 high from `y` 147, over the full width. Icon 15 px at `x` 22, name from 40, 14 px indent per level. The caret of a folder is left of the icon, at 8, and files keep that column free so icons of one level line up |
| Preview strip | 0-210 | 1043-1097 | Only for the hovered or last played sample. A name row with the folder and the star at the right, then the waveform. It takes the space from the tree |
| Status text | 0-210 | above the search bar | Only when there is something to say |
| Search bar | 0-210 | 1097-1125 | Search field over the full width with 4 px around it |

### What to change

| Now | Target | File |
| --- | --- | --- |
| Title bar 34 high | `docked_title_height`, level with the playlist's | `config.rs`, `TITLE_HEIGHT` |
| Search box between title and tabs, 45 high with its margins | A 28 px bar along the bottom, the field 20 high. `FocusSearch` still puts the cursor in it | `component.rs`, `render` |
| Tabs 30 high plus padding, active tab labelled | 32 high, icons only, equal width. The label stays as tooltip and spoken name | `component.rs`, `tabs` |
| Rows 28 high | `browser_row_height` (24) | `config.rs`, `ROW_HEIGHT` |
| Preview strip about 130 high, with a row for folder and format | 54 high. The folder shares the name row, and the file name has the format | `preview.rs` |
| 7 px between icon and name | 3 px | `config.rs`, `ROW_GAP` |
| 1 px line between browser and playlist | An 8 px gap in the window background, which is also the resize handle | `layout.rs` |

The status text, the star column, history back and forward, and drops from outside keep working as they do.

## Playlist

Files: `crates/editors/src/playlist/`, `crates/editors/src/shared/`.

### Title bar, y 84-108

All tools are `title_tool` at a 22 px pitch, 6 px between groups.

| Item | x |
| --- | --- |
| Menu triangle | 222-242 |
| Snap magnet | 244-264 |
| Draw, paint, delete, mute, slip, slice, select, zoom | 278, 300, 322, 344, 366, 388, 410, 432 |
| Title, "Playlist - Arrangement" | from 460 |
| Time ruler toggle | after the title, 8 px on |

The order is the one we have.

### Body

| Item | x | y | Notes |
| --- | --- | --- | --- |
| Picker | 218-380 | 108-1125 | 162 wide |
| Picker tabs | 242, 291, 340 | center 134 | Three icons at a 49 px pitch in a 50 px high row. Order: patterns, audio, automation |
| Picker list | 221-361 | from 158 | Items 140x30 at a 32 px pitch |
| Picker scrollbar | 367-378 | 158-1097 | Only when the list is longer than the panel |
| Picker "+" | center 291 | 1100-1122 | Adds a pattern, as the toolbar's "+" does |
| Track corner | 387-498 | 108-148 | "+" (insert track) at 391-411, centered on the ruler |
| Ruler | 501-2000 | 108-130 | Bar numbers |
| Marker lane | 501-2000 | 130-146 | New lane for marker names |
| Tracks | 387-2000 | from 148 | Pitch 54 |

The reference has a song overview above its ruler, which we do not have. Without it the ruler starts right under the title bar and everything below moves up by 22 px, as in the table.

### Pattern picker item

140x30, corners 4. Type icon 11 px at 9 from the left, name from 20, both on the center line of the top 20 px. The bottom 8 px show the notes as in a clip preview, using `PatternPreview`. The color bar we have stays at the left edge. The current pattern keeps the selected background.

### Track header

The chip is 102x51 at `x` 387-489, corners 4, with a 3 px gap to the next one and 12 px to the grid. Name at the top left, 2 px in and 16 high. The mute light is 6 px, 6 px from the right and bottom edges. An icon goes before the name and a grouped track is indented by 10 px, both as now.

### Clip

Fills the track height less 3 px, and its length less 2 px. Corners 4. Caption 15 high with an 11 px type icon at 4 from the left and the name from 16. The clip menu, which is the triangle in the caption now, takes the place of that icon: a click on the icon opens it. The body starts 2 px under the caption.

### Zoom of a new playlist

23 px per bar, which is 0.06 px per tick. With that, bar numbers show on every second bar, 46 px apart.

### What to change

| Now | Target | File |
| --- | --- | --- |
| Picker 104 wide | 162 | `shared/config.rs`, `PATTERN_PICKER_WIDTH` |
| Picker rows are plain lines at 24 | 140x30 blocks at 32, with icon and notes | `pattern_picker.rs`, `row` |
| Picker tabs at the left, audio first | Spread over the width, patterns first | `pattern_picker.rs`, `ClipTab::ALL` and `picker` |
| No "+" in the picker | A 22 px row at the bottom | `pattern_picker.rs` |
| Track header is flush and square | A chip with gaps and corners | `shared/types/drawing.rs`, `paint_rows` |
| Empty corner above the headers | "+" that inserts a track | `shared/types/editor/controls.rs` |
| Marker names sit in the ruler and hide bar numbers | A lane of their own under the ruler. Clicks and drags on markers use the lane, the ruler keeps seeking and selecting | `shared/types/drawing.rs`, `shared/types/editor/arrangement.rs`, and `Layout` in `shared/types.rs` |
| Clips are square and 1 px apart | Corners 4, 2 px apart. Keep the single quad path: a quad with corner radii is still one quad | `paint.rs`, `surface`; `config.rs`, `CLIP_SEAM` |
| Triangle in the caption | Type icon that opens the same menu | `paint.rs`, `config.rs` |
| 57.6 px per bar | 23 px per bar | `shared/config.rs`, `PLAYLIST_INITIAL_SCALE` |

## Piano roll

Files: `crates/editors/src/piano_roll/`, `crates/editors/src/shared/`. Panel 819x716.

### Title bar, ry 0-30

| Item | rx |
| --- | --- |
| Menu triangle | 6-26 |
| Note tools, snap, scale, chord | 28, 50, 72, 94 |
| Draw, paint, delete, mute, slice, select, zoom | 122, 144, 166, 188, 210, 232, 254 |
| Ghost notes | 282-302 |
| Portamento, slide | 304, 326 |
| Title with channel menu, "Piano roll - Piano" | from 354 |

Everything has to fit a 676 px wide panel, the default. That leaves 552 px for the header view. Portamento and slide are icon buttons with tooltips to make room. If no glyph fits them, keep a one letter label (P, S).

### Body

| Item | rx | ry | Notes |
| --- | --- | --- | --- |
| Note color swatch | 8-76 | 34-50 | Opens the color menu that is in the title bar now |
| Ruler | 80-789 | 30-52 | |
| Keyboard | 5-79 | 52-516 | White keys over the full 74, black keys 47 wide (0.64) |
| Note grid | 80-789 | 52-516 | Rows 19 high |
| Lane divider | 5-789 | 516-524 | Dotted grip in the middle. Dragging it sets the lane height |
| Lane header | 5-79 | 524-710 | Button with the lane's name and a caret at the top, 20 high. It is the lane target menu that is in the title bar now |
| Event lane | 80-789 | 524-710 | 186 high, never more than a third of the body |
| Vertical scrollbar | 794-810 | 52-516 | |

The reference also has a pattern overview above its ruler. We do not have one, so the ruler starts under the title bar.

Zoom of a new piano roll: 400 px per bar, 1.04 px per tick. Notes keep a 1 px gap to the row lines and get corners of 3.

### What to change

| Now | Target | File |
| --- | --- | --- |
| Rows 14 high | 19 | `shared/config.rs`, `PIANO_ROW_HEIGHT` |
| Lane 76 high, fixed | 186, or a third of the body | `shared/config.rs`, `VELOCITY_LANE_HEIGHT`; the cap in `shared/types/editor.rs`, `Surface` |
| Lane target menu and color swatch in the title bar | Lane header and top left corner | `shared/header.rs`, `piano_items`; `shared/types/editor/controls.rs` |
| Lane name painted over the lane header | Replaced by the button | `shared/types/drawing.rs`, `paint_velocity` |
| Ghost toggle at the far right, cut off when the panel is narrow | After the tools | `shared/header.rs` |
| Portamento and slide as words | Icons | `piano_roll/menus.rs`, `glide_toggle` |
| 173 px per bar | 400 px per bar | `shared/config.rs`, `PIANO_INITIAL_SCALE` |
| Black keys 0.68 of the keyboard | 0.64 | `shared/config.rs`, `BLACK_KEY_SHARE` |

The divider that resizes the lane and the scrollbar are new controls. Do them after the rest and leave them out if they need more than the editor's own state.

## Channel rack

Files: `crates/panels/src/channel_rack/`. Panel 530x254.

### Title bar, ry 0-30

| Item | rx | Notes |
| --- | --- | --- |
| Channel options triangle | 6-26 | |
| Display filter | 110-210 | 24 high, over the name column, caret at the right |
| Title, "Channel rack" | from 232 | |
| Swing knob | 326-342 | |
| Pattern length | 348-384 | |
| Graph editor toggle | 390-410 | |
| Graph target | from 414 | Only while the graph shows. The title is hidden then to make room, and the controls start at 232 |

### Row, 31 high

| Item | rx | Size | Notes |
| --- | --- | --- | --- |
| Mute light | 13 | 10x10 | |
| Pan knob | 27 | 16 | `KnobSize::Compact` |
| Volume knob | 45 | 16 | `KnobSize::Compact` |
| Mixer track | 68 | 35x26 | Number at the right |
| Name | 111 | 98x27 | Corners 5. Channel type icon at the left, name centered in the rest |
| Selector | 219 | 10x28 | |
| Steps | 238 | 14x20 | Pitch 17, corners 4. Sixteen steps end at 507 |
| Scrollbar | 516 | 9 wide | |

The list starts 18 px under the title bar. The first row's center is then at `ry` 63.

Footer, `ry` 226-254: 28 high, a 20 px "+" without a face centered under the name column (`rx` 162), the horizontal scrollbar from 234 on.

### What to change

| Now | Target | File |
| --- | --- | --- |
| Title first, then triangle, filter, swing, length, graph | Triangle, filter over the names, title, then the rest | `header.rs`; empty title in `crates/app/src/components/workspace/panels.rs` |
| Small 22 px knobs | Compact 16 px knobs | `channel_row.rs`; the cached width is `knob_small * 2 + GAP` there |
| Mixer track field 24x16 | 35x26 | `channel_row.rs` |
| Name 106x22 | 98x27 | `config.rs`, `NAME_WIDTH`, `NAME_HEIGHT` |
| Selector 7x22 | 10x28 | `config.rs`, `SELECT_WIDTH`, `SELECT_HEIGHT` |
| 2 px between steps | 3 px | `config.rs`, `STEP_GAP`. `graph.rs` and `step_grid.rs` read it too |
| Rows start right under the title bar | 18 px of space first | `component.rs`, `rack-scroll` |
| Footer 44 high with a 32 px button in the middle of the panel | 28 high, "+" under the names | `component.rs`, `footer` and `add_menu` |
| No scrollbars | Vertical at the right, horizontal in the footer | `component.rs` |

The graph editor lane under the selected channel keeps its height (56) and lines up with the steps.

## Mixer

Files: `crates/panels/src/mixer/`. The reference shows no mixer, so this applies its density: a 30 px title bar, 16 px knobs, icons in 34 px or smaller steps, and controls in columns. Panel 1200x440 in the capture.

### Title bar, ry 0-30

| Item | rx |
| --- | --- |
| Mixer menu triangle | 6-26 |
| Title, "Mixer - Master" | from 32 |
| Inspector toggle | right end, ending beside the drag area |

### Strip, 56 wide

Counted from the bottom of the title bar. The fader takes whatever height is left.

| Item | y | Height | Notes |
| --- | --- | --- | --- |
| Number | 0 | 16 | Color line at the top, as now |
| Name | 16 | 18 | |
| Phase, swap, effects | 36 | 16 | Three 13 px switches, centered |
| Arm, input, monitor, dry/wet | 52 | 16 | Four 12 px switches, 1 px apart: 51 wide, so they fit the strip |
| Pan and separation | 70 | 20 | Two 16 px knobs, 6 px apart |
| Mute light | 92 | 14 | |
| Fader and meter | 108 | rest | Side by side: fader 24 wide at 8, meter 10 wide at 38 with the clip light on top. Both have the same length |
| Readout | end - 34 | 14 | |
| Send switch | end - 18 | 18 | |

Order of strips: master, current track, 4 px gap, inserts, inspector.

### Track inspector

It is not in the reference. It stays at the right end of the mixer, 210 wide, the width of the browser.

| Item | Height | Notes |
| --- | --- | --- |
| Loudness | 20 | |
| Ten effect slots | 24 each | 22 px rows with a 2 px gap |
| Output | 24 | |
| Sends | 20 for the heading, 20 per row | |
| Inputs | 20 for the heading, 20 per row | Scrolls with the sends |

### What to change

| Now | Target | File |
| --- | --- | --- |
| Meter above the switches, 56 long | Beside the fader, as long as the fader | `component.rs`, `strip`; `strip.rs`, `height` and `render`; `config.rs`, `METER_LENGTH` |
| Four switches of 13 px run into the next strip | 12 px with 1 px gaps | `config.rs`, `strip.rs`, `record_row` |
| Small 22 px knobs | Compact 16 px knobs | `strip.rs` |
| Inspector 220 wide, slots at a 26 px pitch | 210 wide, 24 px pitch | `config.rs`, `EFFECTS_WIDTH`, `SLOT_GAP` |
| Title first, then inspector toggle and menu | Menu, title, toggle at the right | `header.rs`; empty title in `panels.rs` |

The meter is a cached view of its own, laid over the strip, so that levels do not redraw the controls. Keep that. `fit_faders` has to stretch the meter with the fader. The narrow (52) and wide (72) strip presets stay, and the four switches have to fit the narrow one.

## Controls the reference does not have

| Control | Where it goes |
| --- | --- |
| Time signature | Toolbar row 2, under the transport |
| Tap tempo | Toolbar row 2, under record |
| Step editing | Toolbar row 2, after the typing keyboard |
| Redo | Toolbar row 1, after undo |
| Underrun count | In the CPU panel, at the right |
| Performance and plugin picker buttons | Last two window buttons |
| Browser search field | Bar along the bottom of the browser |
| Browser collapse, refresh and add folder | Browser title bar, at the right |
| Browser preview strip and status | Above the search bar |
| Time ruler toggle | Playlist title bar, after the title |
| Clip menu | The type icon in the clip's caption, and right-click as now |
| Portamento, slide, note color | Piano roll title bar and top left corner |
| Scale and chord menus | Piano roll title bar, after snap |
| Graph editor target | Rack title bar, while the graph shows |
| Mixer, with inspector, loudness, sends and inputs | As in the mixer section |
| Performance, audio editor and pitch editor panels | Same title bar and tool size as the others. Their insides stay |

## In the reference but not in the app

These are features, not layout, so they are not part of this work: window buttons in the toolbar (the system title bar has them), master volume and pitch knobs, a song position slider, loop recording, cut, microphone, help and about buttons, a memory readout, a waveform scope, the song overview over the playlist ruler, the pattern overview in the piano roll, the note, channel and pattern switches in the playlist corner, and browser tags.

## Needs a color change

The reference fills track headers and picker items with the full project color and draws clip captions in gray. We tint headers, mark picker items with a color bar and draw captions in the project color. The sizes and shapes above work with either, so the colors stay.
