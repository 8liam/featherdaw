# Integration brief

Assigned model: Claude Sonnet 5.5 or OpenAI Codex. Branch: `main`. Runs after slices A, B, C and D have committed on their branches.

openstudio is an FL Studio-style music workstation in Rust and GPUI. Four slices built the engine, the editors, the browser and channel rack, and the project layer against frozen interfaces. You merge them, apply their requested changes to frozen files, wire the app together, and prove the v1 scope in `docs/architecture.md` section 2 works end to end.

Read all of `docs/architecture.md`, then `docs/handoff/scaffold.md` and `docs/handoff/slice-{a,b,c,d}.md`.

## Environment

```sh
source /Volumes/predator/openstudio/env.sh          # PATH, CARGO_HOME, RUSTUP_HOME, CARGO_TARGET_DIR on predator
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/integration"
mkdir -p /Volumes/predator/openstudio/{config,cache,tmp,assets}
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache
export TMPDIR=/Volumes/predator/openstudio/tmp
cd /Users/bossman/.t3/projects/openstudio
```

Never build on the internal disk.

## Owned paths

Everything. In particular the frozen files: every `Cargo.toml`, `Cargo.lock`, `crates/core/**`, `crates/utils/**`, every `lib.rs` and `mod.rs`, `crates/state/src/{lib.rs,types.rs,actions.rs,error.rs}`, `crates/state/src/app_state/**`, and all of `crates/app/**`.

## Steps

1. Merge in order A, D, C, B with `git merge --no-ff slice/<name>`. Ownership was disjoint, so conflicts should only appear in files a slice was not allowed to touch. If one appears, the slice broke the ownership rule: keep the owner's version and note it.
2. After each merge: `cargo build --workspace --all-targets` and `cargo test --workspace`. Fix breakage before the next merge.
3. Apply every change requested in the handoff files to frozen files. Keep core changes minimal and update `docs/architecture.md` section 6 to match.
4. Wire the app (`crates/app`):
   - Startup: `tracing-subscriber` with `env-filter`, `load_settings`, `AudioEngine::start` with the saved device and buffer settings (on failure: start without audio and show a notification), `AppState::init(cx, Some(Box::new(handle)))`, `cx.bind_keys` with `studio_ui::key_bindings()`, `studio_editors::key_bindings()`, `studio_panels::key_bindings()` and the app's own global bindings from `keymap/keymap.rs` (architecture section 4: Global and transport, Window navigation tables), `cx.set_menus` with the menus listed in architecture section 3.
   - Workspace view (`components/workspace/`): toolbar, hint bar, browser in `h_resizable`, playlist as the background, channel rack, piano roll and mixer in `FloatingPanel`s with z-order and focus. Handles every global action from `studio_state::actions` by calling into the stores and `EngineBridge`. Panel visibility in `WorkspaceState::panels`; panel geometry saved in the project's `PanelLayout` via `Edit::SetPanelLayout` when a drag ends.
   - Typing keyboard to piano (Cmd+T): when on, letter keys play notes on the selected channel through `NoteOn`/`NoteOff`, and tool shortcuts need Shift (FL manual: "single key shortcuts play notes instead. Add (Shift) to use the tool shortcuts"). Use a two-row layout (white keys on Z X C V B N M and Q W E R T Y U, black keys on the row above each) defined in `crates/app/src/keymap/config.rs`. FL's exact default layout was not verified from a source; check it against FL before release and adjust the config.
   - Debug overlay (`crates/app/src/components/debug_overlay/`), toggled from the View menu, as specified in architecture section 7. It provides the frame-time and idle numbers in the performance table.
   - Key bindings: every binding without Cmd uses `"<Context> && !Input"`. Verify on hardware that `shift-0` .. `shift-6` fire on a US layout; if macOS reports the shifted symbol, bind that too.
   - Unsaved changes: on close or open, if `ProjectStore::is_dirty`, ask Save, Discard or Cancel with a gpui-component dialog.
   - Export WAV (Cmd+R): save dialog, then `export_wav` on the background executor, with a progress notification.
   - Help (F1): open `docs/architecture.md` section 4 in the browser or show a dialog listing the shortcuts and the macOS fn-key note.
5. Flip `[workspace.lints.cargo] unused_dependencies` to `"warn"` and remove unused dependencies.
6. Remove every `STUB(` comment (target: zero matches) and any dead code.
7. Run the end-to-end scenario and the performance checks below. Record results.

## End-to-end scenario

Run `cargo run -p openstudio --release` and do all of this by hand. Each step must work.

1. Drag a sample folder from `/Volumes/predator/openstudio/assets` onto the browser. It appears, scans in the background, and the UI stays responsive.
2. Quit and relaunch. The folder is still in the browser.
3. Click a kick sample: it previews. Shift+Down steps and previews the next one.
4. Drag the kick onto the channel rack "Kick" row. The row shows the sample name.
5. Click steps 1, 5, 9, 13. Press Space: the kick plays in pattern mode at 130 BPM. The playhead moves; meters move.
6. Press F7, draw a melody for another channel in the piano roll; press Cmd+Z, the last note disappears; Cmd+Z again, it comes back (FL toggle); Cmd+Shift+Z redoes after Cmd+Opt+Z.
7. Press F5, place Pattern 1 four times in the playlist with the draw tool. Press L for song mode, Space: the song plays and stops at the end.
8. Drag a loop from the browser into the playlist: an audio clip with a waveform appears and plays in sync.
9. Press F9: lower the kick's insert fader; the level drops without zipper noise. Solo it with S.
10. Cmd+S, save as `/Volumes/predator/openstudio/tmp/demo.osp`. Quit, relaunch, open it with Cmd+O: everything is restored, including panel positions.
11. Cmd+R: export WAV; open the file in QuickLook; it matches what played.
12. Click into the browser search field and type "p d c": no tool shortcuts fire.

## Performance checks

Fill in this table in `docs/handoff/integration.md` with measured numbers (targets from architecture section 7):

| Check | Command or method | Target |
| --- | --- | --- |
| Render cost | `cargo bench -p studio-engine` | under 1.07 ms per 256 frames |
| No allocation | `cargo test -p studio-engine --test no_alloc --release` | pass |
| Soak | 10 minutes playback at 128 frames, read `EngineState::xruns` | 0 xruns |
| UI frame time | debug overlay, playback with all panels open | p99 under 6 ms |
| Idle | debug overlay, no input, stopped | 0 frames per second |
| Folder scan | `cargo test -p studio-library --release scan_large -- --ignored` | first batch under 200 ms, full under 5 s |
| Startup | log timestamp at first frame | under 1 s |
| Alloc check build | `cargo run -p openstudio --release --features alloc-check`, play the demo song for 60 s | no abort |

## Acceptance criteria

- All slice branches merged into `main`.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.
- `grep -rn "STUB(" crates` returns nothing.
- The end-to-end scenario passes, every step.
- The performance table is filled in; misses are listed as open issues with numbers, not hidden.
- `docs/architecture.md` matches the code (interfaces, file tree, versions).

## Verification commands

```sh
source /Volumes/predator/openstudio/env.sh && export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/integration"
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache TMPDIR=/Volumes/predator/openstudio/tmp
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p studio-engine --test no_alloc --release
cargo bench -p studio-engine
cargo test -p studio-library --release scan_large -- --ignored
grep -rn "STUB(" crates || echo "no stubs"
cargo run -p openstudio --release
```

## Rules

- No `unwrap`, `expect`, `panic!`, `todo!` outside tests. `anyhow` only in `crates/app`.
- Conventional commits, subject at most 72 characters, no emojis, no AI attribution, no `Co-Authored-By`. Merge commits use `chore(merge): ...` subjects, for example `chore(merge): bring in audio engine slice`. Never push. Never force anything.

## Handoff

Write `docs/handoff/integration.md`: merge notes, frozen-file changes applied, scenario results step by step, the performance table, and open issues.
