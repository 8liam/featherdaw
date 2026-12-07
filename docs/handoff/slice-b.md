# Slice B handoff

The widget kit, playlist, piano roll, key bindings and demos are on `slice/b-editors`. The editor canvases cull sorted timeline data and have separate playhead entities. Pointer edits use local previews and commit one `Edit::Batch` on release. The piano roll observes `ChangeScope::Patterns` for pattern length changes.

The piano roll stores note properties on each note. Playlist name and color edit the clip's pattern or audio channel, so clips using the same source share those properties. Copy and paste use the editor's local clipboard. Auto-length patterns use the last note end rounded up to a bar, with a minimum of 16 steps.

## Integration

- Keep the app's `studio_editors::key_bindings()` registration and mount `Playlist::new` and `PianoRoll::new` in the workspace. Retain focus on the editor's `Focusable` handle when activating its panel.
- Subscribe to `FloatingPanelEvent`. Use `Focused` for panel stacking and `CloseRequested` for visibility. Persist the `PanelGeometry` from `Moved` and `Resized` through `Edit::SetPanelLayout`. Restore geometry using `FloatingPanel::set_geometry`.
- Integrate slice A's `SampleStore::load`, peak notifications and `EngineBridge`. Playlist drop expects a loaded id and buffer. It adds a missing `SampleRef`, an audio-clip channel and the clip in the same project edit. The bridge supplies the sample rate for waveform frame ranges and emits transport and playhead events. The playlist follows song mode and the piano roll follows pattern mode.
- Verify on the integrated app that D's history undoes each drag once, that compiled pattern lengths match the editor's Auto length rule, and that physical macOS Shift-digit keys reach the editor actions.
- The scaffold interfaces remain valid. The changes above use their existing signatures and the public floating panel geometry setter.

## Verification

Run from the slice worktree with `CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/slice-b`.

```text
cargo fmt --all --check                                            exit 0
cargo clippy -p studio-ui -p studio-editors --all-targets -- -D warnings
    Finished dev profile                                          exit 0
cargo test -p studio-ui -p studio-editors
    studio-editors: 15 passed; 0 failed
    studio-ui:       1 passed; 0 failed
cargo build --workspace --all-targets                              exit 0
rg -nF 'STUB(B)' crates                                            0 matches
```

GPUI event tests covered pattern picker drag and drop, clip placement and edits, track mute, note tools and velocity, selection and key bindings, text input isolation, pattern length changes, and zero edits before mouse-up followed by one project change on mouse-up.

### Release stress demos

Ran each example three times with `--release -- --stress` in a 1280 × 840 content area. The paint timer covers the editor canvas paint callback. The separately logged canvas prepaint rounded to 0 µs in these runs.

| Demo | Content | Paint samples |
| --- | --- | --- |
| `playlist_demo` | 2,000 clips across 200 tracks | 1,476 µs, 1,525 µs, 1,479 µs |
| `piano_roll_demo` | 10,000 notes | 682 µs, 693 µs, 716 µs |

The demo root frame trace counted one startup frame and zero additional frames over a two-second idle interval, in all six runs. The trace is enabled with `RUST_LOG=studio_editors=debug,playlist_demo=trace,piano_roll_demo=trace,warn`.

The slice demos use silent scaffold state. Live browser audio drop, audible key preview, playhead follow during engine playback and undo remain integration checks. The playlist demo exercises waveform painting with synthetic peaks.
