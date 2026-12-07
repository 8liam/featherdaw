# Slice A handoff: audio engine and media

Branch `slice/a-engine`. `studio-engine`, `studio-media`, `SampleStore` and `EngineBridge` are implemented. No `STUB(A)` remains. No frozen file was edited.

## Integration must do these

### 1. Check the mixer order that `compile_song` produces

This is the one that can break audio silently.

The renderer reads `RenderSong::mixer` as indexed by mixer track number: entry 0 is master, entry `n` is insert `n`. `RenderChannel::mixer_track`, `route_to`, `SetMixerParam::track` and `EngineState::meters` all use the same numbers. The renderer works out the processing order itself (sources before destinations, master last, loops and unknown targets sent to master).

The slice D brief says to emit the tracks "ordered so every track comes before the track it routes to, master last", and a doc comment on `RenderSong::mixer` in core says the same. `RenderMixerTrack` has no id, so a reordered list cannot be matched to track numbers. If slice D reordered the list, change `compile_song` to emit `project.mixer.tracks` in their own order, and fix the core doc comment:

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
- Subscribe to `EngineEvent::DeviceError`. "Restart audio" is not possible yet: `EngineBridge` has no way to swap its engine. It needs a `replace_engine` method that also resets `sent_mode`, `sent_pattern` and `song_dirty`.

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
- `EngineHandle::device_error_flag`, `EngineBridge::{set_sample_rate, set_device_error_flag, dropped_commands, tick}` are new.
- The benches use their own `main`, so `render_256` also prints p99.

## Left, and not verified

- Nobody listened to the output. The example runs were checked by meter values and the xrun counter.
- The 10 minute soak at 128 frames was not run.
- `EngineBridge` is tested against a fake engine, not a real `EngineHandle`.
- No test with a device chosen by name, a mono or multichannel device, or a real device error.
- Decoding is tested on WAV. AIFF, FLAC and M4A were tried once by hand and decoded. MP3 and Ogg were not tried (no encoder here).
- M4A keeps the AAC encoder priming and padding: a 1.000 s source probed as 1.068 s and decoded to 51,270 frames at 48 kHz instead of 48,000.
- `compile_song` is still the stub on this branch, so the app produces an empty song until slice D merges.
- The browser preview strip cannot show a waveform for a file that was only previewed: `SampleStore::peaks` takes a `SampleId`, and previews have none.

## Benchmarks

Release build on this machine, other slices building at the same time.

| Benchmark | Result | Target |
| --- | --- | --- |
| `render_256` p99, 32 channels, 64 voices, 16 inserts | 30 to 64 us over two runs | under 1.07 ms |
| 10 s stereo decode and resample | 6.4 ms | under 50 ms |
| 5 min stereo peaks | 10.2 ms | under 150 ms |
| Cached peak load, 5 min | 0.33 ms | under 5 ms |

The slower `render_256` run had one callback at 1.37 ms (p50 38 us), most likely preemption.

## Verification output

`CARGO_TARGET_DIR=/Volumes/predator/openstudio/target/slice-a`, sources touched first. Per-test lines and zero-test results are trimmed.

```text
$ cargo fmt --all --check
[exit 0]
$ cargo clippy -p studio-engine -p studio-media -p studio-state --all-targets -- -D warnings
[exit 0]
$ cargo clippy -p studio-engine --all-targets --features alloc-check -- -D warnings
[exit 0]
$ cargo test -p studio-engine -p studio-media
test result: ok. 41 passed; 0 failed        (engine unit)
test result: ok. 1 passed; 0 failed         (export)
test result: ok. 1 passed; 0 failed         (no_alloc)
test result: ok. 14 passed; 0 failed        (media)
[exit 0]
$ cargo test -p studio-state
test result: ok. 13 passed; 0 failed
[exit 0]
$ cargo test -p studio-engine --test no_alloc --release
test result: ok. 1 passed; 0 failed
[exit 0]
$ cargo bench -p studio-engine --bench render
render_256              time:   [41.226 µs 43.692 µs 46.008 µs]
render_256 over 20000 callbacks: p50 37.792µs, p99 64µs, max 1.372292ms; 32 channels sounding
[exit 0]
$ cargo bench -p studio-media --bench media
decode_resample_10s_stereo time: [6.1011 ms 6.3845 ms 6.8573 ms]
peaks_5min_stereo          time: [10.193 ms 10.214 ms 10.251 ms]
peaks_cached_load_5min     time: [331.86 µs 334.08 µs 338.34 µs]
[exit 0]
$ cargo run -p studio-engine --example play_test_song --release
running at 48000 Hz, asked for 256 frames, alloc-check false
playhead 8 ticks, master peak 0.291, cpu load 0.08% (worst 0.11%), xruns 0, device error false
[exit 0]
$ cargo run -p studio-engine --example play_test_song --release --features alloc-check
running at 48000 Hz, asked for 256 frames, alloc-check true
playhead 0 ticks, master peak 0.052, cpu load 0.07% (worst 0.11%), xruns 0, device error false
[exit 0]
$ cargo build --workspace --all-targets
[exit 0]
$ cargo test --workspace
[exit 0]
$ cargo clippy -p openstudio --features alloc-check -- -D warnings
[exit 0]
$ grep -rn "STUB(A)" crates
(none)
```

`cargo bench` was run with `--bench render` and `--bench media`, so that the lib test targets do not receive criterion arguments.
