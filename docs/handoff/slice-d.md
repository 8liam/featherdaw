# Slice D handoff

`slice/d-project` implements project history, render compilation, versioned project files, settings, store IO and workspace selection. It adds the toolbar, hint bar, mixer and their demos. The branch changes only slice D paths.

## Integration

- Build with slice A's engine and bridge and slice B's widget kit. The scaffold widget and polling stubs let slice D compile in isolation. The demos use simulated `EngineControl` implementations through the normal bridge.
- Mount `Mixer::new(window, cx)` in the Mixer panel. The scaffold already mounts `Toolbar` and `HintBar` and registers `studio_panels::key_bindings()`.
- Wire the toolbar's global actions in the workspace and native menus. The pattern handlers call `workspace.next_pattern(cx)` and `workspace.prev_pattern(cx)`. Bind `=`, `-` and the other global shortcuts in the app's Workspace context. The toolbar sends Stop through the bridge and sends tempo during drags.
- Handle `ToggleMetronome` by taking the inverse of `workspace.metronome`, setting it through `workspace.set_metronome(enabled, cx)` and sending `EngineCommand::SetMetronome(enabled)` through the bridge. The workspace field drives the button's active appearance.
- Open and save actions should await `ProjectStore::open` and `ProjectStore::save` and surface their errors. The store emits `Loaded`, `Saved` and scoped `Changed` events. It searches the configured library roots on open and adds successful saves to recent files.
- Use `load_settings()` and `save_settings()` when wiring app preferences. In addition to the audio settings, recent paths and browser width, `AppSettings::panels` is the list of panels visible at startup. Project open uses the file's own panel visibility.
- Keep `EngineBridge` as the owner of `SwapSong`, `SetPlayMode` and `SetCurrentPattern` dispatch. The render snapshot uses mixer track numbers. Update the frozen documentation in `crates/core/src/audio/types.rs`:

```diff
-    /// In processing order: inserts before master.
+    /// Indexed by mixer track number; 0 is master. The engine orders processing.
     pub mixer: Vec<RenderMixerTrack>,
```

## Implementation choices

- The compiler preserves the timing of muted notes in Auto length calculations and rounds the last note end up to a bar. Empty Auto patterns compile to zero ticks and use the engine's empty-pattern fallback. Slice B's editor applies a 16-step minimum to Auto previews. Check that minimum when integrating nondefault time signatures.
- Mixer gain runs from 0 to 2 linear. A move swaps inserts and remaps affected channel links and track routes in one undoable edit. Master stays at index 0. The route picker excludes targets that would create feedback.
- Save writes a synced sibling `.tmp` before rename. The loader validates gain, pan, MIDI values, tempo and model references. Version 1 is the first format, so older files reach the migration hook and get an unsupported-format error.
- Save completion clears dirty only when the same project revision was written. An open superseded by a newer open or a project edit reports an error.

## Verification

Run from the slice D worktree with `CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/slice-d`.

```text
cargo fmt --all --check                                            exit 0
cargo clippy -p studio-project -p studio-state -p studio-panels --all-targets -- -D warnings
  Finished dev profile                                            exit 0
cargo test -p studio-project -p studio-state -p studio-panels
  studio-project  12 passed
  studio-state     4 passed
  studio-panels    2 passed
cargo test -p studio-project --release -- --nocapture
  12 unit tests and 1 IO performance test passed
  1,000 patterns and 10,000 notes: save 12.55125ms, load 9.117875ms
cargo build --workspace --all-targets                              exit 0
rg -nF 'STUB(D)' crates                                           0 matches
```

A separate check compiled against the read-only widget kit from slice B `bbbb649` and the engine, media and engine-facing state from slice A `c427868`. Both demo windows opened. Four GPUI event probes passed. They covered transport actions, pattern and snap dropdowns, simulated meter updates, mixer shortcuts, route selection and renaming. Tempo, fader and pan each produced zero history entries during the drag and one on release.

The demos use simulated audio. Physical mouse and keyboard interaction and real audio output remain integration checks.
