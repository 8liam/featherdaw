# Icon audit

Call sites in `crates/panels`, `crates/editors` and `crates/app/src` that draw an icon without `FlIcon`, or that use an `FlIcon` stand-in where a dedicated glyph now exists. Each row names the variant to switch to. Wiring is left to the crate owners.

Search used: `IconName::`, `svg`, non-ASCII string literals, and short `&str` constants in `config.rs` files. `crates/app/src` draws no icons today: its short strings are key names, separators and file extensions.

## Non-FlIcon icons

| # | Call site | Today | Use |
|---|-----------|-------|-----|
| 1 | `crates/panels/src/channel_rack/component.rs` (`add_menu`) | wired: `FlIcon::Add` | done |
| 2 | `crates/panels/src/toolbar/config.rs:121` (`PATTERN_ADD_LABEL`, used at `toolbar/pattern_selector.rs:90`) | `"+"` text label | `FlIcon::Add` |
| 3 | `crates/panels/src/browser/config.rs:43` (`OPEN`, used at `browser/tree_row.rs:94`) | `"▾"` | `FlIcon::TreeExpanded` |
| 4 | `crates/panels/src/browser/config.rs:44` (`CLOSED`, used at `browser/tree_row.rs:94`) | `"▸"` | `FlIcon::TreeCollapsed` |
| 5 | `crates/panels/src/param_editor/config.rs:19` (`PREVIOUS`, used at `param_editor/presets.rs:79`) | `"‹"` | `FlIcon::Previous` |
| 6 | `crates/panels/src/param_editor/config.rs:20` (`NEXT`, used at `param_editor/presets.rs:87`) | `"›"` | `FlIcon::Next` |
| 7 | `crates/panels/src/mixer/config.rs:97` (`SEND_ARROW`, used at `mixer/sends.rs:142`) | `"→"` before the target track | `FlIcon::Route` |
| 8 | `crates/panels/src/mixer/sends.rs:150` | `IconName::Close` (remove send) | `FlIcon::Close` |
| 9 | `crates/panels/src/mixer/sends.rs:185` | `IconName::Plus` (add send) | `FlIcon::Send` (or `FlIcon::Add`) |
| 10 | `crates/panels/src/toolbar/config.rs:53` (`PAT_LABEL`, used at `toolbar/transport.rs:70`) | `"PAT"` text | `FlIcon::PatternMode` (keep text as tooltip) |
| 11 | `crates/panels/src/toolbar/config.rs:54` (`SONG_LABEL`, used at `toolbar/transport.rs:71`) | `"SONG"` text | `FlIcon::SongMode` (keep text as tooltip) |
| 12 | `crates/panels/src/toolbar/config.rs:91` (`CPU_LABEL`, used at `toolbar/transport.rs:242`) | `"CPU"` text before the meter | `FlIcon::Cpu` |

## FlIcon stand-ins with a better match

| # | Call site | Today | Use |
|---|-----------|-------|-----|
| 13 | `crates/panels/src/browser/config.rs:37` (Project tab) | `FlIcon::Playlist` | `FlIcon::ProjectFile` |
| 14 | `crates/panels/src/browser/config.rs:39` (Presets tab) | `FlIcon::Save` | `FlIcon::Preset` |
| 15 | `crates/panels/src/browser/config.rs:47` (`PRESET_GLYPH`) | `FlIcon::Save` | `FlIcon::Preset` |
| 16 | `crates/panels/src/browser/config.rs:48` (`PROJECT_GLYPH`) | `FlIcon::Playlist` | `FlIcon::ProjectFile` |
| 17 | `crates/panels/src/browser/config.rs:45` (`FOLDER_GLYPH`) | `FlIcon::Folder` for every folder | `FlIcon::FolderOpen` when the row is expanded, `FlIcon::Folder` otherwise |
| 18 | `crates/panels/src/channel_rack/header.rs` (`options_menu`) | wired: `FlIcon::MenuTriangle`, as in the other title bars | done |
| 19 | `crates/panels/src/toolbar/config.rs:48` (`UNDO`, tooltip "Undo / redo") | `FlIcon::Undo` only | add a redo button with `FlIcon::Redo` |
| 20 | `crates/panels/src/toolbar/config.rs:50` (`RENDER`, "Export WAV") | `FlIcon::Render` | keep, or `FlIcon::Export` for a generic export menu |
| 21 | `crates/editors/src/playlist/pattern_picker.rs:47` (Patterns list) | `FlIcon::PatternClip` (done; `FlIcon::Slip` is also wired in the playlist toolbar) | done |
| 22 | `crates/editors/src/piano_roll/menus.rs:96` (`GLUE_ITEM` menu entry) | text only | `FlIcon::Glue` as the item icon |
| 23 | `crates/panels/src/mixer/effects.rs:112` (effect slot menu) | `FlIcon::MenuTriangle` | `FlIcon::FxSlot` beside the slot name; keep the triangle for the menu |

## Left as text on purpose

| # | Call site | Text | Why |
|---|-----------|------|-----|
| 24 | `crates/panels/src/mixer/config.rs:39` (`MASTER_CELL`, `mixer/strip.rs:212`) | `"M"` | track-number cell, a label not an icon |
| 25 | `crates/panels/src/mixer/config.rs:40` (`CURRENT_CELL`, `mixer/strip.rs:210`) | `"C"` | same as above |
| 26 | `crates/panels/src/mixer/strip.rs:275` (`mute_led`) | LED with solo ring | FL idiom is an LED; `FlIcon::Mute` / `FlIcon::Solo` fit menus and tooltips if needed |

## Glyphs added for slots that have no UI yet

`Detach`, `Memory`, `Open`, `TempoTap`, `Insert`, `ArmRecord`, `File`, `StepGrid`, `Detune`, `GhostNotes`, `Clone`. Suggested homes: panel title bars (`Detach`, next to `Minimize`/`Maximize`/`Close`), toolbar monitor (`Memory`), file menu (`Open`), tempo control (`TempoTap`), mixer track header (`Insert`, `ArmRecord`), browser unknown-file rows (`File`), channel rack step view switch (`StepGrid`; the rack's graph editor toggle now uses `GraphEditor`), piano roll tools (`Detune`, `GhostNotes`), pattern selector clone item at `crates/panels/src/toolbar/config.rs` `PATTERN_CLONE` (`Clone`).
