# Slice C handoff

Folder imports from the directory picker and Finder use the same store. Valid roots are written atomically to versioned `library.json` and restored on the next launch. Scans walk in the background, merge up to 500 entries at a time, and notify at most once per 17 ms. Empty scanned branches are pruned. Configured roots stay visible so users can remove an empty or offline root.

The Browser virtualizes the tree, filters by sample name, handles keyboard navigation, previews through `SampleStore`, and dispatches sample drags and replacement edits. The rack implements channel selection, mute and solo, rename, pan and volume, mixer routing, channel edits, step clipboard and shifts, and pattern length. It paints a drag as one batched edit and renders melodic lanes as miniature piano rolls. The step canvases cache their paint independently of the activity LEDs.

## Verification

- `cargo test -p studio-library -- --nocapture` passed 7 tests. The 100,000-entry search took **5.226791 ms** in debug.
- `cargo test -p studio-library --release scan_large -- --ignored --nocapture` passed. The 50,000-file first batch took **248.667 µs**, scanning plus indexing took **25.700459 ms**, and the slowest batch merge took **249.084 µs**. These timings exclude fixture creation, GPUI scheduling, and rendering.
- `cargo test -p studio-panels --lib -- --nocapture` passed 3 tests. GPUI verified that browser search keeps text input, a paint or erase drag emits one project change, step clipboard and shifts work, and rack shortcuts cover selection, reorder, clone, route, mute, solo, and delete.
- The isolated `browser_folder_import_restarts` test passed separately. GPUI simulated the directory picker and a macOS-style file drop, then a fresh store read both roots. Saved output was `library.json version 1, folders: ['Picked', 'Dropped']`.
- `cargo fmt --all --check`, `cargo clippy -p studio-library -p studio-state -p studio-panels --all-targets -- -D warnings`, and `cargo build --workspace --all-targets` passed. No `STUB(C)` comments remain.
- `cargo run -p studio-panels --example browser_demo` and `cargo run -p studio-panels --example channel_rack_demo` both launched and stayed alive during the smoke check. The directory picker, Finder drop and keyboard proofs used GPUI's test platform. Physical Finder interaction and scrolling with the large fixture remain unmeasured.

To rerun the isolated import test after sourcing the slice environment:

```sh
export OPENSTUDIO_BROWSER_TEST_ROOT="$(mktemp -d "$TMPDIR/browser-import.XXXXXX")"
export OPENSTUDIO_CONFIG_DIR="$OPENSTUDIO_BROWSER_TEST_ROOT/config"
cargo test -p studio-panels --lib browser_folder_import_restarts -- --ignored --nocapture
```

## Integration

Bring in slice A for audio and live activity, slice B for the knob, LCD, and waveform widgets, and slice D for undo history and the real hint bar. The demos use silent scaffold state. Audible preview, finished-widget mouse interaction, waveform paint, and integrated undo remain unverified. The preview strip uses peaks for samples already assigned to the project. Slice A's audition cache exposes audio playback through `preview`, while preview-only peaks and decode failures have no UI API. Surfacing those requires extending `SampleStore` to cache and expose preview peaks by path and publish the latest preview failure.

Wrap the app workspace in the gpui-component root for browser popup menus. Apply this change in `crates/app/src/main.rs` if the integration workspace does not already use that wrapper.

```diff
             gpui::open_window(window_options(cx), cx, |window, cx| {
-                cx.new(|cx| Workspace::new(window, cx))
+                let workspace = cx.new(|cx| Workspace::new(window, cx));
+                cx.new(|cx| gpui::component::Root::new(workspace, window, cx))
             })
```

Mount `ChannelRack` in the workspace. Collect `studio_panels::key_bindings()` as the scaffold already does. Handle Cmd+Enter on the common parent of the rack and playlist, with the playlist visible before focusing it. The handler for the scaffold workspace in `crates/app/src/components/workspace/component.rs` is:

```diff
-use gpui::{
-    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
-    Styled as _, Window, div,
-};
+use gpui::{
+    AppContext as _, Context, Focusable as _, InteractiveElement as _, IntoElement,
+    ParentElement as _, Render, Styled as _, Window, div,
+};
@@
             .track_focus(&self.focus_handle)
             .on_action(cx.listener(Self::toggle_play))
+            .on_action(cx.listener(
+                |this, _: &studio_panels::channel_rack::actions::FocusPlaylist, window, cx| {
+                    window.focus(&this.playlist.focus_handle(cx), cx);
+                },
+            ))
```

No manifest, frozen module, or core changes are required.
