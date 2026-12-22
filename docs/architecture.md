# FeatherDAW architecture

FeatherDAW is a pattern-based music workstation for macOS, written in Rust on GPUI. Its layout and keyboard shortcuts follow FL Studio closely, so FL users can work without relearning. This document was the single source of truth for v1.

Status: design approved for v1 scaffold. Last verified against upstream sources on 2026-12-07.

## Contents

1. Environment
2. Product scope
3. Layout
4. Keyboard and mouse
5. GPUI dependency
6. Architecture
7. Performance
8. Code conventions
9. Work breakdown
10. Open risks
11. Sources

## 1. Environment

Target: macOS on Apple Silicon with Xcode and Metal installed. Rust 1.100 stable, edition 2024, pinned in `rust-toolchain.toml`. [development.md](development.md) covers building and running.

The app reads these overrides for runtime data during development (see `crates/utils/src/paths.rs`):

```sh
export FEATHERDAW_CONFIG_DIR=/path/to/scratch/config
export FEATHERDAW_CACHE_DIR=/path/to/scratch/cache
```

Agents working in parallel give each worktree its own `CARGO_TARGET_DIR` so they do not serialize on cargo's build-directory lock.

Never commit audio files larger than 100 KB; tests generate their audio with `hound`.

Dependency source for every crate is on disk at `$CARGO_HOME/registry/src/index.crates.io-*/<crate>-<version>/`. Several pinned crates (gpui-pre 0.3.16, cpal 0.18, symphonia 0.6, rubato 5) changed their APIs after most models' training data. Read the source there before writing code against them.

## 2. Product scope

### v1: in

v1 is a usable app: you can import sample folders, build drum patterns and melodies from samples, arrange them in a song and mix them. The project can be saved, reopened, then exported to WAV.

- Transport: play/stop, play/pause, pattern mode and song mode, tempo (10 to 522 BPM, the FL range), song position display (bars:steps:ticks), metronome, playhead follow, loop of the current pattern in pattern mode.
- Browser: user adds sample folders by drag and drop from Finder or with an "Add folder" button. Folders persist across launches. Tree view of folders and audio files (wav, aiff, flac, mp3, ogg), incremental background scan, search by name, click to preview (5 seconds, like FL), Alt+click for full preview, Shift+Up/Down to step with preview, drag a file onto the channel rack or playlist, Enter to replace the selected channel's sample.
- Channel rack: sampler channels, each with mute, pan, volume, mixer track route, plus name and color. Step sequencer with 16 steps by default (4 beats x 4 bars of steps, FL's default) and adjustable pattern length. Add, clone, delete, reorder channels. Per-channel mini piano-roll preview when a lane holds non-step notes.
- Piano roll: notes for the selected channel in the current pattern. Seven tools: draw, paint, delete, select, slice, mute, zoom. Snap selector. Velocity lane (event editor) with drag editing. Copy, cut, paste, duplicate, transpose, quick quantize, quick legato. Ghost notes from other channels are post-v1.
- Playlist: tracks holding pattern clips and audio clips. Same tool set as the piano roll. Snap, zoom, scrolling in both directions, track mute, clip mute, clip resize from the right edge, duplicate, delete. Pattern picker on the left side. Audio clips show cached waveforms.
- Mixer: master plus 32 insert tracks. Volume fader, pan knob, mute, solo, peak meters, track name and color, routing from each insert to master. Channels route to inserts.
- Sample playback: one-shot sampler with per-note pitch from MIDI key relative to the channel root key (resampling playback), velocity to gain, pan, linear amp envelope with a short declick release.
- Audio engine: cpal output on the default device, 48 kHz preferred, 256-frame buffer by default, lock-free command and state transport, offline render path shared with real-time playback.
- Project save/load: `.osp` files, versioned JSON, sample paths stored absolute and relative to the project, missing samples searched in library folders (FL does the same). Save, Save as, Save new version, Open, recent files, dirty indicator, confirm on close with unsaved changes.
- Export: offline render of the song to 16-bit or 24-bit WAV.
- Undo and redo for every project edit.
- Typing keyboard to piano (Cmd+T) for auditioning the selected channel.
- macOS app menu with File, Edit, Add, Patterns, View, Options, Tools, Help.

### v1: out

- Plugin hosting (VST3, AU, CLAP). The processor API in `crates/plugin` is built for it (see `docs/plugins.md`), but no host exists yet. A built-in synth and a built-in delay are the only processors.
- Recording audio or MIDI. MIDI input devices.
- Automation clips, time markers, tempo changes during a song.
- Time stretching and audio clip pitch shifting.
- Gopher, plugin picker, Edison, touch controller.
- Channel groups (filter groups), zip and unzip.
- Floating detached windows across monitors. All panels live inside the main window in v1.
- Windows and Linux builds. Code stays portable, but only macOS is tested.
- Importing FL Studio `.flp` files.

### After v1

In rough priority order:

1. Mixer effect slots with built-in EQ, compressor, delay plus reverb.
2. Automation clips and tempo automation.
3. Audio and MIDI recording, MIDI input.
4. CLAP plugin hosting, then VST3 and AU.
5. A simple built-in synth channel.
6. Time stretching for audio clips.
7. Filesystem watching for library folders, and tags and favorites in the browser.
8. Detached panel windows for multiple monitors.
9. Windows and Linux.

## 3. Layout

### FL Studio's layout

FL Studio uses one main window. A toolbar runs across the top: the main menu and hint panel at the left, then the transport panel (PAT/SONG switch, play, stop, record), tempo, song position and time panel, pattern selector, the CPU/memory panel, the recording panel (metronome, count-in, blend, loop record), the snap selector, and shortcut buttons that open the Playlist, Piano roll, Channel rack, Mixer plus Browser. The Browser docks at the left edge with a draggable divider. The Playlist usually fills the workspace. The Channel rack, Piano roll and Mixer are child windows that float over the Playlist, snap to each other, and can be moved, resized, maximized or closed. F5, F6, F7, F9 and Alt+F8 toggle them.

### FeatherDAW v1 layout

```
+------------------------------------------------------------------------------------------+
| menu | hint text        | PAT/SONG > [] (o) | 130.000 | 001:01:00 | Pattern 1 v | CPU |   |  toolbar
|      |                  | metronome countin | snap: Step v |  [PL] [PR] [CR] [MX] [BR]    |
+--------------+---------------------------------------------------------------------------+
| BROWSER      | PLAYLIST (workspace background)                                           |
|              | +---------+------------------------------------------------------------+ |
| + Add folder | | pattern | 1    2    3    4    5    6    7    8   (timeline ruler)     | |
| [search    ] | | picker  +------------------------------------------------------------+ |
| > Drums      | | Pat 1   | Track 1 [==Pat 1==][==Pat 1==]                            | |
|   > Kicks    | | Pat 2   | Track 2      [==Pat 2==========]                          | |
|     kick.wav | |         | Track 3 [~~~~audio clip waveform~~~~]                     | |
| > Loops      | |   +-----------------------------+                                    | |
|              | |   | CHANNEL RACK  (floating)    |   +------------------------------+ | |
|              | |   | o (m) (p) [vol] [1] Kick ## | | PIANO ROLL (floating)        | | |
|              | |   | o (m) (p) [vol] [2] Snare # | | keys | note grid              | | |
|              | |   | [+]                         | |      | velocity lane          | | |
|              | |   +-----------------------------+ +------------------------------+ | |
|--------------| +---------------------------------------------------------------------+ |
| preview wave | MIXER (floating, docked bottom by default)  M | 1 | 2 | 3 ... meters     |
+--------------+---------------------------------------------------------------------------+
| hint bar: "Volume 78% (-2.1 dB)"                                                         |
+------------------------------------------------------------------------------------------+
```

Decisions:

- The Browser docks left in a horizontal resizable split (`gpui::component::resizable::h_resizable`). Width persists in settings.
- The Playlist fills the workspace and is always present behind floating panels, as in FL. Enter maximizes or restores it.
- Channel rack, Piano roll and Mixer are floating panels inside the main window. FeatherDAW implements them as a `floating_panel` component: title bar with drag to move, close button, resize from the bottom-right corner, click to raise. F6, F7 and F9 toggle visibility. Escape closes the focused panel. F12 closes all. Tab cycles focus between open panels. Panel geometry persists per project, like FL.
- A corner notice asks for a GitHub star once, 15 minutes into a session. It waits while a dialog or a recording is open. `star_prompt_shown` in settings is written before it appears, so it never comes back.
- Panels do not snap to each other in v1. That is a deliberate deviation.
- The macOS native menu bar carries File, Edit, Add, Patterns, View, Options, Tools and Help in FL's order, set with `cx.set_menus`. The toolbar also has a compact menu button at its left for FL muscle memory. Both build from one spec, `studio_state::menu::MAIN_MENU`, so items, labels and check marks match.
- Themes: Dark (default), Light, Classic, Lagoon, and System, which follows the operating system between Dark and Light while the app runs. Each is one `Palette` in `crates/ui/src/theme/config.rs`, the only place with hex colors. `set_theme` switches live and repaints every window; the choice is `theme` in settings. Project colors are user data and stay as stored: text and notes on them take `ThemeColors::ink_on`.

### Mapping to GPUI views

Each row is one GPUI view (`Entity<T>` implementing `Render`) or one stateless component (`RenderOnce`). Crate and owner are in section 9.

| UI region | GPUI type | Path | Notes |
| --- | --- | --- | --- |
| Main window root | `Workspace` view | `crates/app/src/components/workspace/` | Owns layout, panel visibility, focus, key context `Workspace` |
| Toolbar | `Toolbar` view | `crates/panels/src/toolbar/` | Transport, tempo LCD, song position, pattern selector, snap, shortcut buttons, CPU |
| Hint bar | `HintBar` view | `crates/panels/src/hint_bar/` | Reads `WorkspaceState::hint` |
| Browser | `Browser` view | `crates/panels/src/browser/` | Virtualized tree with `gpui::uniform_list`, search input, preview waveform |
| Channel rack | `ChannelRack` view | `crates/panels/src/channel_rack/` | Rows are `RenderOnce` components; step grid painted with `canvas` |
| Piano roll | `PianoRoll` view | `crates/editors/src/piano_roll/` | Keyboard, grid, notes, velocity lane: all painted with `canvas`; playhead in a separate small view |
| Playlist | `Playlist` view | `crates/editors/src/playlist/` | Ruler, track headers, clip canvas, pattern picker; playhead overlay view |
| Mixer | `Mixer` view | `crates/panels/src/mixer/` | Horizontal strip list; meters painted by `meter` widget |
| Floating panel frame | `FloatingPanel` view | `crates/ui/src/floating_panel/` | Generic container for rack, piano roll, mixer |
| Knob, fader, meter, LCD, step button, waveform | `RenderOnce` components | `crates/ui/src/<name>/` | Custom painted with `canvas` |

## 4. Keyboard and mouse

Bindings below come from the Image-Line online manual's "Keyboard & Mouse Shortcuts" page, which lists Windows and macOS keys side by side, cross-checked against producer.zone's shortcut list. The manual's own key mapping is: Ctrl becomes Cmd, Alt becomes Opt, Backspace becomes delete, Delete becomes fn+delete, Insert becomes fn+return.

The last column is GPUI keystroke syntax (`KeyBinding::new("cmd-s", Save, Some("Workspace"))`). In GPUI, Opt is written `alt`. Context is the GPUI key context the binding is registered in; deeper focused contexts win over `Workspace`. Every binding without Cmd is registered with `&& !Input` appended to its context (see the conflict notes); the tables omit it for brevity.

### macOS conflict decisions

FL Studio's own Mac build sets the precedent: the manual remaps quick quantize from Ctrl+Q to Cmd+Opt+Q so Cmd+Q still quits. FeatherDAW follows the manual's Mac column everywhere, with these notes:

- Cmd+Q quits. FL's Mac column also avoids it.
- Cmd+H is panic (stop all sound), as in FL. The app menu keeps "Hide FeatherDAW" without a shortcut.
- Cmd+M toggles the metronome, as in FL. View keeps "Minimize" without a shortcut.
- Cmd+Space is play/pause, as in FL. macOS Spotlight takes it first unless the user changes the Spotlight shortcut. Documented in Help; no alternative binding.
- Cmd+Z toggles undo and redo of the last edit (FL behavior). Cmd+Opt+Z steps back through history (FL). FeatherDAW adds Cmd+Shift+Z as redo, which macOS users expect.
- F-keys need fn on Mac laptops unless "Use F1, F2, etc. keys as standard function keys" is on in System Settings. Help says so.
- GPUI does not report numpad keys separately from the main row (checked: gpui-pre-macos 0.3.16 only special-cases numpad Enter). FL's numpad bindings for pattern next and previous (`+`, `-`) are bound to main-row `=` and `-`. Numpad 0, `*` and `/` transport bindings are post-v1.
- Bindings without Cmd (letters, digits, Space, `=`, `-`, Backspace, Enter, Tab, Delete, Home, F-keys) use a context predicate that excludes text inputs, for example `KeyBinding::new("l", ToggleSongMode, Some("Workspace && !Input"))`. Verified in the spike with gpui-kit 0.13.0 and `TestAppContext`: with plain `Workspace`, typing "a l b" into a gpui-component `Input` fired the `l` action and dropped the letter; with `Workspace && !Input` no action fired and the text arrived intact. `Input` is the key context set by gpui-base's input state (`gpui-base-0.13.0/src/input/base/state.rs`).
- Single-letter tool keys (P, B, D, E, C, T, Z) and digits are also limited to the `Playlist`, `PianoRoll`, `ChannelRack` and `Mixer` contexts, so they never fire from the browser.
- The spike confirmed that `shift-0`, `alt-1`, `=`, `-`, `f5`, `alt-f8`, `cmd-alt-q`, `pageup`, `home`, `delete`, `backspace`, `cmd-shift-z`, `shift-enter` and `alt-delete` all parse. gpui-pre-macos 0.3.16 (`events.rs`) reports Shift plus a key that is not a lowercase letter as the shifted character without Shift, so the editors bind both `shift-0` and `)`, and so on through `shift-6` and `^` (US layout). Not yet pressed on hardware.
- On Mac laptops, Home is fn+left, PgUp/PgDown are fn+up/fn+down, Delete is fn+delete. These are macOS keyboard facts, not FL rules.
- When typing keyboard to piano is on, letter keys play notes on the selected channel. Tools then need Shift plus the letter, as in FL. The layout is two rows: white keys Z X C V B N M and Q W E R T Y U, black keys S D G H J and 2 3 5 6 7, from MIDI key 60. It lives in `crates/app/src/keymap/config.rs`. FL's own layout was not checked against a source.

### Global and transport (context `Workspace`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Start/stop playback | Space | Space | `space` |
| Start/pause playback | Ctrl+Space | Cmd+Space | `cmd-space` |
| Switch pattern/song mode | L | L | `l` |
| Toggle metronome | Ctrl+M | Cmd+M | `cmd-m` |
| Stop sound (panic) | Ctrl+H | Cmd+H | `cmd-h` |
| Typing keyboard to piano | Ctrl+T | Cmd+T | `cmd-t` |
| Undo/redo last edit | Ctrl+Z | Cmd+Z | `cmd-z` |
| Undo step by step | Ctrl+Alt+Z | Cmd+Opt+Z | `cmd-alt-z` |
| Redo (macOS addition) | none | none | `cmd-shift-z` |
| Open file | Ctrl+O | Cmd+O | `cmd-o` |
| Save | Ctrl+S | Cmd+S | `cmd-s` |
| Save as | Ctrl+Shift+S | Cmd+Shift+S | `cmd-shift-s` |
| Save new version | Ctrl+N | Cmd+N | `cmd-n` |
| Export WAV | Ctrl+R | Cmd+R | `cmd-r` |
| Export MIDI | Ctrl+Shift+M | Cmd+Shift+M | `cmd-shift-m` |
| Open recent file 1..9 | Alt+1..9 | Opt+1..9 | `alt-1` .. `alt-9` |
| Toggle snap line/none | Backspace | delete | `backspace` |
| Next pattern | + (numpad) | + (numpad) | `=` |
| Previous pattern | - (numpad) | - (numpad) | `-` |
| Next empty pattern | Ctrl+F4 | Cmd+F4 | `cmd-f4` |
| Clone pattern | Shift+Ctrl+C | Shift+Cmd+C | `cmd-shift-c` |
| Rename pattern | F2 | F2 | `f2` |

### Window navigation (context `Workspace`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Toggle playlist | F5 | F5 | `f5` |
| Toggle channel rack | F6 | F6 | `f6` |
| Toggle piano roll | F7 | F7 | `f7` |
| Toggle mixer | F9 | F9 | `f9` |
| Toggle browser | Alt+F8 | Opt+F8 | `alt-f8` |
| Toggle performance mode panel | | Shift+F5 | `shift-f5` |
| Plugin picker | F8 | F8 | `f8` |
| Maximize/restore playlist | Enter | return | `enter` |
| Close focused window | Esc | Esc | `escape` |
| Close all windows | F12 | F12 | `f12` |
| Cycle windows | Tab | Tab | `tab` |
| Help (shortcut list dialog) | F1 | F1 | `f1` |

### Controls (context `Control`, `Slider` for values)

FL Studio has no keyboard focus on buttons and knobs, so these keys are additions. Tab on a panel still cycles windows as in FL; it moves between controls only once a control has the focus.

| Action | FeatherDAW binding |
| --- | --- |
| Next / previous control, from anywhere | `ctrl-tab`, `ctrl-shift-tab` |
| Next / previous control, from a control | `tab`, `shift-tab` |
| Press the control | `enter`, `space` |
| Back to the panel | `escape` |
| Open the control's context menu | `shift-f10` |
| Change a knob, fader or number field | arrows |
| Change it in small steps | `shift` + arrows |
| Change it in large steps | `pageup`, `pagedown` |
| Set the default value | `home` |

A list whose items the arrow keys pick (rack channels, mixer tracks, browser rows) keeps Tab on the picked item. `studio_ui::ControlExt::control` turns a hand-drawn element into a control, `studio_ui::button` makes a component button one, and `crates/app/src/keymap/tests.rs` fails when one key gets two actions in the same place.

### Channel rack (context `ChannelRack`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Mute/unmute channel 1..10 | 1..9, 0 | 1..9, 0 | `1` .. `9`, `0` |
| Solo channel 1..10 | Ctrl+1..9, 0 | Cmd+1..9, 0 | `cmd-1` .. `cmd-0` |
| Select channel above/below | Up/Down | Up/Down | `up`, `down` |
| Move selected channels up/down | Alt+Up/Down | Opt+Up/Down | `alt-up`, `alt-down` |
| Clone selected channels | Alt+C | Opt+C | `alt-c` |
| Delete selected channels | Alt+Del | Opt+fn+delete | `alt-delete` |
| Route selected channels to free mixer tracks | Ctrl+L | Cmd+L | `cmd-l` |
| Copy steps | Ctrl+C | Cmd+C | `cmd-c` |
| Cut steps | Ctrl+X | Cmd+X | `cmd-x` |
| Paste steps | Ctrl+V | Cmd+V | `cmd-v` |
| Shift steps left/right | Shift+Ctrl+Left/Right | Shift+Cmd+Left/Right | `cmd-shift-left`, `cmd-shift-right` |
| Focus playlist | Ctrl+Enter | Cmd+return | `cmd-enter` |
| Move the step cursor of the selected channel | none | none | `left`, `right` |
| Turn the step under the cursor on or off | none | none | `enter` (while the cursor shows) |
| Hide the step cursor | none | none | `escape` (while the cursor shows) |
| Previous/next display filter | PgUp/PgDn | fn+Up/Down | `pageup`, `pagedown` |

### Playlist (context `Playlist`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Draw tool | P | P | `p` |
| Paint tool | B | B | `b` |
| Delete tool | D | D | `d` |
| Select tool | E | E | `e` |
| Slice tool | C | C | `c` |
| Mute tool | T | T | `t` |
| Zoom tool | Z | Z | `z` |
| Delete selected | Del | fn+delete | `delete` |
| Select all | Ctrl+A | Cmd+A | `cmd-a` |
| Deselect | Ctrl+D | Cmd+D | `cmd-d` |
| Duplicate selection to the right | Ctrl+B | Cmd+B | `cmd-b` |
| Copy / cut / paste | Ctrl+C / X / V | Cmd+C / X / V | `cmd-c`, `cmd-x`, `cmd-v` |
| Move selection left/right | Shift+Left/Right | Shift+Left/Right | `shift-left`, `shift-right` |
| Move selection up/down | Shift+Up/Down | Shift+Up/Down | `shift-up`, `shift-down` |
| Change selected track | Ctrl+Up/Down | Cmd+Up/Down | `cmd-up`, `cmd-down` |
| Mute selection | Alt+M | Opt+M | `alt-m` |
| Unmute selection | Alt+Shift+M | Opt+Shift+M | `alt-shift-m` |
| Invert selection | Shift+I | Shift+I | `shift-i` |
| Playhead to start | Home | Home | `home` |
| Zoom in/out | PgUp/PgDown | PgUp/PgDown | `pageup`, `pagedown` |
| Center on playhead | Shift+0 | Shift+0 | `shift-0` |
| Horizontal zoom levels 1..3 | Shift+1..3 | Shift+1..3 | `shift-1` .. `shift-3` |
| Show all | Shift+4 | Shift+4 | `shift-4` |
| Zoom to selection | Shift+5 | Shift+5 | `shift-5` |

### Piano roll (context `PianoRoll`)

Tool keys P, B, D, E, C, T, Z, Delete, Cmd+A, Cmd+D, Cmd+B, Cmd+C/X/V, Shift+arrows, Home, PgUp/PgDown and Shift+0..5 behave as in the playlist table, bound in the `PianoRoll` context.

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Transpose selection one octave | Ctrl+Up/Down | Cmd+Up/Down | `cmd-up`, `cmd-down` |
| Nudge position | Alt+arrows | Opt+arrows | `alt-left`, `alt-right` |
| Quick quantize | Ctrl+Q | Cmd+Opt+Q | `cmd-alt-q` |
| Quick quantize start times | Shift+Q | Shift+Q | `shift-q` |
| Quick legato | Ctrl+L | Cmd+L | `cmd-l` |
| Mute / unmute selection | Alt+M / Alt+Shift+M | Opt+M / Opt+Shift+M | `alt-m`, `alt-shift-m` |
| Invert selection | Shift+I | Shift+I | `shift-i` |
| Fit notes horizontally | Shift+6 | Shift+6 | `shift-6` |
| Select channel above / below | G / K | G / K | `g`, `k` |
| Show/hide event editor | Shift+Enter | Shift+return | `shift-enter` |
| Select channel with notes above / below | H / J | H / J | `h`, `j` |
| Slide / portamento draw mode | S / O | S / O | `s`, `o` |
| Cycle event editor target | Shift+F | Shift+F | `shift-f` |
| Ghost notes on/off | Alt+V | Opt+V | `alt-v` |
| Strum selected chords | Alt+S | Opt+S | `alt-s` |
| Chop to the 3-3-2 figure | Alt+U (chop tool) | Opt+U | `alt-u` |
| Arpeggiate chords | Alt+A | Opt+A | `alt-a` |
| Flip horizontally / vertically | Alt+Y (flip tool) | Opt+Y | `alt-y`, `alt-shift-y` |
| Snap notes to the scale | none | none | `alt-x` |
| Limit keys and velocities | Alt+K | Opt+K | `alt-k` |
| Select notes on the selection's keys | none | none | `alt-shift-k` |
| Select notes in the selection's velocity range | none | none | `alt-shift-v` |
| Select odd / even notes | none | none | `alt-o`, `alt-e` |

The Notes menu (wrench) holds every note tool with its settings: quantize strength, times (start, end, duration or both) and swing; humanize timing, velocity, pan and fine pitch; chop to grid or 3-3-2; glue; legato; strum time, tension, velocity and direction; arpeggio direction and octaves; flip; snap to scale; limit key range and velocity; and the select tools. Each tool acts on the selection, or every note when nothing is selected, as one undo step. The transforms live in `studio_core::transform_notes`, which `transform_notes` over MCP also runs.

### Mixer (context `Mixer`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Solo current track | S | S | `s` |
| Rename selected track | F2 | F2 | `f2` |
| Link selected channels to selected track | Ctrl+L | Cmd+L | `cmd-l` |
| Move selected track left/right | Alt+Left/Right | Opt+Left/Right | `alt-left`, `alt-right` |
| Select all tracks | Ctrl+A | Cmd+A | `cmd-a` |
| Select the track to the left/right | none checked | none checked | `left`, `right` |

### Browser (context `Browser`)

| Action | FL (Windows) | FL (macOS, manual) | FeatherDAW binding |
| --- | --- | --- | --- |
| Search | Ctrl+F | Cmd+F | `cmd-f` |
| Step through items with preview | Shift+Up/Down | Shift+Up/Down | `shift-up`, `shift-down` |
| Replace selected channel with item | Enter | return | `enter` |
| Collapse all folders | Ctrl+Up | Cmd+Up | `cmd-up` |
| Find next match | F3 | F3 | `f3` |

### Mouse (all editors)

From the same manual pages:

- Left-click with draw tool adds a note or clip. Right-click deletes (temporary delete tool).
- Shift+left-click on a clip or note clones it by dragging.
- Alt (Opt) held during a drag bypasses snap.
- Cmd+drag selects a region. Cmd+Shift+click adds to the selection.
- Cmd+mouse wheel zooms at the cursor. Shift+mouse wheel in the channel rack moves the selected channel.
- Middle-drag pans the view. On a trackpad, two-finger scroll pans.
- Double-click a clip or note opens its properties.
- Knobs and sliders: drag up/down to change, Cmd+drag for fine control (FL uses Ctrl), Opt+click resets to default, Shift while dragging disables snapping to default.
- Opt+click a sample in the browser plays it to the end.

## 5. GPUI dependency

### What exists today (checked 2026-12-07)

| Option | Version | State |
| --- | --- | --- |
| `gpui` on crates.io | 0.2.2, published 2025-10-22 | Stale. Over a year behind Zed main. Not used by the current component ecosystem. |
| Zed git dependency | `zed-industries/zed` main at `ee81223d903a756a4b815a463bfc27bc18a0c9bd` (2026-12-07) | Works, but pulls the whole Zed workspace, has no semver, and gpui-component does not build against arbitrary revs. |
| `gpui-pre` on crates.io | 0.3.16, published 2026-12-07, "gpui-pre snapshot of zed@344bcda" | Weekly snapshots of Zed's gpui crates, published by `huacnlee` (the gpui-component maintainer), not by Zed Industries. |
| `gpui-kit` on crates.io | 0.13.0, published 2026-12-07 | Umbrella crate from `longbridge/gpui-kit` (formerly `longbridge/gpui-component`). Pins `gpui-pre =0.3.16` exactly, re-exports GPUI, `gpui-base`, `gpui-component` 0.13.0 and an icon asset set. |

Zed commit `344bcda06a42124147911e689684d48a8853ef6b` is dated 2026-12-06.

### Decision

Use `gpui-kit = "=0.13.0"`, renamed to `gpui` in the workspace so code reads `use gpui::...`:

```toml
[workspace.dependencies]
gpui = { package = "gpui-kit", version = "=0.13.0", default-features = false, features = ["gpui-pre", "component", "assets"] }
```

Reasons:

- One dependency gives GPUI, the macOS platform crate and a component library that is tested against that exact GPUI snapshot. The gpui-kit workspace comments say they pin exact versions because a caret requirement once moved apps onto a snapshot gpui-component did not compile with.
- Components we use from it: `resizable` (browser split), `input` (search and rename fields), `button`, `menu` and popover menus, `dialog`, `notification`, `tooltip`, `scroll`, `virtual_list`.
- The `speech` feature stays off. It pulls cpal 0.15, which would sit beside our cpal 0.18.
- Default features also include `x11` and `web-threads`, which are irrelevant on macOS. Turning defaults off keeps the build lean. The scaffold must confirm that `default-features = false` with `gpui-pre`, `component` and `assets` builds and opens a window; if it does not, fall back to default features and note it.
- `Cargo.lock` is committed. Upgrades happen only as a dedicated change that bumps gpui-kit and re-runs every slice's checks.

Verified in a throwaway spike on this machine (cold build 55 s, then incremental): the renamed dependency compiles, `gpui::application().with_assets(gpui::assets::Assets).run(...)` plus `gpui::init(cx)` and `gpui::open_window(...)` open a window, and `actions!`, `#[derive(IntoElement)]`, `KeyBinding::new`, `key_context`, `on_action`, `canvas`, `paint_quad`, `PathBuilder` with `paint_path`, and `uniform_list` with 100,000 rows all compile. Clippy with the deny lints in section 8 passes on that code.

App entry point (verified):

```rust
use gpui::TaskExt as _;

fn main() {
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            gpui::open_window(gpui::WindowOptions::default(), cx, |_window, cx| {
                cx.new(|cx| Workspace::new(cx))
            })
            .detach_and_log_err(cx);
        });
}
```

`gpui::open_window` wraps the view in gpui-component's `Root`, which renders dialogs and notifications above it.

GPUI APIs the design relies on, all present in gpui-pre 0.3.16:

| API | Use |
| --- | --- |
| `canvas(prepaint, paint)` with `window.paint_quad(fill(bounds, color))`, `window.paint_path(path, color)`, `PathBuilder::stroke/fill` | Playlist, piano roll, step grid, meters, knobs, waveforms |
| `uniform_list(id, count, render_range)` and `gpui::component::v_virtual_list` | Browser tree, long lists |
| `Entity::cached(style)` | Skip re-rendering views that were not notified (redraw scoping) |
| `window.request_animation_frame()` | Frame-driven playhead and meter updates, only while playing |
| `cx.background_executor().spawn(...)`, `cx.spawn(...)` | Folder scans, decoding, peak computation, file IO |
| `actions!`, `KeyBinding::new`, `cx.bind_keys`, `.key_context(...)`, `.on_action(...)` | Keymap |
| `ExternalPaths` with `.on_drop::<ExternalPaths>(...)` | Drag folders and files from Finder |
| `cx.prompt_for_paths(...)` | "Add folder", Open and Save dialogs |
| `cx.set_menus(...)` | macOS menu bar |
| `EventEmitter`, `cx.subscribe`, `cx.observe` | Store change events |

## 6. Architecture

### Cargo workspace

```
featherdaw/
  Cargo.toml                 workspace, all dependency versions, lints, profiles
  Cargo.lock                 committed
  rust-toolchain.toml        channel = "1.100"
  docs/
  crates/
    core/      studio-core     model, edits, engine protocol, render snapshot types. No IO, no gpui.
    plugin/    studio-plugin   processor API, parameter descriptors, registry, built-in synth and delay
    utils/     studio-utils    pure helpers: dB math, time formatting, color math, path resolution
    engine/    studio-engine   real-time audio: renderer, sampler voices, mixer DSP, cpal driver, offline export
    media/     studio-media    decoding, resampling, waveform peaks and peak cache
    library/   studio-library  library folder persistence, folder scanning, index, search
    project/   studio-project  undo history, song compiler, .osp save/load, app settings
    state/     studio-state    gpui entities that own app state and bridge to engine, media, library
    ui/        studio-ui       theme and custom-painted widgets, floating panel frame
    editors/   studio-editors  playlist and piano roll
    panels/    studio-panels   toolbar, hint bar, browser, channel rack, mixer, parameter editor
    app/       featherdaw      binary: workspace, layout, keymap, menus, wiring
```

Dependency graph (arrows point at dependencies):

```
app -> panels, editors, ui, state, project, engine, plugin, core
panels  -> ui, state, library, plugin, core, utils
editors -> ui, state, core, utils
ui      -> core, gpui
state   -> project, library, media, engine, plugin, core, utils, gpui
project -> plugin, core, utils
library -> utils
media   -> core, utils
engine  -> plugin, core, utils
core    -> plugin
plugin  -> utils
```

Only `ui`, `editors`, `panels`, `state` and `app` depend on gpui. `core`, `plugin`, `engine`, `media`, `library` and `project` build and test without a window.

### Pinned dependencies

Every version below resolves together on Rust 1.100 (checked with `cargo check --all-targets` in the spike):

| Crate | Version | Used by | Purpose |
| --- | --- | --- | --- |
| gpui-kit (as `gpui`) | =0.13.0 | ui, editors, panels, state, app | UI framework and components |
| cpal | 0.18.2 | engine | Audio output |
| rtrb | 0.4.1 | engine, state | Wait-free SPSC ring buffers |
| triple_buffer | 9.0.1 | engine, state | Latest-value state from audio thread to UI |
| hound | 3.5.1 | engine (export), test fixtures | WAV writing |
| symphonia | 0.6.1, features `all-codecs`, `all-formats` | media | Decoding wav, aiff, flac, mp3, ogg, m4a |
| rubato | 5.1.0 | media | Sample rate conversion at load time |
| serde | 1.0.229, features `derive`, `rc` | core, project, library, media | Serialization |
| serde_json | 1.0.157 | project, library | Project and settings files |
| postcard | 1.2.0, feature `use-std` | media | Binary peak cache files |
| blake3 | 1.8.9 | media | Peak cache keys |
| thiserror | 2.0.21 | all library crates | Error enums |
| anyhow | 1.0.105 | app only | Top-level error reporting |
| tracing | 0.1.44 | all | Logging |
| tracing-subscriber | 0.3.23, feature `env-filter` | app | Log output |
| dirs | 7.0.0 | utils | Config and cache directories |
| walkdir | 2.5.1 | library | Folder scanning |
| smallvec | 1.16.6, feature `serde` | state, editors, panels | Small selection sets |
| assert_no_alloc | 1.1.2, `default-features = false` | engine (tests), app (feature `alloc-check`) | Detect allocations in the audio callback. Its default feature `disable_release` makes it a no-op in release builds, so defaults stay off. |
| criterion | 0.8.2 (dev) | engine, media | Benchmarks |
| tempfile | 3.27.0 (dev) | project, library, media | Test directories (honors `TMPDIR`) |

### Shared core types (`crates/core`)

`studio-core` is frozen after the scaffold. A slice that needs a change writes it in its handoff notes; the integration task applies it.

`Pattern::length_ticks(signature)` (`crates/core/src/project/query.rs`) is the one rule for how long a pattern is, used by the compiler, the editors and the channel rack: `Steps(n)` is `n` steps, `Auto` is the end of the last note (muted notes count) rounded up to a whole bar, at least one bar.

Time and identity:

```rust
// crates/core/src/time/types.rs
pub struct Tick(pub u64);             // PPQ ticks; PPQ = 96 (FL's default timebase)
pub struct Bpm(pub f64);              // 10.0 ..= 522.0
pub struct TimeSignature { pub numerator: u8, pub denominator: u8 }
pub enum Snap { None, Line, QuarterStep, HalfStep, Step, Beat, Bar }
pub enum PlayMode { Pattern, Song }

// crates/core/src/ids/types.rs  (all Copy, Eq, Hash, Ord, Serialize)
pub struct ChannelId(pub u32);
pub struct PatternId(pub u32);
pub struct PlaylistTrackId(pub u32);
pub struct ClipId(pub u64);
pub struct NoteId(pub u64);
pub struct SampleId(pub u64);
pub struct MixerTrackIndex(pub u16);  // 0 = master, 1..=32 inserts
```

Ids come from a counter inside `Project` (`Project::next_id`), so they are stable across save and load.

Project model:

```rust
// crates/core/src/project/types.rs
pub struct Project {
    pub format_version: u32,
    pub meta: ProjectMeta,
    pub tempo: Bpm,
    pub time_signature: TimeSignature,
    pub channels: Vec<Channel>,          // channel rack order
    pub patterns: Vec<Pattern>,          // pattern selector order
    pub playlist: Playlist,
    pub mixer: Mixer,
    pub samples: Vec<SampleRef>,         // project sample pool (paths, not audio)
    pub panels: PanelLayout,             // floating panel geometry, saved per project
    pub pitch_edits: Vec<PitchEdit>,     // pitch editor notes per audio clip
    next_id: u64,
}

pub struct Channel {
    pub id: ChannelId,
    pub name: String,
    pub color: Rgb,
    pub kind: ChannelKind,
    pub volume: f32,                     // linear gain, 0.0 ..= CHANNEL_VOLUME_MAX
    pub pan: f32,                        // -1.0 ..= 1.0
    pub muted: bool,
    pub mixer_track: MixerTrackIndex,
}

pub enum ChannelKind {
    Sampler { sample: Option<SampleId>, root_key: u8 },
    AudioClip { sample: SampleId },      // created when audio is dropped on the playlist, as in FL
}

pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    pub color: Rgb,
    pub length: PatternLength,           // Auto (from content) or Steps(u32)
    pub lanes: Vec<PatternLane>,         // one per channel that has data
}

pub struct PatternLane { pub channel: ChannelId, pub notes: Vec<Note> }  // sorted by start

pub struct Note {
    pub id: NoteId,
    pub start: Tick,
    pub length: Tick,
    pub key: u8,                         // MIDI key
    pub velocity: f32,                   // 0.0 ..= 1.0
    pub pan: f32,
    pub muted: bool,
}

pub struct Playlist { pub tracks: Vec<PlaylistTrack>, pub clips: Vec<Clip> }  // clips sorted by start
pub struct PlaylistTrack { pub id: PlaylistTrackId, pub name: String, pub color: Rgb, pub muted: bool, pub height: TrackHeight }
pub struct Clip { pub id: ClipId, pub track: PlaylistTrackId, pub start: Tick, pub length: Tick, pub source: ClipSource, pub muted: bool }
pub enum ClipSource {
    Pattern { pattern: PatternId, offset: Tick },
    Audio { channel: ChannelId, offset_frames: u64 },
}

pub struct Mixer { pub tracks: Vec<MixerTrack> }   // index 0 is master
pub struct MixerTrack { pub name: String, pub color: Rgb, pub volume: f32, pub pan: f32, pub muted: bool, pub solo: bool, pub route_to: MixerTrackIndex, pub effects: Vec<EffectSlot>, pub sends: Vec<MixerSend> }
pub struct MixerSend { pub to: MixerTrackIndex, pub level: f32 }   // post-fader, sorted by `to`

pub struct SampleRef { pub id: SampleId, pub path: PathBuf, pub relative_path: Option<PathBuf> }
```

The step sequencer and the piano roll share one representation, as in FL: a step is a note one step long (24 ticks at PPQ 96) at the channel root key. Toggling step `n` adds or removes that note.

Edits. Every project change goes through one enum. Field changes use field enums, not structs of optional fields:

```rust
// crates/core/src/edit/types.rs
pub enum Edit {
    AddChannel { channel: Channel, index: usize },
    RemoveChannel { id: ChannelId },
    MoveChannel { id: ChannelId, to: usize },
    SetChannel { id: ChannelId, field: ChannelField },
    AddPattern { pattern: Pattern, index: usize },
    RemovePattern { id: PatternId },
    SetPattern { id: PatternId, field: PatternField },
    AddNotes { pattern: PatternId, channel: ChannelId, notes: Vec<Note> },
    RemoveNotes { pattern: PatternId, channel: ChannelId, ids: Vec<NoteId> },
    ReplaceNotes { pattern: PatternId, channel: ChannelId, notes: Vec<Note> },   // matched by id
    AddPlaylistTrack { track: PlaylistTrack, index: usize },
    SetPlaylistTrack { id: PlaylistTrackId, field: PlaylistTrackField },
    AddClips { clips: Vec<Clip> },
    RemoveClips { ids: Vec<ClipId> },
    ReplaceClips { clips: Vec<Clip> },
    SetMixerTrack { index: MixerTrackIndex, field: MixerTrackField },
    SetMixerSends { index: MixerTrackIndex, sends: Vec<MixerSend> },   // rejects loops
    SetTempo { tempo: Bpm },
    SetTimeSignature { signature: TimeSignature },
    AddSample { sample: SampleRef },
    SetPanelLayout { layout: PanelLayout },
    Batch { label: EditLabel, edits: Vec<Edit> },
}

pub enum ChannelField { Name(String), Color(Rgb), Volume(f32), Pan(f32), Muted(bool), MixerTrack(MixerTrackIndex), Kind(ChannelKind) }
pub enum PatternField { Name(String), Color(Rgb), Length(PatternLength) }
pub enum PlaylistTrackField { Name(String), Color(Rgb), Muted(bool), Height(TrackHeight) }
pub enum MixerTrackField { Name(String), Color(Rgb), Volume(f32), Pan(f32), Muted(bool), Solo(bool), RouteTo(MixerTrackIndex) }

// crates/core/src/edit/apply.rs
pub fn apply(project: &mut Project, edit: Edit) -> Result<Edit, EditError>;   // returns the inverse edit
```

Supporting types, also frozen:

```rust
pub struct EditLabel(pub Cow<'static, str>);   // shown in the hint bar as "Undo: <label>"
impl Edit { pub fn label(&self) -> EditLabel; }  // per-variant default label from core config.rs; Batch returns its own label
pub enum PatternLength { Auto, Steps(u32) }
pub enum TrackHeight { Small, Normal, Large }    // pixel values live in studio-ui theme sizes
pub struct ProjectMeta { pub name: String, pub author: String, pub created_unix_secs: u64 }
pub enum PanelKind { Playlist, ChannelRack, PianoRoll, Mixer, Browser }
pub struct PanelGeometry { pub kind: PanelKind, pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub visible: bool }
pub struct PanelLayout { pub panels: Vec<PanelGeometry> }
pub struct PreviewRequest { pub buffer: Arc<SampleBuffer>, pub max_frames: Option<usize> }   // None plays to the end
pub enum EngineSendError { QueueFull }
pub enum EditError { ChannelNotFound(ChannelId), PatternNotFound(PatternId), TrackNotFound(PlaylistTrackId), ClipNotFound(ClipId), NoteNotFound(NoteId), MixerTrackOutOfRange(MixerTrackIndex), IndexOutOfRange(usize), LimitReached }
```

Engine protocol and render snapshot:

```rust
// crates/core/src/audio/types.rs
pub struct SampleBuffer {                 // decoded, resampled to engine rate, planar
    pub sample_rate: u32,
    pub channels: u16,                    // 1 or 2
    pub frames: usize,
    pub data: Box<[f32]>,                 // channel 0 frames, then channel 1 frames
}

pub struct SamplePool { /* HashMap<SampleId, Arc<SampleBuffer>> with get/insert/remove */ }

pub struct WaveformPeaks {               // min/max pyramid for drawing
    pub frames: usize,
    pub channels: u16,
    pub levels: Vec<PeakLevel>,          // finest first
}
pub struct PeakLevel { pub frames_per_bin: u32, pub bins: Vec<[MinMax; 2]> }
pub struct MinMax { pub min: f32, pub max: f32 }

pub struct RenderSong {                  // immutable, compiled from Project, sent to the audio thread
    pub tempo: Bpm,
    pub time_signature: TimeSignature,   // metronome beat unit and bar accent
    pub channels: Vec<RenderChannel>,
    pub patterns: Vec<RenderPattern>,    // index = position in Project::patterns
    pub clips: Vec<RenderClip>,          // sorted by start, muted clips removed
    pub mixer: Vec<RenderMixerTrack>,    // indexed by track number, 0 is master; the engine orders processing
    pub song_length: Tick,
}
pub struct RenderChannel { pub sample: Option<Arc<SampleBuffer>>, pub root_key: u8, pub volume: f32, pub pan: f32, pub muted: bool, pub mixer_track: u16 }
pub struct RenderPattern { pub length: Tick, pub notes: Vec<RenderNote> }   // sorted by start
pub struct RenderNote { pub start: Tick, pub length: Tick, pub channel: u32, pub key: u8, pub velocity: f32, pub pan: f32 }
pub enum RenderClipKind { Pattern { pattern: u32, offset: Tick }, Audio { channel: u32, offset_frames: u64 } }
pub struct RenderClip { pub start: Tick, pub end: Tick, pub kind: RenderClipKind }
pub struct RenderMixerTrack { pub volume: f32, pub pan: f32, pub muted: bool, pub solo: bool, pub route_to: u16 }

pub enum EngineCommand {
    Play, Stop, Pause,
    SetPosition(Tick),
    SetPlayMode(PlayMode),
    SetCurrentPattern(u32),
    SetTempo(Bpm),
    SetMetronome(bool),
    SwapSong(Box<RenderSong>),
    SetChannelParam { channel: u32, param: ChannelParam, value: f32 },
    SetMixerParam { track: u16, param: MixerParam, value: f32 },
    SetMixerSendLevel { track: u16, to: u16, level: f32 },
    NoteOn { channel: u32, key: u8, velocity: f32 },
    NoteOff { channel: u32, key: u8 },
    Preview(PreviewRequest),             // browser preview: Arc<SampleBuffer> plus max length
    StopPreview,
    Panic,
    InstallProcessor { slot: u32, processor: ProcessorBox },   // prepared on the UI thread
    RemoveProcessor { slot: u32 },
    SetProcessorParam { slot: u32, param: ParamId, value: f64 },
}
pub enum ChannelParam { Volume, Pan, Mute }
pub enum MixerParam { Volume, Pan, Mute, Solo }

pub enum Garbage { Song(Box<RenderSong>), Sample(Arc<SampleBuffer>), Processor(ProcessorBox) }   // returned to a non-RT thread for dropping

#[derive(Clone)]
pub struct EngineState {                 // published every callback through triple_buffer
    pub playing: bool,
    pub mode: PlayMode,
    pub playhead: Tick,
    pub position_seconds: f64,           // song mode follows tempo automation
    pub tempo: Bpm,                      // after tempo automation
    pub cpu_load: f32,                   // render time / buffer time
    pub xruns: u32,
    pub meters: [StereoPeak; MAX_MIXER_TRACKS],
    pub channel_activity: [f32; MAX_CHANNELS],
}
pub struct StereoPeak { pub left: f32, pub right: f32 }

pub trait EngineControl {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError>;
    fn latest_state(&mut self) -> &EngineState;
    fn collect_garbage(&mut self) -> usize;
}
```

Limits live in `crates/core/src/config.rs`: `PPQ = 96`, `STEPS_PER_BEAT = 4`, `DEFAULT_PATTERN_STEPS = 16`, `MAX_CHANNELS = 128`, `MAX_MIXER_TRACKS = 33`, `MAX_VOICES = 128`, `TEMPO_MIN = 10.0`, `TEMPO_MAX = 522.0`, `DEFAULT_TEMPO = 130.0` (a FeatherDAW choice, not taken from the FL manual), `CHANNEL_VOLUME_MAX`, `MAX_EFFECT_SLOTS = 10`, `MAX_MIXER_SENDS = 32`, `PROJECT_FORMAT_VERSION = 4`. Older files load through `crates/project/src/io/migrate.rs`: the new fields (instrument channels and effect slots in v2, automation in v3, mixer sends in v4) take their serde defaults.

### Crate interfaces

Engine (`studio-engine`):

```rust
pub struct EngineConfig { pub preferred_sample_rate: u32, pub buffer_frames: u32, pub device_name: Option<String>, pub follow_device_rate: bool }
pub trait OutputBackend { fn open(...); fn devices(...); }   // CpalBackend, or fake::FakeBackend in tests
pub struct AudioEngine { /* owns the backend's stream; dropping it stops audio */ }
impl AudioEngine {
    pub fn start(config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError>;
    pub fn start_or_fall_back(backend: &dyn OutputBackend, config: &EngineConfig) -> Result<Started, EngineError>;
    pub fn sample_rate(&self) -> u32;
    pub fn output_devices() -> Result<Vec<DeviceInfo>, EngineError>;
}
pub struct EngineHandle { /* rtrb::Producer<EngineCommand>, triple_buffer::Output<EngineState>, rtrb::Consumer<Garbage> */ }
impl EngineControl for EngineHandle { ... }

pub struct Renderer { /* everything the audio thread owns */ }
impl Renderer {
    pub fn new(sample_rate: u32, max_block_frames: usize) -> (Renderer, EngineHandle);  // no device needed
    pub fn render(&mut self, out: &mut [f32]);   // interleaved stereo; the only function the callback calls
}
pub fn export_wav(song: &RenderSong, sample_rate: u32, options: &ExportOptions, path: &Path) -> Result<ExportReport, EngineError>;
```

The cpal callback is a thin shim around `Renderer::render`. Unit tests and benchmarks drive `Renderer` without a device, as does the WAV export.

Media (`studio-media`):

```rust
pub fn decode_file(path: &Path, target_sample_rate: u32) -> Result<SampleBuffer, MediaError>;   // decode + resample
pub fn compute_peaks(buffer: &SampleBuffer) -> WaveformPeaks;
pub struct PeakCache { /* dir from studio_utils::paths::cache_dir() */ }
impl PeakCache {
    pub fn open() -> Result<PeakCache, MediaError>;
    pub fn get_or_compute(&self, path: &Path, buffer: &SampleBuffer) -> Result<WaveformPeaks, MediaError>;
}
pub fn probe_info(path: &Path) -> Result<AudioFileInfo, MediaError>;   // duration, channels, rate, without full decode
```

Library (`studio-library`):

```rust
pub struct LibraryConfig { pub folders: Vec<LibraryFolder> }           // persisted to <config_dir>/library.json
pub struct LibraryFolder { pub id: LibraryFolderId, pub path: PathBuf, pub display_name: String }
pub fn load_config() -> Result<LibraryConfig, LibraryError>;
pub fn save_config(config: &LibraryConfig) -> Result<(), LibraryError>;
pub struct LibraryIndex { /* flat arena of entries, parent links, sorted children */ }
pub struct LibraryEntry { pub id: EntryId, pub parent: Option<EntryId>, pub name: String, pub kind: EntryKind, pub path: PathBuf }
pub enum EntryKind { Folder, Audio(AudioFormat) }
pub fn scan_folder(folder: &LibraryFolder, sink: &mut dyn FnMut(ScanBatch)) -> Result<ScanSummary, LibraryError>;  // blocking; run on background executor
impl LibraryIndex {
    pub fn apply_batch(&mut self, batch: ScanBatch);
    pub fn visible_rows(&self, expanded: &ExpandedSet, filter: Option<&SearchQuery>) -> Vec<VisibleRow>;
    pub fn search(&self, query: &SearchQuery, limit: usize) -> Vec<EntryId>;
}
```

Project (`studio-project`):

```rust
pub struct History { /* undo and redo stacks of (label, inverse edit) */ }
impl History {
    pub fn record(&mut self, label: EditLabel, inverse: Edit);
    pub fn undo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;
    pub fn redo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;
    pub fn undo_toggle(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;  // FL Cmd+Z
}
pub fn compile_song(project: &Project, pool: &SamplePool) -> RenderSong;
pub fn save_project(project: &Project, path: &Path) -> Result<(), ProjectError>;     // atomic write: temp file then rename
pub fn load_project(path: &Path) -> Result<LoadedProject, ProjectError>;            // migrates older format_version
pub fn resolve_missing_samples(project: &mut Project, search_roots: &[PathBuf]) -> Vec<SampleId>;
pub struct AppSettings { pub audio: AudioSettings, pub recent_files: Vec<PathBuf>, pub browser_width: f32, pub panels: Vec<PanelKind>, pub star_prompt_shown: bool, pub theme: ThemeChoice }
pub fn load_settings() -> Result<AppSettings, ProjectError>;
pub fn save_settings(settings: &AppSettings) -> Result<(), ProjectError>;
```

State (`studio-state`), the only place UI and services meet:

```rust
pub struct AppState {                    // registered as a gpui Global
    pub project: Entity<ProjectStore>,
    pub workspace: Entity<WorkspaceState>,
    pub library: Entity<LibraryStore>,
    pub samples: Entity<SampleStore>,
    pub engine: Entity<EngineBridge>,
}

// project_store/store.rs
impl ProjectStore {
    pub fn project(&self) -> &Project;
    pub fn apply(&mut self, edit: Edit, cx: &mut Context<Self>) -> Result<(), StateError>;
    pub fn undo(&mut self, cx: &mut Context<Self>);
    pub fn redo(&mut self, cx: &mut Context<Self>);
    pub fn undo_toggle(&mut self, cx: &mut Context<Self>);
    pub fn is_dirty(&self) -> bool;
    pub fn path(&self) -> Option<&Path>;
    pub fn save(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) -> Task<Result<(), StateError>>;
    pub fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<Result<(), StateError>>;
    pub fn sync_panel_visibility(&mut self, visible: impl Fn(PanelKind) -> bool);  // before a save; no undo step
    pub fn history_len(&self) -> usize;
}
impl EventEmitter<ProjectEvent> for ProjectStore {}
pub enum ProjectEvent { Changed(ChangeScope), Loaded, Saved }
pub enum ChangeScope { Channels, Pattern(PatternId), Patterns, Playlist, Mixer, Tempo, Samples, All }

// workspace_state/state.rs: UI selection and modes that are not part of the saved song
pub struct WorkspaceState {                       // PanelKind comes from studio-core
    pub current_pattern: PatternId,
    pub selected_channels: SmallVec<[ChannelId; 8]>,
    pub play_mode: PlayMode,
    pub snap: Snap,
    pub tool: EditTool,
    pub typing_piano: bool,
    pub hint: SharedString,
    pub panels: PanelVisibility,
}

// library_store/store.rs
impl LibraryStore {
    pub fn folders(&self) -> &[LibraryFolder];
    pub fn add_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Result<(), StateError>;   // persists, starts background scan
    pub fn remove_folder(&mut self, id: LibraryFolderId, cx: &mut Context<Self>);
    pub fn rescan(&mut self, cx: &mut Context<Self>);
    pub fn index(&self) -> &LibraryIndex;
    pub fn scan_progress(&self) -> ScanProgress;
}

// sample_store/store.rs
impl SampleStore {
    pub fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<Result<SampleId, StateError>>;  // decode on background executor
    pub fn buffer(&self, id: SampleId) -> Option<Arc<SampleBuffer>>;
    pub fn peaks(&self, id: SampleId) -> Option<Arc<WaveformPeaks>>;
    pub fn preview(&mut self, path: PathBuf, full: bool, cx: &mut Context<Self>);
    pub fn preview_peaks(&self, path: &Path) -> Option<Arc<WaveformPeaks>>;
    pub fn preview_error(&self) -> Option<SharedString>;
    pub fn pool(&self) -> &SamplePool;
}

// engine_bridge/bridge.rs
impl EngineBridge {
    pub fn state(&self) -> &EngineState;                   // copy refreshed each frame while playing
    pub fn send(&mut self, command: EngineCommand);        // logs and counts QueueFull, never blocks
    pub fn sample_rate(&self) -> u32;
    pub fn set_sample_rate(&mut self, sample_rate: u32);   // call before any sample loads
    pub fn set_stream_signals(&mut self, signals: Arc<StreamSignals>);   // from EngineHandle::signals
    pub fn detach_engine(&mut self, cx: &mut Context<Self>) -> ResumePoint;   // before the stream closes
    pub fn resume_at(&mut self, point: ResumePoint);   // after replace_engine
    pub fn replace_engine(&mut self, engine: Box<dyn EngineControl>, cx: &mut Context<Self>);  // restart audio
    pub fn tick(&mut self, cx: &mut Context<Self>) -> bool;
}
impl EventEmitter<EngineEvent> for EngineBridge {}
pub enum EngineEvent { PlayheadMoved, TransportChanged, MetersUpdated, DeviceFault(StreamFault), DeviceRerouted }

// types.rs (frozen): drag payloads shared by the browser, channel rack and playlist
pub struct DraggedSample { pub path: PathBuf, pub name: SharedString }
pub struct DraggedPattern { pub pattern: PatternId }
```

UI widget API (`studio-ui`), frozen as signatures so slices C and D can use the widgets while slice B implements them. Handlers are `impl Fn(..., &mut Window, &mut App) + 'static`, stored as `Rc<dyn Fn>`:

```rust
pub fn init(cx: &mut App);                         // registers the Theme global; call before AppState::init
pub fn theme(cx: &App) -> &Theme;
pub fn set_theme(choice: ThemeChoice, cx: &mut App);  // applies and repaints; the app saves it
pub fn follow_appearance(appearance: WindowAppearance, cx: &mut App);  // only for System
pub fn theme_status(cx: &App) -> ThemeStatus;       // the choice and the theme on screen
pub struct Theme { pub colors: ThemeColors, pub sizes: ThemeSizes }
pub struct ThemeColors {                           // gpui::Hsla each
    pub background, panel, panel_header, border, text, text_muted, accent,
    pub step_on, step_off, step_off_alt, grid_bar, grid_beat, grid_step,
    pub note, note_selected, clip_pattern, clip_audio, selection, playhead,
    pub meter_low, meter_mid, meter_high, muted,
}
pub struct ThemeSizes {                            // gpui::Pixels each
    pub toolbar_height, hint_bar_height, browser_row_height, channel_row_height,
    pub knob_small, knob_large, fader_width, fader_height, meter_width,
    pub step_width, step_height, piano_key_width, ruler_height, track_header_width,
    pub track_height_small, track_height_normal, track_height_large,
}

Knob::new(id: impl Into<ElementId>, value: f32)             // value 0.0..=1.0
    .default_value(f32).bipolar(bool).size(KnobSize).label(SharedString)
    .on_change(impl Fn(f32, &mut Window, &mut App) + 'static)
    .on_commit(impl Fn(f32, &mut Window, &mut App) + 'static)
Fader::new(id, value: f32).default_value(f32).height(Pixels).on_change(..).on_commit(..)
Meter::new(id, peak: StereoPeak).orientation(Orientation).length(Pixels)
Lcd::new(id, text: SharedString).min_chars(usize)
    .on_drag(impl Fn(i32, &mut Window, &mut App) + 'static)  // signed steps from vertical drag
    .on_step(impl Fn(i32, &mut Window, &mut App) + 'static)  // +1 top edge click, -1 bottom edge click
StepButton::new(id, on: bool, index: u32).accent(bool).on_toggle(impl Fn(bool, &mut Window, &mut App) + 'static)
Waveform::new(id, peaks: Arc<WaveformPeaks>).frames(Range<usize>).color(Hsla)
ToolButton::new(id, icon: gpui::component::IconName, active: bool).tooltip(SharedString).on_click(impl Fn(&ClickEvent, &mut Window, &mut App) + 'static)

pub struct FloatingPanel;                          // Entity
impl FloatingPanel { pub fn new(title: SharedString, content: AnyView, geometry: PanelGeometry, cx: &mut Context<Self>) -> Self; }
impl EventEmitter<FloatingPanelEvent> for FloatingPanel {}
pub enum FloatingPanelEvent { Moved(PanelGeometry), Resized(PanelGeometry), CloseRequested, Focused }
```

The `ThemeColors` and `ThemeSizes` listings are shorthand; each name is its own `pub` field.

Each UI crate exposes its actions and its bindings, and only the app collects them:

```rust
// crates/editors/src/lib.rs, crates/panels/src/lib.rs, crates/ui/src/lib.rs
pub fn key_bindings() -> Vec<gpui::KeyBinding>;
```

### State ownership and data flow

```
             UI thread (gpui)                                    audio thread (cpal)
 +-----------------------------------------------+        +------------------------------+
 | views -- Edit --> ProjectStore (Project,      |        |                              |
 |                   History) -- Changed(scope)  |        |  Renderer                    |
 |                         |                     |        |    owns RenderSong, voices,  |
 |                         v                     |  rtrb  |    mixer buffers, transport  |
 |   EngineBridge: compile_song (coalesced to    | -----> |    pops EngineCommand        |
 |   once per frame) -> SwapSong(Box<RenderSong>)| cmds   |    renders block             |
 |                                               |        |    writes EngineState        |
 |   knob drags -> SetChannelParam (live, no     | <----- |  triple_buffer               |
 |   undo) then one Edit on mouse-up             | state  |                              |
 |                                               | <----- |  old RenderSong / Arc -> rtrb|
 |   EngineBridge drops Garbage on UI thread     | garbage|  garbage ring                |
 +-----------------------------------------------+        +------------------------------+
         ^                         ^
  background executor: folder scans (LibraryStore), decode + peaks (SampleStore), file IO
```

Rules:

1. `Project` is owned by `ProjectStore` and mutated only through `ProjectStore::apply`, which calls `studio_core::edit::apply` and records the inverse in `History`.
2. The audio thread owns `Renderer` and everything inside it. It never sees `Project` or any gpui type.
3. The UI never reads audio-thread memory except through `triple_buffer::Output<EngineState>`.
4. All audio-thread inputs arrive as `EngineCommand` through one `rtrb` ring of capacity `COMMAND_QUEUE_CAPACITY` (1024). All buffers the audio thread needs are allocated on the UI thread and moved in (`SwapSong`, `Preview`).
5. Anything the audio thread lets go of (`Box<RenderSong>`, `Arc<SampleBuffer>`, replaced processors) goes into the garbage ring. `EngineBridge` drains it every frame. Freeing never happens on the audio thread.
6. Continuous gestures (fader and knob drags) send `SetChannelParam`, `SetMixerParam` or `SetProcessorParam` live, then commit one `Edit` on release, so undo gets one step per gesture.
7. Background work returns results to the UI thread through `cx.spawn` and updates the owning entity, which emits an event.
8. Processor instances are created and prepared on the UI thread by `ProcessorHost` (`crates/project/src/processors/`), which `EngineBridge` owns. Before each `SwapSong` it diffs the project against the instances it holds and sends `InstallProcessor`, `RemoveProcessor` or `SetProcessorParam`. Instances are keyed by channel or effect slot id, so a recompile or a reorder keeps them and their voices.

### Audio engine design

- Block processing: the callback splits the device buffer into sub-blocks of at most `MAX_BLOCK_FRAMES` (512). Events are sample-accurate inside a block.
- Transport converts ticks to frames as `frames_per_tick = sample_rate * 60 / (bpm * PPQ)`, kept as f64 to avoid drift.
- Song mode walks `RenderSong::clips` with a cursor. Pattern mode loops `RenderPattern` at `current_pattern`. A cursor per active clip finds the next note with a binary search on `start`, so seeking is O(log n).
- Voices: fixed pool of `MAX_VOICES` (128), allocated at `Renderer::new`. Voice stealing takes the oldest released voice, then the oldest voice. Each voice reads its `Arc<SampleBuffer>` with linear interpolation at `2^((key - root_key) / 12)`.
- Mixer: per-track stereo scratch buffers preallocated for `MAX_MIXER_TRACKS`. `RenderSong::mixer` is indexed by track number with master at 0, and `compile_song` keeps that order. Channels sum into their track; the engine processes inserts before the tracks they feed, master last. Each insert also has post-fader sends (`MixerTrack::sends`, at most one per destination). The engine orders tracks with a topological sort over routes and sends. Edits that would close a loop fail with `EditError::MixerCycle`, loading repairs loops, and the engine drops any send that still closes one. Pan law: constant power (-3 dB at center). Solo follows FL: soloing a track mutes every other insert except tracks that reach it or that it reaches, through routes or sends.
- Delay compensation: each processor's `latency()` is read when it is installed and again after it receives a parameter change, so a lookahead knob moves the compensation. Each bus starts with the latency of the slowest instrument plugin writing into it. The mixer then adds up the latency of each track's effects with a mix above zero and walks the track order: a track's output is late by its input delay plus that latency, and each track's input delay is the latest arrival among everything feeding it. Sampler voices are held back by the bus input delay, each instrument by that delay minus its own latency, and each route or send by the difference between its destination's arrival and the track's output. An effect mixed between 0% and 100% also delays its dry signal by its own latency, so dry and wet line up. The metronome is added after the master strip and delayed by the master's total latency, so it stays on the beat. Export drops that many frames from the start and renders as many past the end, so the file starts with the song. While recording, `RecordingPosition::started_at` is pushed back by the same amount, the moment the first transport frame is heard.
- Delay lines: a path gets a stereo line only while it needs a delay. Lines come from one pool of `lines x (delay + one block)` frames. Every renderer starts with `DEFAULT_DELAY_LINES` lines of `DEFAULT_DELAY_FRAMES`, about 320 KB with 512-frame blocks. When the delays need more lines or longer ones (up to `MAX_DELAY_COMPENSATION_FRAMES`), the audio thread publishes the size it wants and the UI thread allocates it in `EngineHandle::collect_garbage`. Pools travel over two engine-private rings, so the audio thread neither allocates nor frees. On arrival, each line's recent history is copied over and the old pool goes back the same way. A smaller pool is asked for when the delays shrink, never below the default. Until a bigger pool arrives, paths without a line play undelayed. Export sizes the pool on its own thread before it renders. A delay change crossfades from the old delay to the new one over `DELAY_CROSSFADE_SECONDS`. On a new line the fade waits until the line holds enough history, so it never fades into silence. A song loaded while stopped applies its delays at once.
- Parameter smoothing: volume and pan changes ramp over `PARAM_SMOOTHING_MS` (10 ms) to avoid zipper noise.
- Song time: `TempoMap` (`crates/core/src/time/tempo_map.rs`) converts ticks to seconds and back, following the tempo automation lane the way the engine plays it in song mode: base tempo before the first clip, the envelope inside clips, the last value held after. It samples the lane every `TEMPO_MAP_STEP_TICKS` and lookups do not allocate. `compile_song` stores one in `RenderSong::tempo_map`, `studio_project::tempo_map(&project)` builds one for the UI, and the engine publishes `EngineState::position_seconds` and the automated `EngineState::tempo`.
- Pitch bend: `EngineCommand::PitchBend { channel, value }` with `value` from -1.0 to 1.0. Instrument channels get `EventKind::PitchBend`; the built-in synth, TriOsc, FM and sampler bend by `PITCH_BEND_RANGE_SEMITONES` (2), the sampler through its Bend Range parameter. Sampler channels bend their voices by the same range. CLAP plugins get a MIDI pitch bend or, in the CLAP note dialect, a tuning note expression; AU instruments get a MIDI pitch bend; VST3 ignores it until `IMidiMapping` is wired up. `pitch_bend_from_midi` turns the two MIDI data bytes into the -1.0 to 1.0 value.
- Note expression: `NoteExpression::curves` holds a note's bend (semitones), pressure and timbre as `NoteCurves`, shared through an `Arc` so copies are cheap. `compile_song` lists them in `RenderSong::curves`, sorted by `CurveKey`, and each `RenderNote::curve` points into the list. A sounding note remembers its key and looks its curves up again after a song swap, so edits are heard while it plays. The engine reads the curves every `CURVE_INTERVAL_FRAMES` (128) and sends `EventKind::NoteExpression` when a value moved. Live input sends `EngineCommand::NoteExpression`. Sampler channels, arpeggiated notes and slide notes ignore curves.
- MPE input: `crates/app/src/audio/mpe.rs` follows each port's zones. In the default `MpeMode::Auto` a zone exists once the controller sends an MPE Configuration Message (RPN 6 on channel 1 or 16); `Project::mpe` can force a zone or turn MPE off. Bend, pressure and CC74 on a member channel go to the note held on that channel, and a take thins them into its curves (`curve_from_samples`). The master channel's wheel bends the whole channel, its sustain pedal holds the zone's notes, and its pressure and CC74 are not applied to notes. Bend in a take is stored in semitones, so the bend range can change later.
- Time signature: `Project::time_signature` (default 4/4, numerator 1 to 32, beat unit a power of two up to 32). Bars and beats come from `ticks_per_bar`, `ticks_per_signature_beat` and `tick_to_bar_beat`. `Snap::Beat` stays a quarter note. The metronome clicks on each beat of the beat unit and accents the first beat of each bar, and the count-in lasts one bar.
- Metering: per-track peak with `METER_DECAY_DB_PER_SECOND` falloff, written to `EngineState` each callback.
- CPU load: measured with `std::time::Instant` around `render`, smoothed, published in `EngineState::cpu_load`. FL's CPU meter has the same meaning (time to fill the buffer over buffer length).
- Xruns: the renderer counts one when the time since the previous callback exceeds `XRUN_GAP_FACTOR` (1.5) times the buffer period, when a render takes longer than the buffer duration, or when a sandboxed plugin missed the deadline of the callback. A callback that comes late only because the last one was slow is not counted again. Devices that report underruns are counted beside it, and `EngineState::xruns` is the larger of the two. `EngineBridge::xruns` adds the engines before a restart; the toolbar's CPU panel shows it once it is above zero.
- Device output goes through `OutputBackend`. `CpalBackend` is the real one; `fake::FakeBackend` (feature `test-support`) has devices that tests plug, unplug, reclock and pump.
- Stream events set atomics in `StreamSignals`. `EngineBridge` turns them into `EngineEvent::DeviceFault`, and reports `Stalled` when the device has asked for no audio for 3 s.
- `workspace/device_watch.rs` replaces a failed stream off the UI thread. A missing device falls back to the system default, and is looked for every 2 s and returned to, except during a take. Playback goes on from the same playhead. With no device at all it pauses, and stays paused when one appears. After a rate change the stream reopens at the device's new rate, processors are prepared again and samples decoded again. More than 3 restarts within 30 s leave audio off until "Restart audio".
- A panic in the audio callback is caught at the callback's edge. The renderer is not called again, the stream plays silence, and the app restarts the engine with playback paused. With `alloc-check` a panic still aborts, since panicking allocates. A crash inside a hosted plugin's native code is not a panic and still ends the app.

### App crate (`crates/app`)

```
src/
  main.rs         logging, command line, application
  startup.rs      settings, audio, stores, keymap, menus, window
  config.rs       window and logging constants
  alloc_check.rs  global allocator behind the alloc-check feature
  audio/          the Audio global: start and restart the output stream
  keymap/         global bindings and the typing keyboard layout
  menus/          macOS menu bar and the app-only actions
  utils/          command line parsing, save and export file names
  components/
    workspace/    root view: component, layout, panels, transport (action handlers),
                  files, patterns, typing, tests (with tests/scenario.rs)
    dialogs/      shortcut list, rename, unsaved changes
    debug_overlay/
```

Command line: `featherdaw [project.osp] [--play] [--song] [--debug-overlay]`.

Workspace behaviour that no other section states:

- Menu items whose key has no Cmd dispatch a wrapper action (`menus::FromMenu`). macOS would otherwise bind the key as a menu shortcut and take it from a text input.
- F5 focuses the playlist before it hides it. F6, F7, F9 and Opt+F8 show or hide. Return maximizes the playlist and restores.
- A panel drag or resize records `Edit::SetPanelLayout` once, on release, so it is one undo step. Panel visibility is copied into the project just before a save without an undo step.
- One settings window has FL's tab strip: MIDI, Audio, General, File, Project, Info, About, Appearance. F10 opens it on MIDI and F11 on Info; each Options settings item opens its tab. The theme in Appearance applies and saves at once; Cancel keeps it. Project and Info changes are undoable project edits.
- The native menu bar is a snapshot, so the workspace rebuilds it when metronome, typing keyboard, precount, song mode or snap change, to keep the check marks right.
- Settings keep the open panels and browser width for the next new session. An opened project brings its own panel layout.

## 7. Performance

### Rules

Audio thread:

- No locks, no allocation, no deallocation, no syscalls, no logging, no `Result` with heap payloads in `Renderer::render`. Errors become atomic counters.
- Only `rtrb` (wait-free SPSC) and `triple_buffer` cross the thread boundary. No `Mutex`, no `RwLock`, no `crossbeam` channels that may allocate.
- `assert_no_alloc` guards `render` in tests (`crates/engine/tests/no_alloc.rs` declares the `AllocDisabler` global allocator) and in the app behind the `alloc-check` feature.

UI thread:

- Folder scans, file decoding, resampling, peak computation, project load and save, and WAV export run on `cx.background_executor()`. The UI thread only merges results.
- Long lists are virtualized: the browser tree and any list over 100 rows use `uniform_list` or `v_virtual_list`.
- The playlist clip area, piano roll grid and notes, step grid, mixer meters, knobs, faders, waveforms: all painted with `canvas`, not built from thousands of divs.
- Painting culls to the visible tick range with a binary search on sorted `start` ticks.
- Waveforms draw from the `WaveformPeaks` pyramid level whose `frames_per_bin` is closest to (and at most) the current frames per pixel. Never iterate raw samples while painting.
- Peaks are cached on disk in `<cache_dir>/peaks/<blake3 of path, size, mtime>.peaks` (postcard). A cache hit skips decoding for display.
- Redraw scoping: views subscribe to `ProjectEvent::Changed(scope)` and call `cx.notify()` only when the scope affects them. The playhead and meters are separate small views; the big canvases are wrapped in `Entity::cached` so a playhead move does not re-render them.
- Animation frames are requested only while playing, previewing or dragging. When idle, the app renders zero frames.
- `compile_song` runs at most once per frame, coalescing bursts of edits.

### Targets

All measured on this machine (Apple Silicon, 12 cores), release build, unless noted.

| Area | Target | How measured |
| --- | --- | --- |
| Audio render cost | 32 channels, 64 active voices, 16 inserts at 48 kHz: `render` of 256 frames under 20% of buffer time (1.07 ms), p99 | `cargo bench -p studio-engine` (criterion `render_256`) |
| Audio allocation | Zero allocations in `render` across a 60 s song | `cargo test -p studio-engine --test no_alloc` |
| Glitch-free playback | Zero xruns in a 10 minute soak at 128 frames | `EngineState::xruns` read by the integration soak test |
| Command latency | Command applied within the next callback | Engine unit test: push command, render one block, observe effect |
| UI frame time | p99 under 6 ms during playback with playlist, rack, piano roll and mixer open (8.3 ms budget at 120 Hz) | Debug overlay (below) |
| Idle cost | 0 frames per second when idle | Debug overlay (below) |
| Playlist paint | 2,000 clips, 200 tracks, full window: paint under 3 ms | Timed in `crates/editors/benches` or debug timing |
| Piano roll paint | 10,000 notes in a pattern: paint under 3 ms | Same |
| Browser | 100,000 entries scroll at display refresh, no frame over 8.3 ms | Manual with debug overlay |
| Folder scan | 50,000 files: first rows visible under 200 ms, full scan under 5 s, no UI stall over 2 ms | `cargo test -p studio-library --release scan_large -- --ignored` against a generated fixture folder (path set in `crates/library/src/scan/tests.rs`) |
| Sample load | 10 s stereo 44.1 kHz WAV decoded and resampled to 48 kHz under 50 ms | `cargo bench -p studio-media` |
| Peaks | 5 min stereo file: compute under 150 ms, cached load under 5 ms | `cargo bench -p studio-media` |
| Project IO | 1,000 patterns, 10,000 notes: save and load each under 50 ms | `cargo test -p studio-project --release` |
| Startup | Window visible under 1 s with 10 library folders (index rebuilt in background) | Timestamp log at first frame |

Debug overlay: owned by integration in `crates/app/src/components/debug_overlay/`, toggled from the View menu. A small `canvas` in the workspace root records `Instant::now()` in its paint callback, so each drawn frame is counted without requesting new frames (`window.on_next_frame` is not used because it creates frame demand). The overlay shows frames per second, p50 and p99 of the time from the start of `Workspace::render` to the end of that paint callback over the last 600 frames, plus `EngineState::cpu_load` and `xruns`. While it is shown the same line is logged every 5 s, with the number of frames drawn and the playhead. The figure is CPU time to build the frame: it excludes GPU work, presentation, and the dialog and notification layers that paint after the workspace.

## 8. Code conventions

These adapt the user's TypeScript rules to Rust. Review enforces what lints cannot.

### Layout inside a crate

```
crates/<crate>/src/
  lib.rs          module declarations and pub use only, no logic
  types.rs        crate-wide types (or types/ folder)
  config.rs       crate-wide constants
  error.rs        thiserror enum for the crate
  <module>/       one folder per domain module
    mod.rs        declarations and re-exports only
    types.rs      structs, enums, traits for the module
    config.rs     constants for the module
    <logic>.rs    small focused files, one concern each
    tests.rs      unit tests (#[cfg(test)])
```

UI components get one folder each, named after the component in snake_case (kebab-case folders become snake_case in Rust):

```
crates/ui/src/knob/
  mod.rs          pub use component::Knob; pub use types::*;
  component.rs    UI only: RenderOnce or Render impl, event wiring
  types.rs        props, state and event types
  config.rs       sizes, strings, labels, color tokens, numeric constants
  paint.rs        canvas painting helpers (when the component paints)
  actions.rs      actions! and key bindings (when the component has keys)
  tests.rs        when needed
```

The `components/`, `lib/` and `utils/` split maps to crates: `studio-ui`, `studio-editors` and `studio-panels` are components; `studio-core`, `studio-engine`, `studio-media`, `studio-library`, `studio-project` and `studio-state` are lib (domain and services); `studio-utils` is utils (pure, generic, no domain types). A slice's private helpers go in `<crate>/src/utils/` inside crates it owns.

### Rules

- No magic numbers or strings in logic. Every user-facing string, label, key name, size, color, duration, limit, default value lives in a `config.rs` as `pub const`. Colors are theme tokens from `crates/ui/src/theme/config.rs`; components never write hex values.
- Types live in `types.rs`. Logic files import them.
- Enums over flag soup: use enums with data (`ChannelField::Volume(f32)`) rather than structs of `Option`s or `bool` pairs.
- Newtypes for units: `Tick`, `Bpm`, ids. Do not pass raw `u64` ticks across crate boundaries.
- Errors: each library crate has `error.rs` with a `thiserror` enum. Functions that can fail return `Result<T, CrateError>`. `anyhow` is allowed only in the `featherdaw` binary. Errors shown to users go through gpui-component notifications with text from `config.rs`.
- No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!` outside tests. Enforced by workspace clippy lints set to deny; `clippy.toml` allows unwrap and expect in tests.
- `unsafe_code` is denied workspace-wide. Nothing in the design needs it.
- Small units: functions under about 50 lines, files under about 400 lines. Split when larger.
- Public items get a one-line doc comment. Comments explain why, not what.
- No dead code, no commented-out code. Scaffold stubs must be gone before integration finishes.
- `cargo fmt` with default settings. `cargo clippy --workspace --all-targets -- -D warnings` must pass.

A root `clippy.toml` sets `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`, so unit tests and `tests/*.rs` may unwrap.

Workspace lints (in the root `Cargo.toml`, every crate has `[lints] workspace = true`):

```toml
[workspace.lints.rust]
unsafe_code = "deny"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
dbg_macro = "deny"

[workspace.lints.cargo]
unused_dependencies = "warn"
```

### Git

- Conventional commits, subject at most 72 characters, no emojis, no AI attribution or `Co-Authored-By` trailers.
- Each slice works on its own branch from the scaffold commit (`slice/<name>`), in its own git worktree. Never push.

## 9. Work breakdown

Order: scaffold (one agent) then four slices in parallel then integration (one agent).

| Task | Model | Branch |
| --- | --- | --- |
| Scaffold | Claude Sonnet 5.5 | `main` |
| Slice A: audio engine and media | Claude Sonnet 5.5 | `slice/a-engine` |
| Slice B: widgets, playlist, piano roll | OpenAI Codex | `slice/b-editors` |
| Slice C: library, browser, channel rack | GLM-5.4 | `slice/c-browser` |
| Slice D: project IO, undo, toolbar, mixer | GLM-5.3 | `slice/d-project` |
| Integration | Claude Sonnet 5.5 or OpenAI Codex | `main` |

### File ownership

No two slices own the same file. Every module file exists after the scaffold, so slices never edit `lib.rs`, `mod.rs` declarations, any `Cargo.toml` or `Cargo.lock`.

| Path | Owner after scaffold |
| --- | --- |
| `Cargo.toml`, `Cargo.lock`, `crates/*/Cargo.toml`, `rust-toolchain.toml` | Integration only |
| `crates/core/**`, `crates/utils/**` | Frozen; integration applies requested changes |
| `crates/*/src/lib.rs`, every `mod.rs` | Frozen; integration only |
| `crates/engine/**` (except lib.rs, mod.rs), `crates/media/**` | A |
| `crates/state/src/engine_bridge/*`, `crates/state/src/sample_store/*` (not `mod.rs`) | A |
| `crates/ui/**`, `crates/editors/**` | B |
| `crates/library/**`, `crates/state/src/library_store/*` (not `mod.rs`) | C |
| `crates/panels/src/browser/**`, `crates/panels/src/channel_rack/**`, `crates/panels/examples/{browser,channel_rack}_demo.rs` | C |
| `crates/project/**`, `crates/state/src/project_store/*`, `crates/state/src/workspace_state/*` (not `mod.rs`) | D |
| `crates/panels/src/toolbar/**`, `crates/panels/src/mixer/**`, `crates/panels/src/hint_bar/**`, `crates/panels/examples/{toolbar,mixer}_demo.rs` | D |
| `crates/app/**`, `crates/state/src/app_state/**`, `crates/state/src/{types,actions,error}.rs` | Integration |
| `docs/**` | Architect; slices add only `docs/handoff/<slice>.md` |

Each slice may add files inside folders it owns, but a new module needs a `mod` line in a frozen file. So the scaffold creates every module file listed in the briefs, and slices put extra code in those files or in submodules declared from files they own (for example `crates/engine/src/voice/mod.rs` is frozen, but `crates/engine/src/voice/sampler.rs` can declare `mod interpolate;` and own `voice/sampler/interpolate.rs`).

Each slice wrote `docs/handoff/<slice>.md`: what is done, what is not, verification output, and any change it needs in frozen files. The slice briefs and handoff notes were removed from the repository after integration.

## 10. Open risks

- gpui-pre and gpui-kit are third-party snapshots published by one maintainer (`huacnlee`), weekly, with breaking changes possible in any release. Mitigation: exact pin, committed lock file, upgrades as separate changes. If the snapshots stop, fall back to a git dependency on `zed-industries/zed` at a pinned rev and drop gpui-component widgets we cannot replace.
- GPUI has little documentation. Agents must read source in `$CARGO_HOME/registry/src`. The spike proved the core APIs listed in section 5; floating panel drag, raise, resize: these need custom code and are the least proven part of the layout.
- `default-features = false` on gpui-kit is untested in the spike (the spike used defaults). The scaffold verifies it and may fall back.
- cpal 0.18 on macOS 27: the spike opened a 48 kHz f32 stream with buffer range 15 to 4096 frames. Fixed 128-frame buffers are not yet proven under load; the soak test covers it.
- Shift+digit bindings (`shift-0` to `shift-6`) parse in GPUI, but macOS may deliver them as `)` and the other shifted symbols on a US layout. Integration verifies on hardware.
- Cmd+Space, Cmd+H and Cmd+M collide with macOS conventions. We follow FL; some users will want remapping, which is post-v1.
- F-keys on laptops need fn. Users may think F5 to F9 do not work. Help and the hint bar mention it on first launch.
- Four agents work in parallel against frozen interfaces. If an interface in `studio-core` or `studio-state` is wrong, slices route around it until integration. Integration may take longer than a slice.
- GLM models on slices C and D have less GPUI exposure. Their briefs include verified code snippets and their slices avoid the hardest painting work.
- Disk: each per-slice target directory for a GPUI build takes several GB.

## 11. Sources

- Image-Line, FL Studio online manual, "Keyboard & Mouse Shortcuts": https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_shortcuts.htm
- Image-Line, "FL Studio User Interfaces" (PPQ 96 default, knob/slider modifiers, middle-drag): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/basics_interface.htm
- Image-Line, "Toolbar" (panel list, tempo range 10 to 522 BPM, CPU meter meaning): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm
- Image-Line, "The Browser" (adding folders by drag and drop, 5 second preview, Shift+arrows stepping): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm
- Image-Line, "File settings" (Browser extra search folders, missing sample search): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_files.htm
- Image-Line, "Channel Rack" (default 16 steps, row layout mute, pan, volume, mixer track): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm
- Image-Line, "Mixer" (FL has 500 inserts plus master): https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm
- producer.zone, "Top 100 FL Studio Shortcuts Every Producer Should Know" (Mac column cross-check): https://producer.zone/daw/top-fl-studio-shortcuts-every-producer-should-know/
- crates.io API for every version in section 6, queried 2026-12-07.
- longbridge/gpui-kit repository, `Cargo.toml` and `examples/ai_recipes/src/bootstrap.rs`: https://github.com/longbridge/gpui-kit
- zed-industries/zed commits `344bcda` and `ee81223d`: https://github.com/zed-industries/zed
