# Scaffold brief

Assigned model: Claude Sonnet 5.5. Branch: `main`. Runs alone, before any slice starts.

You build the skeleton that four agents will fill in parallel. Your output decides whether their branches merge cleanly, so the file tree and the public signatures matter more than any logic. Read `docs/architecture.md` completely before starting; sections 5, 6 and 8 are the contract.

## Environment

```sh
source /Volumes/predator/openstudio/env.sh          # PATH, CARGO_HOME, RUSTUP_HOME, CARGO_TARGET_DIR on predator
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/scaffold"
mkdir -p /Volumes/predator/openstudio/{config,cache,tmp,assets}
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache
export TMPDIR=/Volumes/predator/openstudio/tmp
cd /Users/bossman/.t3/projects/openstudio
```

Never build on the internal disk (about 20 GB free). Dependency sources are at `$CARGO_HOME/registry/src/index.crates.io-*/`. gpui-pre 0.3.16, gpui-kit 0.13.0, cpal 0.18, symphonia 0.6 and rubato 5 are newer than most training data: read their source before using an API.

## Deliverables

1. Root `Cargo.toml`: workspace with `resolver = "3"`, `members = ["crates/*"]`, `[workspace.package]` (edition 2024, version 0.1.0, publish false, rust-version 1.100), `[workspace.dependencies]` with every crate and exact version from architecture section 6, `[workspace.lints]` from section 8, and profiles:
   ```toml
   [profile.dev]
   debug = "limited"
   split-debuginfo = "unpacked"
   [profile.dev.package."*"]
   opt-level = 2          # dependencies optimized so audio and gpui run usable in debug
   [profile.release]
   lto = "thin"
   codegen-units = 1
   ```
2. `rust-toolchain.toml` with `channel = "1.100"` and components `rustfmt`, `clippy`.
3. `.gitignore` with `/target` and `*.osp.tmp`. Root `clippy.toml` with `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`.
4. Every crate from architecture section 6 with its `Cargo.toml` (`[lints] workspace = true`, dependencies via `workspace = true`, the dependency graph exactly as in section 6). `crates/engine` and `crates/media` declare `[[bench]]` targets with `harness = false`. `crates/app` has feature `alloc-check = []`.
5. The full module tree below, every file present, every `mod` line written.
6. `studio-core` and `studio-utils` fully implemented with unit tests (they are frozen after you).
7. `studio-state` minimal but working (details below), because every UI demo depends on it at runtime.
8. Stubs everywhere else, with final public signatures.
9. `crates/app` opens a window with the placeholder layout.
10. One example per UI area under `crates/editors/examples/` and `crates/panels/examples/`, each opening a window with its component inside `studio_state::AppState::init_demo(cx)`.
11. `Cargo.lock` committed.

### gpui dependency line

```toml
gpui = { package = "gpui-kit", version = "=0.13.0", default-features = false, features = ["gpui-pre", "component", "assets"] }
```

If this fails to build or open a window, switch to `gpui = { package = "gpui-kit", version = "=0.13.0" }` (default features) and record that in the commit body and in `docs/handoff/scaffold.md`. The default-features build was verified on this machine; the trimmed one was not.

Do not enable gpui-kit's `speech` feature (it pulls cpal 0.15).

In `crates/state/Cargo.toml`, `crates/editors/Cargo.toml` and `crates/panels/Cargo.toml`, add `[dev-dependencies] gpui = { workspace = true, features = ["test-support"] }` so slices can use `gpui::TestAppContext`.

Declare `assert_no_alloc = { version = "1.1.2", default-features = false }`. Its default feature `disable_release` makes it a no-op in release builds.

## Module tree

`(F)` marks files frozen after the scaffold: only integration edits them. Every `lib.rs` and `mod.rs` is frozen. Other files belong to the slice named in the right column, and you leave stubs there.

```
crates/core/src/            all frozen, fully implemented by you
  lib.rs config.rs error.rs
  ids/{mod.rs,types.rs}
  time/{mod.rs,types.rs,convert.rs}           Tick, Bpm, TimeSignature, Snap, PlayMode; tick<->step<->beat<->bar, snap_tick()
  color/{mod.rs,types.rs}                     Rgb newtype, serde as "#rrggbb"
  project/{mod.rs,types.rs,defaults.rs,query.rs}   Project::new_default(), lookups by id
  edit/{mod.rs,types.rs,apply.rs,tests.rs}    Edit enum, field enums, apply() returning the inverse
  audio/{mod.rs,types.rs,sample_pool.rs}      SampleBuffer, SamplePool, WaveformPeaks, RenderSong..., EngineCommand, EngineState, Garbage, EngineControl

crates/utils/src/           all frozen, fully implemented by you
  lib.rs config.rs
  gain.rs            db_to_linear, linear_to_db, constant-power pan law
  time_format.rs     format_bars_steps_ticks(ticks, ppq, steps_per_beat, beats_per_bar) -> "001:01:00"
  paths.rs           config_dir(), cache_dir() honoring OPENSTUDIO_CONFIG_DIR / OPENSTUDIO_CACHE_DIR, else dirs::config_dir()/openstudio

crates/engine/src/          slice A
  lib.rs (F) config.rs error.rs types.rs
  renderer/{mod.rs (F),renderer.rs,transport.rs,scheduler.rs}
  voice/{mod.rs (F),pool.rs,sampler.rs}
  mixer/{mod.rs (F),mixer.rs,meter.rs,smoothing.rs}
  metronome/{mod.rs (F),click.rs}
  preview/{mod.rs (F),preview.rs}
  driver/{mod.rs (F),cpal_driver.rs}
  handle/{mod.rs (F),handle.rs}
  export/{mod.rs (F),wav.rs}
crates/engine/tests/no_alloc.rs     slice A
crates/engine/benches/render.rs     slice A

crates/media/src/           slice A
  lib.rs (F) config.rs error.rs types.rs
  decode/{mod.rs (F),decoder.rs}
  resample/{mod.rs (F),resampler.rs}
  peaks/{mod.rs (F),compute.rs,cache.rs}
  probe/{mod.rs (F),probe.rs}
crates/media/benches/media.rs       slice A

crates/library/src/         slice C
  lib.rs (F) config.rs error.rs types.rs
  persist/{mod.rs (F),store.rs}
  scan/{mod.rs (F),scanner.rs}
  index/{mod.rs (F),index.rs,rows.rs}
  search/{mod.rs (F),search.rs}

crates/project/src/         slice D
  lib.rs (F) config.rs error.rs types.rs
  history/{mod.rs (F),history.rs}
  compile/{mod.rs (F),compile.rs}
  io/{mod.rs (F),save.rs,load.rs,migrate.rs,resolve.rs}
  settings/{mod.rs (F),settings.rs}

crates/state/src/
  lib.rs (F) types.rs (F) actions.rs (F) error.rs (integration)
  app_state/{mod.rs (F),app_state.rs (integration)}
  project_store/{mod.rs (F),store.rs,config.rs,types.rs}       slice D
  workspace_state/{mod.rs (F),state.rs,config.rs,types.rs}     slice D
  library_store/{mod.rs (F),store.rs,config.rs,types.rs}       slice C
  sample_store/{mod.rs (F),store.rs,config.rs,types.rs}        slice A
  engine_bridge/{mod.rs (F),bridge.rs,config.rs,types.rs}      slice A

crates/ui/src/              slice B
  lib.rs (F)
  theme/{mod.rs (F),theme.rs,types.rs,config.rs}
  knob/ fader/ meter/ lcd/ step_button/ waveform/ floating_panel/ tool_button/
     each: {mod.rs (F),component.rs,types.rs,config.rs,paint.rs}
  bindings.rs                                   pub fn key_bindings() -> Vec<KeyBinding>

crates/editors/src/         slice B
  lib.rs (F)
  shared/{mod.rs (F),actions.rs,tools.rs,viewport.rs,snap.rs,selection.rs,types.rs,config.rs}
  playlist/{mod.rs (F),component.rs,types.rs,config.rs,paint.rs,actions.rs,interaction.rs,playhead.rs,pattern_picker.rs}
  piano_roll/{mod.rs (F),component.rs,types.rs,config.rs,paint.rs,actions.rs,interaction.rs,keyboard.rs,velocity_lane.rs,playhead.rs}
crates/editors/examples/{playlist_demo.rs,piano_roll_demo.rs}        slice B

crates/panels/src/
  lib.rs (F)
  browser/{mod.rs (F),component.rs,types.rs,config.rs,actions.rs,tree_row.rs,preview.rs}              slice C
  channel_rack/{mod.rs (F),component.rs,types.rs,config.rs,actions.rs,channel_row.rs,step_grid.rs}    slice C
  mixer/{mod.rs (F),component.rs,types.rs,config.rs,actions.rs,strip.rs}                              slice D
  toolbar/{mod.rs (F),component.rs,types.rs,config.rs,actions.rs,transport.rs,tempo.rs,pattern_selector.rs,snap_selector.rs}   slice D
  hint_bar/{mod.rs (F),component.rs,types.rs,config.rs}                                               slice D
crates/panels/examples/{browser_demo.rs,channel_rack_demo.rs}        slice C
crates/panels/examples/{mixer_demo.rs,toolbar_demo.rs}               slice D

crates/app/src/             integration
  main.rs config.rs alloc_check.rs
  components/{mod.rs,workspace/{mod.rs,component.rs,types.rs,config.rs,actions.rs,layout.rs}}
  menus/{mod.rs,menus.rs,config.rs}
  keymap/{mod.rs,keymap.rs}
```

`crates/panels/src/lib.rs` must define `pub fn key_bindings() -> Vec<KeyBinding>` that concatenates `browser::key_bindings()`, `channel_rack::key_bindings()`, `mixer::key_bindings()` and `toolbar::key_bindings()`, each defined in that component's `actions.rs` (returning an empty `Vec` as a stub). Do the same in `crates/editors/src/lib.rs` for `playlist` and `piano_roll`. In `crates/ui/src/lib.rs`, re-export `bindings::key_bindings`.

## What to implement fully

### studio-core

All types from architecture section 6, including the "Supporting types" block (`EditLabel`, `PatternLength`, `TrackHeight`, `ProjectMeta`, `PanelKind`, `PanelGeometry`, `PanelLayout`, `PreviewRequest`, `EngineSendError`, `EditError`), with `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]` where sensible (`SampleBuffer` and the render types are not serialized). `Project` keeps `next_id` private with `pub fn allocate_id(&mut self) -> u64`. Implement:

- `Project::new_default()`: tempo `DEFAULT_TEMPO`, 4/4, one pattern "Pattern 1", four sampler channels without samples named "Kick", "Clap", "Hat", "Snare" (FL's default template names, kept in `config.rs`), 16 playlist tracks, master plus 32 inserts.
- `edit::apply(&mut Project, Edit) -> Result<Edit, EditError>` for every variant, returning the exact inverse. `Batch` returns a `Batch` of inverses in reverse order. Keep lanes and clips sorted by `start` after every edit.
- `time::convert`: `ticks_per_step()`, `ticks_per_beat()`, `ticks_per_bar(sig)`, `snap_tick(tick, snap, sig, round)`, `frames_per_tick(sample_rate, bpm)`.
- `SamplePool`: `new`, `insert`, `get`, `remove`, `len`.
- Tests: apply then apply(inverse) restores the original project, for every `Edit` variant (property-style loop over a list of edits is enough). Sorting invariants. Snap math.

### studio-utils

Small, pure, tested. `paths::config_dir()` and `paths::cache_dir()` return `Result<PathBuf, PathsError>` and create the directory.

### studio-state

Implement enough that demos run:

- `types.rs`: `ProjectEvent`, `ChangeScope`, `EngineEvent`, `EditTool { Draw, Paint, Delete, Select, Slice, Mute, Zoom }`, `PanelVisibility` (uses `studio_core::PanelKind`), `ScanProgress`, and the drag payloads `DraggedSample { pub path: PathBuf, pub name: SharedString }` and `DraggedPattern { pub pattern: PatternId }`.
- `actions.rs`: global actions with `gpui::actions!(studio, [...])`: `TogglePlay, PlayPause, ToggleSongMode, ToggleMetronome, Panic, ToggleTypingPiano, Undo, UndoStep, Redo, Open, Save, SaveAs, SaveNewVersion, ExportWav, ToggleSnap, NextPattern, PrevPattern, NextEmptyPattern, ClonePattern, RenamePattern, TogglePlaylist, ToggleChannelRack, TogglePianoRoll, ToggleMixer, ToggleBrowser, MaximizePlaylist, CloseFocusedPanel, CloseAllPanels, CyclePanels, OpenHelp`. Add `OpenRecent { index: usize }` as a data action if it compiles cleanly with the gpui-kit re-exports; otherwise `OpenRecent1` to `OpenRecent9`.
- `ProjectStore` (`project_store/store.rs`): holds `Project`, `History` (from studio-project), dirty flag, path. `apply` calls `studio_core::edit::apply`, records the inverse, marks dirty, emits `ProjectEvent::Changed(scope)` with the scope derived from the edit. `undo`, `redo`, `undo_toggle` call `History` (stubbed in studio-project, so they no-op for now). `save` and `open` return a task that resolves to `Err(StateError::NotImplemented)`.
- `WorkspaceState`: plain fields with setters that `cx.notify()`, including `set_hint(text, cx)` used by every panel for hint-bar messages.
- `LibraryStore`, `SampleStore`: hold empty data; methods return defaults or `Err(StateError::NotImplemented)`.
- `EngineBridge`: holds `Option<Box<dyn EngineControl>>` and a default `EngineState`. `send` drops the command when the engine is `None`.
- `AppState::init(cx, engine: Option<Box<dyn EngineControl>>)` creates all entities and stores `AppState` as a gpui `Global`. `AppState::init_demo(cx)` calls `init(cx, None)`. `AppState::global(cx) -> &AppState`.

## Stub rules

- Final public signatures from architecture section 6. Slices may add methods and private fields but must not change existing signatures.
- No `todo!()`, `unimplemented!()` or `panic!()` (denied by lint). A stub returns a safe default (empty `Vec`, `Ok(())`, default struct) or `Err(<Crate>Error::NotImplemented)`.
- Mark each stub body with a comment `// STUB(<slice>): <what goes here>` using slice letters `A`, `B`, `C`, `D`. Integration must reach zero matches for `STUB(`.
- UI stubs render a labeled placeholder `div` with the component name, sized as the real component will be. Use colors from `studio_ui::theme` stubs, never hex in components.
- `studio-ui` gets the exact widget API from architecture section 6 ("UI widget API"): `init`, `theme`, `Theme` with every `ThemeColors` and `ThemeSizes` field (fill them with reasonable FL-like dark values in `theme/config.rs`), and every builder method on `Knob`, `Fader`, `Meter`, `Lcd`, `StepButton`, `Waveform`, `ToolButton`, plus `FloatingPanel` with its events. Builders store their values; `render` draws the placeholder. Slices C and D code against these while slice B implements them.
- Every example calls `studio_ui::init(cx)` before `studio_state::AppState::init_demo(cx)`.
- Key bindings without Cmd use the context predicate `"<Context> && !Input"` (verified necessary: a bare binding in a parent context steals letters from gpui-component inputs).
- Each component folder's `config.rs` exists, even if it only holds a placeholder label constant.

## App window

`cargo run -p openstudio` opens one window titled "openstudio" at 1440 x 900 with:

- a 56 px toolbar placeholder across the top,
- a 24 px hint bar placeholder at the bottom,
- a browser placeholder at the left inside `gpui::component::resizable::h_resizable`, default 260 px wide,
- a playlist placeholder filling the rest,
- the key context `Workspace` with `space` bound to `TogglePlay` (context `"Workspace && !Input"`) that logs through `tracing`.

`main.rs` uses `anyhow` for startup errors and `tracing-subscriber` with `env-filter`. `alloc_check.rs` declares the `assert_no_alloc::AllocDisabler` global allocator behind `#[cfg(feature = "alloc-check")]`.

Verified bootstrap (works with the renamed dependency):

```rust
use gpui::TaskExt as _;
gpui::application().with_assets(gpui::assets::Assets).run(|cx| {
    gpui::init(cx);
    gpui::open_window(gpui::WindowOptions::default(), cx, |_window, cx| cx.new(|cx| Workspace::new(cx)))
        .detach_and_log_err(cx);
});
```

## Acceptance criteria

- `cargo build --workspace --all-targets` succeeds.
- `cargo test --workspace` passes; studio-core and studio-utils tests exist and pass.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo fmt --all --check` passes.
- `cargo run -p openstudio` opens the window above and stays open (check: launch, wait 5 s, process still alive, then quit).
- Each example builds and opens a window: `cargo run -p studio-editors --example playlist_demo` and the other five.
- Every file in the module tree exists. `grep -rn "STUB(" crates | wc -l` is printed in the handoff.
- No file over 400 lines, no magic numbers in logic (constants in `config.rs`).
- `Cargo.lock` committed.

## Verification commands

```sh
source /Volumes/predator/openstudio/env.sh && export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/scaffold"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --examples
( cargo run -p openstudio & sleep 8; pgrep -x openstudio && pkill -x openstudio )
grep -rn "STUB(" crates | wc -l
```

## Commits

Conventional commits, subject at most 72 characters, no emojis, no AI attribution, no `Co-Authored-By`. Several small commits are fine, for example `build(workspace): pin gpui-kit and audio crates`, `feat(core): add project model and invertible edits`, `feat(app): open placeholder workspace window`. Commit on `main`. Never push.

## Handoff

Write `docs/handoff/scaffold.md`: gpui feature set used, any deviation from the architecture, the stub count, and the exact command output of the verification block.
