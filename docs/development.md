# Development

## Requirements

The Rust toolchain pinned in `rust-toolchain.toml` (1.100, with rustfmt and clippy). rustup picks it up on its own. Development so far has been on macOS with Xcode installed.

## Build and run

```sh
cargo run -p openstudio --release
```

The binary takes an optional project and flags:

```sh
openstudio [project.osp] [--play] [--song] [--debug-overlay]
```

| Flag | Effect |
| --- | --- |
| `--play` | Start playback, after the project has loaded if one is given |
| `--song` | Start in song mode |
| `--debug-overlay` | Show frame times, CPU load and xruns, and log them |

Through cargo, put them after `--`:

```sh
cargo run -p openstudio --release -- song.osp --play --song
```

## Environment variables

| Variable | Effect |
| --- | --- |
| `OPENSTUDIO_CONFIG_DIR` | Replaces the platform config directory, which holds settings and the sample folder list |
| `OPENSTUDIO_CACHE_DIR` | Replaces the platform cache directory, which holds waveform peaks |
| `RUST_LOG` | Log filter. Defaults to `info` |

To change the audio device, sample rate or buffer size, edit `settings.json` in the config directory. The app has no device picker yet.

## The development machine

The toolchain, build output and development user data live on an external volume. Load the environment file before running cargo:

```sh
source /Volumes/predator/openstudio/env.sh
```

It sets `PATH`, `CARGO_HOME`, `RUSTUP_HOME`, `CARGO_TARGET_DIR`, `OPENSTUDIO_CONFIG_DIR` and `OPENSTUDIO_CACHE_DIR`. On other machines a normal rustup install works without it.

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests that save projects add temporary paths to the recent files of the active config directory. Point `OPENSTUDIO_CONFIG_DIR` at a scratch folder to keep your own list clean.

### End to end test

Ignored by default. It needs a folder with `kick.wav`, `snare.wav` and `loop_130bpm_2bar.wav` (two bars at 130 BPM), an output folder and a config directory it may write to:

```sh
OPENSTUDIO_SCENARIO_ASSETS=/path/to/samples \
OPENSTUDIO_SCENARIO_OUT=/path/to/output \
OPENSTUDIO_CONFIG_DIR="$(mktemp -d)" \
cargo test -p openstudio end_to_end -- --ignored --nocapture
```

## Audio thread checks

The `alloc-check` feature aborts the process if the audio callback allocates:

```sh
cargo run -p openstudio --release --features alloc-check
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

Single views can be run on their own:

```sh
cargo run -p studio-panels --example browser_demo
cargo run -p studio-panels --example channel_rack_demo
cargo run -p studio-panels --example mixer_demo
cargo run -p studio-panels --example toolbar_demo
cargo run -p studio-editors --example piano_roll_demo
cargo run -p studio-editors --example playlist_demo
```
