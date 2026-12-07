<img src="assets/icon.svg" width="64" height="64" alt="">

# openstudio

A small DAW for macOS in Rust and GPUI, laid out like FL Studio: browser, channel rack, playlist, piano roll and mixer. The design is in [docs/architecture.md](docs/architecture.md).

Created in [T3 Code](https://t3.codes).

## Build and run

Needs macOS and the Rust toolchain in `rust-toolchain.toml` (1.100).

On the development machine the toolchain and build output live on an external volume, so load the environment file first:

```sh
source /Volumes/predator/openstudio/env.sh
cargo run -p openstudio --release
```

The env file sets `PATH`, `CARGO_HOME`, `RUSTUP_HOME` and `CARGO_TARGET_DIR`. Elsewhere, a normal rustup install works without it.

Settings and the sample folder list go to the platform config directory, waveform caches to the cache directory. `OPENSTUDIO_CONFIG_DIR` and `OPENSTUDIO_CACHE_DIR` override them.

The binary takes an optional project and flags:

```sh
openstudio [project.osp] [--play] [--song] [--debug-overlay]
```

## Checks

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The end to end test is ignored by default. It needs a folder with `kick.wav`, `snare.wav` and `loop_130bpm_2bar.wav` (two bars at 130 BPM), an output folder and a config directory it may write to:

```sh
OPENSTUDIO_SCENARIO_ASSETS=/path/to/samples \
OPENSTUDIO_SCENARIO_OUT=/path/to/output \
OPENSTUDIO_CONFIG_DIR="$(mktemp -d)" \
cargo test -p openstudio end_to_end -- --ignored --nocapture
```

## Shortcuts

F1 shows the full list in the app. Mac laptops need fn for the F-keys unless System Settings uses them as standard function keys.

| Keys | Action |
| --- | --- |
| Space | Play or stop |
| L | Pattern or song mode |
| Cmd+M | Metronome |
| Cmd+H | Stop all sound |
| Cmd+T | Typing keyboard to piano (tools then need Shift) |
| Cmd+Z | Undo or redo the last edit |
| Cmd+Opt+Z, Cmd+Shift+Z | Step back, redo |
| Cmd+O, Cmd+S, Cmd+Shift+S | Open, save, save as |
| Cmd+N | Save a numbered copy |
| Cmd+R | Export WAV (24-bit is in the File menu) |
| =, - | Next, previous pattern |
| F5, F6, F7, F9 | Playlist, channel rack, piano roll, mixer |
| Opt+F8 | Browser |
| Return | Maximize or restore the playlist |
| Esc, F12 | Close the focused panel, close all |
| Tab | Next panel |
| P, B, D, E, C, T, Z | Draw, paint, delete, select, slice, mute, zoom (playlist and piano roll) |
| S | Solo the mixer track |
| Shift+Up, Shift+Down | Step through samples and preview (browser) |

Cmd+Space is play or pause, but Spotlight takes it unless you change the Spotlight shortcut.
