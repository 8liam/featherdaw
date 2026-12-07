# Slice A handoff: audio engine and media

Branch `slice/a-engine`. `studio-engine`, `studio-media`, `SampleStore` and `EngineBridge` are implemented. No `STUB(A)` remains. No frozen file was edited.

## Integration must do these

### 1. Decide the mixer order: `compile_song` must not reorder tracks

This deviates from the architecture, the core doc comment and the slice D brief, and getting it wrong breaks audio silently. When I finished, the slice D branch had no commits and `compile_song` was still the stub, so telling slice D now avoids rework.

The renderer reads `RenderSong::mixer` as indexed by mixer track number: entry 0 is master, entry `n` is insert `n`. `RenderChannel::mixer_track`, `route_to`, `SetMixerParam::track` and `EngineState::meters` all use the same numbers. The renderer works out the processing order itself (sources before destinations, master last, loops and unknown targets sent to master).

The slice D brief says to emit the tracks "ordered so every track comes before the track it routes to, master last", and a doc comment on `RenderSong::mixer` in core says the same. `RenderMixerTrack` has no id, so a reordered list cannot be matched to track numbers. `compile_song` should emit `project.mixer.tracks` in their own order, with `mixer_track` and `route_to` as plain track numbers. Fix the core doc comment to match:

```diff
--- a/crates/core/src/audio/types.rs
-    /// In processing order: inserts before master.
+    /// Indexed by mixer track number; 0 is master. The engine orders processing.
     pub mixer: Vec<RenderMixerTrack>,
```

### 2. Start the engine in `crates/app/src/main.rs`

Not compiled: the app is not mine to edit.

```diff
+/// Keeps the output stream alive. Dropping it stops audio.
+struct Audio(#[allow(dead_code)] studio_engine::AudioEngine);
+impl gpui::Global for Audio {}
@@
-            studio_state::AppState::init(cx, None);
+            // Build the config from `load_settings()` once slice D is merged.
+            match studio_engine::AudioEngine::start(&studio_engine::EngineConfig::default()) {
+                Ok((engine, handle)) => {
+                    let sample_rate = engine.sample_rate();
+                    let device_error = handle.device_error_flag();
+                    studio_state::AppState::init(cx, Some(Box::new(handle)));
+                    let bridge = studio_state::AppState::global(cx).engine.clone();
+                    bridge.update(cx, |bridge, _| {
+                        bridge.set_sample_rate(sample_rate);
+                        bridge.set_device_error_flag(device_error);
+                    });
+                    cx.set_global(Audio(engine));
+                }
+                Err(error) => {
+                    // Also show a notification.
+                    tracing::error!(%error, "running without audio");
+                    studio_state::AppState::init(cx, None);
+                }
+            }
```

Call `set_sample_rate` before any sample loads, or samples are decoded for 48 kHz. They still play at the right pitch, since voices correct for the buffer rate.

### 3. Frame driving needs no wiring

`EngineBridge` has no `Window`, so it polls on a gpui timer: every 16 ms while something plays or sounds, every 50 ms otherwise. It emits events only when a value changes, so an idle app draws no frames.

If the playhead looks uneven against the display, a view can also call `engine.update(cx, |bridge, cx| bridge.tick(cx))` and then `window.request_animation_frame()` while `tick` returns true. Do not call `tick` from inside a `SampleStore` update.

### 4. Rules for callers

- The bridge sends `SwapSong`, `SetPlayMode` and `SetCurrentPattern` itself, from project events and `WorkspaceState`. The app sends `Play`, `Pause`, `Stop`, `SetPosition`, `SetMetronome` and `Panic`.
- Switch pattern or song mode with `WorkspaceState::set_play_mode`. The engine restarts from tick 0 on a switch.
- `SampleStore::load` returns the existing id when the project already has the file. Slices B and C must leave `Edit::AddSample` out of the batch when `project.samples` contains that id, or the whole batch fails with `DuplicateId`.
- `SampleStore` reloads every project sample on `ProjectEvent::Loaded`.
- Subscribe to `EngineEvent::DeviceError`. For "Restart audio": start a new `AudioEngine`, replace the `Audio` global, then call `replace_engine`, `set_sample_rate` and `set_device_error_flag` on the bridge, and send `SetMetronome` again. If the rate changed, loaded samples keep the old one and are resampled by the voices.

### 5. Alloc check

The cpal callback body runs inside `assert_no_alloc` under the `alloc-check` feature. I confirmed it bites: with an allocation injected into the callback, `play_test_song --features alloc-check` aborted with exit 134. Run the soak test with `cargo run -p openstudio --release --features alloc-check`.

### 6. Proposed change in core (optional)

`RenderSong` has no time signature, so the metronome accents every fourth beat.

```diff
 pub struct RenderSong {
     pub tempo: Bpm,
+    /// Beats in a bar, for the metronome accent. 0 means 4.
+    pub beats_per_bar: u8,
```

`compile_song` would set it from `project.time_signature.numerator`, and `Scheduler::dispatch` would use it in place of `METRONOME_BEATS_PER_BAR`.

## Choices the brief did not settle

- Pan law: the -3 dB center is applied once, at the sampler voice, to note pan plus channel pan. Mixer strips use the same constant-power curve scaled by the square root of 2, so a centered strip is unity and a hard-panned one is +3 dB. Applying -3 dB per stage would have put a default project at -9 dB.
- Preview plays into the master strip at unity.
- A pattern repeats inside a clip longer than itself. A pattern of length 0 loops as one bar.
- At the end of the song the transport stops and rewinds; voices finish on their own.
- Notes keep sounding after `SwapSong`. Audio clip voices whose clip moved or vanished are released.
- Live `SetChannelParam` and `SetMixerParam` values are replaced by the next `SwapSong`.
- Finished loads mark the song dirty, because the pool changed without a project event.
- A full garbage ring holds up to 4 items on the audio thread, and `SwapSong` and `Preview` stay queued until there is room. Commands behind them wait too.
- At most 256 clips sound at once; further ones are skipped.
- `EngineError` and `MediaError` lost `NotImplemented` and gained real variants.
- `EngineHandle::device_error_flag`, `EngineBridge::{set_sample_rate, set_device_error_flag, replace_engine, dropped_commands, tick}` are new.
- Types used by one module (`Mixer`, `Voice`, `Trash`, `Transport` and others) sit next to their impls on purpose. Public and shared types are in `types.rs`.
- The benches use their own `main`, so `render_256` also prints p99.

## Left, and not verified

- Nobody listened to the output. The example runs were checked by meter values and the xrun counter.
- The 10 minute soak at 128 frames was not run.
- `EngineBridge` is tested against a fake engine, not a real `EngineHandle`.
- No test with a device chosen by name, a mono or multichannel device, or a real device error.
- Decoding is tested on WAV. AIFF, FLAC and M4A were tried once by hand and decoded. MP3 and Ogg were not tried (no encoder here).
- M4A keeps the AAC encoder priming and padding: a 1.000 s source probed as 1.068 s and decoded to 51,270 frames at 48 kHz instead of 48,000. symphonia's `gapless` decoder option is already on by default, but its AAC decoder does not trim, so a fix means reading the MP4 edit list. The MP3 decoder does trim.
- `compile_song` is still the stub on this branch, so the app produces an empty song until slice D merges.
- The browser preview strip cannot show a waveform for a file that was only previewed: `SampleStore::peaks` takes a `SampleId`, and previews have none.

## Benchmarks

Release build on this machine, other slices building at times.

| Benchmark | Result | Target |
| --- | --- | --- |
| `render_256` p99, 32 channels, 64 voices, 16 inserts | 30 to 64 us over four runs | under 1.07 ms |
| 10 s stereo decode and resample | 6.0 ms | under 50 ms |
| 5 min stereo peaks | 10.2 ms | under 150 ms |
| Cached peak load, 5 min | 0.33 ms | under 5 ms |

One of those runs (p50 38 us) had a single callback at 1.37 ms, most likely preemption.

## Verification output

Run on the final code with `CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/slice-a`, sources touched first. Per-test lines, build progress and zero-test results are filtered out.

```text
$ cargo fmt --all --check
[exit 0]
$ cargo clippy -p studio-engine -p studio-media -p studio-state --all-targets -- -D warnings
[exit 0]
$ cargo test -p studio-engine -p studio-media
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.49s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.44s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
[exit 0]
$ cargo test -p studio-engine --test no_alloc --release
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s
[exit 0]
$ cargo bench -p studio-engine
render_256              time:   [26.357 µs 26.631 µs 27.160 µs]
render_256 over 20000 callbacks: p50 25.833µs, p99 31.958µs, max 46.625µs; 32 channels sounding
[exit 0]
$ cargo bench -p studio-media
decode_resample_10s_stereo
                        time:   [5.9481 ms 5.9656 ms 5.9831 ms]
peaks_5min_stereo       time:   [10.204 ms 10.210 ms 10.218 ms]
peaks_cached_load_5min  time:   [329.11 µs 332.42 µs 336.08 µs]
[exit 0]
$ cargo run -p studio-engine --example play_test_song --release
running at 48000 Hz, asked for 256 frames, alloc-check false
playhead 8 ticks, master peak 0.291, cpu load 0.06% (worst 0.11%), xruns 0, device error false
[exit 0]
$ cargo build --workspace --all-targets
[exit 0]
$ grep -rn "STUB(A)" crates
(none)
--- beyond the brief
$ cargo clippy -p studio-engine --all-targets --features alloc-check -- -D warnings
[exit 0]
$ cargo test -p studio-state
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
[exit 0]
$ cargo run -p studio-engine --example play_test_song --release --features alloc-check
running at 48000 Hz, asked for 256 frames, alloc-check true
playhead 6 ticks, master peak 0.305, cpu load 0.08% (worst 0.12%), xruns 0, device error false
[exit 0]
$ cargo test --workspace
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.48s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
[exit 0]
$ cargo clippy -p openstudio --features alloc-check -- -D warnings
[exit 0]
```
