# Slice A: audio engine and media

Assigned model: Claude Sonnet 5.5. Branch: `slice/a-engine`. Runs in parallel with slices B, C and D after the scaffold commit on `main`.

openstudio is an FL Studio-style music workstation in Rust and GPUI. You build the real-time audio engine, the sample decoding pipeline, and the two state entities that connect them to the UI. This is the hardest slice: the audio thread must never allocate, lock or free memory.

Read `docs/architecture.md` sections 6 (architecture, especially "Engine protocol", "State ownership and data flow", "Audio engine design") and 7 (performance) before writing code. The types you consume are already implemented in `crates/core/src/audio/types.rs`, `crates/core/src/time/` and `crates/core/src/config.rs`.

## Environment

```sh
source /Volumes/predator/openstudio/env.sh          # PATH, CARGO_HOME, RUSTUP_HOME, CARGO_TARGET_DIR on predator
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-a"
mkdir -p /Volumes/predator/openstudio/{config,cache,tmp,assets,worktrees}
export OPENSTUDIO_CONFIG_DIR=/Volumes/predator/openstudio/config
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache
export TMPDIR=/Volumes/predator/openstudio/tmp
cd /Users/bossman/.t3/projects/openstudio
git worktree add /Volumes/predator/openstudio/worktrees/slice-a -b slice/a-engine main
cd /Volumes/predator/openstudio/worktrees/slice-a
```

Never build on the internal disk. Test audio files larger than 100 KB go in `/Volumes/predator/openstudio/assets`, never in git; generate small fixtures in tests with `hound`.

## Owned paths

You may create and edit only these. Every `lib.rs` and `mod.rs` is frozen.

- `crates/engine/**` except `src/lib.rs` and every `mod.rs`
- `crates/media/**` except `src/lib.rs` and every `mod.rs`
- `crates/state/src/sample_store/{store.rs,config.rs,types.rs}`
- `crates/state/src/engine_bridge/{bridge.rs,config.rs,types.rs}`
- `docs/handoff/slice-a.md`

To add a submodule, declare it from a file you own (for example `mod interpolate;` inside `voice/sampler.rs` with the file at `voice/sampler/interpolate.rs`).

Do not edit any `Cargo.toml`, `Cargo.lock`, `crates/core/**`, `crates/utils/**`. If you need a change there, write it in your handoff file; integration applies it.

## Interfaces you consume

From `studio-core` (read the files, do not change them): `RenderSong`, `RenderChannel`, `RenderPattern`, `RenderNote`, `RenderClip`, `RenderClipKind`, `RenderMixerTrack`, `SampleBuffer`, `SamplePool`, `WaveformPeaks`, `PeakLevel`, `MinMax`, `EngineCommand`, `ChannelParam`, `MixerParam`, `PreviewRequest`, `Garbage`, `EngineState`, `StereoPeak`, `EngineControl`, `Tick`, `Bpm`, `PlayMode`, constants `PPQ`, `MAX_VOICES`, `MAX_CHANNELS`, `MAX_MIXER_TRACKS`.

From `studio-utils`: `gain::{db_to_linear, linear_to_db, pan_law}`, `paths::cache_dir()`.

From `studio-project` (slice D is writing it in parallel; the scaffold stub returns an empty song): `compile_song(&Project, &SamplePool) -> RenderSong`. Call it; do not reimplement it.

## Interfaces you provide

Keep the scaffold signatures. Fill in the bodies.

```rust
// studio-engine
pub struct EngineConfig { pub preferred_sample_rate: u32, pub buffer_frames: u32, pub device_name: Option<String> }
impl AudioEngine {
    pub fn start(config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError>;
    pub fn sample_rate(&self) -> u32;
    pub fn output_devices() -> Result<Vec<DeviceInfo>, EngineError>;
}
impl EngineControl for EngineHandle { /* send, latest_state, collect_garbage */ }
impl Renderer {
    pub fn new(sample_rate: u32, max_block_frames: usize) -> (Renderer, EngineHandle);
    pub fn render(&mut self, out: &mut [f32]);     // interleaved stereo f32
}
pub fn export_wav(song: &RenderSong, sample_rate: u32, options: &ExportOptions, path: &Path) -> Result<ExportReport, EngineError>;

// studio-media
pub fn decode_file(path: &Path, target_sample_rate: u32) -> Result<SampleBuffer, MediaError>;
pub fn compute_peaks(buffer: &SampleBuffer) -> WaveformPeaks;
impl PeakCache { pub fn open() -> Result<PeakCache, MediaError>; pub fn get_or_compute(&self, path: &Path, buffer: &SampleBuffer) -> Result<WaveformPeaks, MediaError>; }
pub fn probe_info(path: &Path) -> Result<AudioFileInfo, MediaError>;

// studio-state
impl SampleStore {
    pub fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<Result<SampleId, StateError>>;
    pub fn buffer(&self, id: SampleId) -> Option<Arc<SampleBuffer>>;
    pub fn peaks(&self, id: SampleId) -> Option<Arc<WaveformPeaks>>;
    pub fn preview(&mut self, path: PathBuf, full: bool, cx: &mut Context<Self>);
    pub fn pool(&self) -> &SamplePool;
}
impl EngineBridge {
    pub fn state(&self) -> &EngineState;
    pub fn send(&mut self, command: EngineCommand);
    pub fn sample_rate(&self) -> u32;
}
```

## Requirements

Engine:

1. `Renderer::render` is the only function the cpal callback calls. It processes in sub-blocks of at most `MAX_BLOCK_FRAMES` (512, in `engine/src/config.rs`), drains the command ring at the start of each callback, and publishes `EngineState` through `triple_buffer` at the end.
2. Transport: play, stop (returns playhead to the start of the song or pattern), pause (keeps position), set position, pattern mode looping `current_pattern`, song mode over `clips` until `song_length` then stop. Tick-to-frame conversion in f64.
3. Scheduling is sample-accurate. Use a cursor per active clip and binary search on `start` when seeking.
4. Sampler voices: fixed pool of `MAX_VOICES`, created in `Renderer::new`. Pitch ratio `2^((key - root_key) / 12)` times `buffer.sample_rate / engine_rate`, linear interpolation, velocity to gain, note pan plus channel pan, a 2 ms declick release (constant in `config.rs`). Note-off at note end. Voice stealing: oldest released, then oldest.
5. Audio clips (`RenderClipKind::Audio`) play the channel's sample from `offset_frames` for the clip length.
6. Mixer: per-track preallocated stereo buffers. Channels sum into `mixer_track`, inserts into `route_to`, master to output. Constant-power pan. Mute and solo with FL semantics (solo keeps tracks routed to or from the soloed track). 10 ms parameter smoothing for volume and pan.
7. Meters: per-track stereo peak with decay, written to `EngineState::meters`. `channel_activity` holds per-channel peak for the rack's activity LEDs.
8. Metronome: click on each beat (accent on the bar), synthesized at `Renderer::new` into a preallocated buffer. Enabled by `SetMetronome`.
9. Preview: one dedicated preview voice for `EngineCommand::Preview`, routed to master, stopped by `StopPreview` or after the requested max length (5 s default, full when requested).
10. `SwapSong`: replace the current song, keep the playhead, keep voices sounding until their notes end, push the old `Box<RenderSong>` to the garbage ring. If the garbage ring is full, keep the old song in a fixed-size holding slot and retry next callback; never drop it on the audio thread.
11. `Arc` ownership: each voice holds its own `Arc<SampleBuffer>` clone, taken from the song or the preview request when the voice starts (cloning an `Arc` only bumps a counter, no allocation). When a voice ends, its `Arc` goes into the garbage ring as `Garbage::Sample`, because it might be the last reference after a song swap. Size the garbage ring as `MAX_VOICES + GARBAGE_SONG_SLOTS` (128 + 16) or more, in `config.rs`. The same applies to the `Arc` inside a finished `Preview`.
12. `Panic`: release all voices immediately with the declick.
13. CPU load: time `render` with `Instant`, divide by buffer duration, smooth, publish.
14. Xruns: cpal does not report CoreAudio underruns. Count one when the time since the previous callback exceeds `XRUN_GAP_FACTOR` (1.5) times the buffer period, or when a render takes longer than the buffer duration. Publish in `EngineState::xruns`.
15. cpal driver: default output device (or by name), f32 format, `BufferSize::Fixed(buffer_frames)` when the device range allows it, else default. Stereo output; if the device has more channels, write the first two and zero the rest. The error callback sets an `AtomicBool` that `EngineHandle` exposes.
16. `export_wav`: render offline with a fresh `Renderer`, song mode from tick 0 to `song_length` plus a tail of 1 s, write 16-bit or 24-bit WAV with `hound`.

Media:

1. `decode_file`: symphonia probe and decode, convert to planar f32, downmix more than 2 channels to stereo, resample to `target_sample_rate` with rubato `Fft` when rates differ.
2. `compute_peaks`: min/max pyramid, finest level 64 frames per bin, each next level 4x coarser, until one level has 256 bins or fewer (constants in `media/src/config.rs`).
3. `PeakCache`: files at `<cache_dir>/peaks/<blake3(path bytes, file size, mtime)>.peaks` written with postcard, atomic write (temp then rename). Corrupt files are deleted and recomputed.
4. `probe_info`: format, channel count, sample rate, duration, without decoding all packets.

State:

1. `SampleStore::load`: dedupe by canonical path; run decode and peaks on `cx.background_executor()`; on completion insert into `SamplePool`, store peaks, `cx.notify()`. Target rate is `EngineBridge::sample_rate()`.
2. `SampleStore::preview`: decode on the background executor, then `EngineBridge::send(Preview(...))`. Cache the last 16 previewed buffers (LRU) so stepping through a folder is instant.
3. `EngineBridge`: subscribe to `ProjectStore` `ProjectEvent::Changed`, mark the song dirty, and on the next frame call `compile_song` once and send `SwapSong`. While playing, request an animation frame every frame, read `latest_state()`, emit `PlayheadMoved` and `MetersUpdated`, and call `collect_garbage()`. When stopped, stop requesting frames. Command queue full: log once per second with `tracing::warn!`, never block.

## Verified API notes

These signatures were checked against the pinned sources on this machine.

cpal 0.18.2 (config is passed by value; there is a timeout argument):

```rust
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
let host = cpal::default_host();
let device = host.default_output_device().ok_or(EngineError::NoDevice)?;
let supported = device.default_output_config()?;          // e.g. 2 ch, 48000 Hz, F32, buffer Range { min: 15, max: 4096 }
let stream = device.build_output_stream::<f32, _, _>(
    supported.config(),                                    // StreamConfig by value
    move |out: &mut [f32], _info: &cpal::OutputCallbackInfo| renderer.render(out),
    move |err| error_flag.store(true, Ordering::Release),  // keep allocation-free
    None,                                                  // Option<Duration> timeout
)?;
stream.play()?;
```

symphonia 0.6.1 (decode loop that ran on this machine):

```rust
use symphonia::core::{codecs::{audio::AudioDecoderOptions, CodecParameters}, formats::{probe::Hint, FormatOptions, TrackType}, io::MediaSourceStream, meta::MetadataOptions};
let mss = MediaSourceStream::new(Box::new(std::fs::File::open(path)?), Default::default());
let mut format = symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())?;
let track = format.default_track(TrackType::Audio).ok_or(MediaError::NoAudioTrack)?;
let track_id = track.id;
let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else { return Err(MediaError::NoAudioTrack) };
let mut decoder = symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default())?;
while let Some(packet) = format.next_packet()? {          // Ok(None) at end of stream
    if packet.track_id != track_id { continue; }          // field, not a method
    let decoded = decoder.decode(&packet)?;               // GenericAudioBufferRef
    decoded.copy_to_vec_interleaved(&mut scratch);        // Vec<f32>
}
```

rubato 5.1.0 (ran on this machine, 44.1 kHz to 48 kHz):

```rust
use rubato::{Fft, FixedSync, Resampler};
use rubato::audioadapter::Adapter;
let input = rubato::audioadapter_buffers::direct::SequentialSliceOfVecs::new(&channels, channel_count, frames)?;  // &[Vec<f32>]
let mut resampler = Fft::<f32>::new(rate_in, rate_out, 1024, channel_count, FixedSync::Input)?;
let output = resampler.process_all(&input, frames, None)?;   // InterleavedOwned<f32>; output.frames()
```

rtrb 0.4.1: `let (producer, consumer) = rtrb::RingBuffer::<T>::new(capacity);` then `producer.push(v) -> Result<(), PushError<T>>` and `consumer.pop() -> Result<T, PopError>`.

triple_buffer 9.0.1: `let (mut input, mut output) = triple_buffer::triple_buffer(&initial);` On the audio thread write in place with `input.input_buffer_mut()` then `input.publish()` (no allocation, no move of a large struct). On the UI thread `output.read() -> &T`.

assert_no_alloc 1.1.2: in `crates/engine/tests/no_alloc.rs` declare `#[global_allocator] static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;` and wrap `renderer.render(&mut buf)` in `assert_no_alloc::assert_no_alloc(|| ...)`. Its default feature `disable_release` turns it into a no-op in release builds. The workspace therefore declares it with `default-features = false`, so it aborts on allocation in debug and release alike, which is what the test wants. If the workspace line still has default features, run the test without `--release` and report that in your handoff.

GPUI (gpui-kit 0.13.0 renamed to `gpui`): `cx.background_executor().spawn(future) -> Task<R>` (future must be `Send + 'static`), `cx.spawn(async move |this: WeakEntity<T>, cx: &mut AsyncApp| { ... })`, `window.request_animation_frame()`, `cx.subscribe(&entity, |this, emitter, event, cx| ...)`. Read `$CARGO_HOME/registry/src/index.crates.io-*/gpui-pre-0.3.16/src/` for anything else.

## Acceptance criteria

- `Renderer` unit tests: silence when stopped; a one-note pattern produces non-zero output at the right frame (within 1 frame) at 120 BPM; pattern mode loops; song mode stops at `song_length`; mute and solo; pan law at center is -3 dB within 0.1 dB; `Panic` silences within the declick time; `SwapSong` keeps the playhead.
- `cargo test -p studio-engine --test no_alloc` renders 60 s of a 32-channel test song with commands mixed in and passes with zero allocations.
- `cargo bench -p studio-engine` reports `render_256` for 32 channels, 64 voices, 16 inserts at 48 kHz under 1.07 ms p99 (20% of buffer time) in release.
- Media tests: decode generated 44.1 kHz mono and stereo WAVs to 48 kHz with correct frame count (within 1 frame of the ratio); peaks pyramid levels and min/max correct on a known signal; peak cache round trip and corrupt-file recovery.
- `cargo bench -p studio-media`: 10 s stereo WAV decode plus resample under 50 ms; 5 min stereo peaks under 150 ms; cached peak load under 5 ms.
- `export_wav` test: output file length equals song length plus tail, and the content matches `Renderer` output sample for sample.
- An example `crates/engine/examples/play_test_song.rs` opens the default device and plays a 4-bar generated drum pattern for 8 s, printing CPU load and xruns at the end.
- No `STUB(A)` comments remain in your files. Clippy and fmt pass.

## Verification commands

```sh
source /Volumes/predator/openstudio/env.sh && export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/slice-a"
export OPENSTUDIO_CACHE_DIR=/Volumes/predator/openstudio/cache TMPDIR=/Volumes/predator/openstudio/tmp
cargo fmt --all --check
cargo clippy -p studio-engine -p studio-media -p studio-state --all-targets -- -D warnings
cargo test -p studio-engine -p studio-media
cargo test -p studio-engine --test no_alloc --release
cargo bench -p studio-engine
cargo bench -p studio-media
cargo run -p studio-engine --example play_test_song --release
cargo build --workspace --all-targets          # proves you did not break other crates
grep -rn "STUB(A)" crates || true
```

## Rules

- No `unwrap`, `expect`, `panic!`, `todo!` outside tests (clippy denies them). Errors are `thiserror` enums in each crate's `error.rs`.
- Constants and user-facing strings live in the module's `config.rs`. Types live in `types.rs`. Files stay under about 400 lines.
- Inside `render`: no allocation, no locks, no `tracing`, no syscalls, no `Arc` drops, no `Vec` growth, no `format!`.
- Conventional commits, subject at most 72 characters, no emojis, no AI attribution, no `Co-Authored-By`. Commit on `slice/a-engine`. Never push.

## Handoff

Write `docs/handoff/slice-a.md`: what is done, benchmark numbers, test output, anything left, and any change you need in frozen files (with the exact diff you propose).
