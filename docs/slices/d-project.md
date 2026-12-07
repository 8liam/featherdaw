# Slice D: project layer, toolbar, mixer

Assigned model: GLM-5.3. Branch: `slice/d-project`. Runs in parallel with slices A, B and C after the scaffold commit on `main`.

openstudio is an FL Studio-style music workstation in Rust and GPUI. You build the project layer (undo history, the song compiler that feeds the audio engine, `.osp` save and load, app settings), the two state entities that hold the project and the UI selection, and three panels: the toolbar, the hint bar and the mixer. Most of your work is plain Rust with unit tests; the panels use stock gpui-component widgets plus the custom widgets from slice B.

Read `docs/architecture.md` sections 2 (scope), 3 (layout, toolbar description), 4 (Global, Window navigation and Mixer shortcut tables), 6 (core types, crate interfaces, state ownership) and 8 (conventions) before writing code.

## Environment

```sh
source /Volumes/predator/openstudio/env.sh          # PATH, CARGO_HOME, RUSTUP_HOME, CARGO_TARGET_DIR on predator
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-d"
mkdir -p /Volumes/predator/openstudio/{config,cache,tmp,assets,worktrees}
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache
export TMPDIR=/Volumes/predator/openstudio/tmp
cd /Users/bossman/.t3/projects/openstudio
git worktree add /Volumes/predator/openstudio/worktrees/slice-d -b slice/d-project main
cd /Volumes/predator/openstudio/worktrees/slice-d
```

Never build on the internal disk. `tempfile` honors `TMPDIR`, so test files land on predator.

## Owned paths

- `crates/project/**` except `src/lib.rs` and every `mod.rs`
- `crates/state/src/project_store/{store.rs,config.rs,types.rs}`
- `crates/state/src/workspace_state/{state.rs,config.rs,types.rs}`
- `crates/panels/src/toolbar/**`, `crates/panels/src/mixer/**`, `crates/panels/src/hint_bar/**`, each except `mod.rs`
- `crates/panels/examples/mixer_demo.rs`, `crates/panels/examples/toolbar_demo.rs`
- `docs/handoff/slice-d.md`

To add a submodule, declare it from a file you own. Do not edit any `Cargo.toml`, `Cargo.lock`, `crates/core/**`, `crates/utils/**`, other files in `crates/state/**` or `crates/panels/src/lib.rs`. Request changes in your handoff file.

## Interfaces you consume

- `studio-core` (implemented, read it): `Project` and every model type, `Edit` with `ChannelField`, `PatternField`, `PlaylistTrackField`, `MixerTrackField`, `edit::apply(&mut Project, Edit) -> Result<Edit, EditError>` (returns the inverse), `RenderSong` and its parts, `SamplePool`, `Tick`, `Bpm`, `PlayMode`, `Snap`, constants in `crates/core/src/config.rs` (`PPQ`, `TEMPO_MIN`, `TEMPO_MAX`, `MAX_MIXER_TRACKS`, `PROJECT_FORMAT_VERSION`).
- `studio-utils`: `paths::config_dir()`, `gain::{db_to_linear, linear_to_db}`, `time_format::format_bars_steps_ticks`.
- `studio-state`: global actions in `studio_state::actions` (`TogglePlay`, `ToggleSongMode`, `ToggleMetronome`, `Undo`, `Save`, `TogglePlaylist`, ...). The toolbar dispatches them with `window.dispatch_action(Box::new(TogglePlay), cx)`; the app handles them. `EngineBridge::state()` gives playhead, CPU load and meters; subscribe to `EngineEvent::PlayheadMoved` and `MetersUpdated`.
- `studio-ui` widgets (slice B fills them in parallel): `Knob`, `Fader`, `Meter`, `Lcd`, `ToolButton`, theme via `studio_ui::theme(cx)`. The exact builder API is in architecture section 6, "UI widget API". Your examples call `studio_ui::init(cx)` before `AppState::init_demo(cx)`.
- gpui-component: `button`, `input`, `select` or `popover` plus `menu` for the pattern and snap selectors, `dialog`, `notification`. Sources at `$CARGO_HOME/registry/src/index.crates.io-*/gpui-component-0.13.0/src/`.

## Interfaces you provide

```rust
// studio-project
impl History {
    pub fn record(&mut self, label: EditLabel, inverse: Edit);
    pub fn undo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;
    pub fn redo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;
    pub fn undo_toggle(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError>;
}
pub fn compile_song(project: &Project, pool: &SamplePool) -> RenderSong;
pub fn save_project(project: &Project, path: &Path) -> Result<(), ProjectError>;
pub fn load_project(path: &Path) -> Result<LoadedProject, ProjectError>;
pub fn resolve_missing_samples(project: &mut Project, search_roots: &[PathBuf]) -> Vec<SampleId>;
pub fn load_settings() -> Result<AppSettings, ProjectError>;
pub fn save_settings(settings: &AppSettings) -> Result<(), ProjectError>;

// studio-state
impl ProjectStore { project, apply, undo, redo, undo_toggle, is_dirty, path, save, open }   // see architecture section 6
pub struct WorkspaceState { current_pattern, selected_channels, play_mode, snap, tool, typing_piano, hint, panels }

// studio-panels
pub struct Toolbar { /* Entity */ }  impl Toolbar { pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self; }
pub struct HintBar { /* Entity */ }  impl HintBar { pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self; }
pub struct Mixer   { /* Entity */ }  impl Mixer   { pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self; }
pub fn key_bindings() -> Vec<KeyBinding>;   // in toolbar/actions.rs and mixer/actions.rs
```

Keep every scaffold signature. Add methods freely. Slices B and C call `ProjectStore::apply` and `WorkspaceState` setters right now; do not change those signatures.

## Requirements

Project crate:

1. `History`: undo and redo stacks of `(EditLabel, Edit)`, capped at `HISTORY_LIMIT` (500, in `config.rs`). `record` clears the redo stack. `undo` applies the stored inverse and pushes the inverse of that onto redo. `undo_toggle` implements FL's Cmd+Z: if the last action was an undo, redo it; otherwise undo.
2. `compile_song`: builds `RenderSong` from `Project` plus `SamplePool`. Channel ids become indices into `channels`; pattern ids become indices into `patterns`; muted clips, muted notes and clips on muted tracks are dropped; notes and clips sorted by start; pattern length is `Steps(n)` times ticks per step, or for `Auto`, the end of the last note rounded up to a whole bar; `song_length` is the end of the last clip. Mixer tracks ordered so every track comes before the track it routes to, master last; routing cycles are broken by routing the offending track to master (and logged). A channel whose sample is not in the pool gets `sample: None`.
3. `.osp` format: pretty JSON via `serde_json`, top-level `format_version`. `save_project` writes `<path>.osp.tmp` then renames (atomic). Each `SampleRef` stores the absolute path and the path relative to the project file's folder.
4. `load_project`: rejects a newer `format_version` with a clear error, runs `migrate` for older ones (v1 has none; write the function and a test that the hook is called), and returns `LoadedProject { project, missing_samples }`.
5. `resolve_missing_samples`: for each sample whose absolute path does not exist, try the relative path, then search each root recursively for the same file name (FL does the same with browser folders). Return the ids still missing.
6. `AppSettings` in `<config_dir>/settings.json`: audio device name, buffer size, sample rate, recent files (max 10, most recent first, duplicates removed), browser width, panel visibility. Missing file returns defaults. Atomic write.

State:

1. `ProjectStore::apply`: take `edit.label()` first, call `studio_core::edit::apply`, on success `History::record(label, inverse)`, set dirty, emit `ProjectEvent::Changed(scope)` where the scope comes from the edit variant (`AddNotes` on pattern P gives `Pattern(P)`, clip edits give `Playlist`, mixer edits give `Mixer`, `Batch` gives the union, falling back to `All` when mixed).
2. `undo`, `redo`, `undo_toggle` update the project, emit `Changed(All)`, set the hint text to "Undo: <label>" or "Redo: <label>" (strings in `config.rs`).
3. `save(None)` saves to the current path or returns `StateError::NoPath`; `save(Some(path))` sets the path. File IO runs on the background executor with a clone of the project. On success: clear dirty, add to recent files, emit `Saved`.
4. `open(path)`: load on the background executor, replace the project, clear history and dirty, emit `Loaded`, and report missing samples through the hint bar.
5. `WorkspaceState`: setters for every field that `cx.notify()`. `set_current_pattern` clamps to existing patterns. `next_pattern` and `prev_pattern` wrap (FL `+`/`-`).

Toolbar (left to right, as in FL's toolbar; see architecture section 3):

1. Menu button (opens a gpui-component menu with File, Edit, Add, Patterns, View, Options, Help items, each dispatching the same global action as the native menu) and the hint text.
2. Transport: PAT/SONG toggle (`ToggleSongMode`, shows current mode), play/pause button (`TogglePlay`), stop button, record button shown disabled (recording is post-v1).
3. Tempo LCD (`Lcd` widget): drag to change, 0.001 BPM fine part like FL, clamp to `TEMPO_MIN..=TEMPO_MAX`. Live drag sends `EngineCommand::SetTempo`; release commits `Edit::SetTempo`.
4. Song position display from `EngineBridge::state().playhead` formatted with `format_bars_steps_ticks` (FL style `001:01:00`). This sub-view alone updates on `PlayheadMoved`.
5. Pattern selector: current pattern name with a dropdown of all patterns; `=`/`-` keys change it (bound as global actions by the app).
6. Snap selector: None, Line, 1/4 step, 1/2 step, Step, Beat, Bar.
7. Metronome toggle (`ToggleMetronome`).
8. CPU meter from `EngineBridge::state().cpu_load`, updated at most 4 times per second.
9. Window shortcut buttons: Playlist, Piano roll, Channel rack, Mixer, Browser (`TogglePlaylist`, `TogglePianoRoll`, `ToggleChannelRack`, `ToggleMixer`, `ToggleBrowser`), active state from `WorkspaceState::panels`.

Hint bar: shows `WorkspaceState::hint`, single line, truncated with an ellipsis.

Mixer (FL behavior from the Image-Line manual, "Mixer"):

1. Horizontal strip list: master first, then inserts 1 to 32. Each strip: track number and name (double-click or F2 renames), meter (`Meter` widget, from `EngineBridge::state().meters`), volume fader (`Fader`), pan knob (`Knob`), mute and solo buttons, route target selector (default master). Selected strip highlighted.
2. Fader and knob drags send `EngineCommand::SetMixerParam` live and commit one `Edit::SetMixerTrack` on release.
3. Volume shows dB in the hint bar while dragging (`linear_to_db`), as FL does.
4. Keyboard: Mixer bindings from architecture section 4 in context `Mixer` (S solo, F2 rename, Cmd+L link selected channels to the selected track, Opt+Left/Right move track, Cmd+A select all).
5. Meters live in a child view per strip (or one canvas for all meters) that updates on `MetersUpdated`; the strips themselves re-render only on `ChangeScope::Mixer` or `All`.
6. Strips scroll horizontally when the panel is narrow.

Examples:

- `toolbar_demo`: window with Toolbar and HintBar on top of an empty area. Buttons dispatch actions; the demo handles them by logging and updating `WorkspaceState` so toggles visibly change.
- `mixer_demo`: window with the Mixer on the default project. Faders, knobs, mute/solo, renaming plus routing all edit the project; a fake meter source animates meters while a "simulate playback" checkbox is on.

## Verified API notes

Checked against gpui-pre 0.3.16 (re-exported by gpui-kit 0.13.0, renamed `gpui` in this workspace).

```rust
// Background IO with a result back on the UI thread
let project = self.project.clone();
let io = cx.background_executor().spawn(async move { studio_project::save_project(&project, &path) });
cx.spawn(async move |this, cx| {
    let result = io.await;
    this.update(cx, |store, cx| { store.finish_save(result, cx); })
})

// Events
impl gpui::EventEmitter<ProjectEvent> for ProjectStore {}
cx.emit(ProjectEvent::Changed(scope));                        // inside Context<ProjectStore>
cx.subscribe(&project_entity, |this, _store, event: &ProjectEvent, cx| { ... }).detach();   // or keep the Subscription in a field

// Dispatch a global action from a toolbar button
.on_click(|_event, window, cx| window.dispatch_action(Box::new(studio_state::actions::TogglePlay), cx))
```

Key bindings without Cmd must exclude text inputs, or typing into a search or rename field triggers them. Register them as `KeyBinding::new("p", SelectDrawTool, Some("Mixer && !Input"))`. This was verified with gpui-kit 0.13.0: a bare `l` bound in a parent context stole the letter from a gpui-component `Input`; adding `&& !Input` fixed it. Bindings with Cmd may use the plain context.

Key bindings: `gpui::actions!(mixer, [SoloTrack, RenameTrack, ...])`, `KeyBinding::new("s", SoloTrack, Some("Mixer && !Input"))`; root element `.key_context("Mixer").track_focus(&self.focus_handle).on_action(cx.listener(|this, _: &SoloTrack, window, cx| ...))`.

serde_json 1.0.157: `serde_json::to_string_pretty(&project)?`, `serde_json::from_slice::<Project>(&bytes)?`. Atomic write: write to the temp file, `sync_all()`, then `std::fs::rename`.

For any other GPUI or gpui-component API, read the source under `$CARGO_HOME/registry/src/index.crates.io-*/gpui-pre-0.3.16/src/` and `gpui-component-0.13.0/src/`. Do not guess method names from older GPUI versions.

## Acceptance criteria

- `cargo test -p studio-project` covers: history record, undo, redo, toggle, limit; `compile_song` index mapping, mute filtering, sorting, pattern length (steps and auto), song length, mixer ordering, cycle breaking; save then load round trip equals the original project; atomic save leaves no temp file; newer `format_version` rejected; relative path resolution and root search for missing samples; settings defaults, round trip and recent-file dedupe.
- `cargo test -p studio-project --release` performance test: 1,000 patterns with 10,000 notes total save and load each under 50 ms.
- `ProjectStore` tests with `gpui::TestAppContext` (defined in `gpui-pre-0.3.16/src/app/test_context.rs`, enabled by the `test-support` feature that the scaffold turns on for `studio-state` dev-dependencies). Scope derivation also gets pure-function tests.
- `toolbar_demo` and `mixer_demo` run and behave as described; every drag produces exactly one edit (log the history length in the demo).
- No `STUB(D)` comments remain. Clippy and fmt pass.

## Verification commands

```sh
source /Volumes/predator/openstudio/env.sh && export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-d"
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config TMPDIR=/Volumes/predator/openstudio/tmp
cargo fmt --all --check
cargo clippy -p studio-project -p studio-state -p studio-panels --all-targets -- -D warnings
cargo test -p studio-project
cargo test -p studio-project --release
cargo test -p studio-state
cargo run -p studio-panels --example toolbar_demo
cargo run -p studio-panels --example mixer_demo
cargo build --workspace --all-targets          # proves you did not break other crates
grep -rn "STUB(D)" crates || true
```

## Rules

- No `unwrap`, `expect`, `panic!`, `todo!` outside tests (clippy denies them). Errors are `thiserror` enums in `crates/project/src/error.rs`.
- Types in `types.rs`, constants and user-facing strings in `config.rs`, colors from the theme. Files stay under about 400 lines.
- Conventional commits, subject at most 72 characters, no emojis, no AI attribution, no `Co-Authored-By`. Commit on `slice/d-project`. Never push.

## Handoff

Write `docs/handoff/slice-d.md`: what is done, test output, what is not done, and any change you need in frozen files (exact diff).
