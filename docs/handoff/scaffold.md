# Scaffold handoff

The workspace, `studio-core`, `studio-utils`, the minimal `studio-state`, every stub and the placeholder app are on `main`. All commands in the verification block exit 0.

## gpui feature set

`gpui-kit = "=0.13.0"` with `default-features = false` and features `gpui-pre`, `component`, `assets`. It builds and opens a window, so no fallback was needed. `speech` is off and the only cpal in `Cargo.lock` is 0.18.2.

## Stubs

`grep -rn "STUB(" crates | wc -l` gives 116: A 27, B 44, C 19, D 26. Seven of the B matches are `allow(dead_code, reason = "STUB(B): ...")` attributes on widget structs. Remove each one when the widget reads its fields.

## Deviations from the architecture

Core, which is now frozen:

- `Edit` has two extra variants, `RemovePlaylistTrack` and `RemoveSample`. Without them `AddPlaylistTrack` and `AddSample` have no inverse.
- `EditError` has two extra variants, `SampleNotFound` and `DuplicateId`. Duplicate ids would break the inverse of an add.
- `RemoveChannel` also removes the channel's notes and audio clips. `RemovePattern` removes its clips, and `RemovePlaylistTrack` removes its clips. The inverse is a `Batch` when there was content.
- Order is canonical so that undo restores a project exactly: lanes by channel id, notes and clips by start then id, samples by id. Empty lanes are dropped.
- `RemoveSample` leaves channels that point at the sample unchanged.
- `apply` checks references, ids and limits. It does not clamp volume, pan, velocity, key or tempo. Callers clamp, and project loading (slice D) should validate.
- `CHANNEL_VOLUME_MAX` is 1.25. The architecture names it without a value.
- `Snap::Line` behaves as a step in `snap_tick`. Editors resolve it from zoom.
- `Project::new_default` leaves `created_unix_secs` at 0. `ProjectStore::new` stamps it.

Additions that slices may rely on:

- `Project` and `ProjectStore` have `allocate_id` plus typed variants (`allocate_note_id`, `allocate_clip_id` and so on). Views need them to build `Add` edits, and they cannot edit `ProjectStore` themselves.
- Store constructors take what they depend on: `WorkspaceState::new(&project, cx)`, `EngineBridge::new(engine, &project, &workspace, cx)`, `SampleStore::new(&project, &engine, cx)`.
- `WorkspaceState::set_panel_visible`, `LibraryIndex::entry`, `Theme::project_color`.
- `studio_ui::init` also switches gpui-component to its dark theme.
- Submodules in frozen `mod.rs` files are `pub(crate)` so sibling modules can use them. Component `actions` modules are public. `hint_bar` has no `actions.rs`.

Build and app:

- Every version in `[workspace.dependencies]` is pinned with `=`.
- `alloc-check` is `["studio-engine/alloc-check"]` in the app, not `[]`. `AllocDisabler` aborts only inside an `assert_no_alloc` scope, and only the engine can open one around the callback. `studio-engine` therefore has an optional `assert_no_alloc` dependency behind its own `alloc-check` feature. Slice A must wrap the cpal callback body under `#[cfg(feature = "alloc-check")]`. Until then the integration alloc check tests nothing.
- Extra dev-dependencies: `tempfile` (engine, state), `hound` (state), `tracing-subscriber` (editors, panels).
- The app also has a `Quit` action on `cmd-q`, a one-item app menu and `keymap/config.rs`.
- `ChangeScope` has no layout variant, so `SetPanelLayout` reports `All`, as do the cascading removals.

## Open points for slices and integration

- The frozen `app_state.rs` calls the store constructors, so slices must keep these signatures: `ProjectStore::new(cx)`, `WorkspaceState::new(&project, cx)`, `LibraryStore::new(cx)`, `EngineBridge::new(engine, &project, &workspace, cx)`, `SampleStore::new(&project, &engine, cx)`.
- `cargo test --workspace` turns on gpui's `test-support` for every member. Never write `use gpui::*` in a test module or next to one: GPUI's `test` macro then shadows `#[test]`. Import names one by one.
- Defaults for sample rate, buffer size and browser width live in `studio-core`'s `config.rs`.
- `AppState::init` receives only an `EngineControl`, so `EngineBridge` does not learn the device sample rate. Slice A needs to add a setter, and integration calls it.
- `EngineBridge` has no `Window`, so it cannot call `request_animation_frame` itself. Slice A needs a timer or a view that drives it.
- `EngineBridge` is created before `SampleStore`. Reach the sample pool through `AppState::global(cx)` after init.
- `SetPattern` reports `ChangeScope::Patterns`. The piano roll brief redraws only on `Pattern(current)` or `All`, so a length change would be missed there.
- `History` is empty, so `ProjectStore::apply` drops inverses until slice D lands.
- `rust-toolchain.toml` made rustup install a `1.100` toolchain (1.100.1) under `RUSTUP_HOME` on predator.

## Not verified

- No physical key press. A temporary `TestAppContext` test confirmed that `space` dispatches `TogglePlay` in the workspace, then was removed. The `tracing` line itself was not observed, and `cmd-q` was not tried.
- `cargo bench` and release builds were not run. The benches compile.
- The examples were checked for a live process with a window, not looked at.

## Other checks

The app window was captured: title "openstudio", 1440 x 900 content, 56 px toolbar, 260 px browser, playlist, 24 px hint bar.

Each example was started with `cargo run`, checked after 6 s and killed. `playlist_demo`, `piano_roll_demo`, `browser_demo`, `channel_rack_demo`, `mixer_demo` and `toolbar_demo` were all alive with a window and logged no error or panic.

The font warning in the app log comes from gpui-component, which asks for a missing font on purpose (`theme/mono_font.rs`).

## Verification output

Run with `CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/scaffold`. Sources were touched first so clippy and build recheck the workspace crates.

```text
$ cargo fmt --all --check
[exit 0]
$ cargo clippy --workspace --all-targets -- -D warnings
    Checking studio-utils v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/utils)
    Checking studio-core v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/core)
    Checking studio-engine v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/engine)
    Checking studio-media v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/media)
    Checking studio-project v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/project)
    Checking studio-library v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/library)
    Checking studio-ui v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/ui)
    Checking studio-state v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/state)
    Checking studio-panels v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/panels)
    Checking studio-editors v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/editors)
    Checking openstudio v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/app)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.73s
[exit 0]
$ cargo clippy -p openstudio --features alloc-check -- -D warnings
    Checking studio-engine v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/engine)
    Checking studio-ui v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/ui)
    Checking studio-state v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/state)
    Checking studio-editors v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/editors)
    Checking studio-panels v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/panels)
    Checking openstudio v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/app)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.46s
[exit 0]
$ cargo clippy -p studio-engine --features alloc-check --all-targets -- -D warnings
    Checking studio-utils v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/utils)
    Checking studio-core v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/core)
    Checking studio-engine v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/engine)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.28s
[exit 0]
$ cargo build --workspace --all-targets
   Compiling studio-utils v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/utils)
   Compiling studio-core v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/core)
   Compiling studio-engine v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/engine)
   Compiling studio-media v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/media)
   Compiling studio-library v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/library)
   Compiling studio-project v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/project)
   Compiling studio-ui v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/ui)
   Compiling studio-state v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/state)
   Compiling studio-panels v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/panels)
   Compiling studio-editors v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/editors)
   Compiling openstudio v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/app)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.98s
[exit 0]
$ cargo test --workspace
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.16s
     Running unittests src/main.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/openstudio/3c4da769e86457ab/out/openstudio-3c4da769e86457ab)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-core/0f04848a7ee4795e/out/studio_core-0f04848a7ee4795e)

running 18 tests
test edit::tests::labels_come_from_config_or_the_batch ... ok
test color::types::tests::rejects_malformed_text ... ok
test audio::sample_pool::tests::insert_get_remove ... ok
test project::tests::default_project_matches_the_template ... ok
test edit::tests::notes_and_clips_stay_sorted ... ok
test edit::tests::channel_count_is_limited ... ok
test edit::tests::removing_a_channel_removes_its_content ... ok
test edit::tests::empty_lanes_are_dropped ... ok
test color::types::tests::serializes_as_hex_string ... ok
test edit::tests::failed_edits_leave_the_project_untouched ... ok
test time::tests::conversions_round_trip ... ok
test time::tests::frames_per_tick_at_120_bpm ... ok
test time::tests::grid_lengths ... ok
test time::tests::snap_grids ... ok
test time::tests::snap_rounding_modes ... ok
test project::tests::ids_stay_unique_across_serialization ... ok
test edit::tests::edits_survive_serialization ... ok
test edit::tests::every_edit_is_undone_and_redone_exactly ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-editors/99c801a942fabff6/out/studio_editors-99c801a942fabff6)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-engine/07c8c057dacfbe23/out/studio_engine-07c8c057dacfbe23)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/no_alloc.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-engine/ce99607b405f1857/out/no_alloc-ce99607b405f1857)

running 1 test
test render_does_not_allocate ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-library/6fe89a66c65bc5ae/out/studio_library-6fe89a66c65bc5ae)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-media/e132810b83a5faf9/out/studio_media-e132810b83a5faf9)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-panels/c1f1237221185263/out/studio_panels-c1f1237221185263)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-project/6e9b16cb6abc345e/out/studio_project-6e9b16cb6abc345e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-state/cae516613d6c2e3f/out/studio_state-cae516613d6c2e3f)

running 2 tests
test project_store::store::tests::batch_scope_is_the_shared_scope_or_all ... ok
test project_store::store::tests::apply_marks_dirty_and_rejects_bad_edits ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-ui/7d77d69763e97217/out/studio_ui-7d77d69763e97217)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (/Volumes/predator/openstudio/target/scaffold/debug/build/studio-utils/8652b015f769395b/out/studio_utils-8652b015f769395b)

running 13 tests
test gain::tests::center_pan_is_minus_three_db ... ok
test gain::tests::conversion_round_trips ... ok
test gain::tests::hard_pan_silences_one_side ... ok
test gain::tests::power_is_constant ... ok
test gain::tests::silence_is_floored ... ok
test gain::tests::unity_is_zero_db ... ok
test paths::tests::missing_base_is_an_error ... ok
test paths::tests::override_wins ... ok
test paths::tests::empty_override_falls_back_to_base ... ok
test time_format::tests::counts_ticks_steps_and_bars ... ok
test time_format::tests::start_of_song ... ok
test time_format::tests::zero_divisors_do_not_panic ... ok
test paths::tests::creates_the_directory ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_editors

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_engine

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_library

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_media

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_panels

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_project

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_state

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_ui

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests studio_utils

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[exit 0]
$ cargo build --workspace --examples
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.16s
[exit 0]
$ ( cargo run -p openstudio & sleep 8; pgrep -x openstudio && pkill -x openstudio )
   Compiling studio-ui v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/ui)
   Compiling studio-state v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/state)
   Compiling studio-editors v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/editors)
   Compiling studio-panels v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/panels)
   Compiling openstudio v0.1.0 (/Users/bossman/.t3/projects/openstudio/crates/app)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.76s
     Running `/Volumes/predator/openstudio/target/scaffold/debug/openstudio`
2026-12-07T14:22:02.570583Z  WARN gpui::text_system: failed to load font Font { family: "gpui-kit-font-that-is-not-installed", features: FontFeatures, fallbacks: None, weight: FontWeight(400.0), style: Normal }: no font found
2026-12-07T14:22:02.572212Z  INFO gpui_macos::system_notifications: system notifications disabled: not running from an app bundle
51668
[exit 0]
$ grep -rn "STUB(" crates | wc -l
     116
```
