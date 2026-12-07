# Slice B: widgets and editors

Assigned model: OpenAI Codex. Branch: `slice/b-editors`. Runs in parallel with slices A, C and D after the scaffold commit on `main`.

openstudio is an FL Studio-style music workstation in Rust and GPUI. You build the custom-painted widget kit (theme, knob, fader, meter, LCD, step button, waveform, floating panel frame, tool button) and the two big editors: the playlist and the piano roll. Everything heavy is painted with GPUI's `canvas`, not built from thousands of elements. FL Studio users must feel at home: same tools, same shortcuts, same mouse behavior.

Read `docs/architecture.md` sections 3 (layout), 4 (keyboard and mouse), 6 (core types and `studio-state`) and 7 (performance) before writing code.

## Environment

```sh
source /Volumes/predator/openstudio/env.sh          # PATH, CARGO_HOME, RUSTUP_HOME, CARGO_TARGET_DIR on predator
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-b"
mkdir -p /Volumes/predator/openstudio/{config,cache,tmp,assets,worktrees}
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache
export TMPDIR=/Volumes/predator/openstudio/tmp
cd /Users/bossman/.t3/projects/openstudio
git worktree add /Volumes/predator/openstudio/worktrees/slice-b -b slice/b-editors main
cd /Volumes/predator/openstudio/worktrees/slice-b
```

Never build on the internal disk.

## Owned paths

- `crates/ui/**` except `src/lib.rs` and every `mod.rs`
- `crates/editors/**` except `src/lib.rs` and every `mod.rs`
- `docs/handoff/slice-b.md`

To add a submodule, declare it from a file you own (for example `mod hit_test;` inside `playlist/interaction.rs`, file at `playlist/interaction/hit_test.rs`). Do not edit any `Cargo.toml`, `Cargo.lock`, `crates/core/**`, `crates/utils/**`, `crates/state/**`. Request changes in your handoff file.

## Interfaces you consume

- `studio-core`: `Project`, `Pattern`, `PatternLane`, `Note`, `Playlist`, `PlaylistTrack`, `Clip`, `ClipSource`, `Edit` and its field enums, `Tick`, `Snap`, `TimeSignature`, `WaveformPeaks`, `PeakLevel`, `MinMax`, `Rgb`, ids, `time::convert::{snap_tick, ticks_per_step, ticks_per_beat, ticks_per_bar}`, constants `PPQ`, `STEPS_PER_BEAT`.
- `studio-state` (read `crates/state/src/`): `AppState::global(cx)` gives `project: Entity<ProjectStore>`, `workspace: Entity<WorkspaceState>`, `samples: Entity<SampleStore>`, `engine: Entity<EngineBridge>`. Mutate the project only with `project.update(cx, |store, cx| store.apply(edit, cx))`. Subscribe to `ProjectEvent::Changed(scope)` and `EngineEvent::PlayheadMoved`. Read the current tool, snap, current pattern and selected channel from `WorkspaceState`. Waveform peaks come from `SampleStore::peaks(sample_id)`.
- Global actions in `studio_state::actions` (`TogglePlay`, `ToggleSnap`, and others) are handled by the app; your editors only bind their own actions.

Other slices are filling `ProjectStore`, `SampleStore` and `EngineBridge` in parallel. The scaffold versions already apply edits and emit events, so your demos work; undo and peaks stay inert until integration, as does the playhead.

## Interfaces you provide

Keep the scaffold signatures. The integration task and slices C and D call these:

```rust
// studio-ui
pub mod theme   { pub struct Theme; /* color and size tokens */ pub fn theme(cx: &App) -> &Theme; }
pub struct Knob        { /* value 0..1, default, on_change(f32), on_commit(f32), on_reset */ }   // RenderOnce
pub struct Fader       { /* vertical, value 0..1, default, on_change, on_commit */ }
pub struct Meter       { /* StereoPeak, orientation */ }
pub struct Lcd         { /* text, on_drag_delta(i32), on_step(i32) */ }
pub struct StepButton  { /* on, accent, on_toggle */ }
pub struct Waveform    { /* Arc<WaveformPeaks>, visible frame range, color */ }
pub struct ToolButton  { /* icon, active, on_click, tooltip */ }
pub struct FloatingPanel { /* view: title, child view, geometry, on_close, on_focus */ }        // Entity
pub fn key_bindings() -> Vec<KeyBinding>;

// studio-editors
pub struct Playlist  { /* Entity */ }   impl Playlist  { pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self; }
pub struct PianoRoll { /* Entity */ }   impl PianoRoll { pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self; }
pub fn key_bindings() -> Vec<KeyBinding>;
```

The exact widget API (every builder method, `Theme` field and `FloatingPanel` event) is in architecture section 6, "UI widget API", and the scaffold stubs match it. Slices C and D are coding against it right now. Do not rename or remove anything in it. Add new methods freely. `studio_ui::init(cx)` registers the theme global; demos call it before `AppState::init_demo(cx)`.

## Requirements

Widgets (`crates/ui`):

1. Theme tokens in `theme/config.rs`: background levels, panel, grid lines (bar, beat, step), accent orange, step on/off greens, note colors, selection, playhead, meter gradient stops, text levels, plus sizes (row heights, knob diameter, fader size). Components never write hex values.
2. `Knob`: drag up/down changes value, Cmd+drag for fine control (one tenth speed), Opt+click resets to default, Shift while dragging disables the snap-to-default detent, mouse wheel steps. Calls `on_change` while dragging and `on_commit` on release (one undo step per gesture). Painted arc with `PathBuilder`.
3. `Fader`: same gestures as the knob, vertical track and cap.
4. `Meter`: stereo bars with green/yellow/red zones from theme tokens, peak hold line.
5. `Lcd`: FL-style numeric display; drag up/down changes value, click top or bottom edge steps.
6. `StepButton`: FL-style step pad, on and off states, alternate colors every 4 steps (beat grouping).
7. `Waveform`: draws min/max from the `PeakLevel` whose `frames_per_bin` is the largest value not above frames per pixel. Never touch raw samples.
8. `FloatingPanel`: title bar with drag to move, close button, bottom-right resize handle, click anywhere raises it (z-order owned by the app workspace through `on_focus`), minimum size from config. Emits geometry changes so the workspace can save them in `PanelLayout`.
9. `ToolButton`: square icon button with active state and tooltip.

Editors (`crates/editors`):

1. Shared viewport math (`shared/viewport.rs`): ticks to pixels and back, horizontal zoom (pixels per tick) with zoom-at-cursor, vertical scroll, visible tick range. Pure functions with unit tests.
2. Shared tools (`shared/tools.rs`): Draw, Paint, Delete, Select, Slice, Mute, Zoom behaviors per FL. Right-click acts as the delete tool. Alt held while dragging bypasses snap. Shift+drag clones. Cmd+drag rubber-band selects; Cmd+Shift+click adds to the selection. Double-click opens properties (v1: a small popover with numeric fields for notes; name and color for clips).
3. Playlist: timeline ruler with bar numbers, track headers (name, color, mute), clip area, pattern picker on the left listing patterns (drag a pattern into the clip area to place it). Pattern clips draw a miniature of their notes. Audio clips draw their waveform with `Waveform` painting code. Clips resize from the right edge with snap. Muted clips draw dimmed. Dropping a `studio_state::types::DraggedSample` (dragged from the browser) on a track creates an audio clip channel (`ChannelKind::AudioClip`) and an audio clip at the drop position: `SampleStore::load`, then one `Edit::Batch` with `AddSample`, `AddChannel` and `AddClips`. Dragging from the pattern picker uses `DraggedPattern`.
4. Piano roll: keyboard column (C labels, black/white keys), note grid with bar/beat/step lines, notes colored by velocity, velocity lane at the bottom (drag to edit, Alt+wheel on a note changes velocity), toggled with Shift+Enter. Draw tool remembers the last note length, as in FL. Clicking a key previews the note through `EngineBridge::send(NoteOn/NoteOff)`.
5. Edits: every change goes through `ProjectStore::apply` with the correct `Edit` (`AddNotes`, `ReplaceNotes`, `RemoveNotes`, `AddClips`, `ReplaceClips`, `RemoveClips`). Drags send nothing until mouse-up, then one `Edit::Batch` with a label, so undo gets one step per gesture. While dragging, draw the preview from local view state.
6. Keyboard: all Playlist and Piano roll bindings from architecture section 4, in contexts `Playlist` and `PianoRoll`, defined in each editor's `actions.rs` and returned by `key_bindings()`. Key bindings without Cmd must exclude text inputs, or typing into a search or rename field triggers them. Register them as `KeyBinding::new("p", SelectDrawTool, Some("Playlist && !Input"))`. This was verified with gpui-kit 0.13.0: a bare `l` bound in a parent context stole the letter from a gpui-component `Input`; adding `&& !Input` fixed it. Bindings with Cmd may use the plain context.
7. Playhead: a separate small view per editor that subscribes to `EngineEvent::PlayheadMoved` and paints a 1 px line. The big canvas view is wrapped with `Entity::cached(...)` so playhead movement does not re-render it. Auto-scroll follows the playhead while playing (FL default).
8. Redraw scoping: the playlist re-renders on `ChangeScope::Playlist | Patterns | Samples | All`; the piano roll only on `Pattern(current)` or `All`, and on current pattern or selected channel changes in `WorkspaceState`.
9. Culling: paint only clips and notes inside the visible tick range, found by binary search on sorted `start`. Grid lines only for the visible range, coarser when zoomed out.
10. Examples: `playlist_demo` and `piano_roll_demo` open a window with `AppState::init_demo(cx)`, generate content (2,000 clips over 200 tracks; 10,000 notes) behind a `--stress` flag, and log paint time per frame with `tracing` at debug level.

## Verified API notes

Checked against gpui-pre 0.3.16 (re-exported by gpui-kit 0.13.0, renamed `gpui` in this workspace). Read `$CARGO_HOME/registry/src/index.crates.io-*/gpui-pre-0.3.16/src/` for more; gpui-component is at `gpui-component-0.13.0/src/`, gpui-base at `gpui-base-0.13.0/src/`.

```rust
use gpui::{canvas, fill, point, px, Bounds, PathBuilder, Pixels, Window, App};

// canvas(prepaint, paint): prepaint returns state T passed to paint
canvas(
    move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| { /* compute visible range, layout */ },
    move |bounds: Bounds<Pixels>, state, window: &mut Window, cx: &mut App| {
        window.paint_quad(fill(rect_bounds, color));            // filled rectangle
        let mut builder = PathBuilder::stroke(px(1.5));         // or PathBuilder::fill()
        builder.move_to(point(x0, y0));
        builder.line_to(point(x1, y1));
        if let Ok(path) = builder.build() { window.paint_path(path, color); }   // build() returns Result
    },
)
.size_full()
```

- `#[derive(IntoElement)]` plus `impl RenderOnce for Knob { fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement }` compiles with the renamed crate.
- `gpui::actions!(playlist, [SelectDrawTool, ...]);` then `KeyBinding::new("p", SelectDrawTool, Some("Playlist"))`; on the root element of the view: `.key_context("Playlist").track_focus(&self.focus_handle).on_action(cx.listener(|this, _: &SelectDrawTool, window, cx| { ... }))`.
- Mouse: `.on_mouse_down(MouseButton::Left, cx.listener(...))`, `.on_mouse_move(...)`, `.on_mouse_up(...)`, `.on_scroll_wheel(...)` on `div()`. Read `elements/div.rs` for event types (`MouseDownEvent` has `position`, `modifiers`, `click_count`).
- Modifiers: `event.modifiers.platform` is Cmd on macOS, `.alt` is Opt, `.shift`, `.control`.
- View caching: `entity.clone().cached(StyleRefinement::default().size_full())` (`view.rs`).
- Animation: `window.request_animation_frame()` schedules the next frame; call it only while dragging or playing.
- Lists: `uniform_list("id", count, |range, window, cx| ...)` for the pattern picker if it grows.
- Popovers, inputs and tooltips: gpui-component modules `popover`, `input`, `tooltip` (`gpui::component::...`).

## Acceptance criteria

- Viewport math, snapping plus hit testing have unit tests (`cargo test -p studio-editors -p studio-ui`).
- `cargo run -p studio-editors --example piano_roll_demo`: all seven tools (draw, paint, delete, select, slice, mute, zoom) work with mouse and keyboard; Cmd+A, Cmd+D, Cmd+B, Cmd+C/X/V, Delete, Shift+arrows, Cmd+Up/Down, Opt+arrows, Cmd+Opt+Q, Opt+M, Shift+I, PgUp/PgDown, Shift+0..6 work; velocity lane edits; each drag creates exactly one edit (check the `ProjectStore` edit count logged in the demo).
- `cargo run -p studio-editors --example playlist_demo`: place pattern clips from the picker, move, resize, clone, slice, mute, delete; waveform painting works with synthetic peaks generated in the demo; track mute works.
- With `--stress`: playlist with 2,000 clips and piano roll with 10,000 notes paint in under 3 ms per frame in release (log output in the handoff).
- Typing into a gpui-component `Input` placed in the demo does not trigger tool shortcuts.
- Idle demo window renders no frames (no animation frame requested when nothing changes).
- No `STUB(B)` comments remain. Clippy and fmt pass.

## Verification commands

```sh
source /Volumes/predator/openstudio/env.sh && export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-b"
cargo fmt --all --check
cargo clippy -p studio-ui -p studio-editors --all-targets -- -D warnings
cargo test -p studio-ui -p studio-editors
cargo run -p studio-editors --example playlist_demo --release -- --stress
cargo run -p studio-editors --example piano_roll_demo --release -- --stress
cargo build --workspace --all-targets          # proves you did not break other crates
grep -rn "STUB(B)" crates || true
```

## Rules

- No `unwrap`, `expect`, `panic!`, `todo!` outside tests (clippy denies them).
- Each component folder has `component.rs` (UI only), `types.rs`, `config.rs`, `paint.rs`. Every string, size, color token use and number lives in `config.rs` or the theme.
- Files stay under about 400 lines. Split painting, hit testing and edit building into separate files.
- Conventional commits, subject at most 72 characters, no emojis, no AI attribution, no `Co-Authored-By`. Commit on `slice/b-editors`. Never push.

## Handoff

Write `docs/handoff/slice-b.md`: what is done, paint timings, what is not done, and any change you need in frozen files (exact diff).
