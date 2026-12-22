# Development

## Requirements

The Rust toolchain pinned in `rust-toolchain.toml` (1.100, with rustfmt and clippy). rustup picks it up on its own. Development so far has been on macOS with Xcode installed.

## Build and run

```sh
cargo run -p featherdaw --release
```

The binary takes an optional project and flags:

```sh
featherdaw [project.osp] [--play] [--song] [--debug-overlay]
```

| Flag | Effect |
| --- | --- |
| `--play` | Start playback, after the project has loaded if one is given |
| `--song` | Start in song mode |
| `--debug-overlay` | Show frame times, CPU load and xruns, and log them |

Through cargo, put them after `--`:

```sh
cargo run -p featherdaw --release -- song.osp --play --song
```

## Environment variables

| Variable | Effect |
| --- | --- |
| `FEATHERDAW_CONFIG_DIR` | Replaces the platform config directory, which holds settings and the sample folder list |
| `FEATHERDAW_CACHE_DIR` | Replaces the platform cache directory, which holds waveform peaks |
| `RUST_LOG` | Log filter. Defaults to `info` |

To change the audio device, sample rate or buffer size, edit `settings.json` in the config directory. The app has no device picker yet.

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests that save projects add temporary paths to the recent files of the active config directory. Point `FEATHERDAW_CONFIG_DIR` at a scratch folder to keep your own list clean.

### End to end test

Ignored by default. It needs a folder with `kick.wav`, `snare.wav` and `loop_130bpm_2bar.wav` (two bars at 130 BPM), an output folder and a config directory it may write to:

```sh
FEATHERDAW_SCENARIO_ASSETS=/path/to/samples \
FEATHERDAW_SCENARIO_OUT=/path/to/output \
FEATHERDAW_CONFIG_DIR="$(mktemp -d)" \
cargo test -p featherdaw end_to_end -- --ignored --nocapture
```

## Audio thread checks

The `alloc-check` feature aborts the process if the audio callback allocates:

```sh
cargo run -p featherdaw --release --features alloc-check
```

`play_test_song` plays a generated drum pattern on the default device. Its optional arguments are seconds to play, buffer frames and master gain:

```sh
cargo run -p studio-engine --release --example play_test_song -- 600 128 0.01
```

## Benchmarks and demos

```sh
cargo bench -p studio-engine --bench render
cargo bench -p studio-media --bench media
```

Whole-window frame timing on the dense demo song, headless, so it runs with the screen locked. It fakes 20 s of playback with the playlist, channel rack, piano roll and mixer open, then wheel scrolling and zooming over the playlist, then stops the engine and times ticks where nothing changes (`idle`) and where only the layer above the workspace does (`overlay`). It prints p50, p95, p99 and max per phase:

```sh
cargo test -p featherdaw --release frame_bench -- --ignored --nocapture
```

`frame_ms` is root render to the end of paint, the span `--debug-overlay` reports. `tick_ms` is all UI thread work of one 16 ms tick. Nothing is presented to a GPU. Set `FRAME_BENCH_PHASE=play` to run one phase, for example under `/usr/bin/time -l` to count its instructions.

Single views can be run on their own:

```sh
cargo run -p studio-panels --example browser_demo
cargo run -p studio-panels --example channel_rack_demo
cargo run -p studio-panels --example mixer_demo
cargo run -p studio-panels --example toolbar_demo
cargo run -p studio-editors --example piano_roll_demo
cargo run -p studio-editors --example playlist_demo
```

## Sample packs

The WAV files in `assets/packs` are synthesized. Regenerate them with:

```sh
python3 scripts/generate-packs.py
```
