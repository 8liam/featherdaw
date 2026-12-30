# Development

## Requirements

The Rust toolchain pinned in `rust-toolchain.toml` (1.100, with rustfmt and clippy). rustup picks it up on its own. Each platform also needs its own build tools, listed in [releasing.md](releasing.md#local-builds). Development so far has been on macOS. [CONTRIBUTING.md](../CONTRIBUTING.md) covers how to send a change.

## Build and run

```sh
cargo run -p featherdaw --release
```

A new git worktree starts without build output. Run this first to take the compiled dependencies from the worktree built last. It needs a file system that can clone files, such as APFS, and both worktrees on one volume:

```sh
scripts/seed-target.sh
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

The audio device, sample rate and buffer size are in Options > Audio and MIDI settings. They are stored in `settings.json` in the config directory.

## Several checkouts on one computer

If several checkouts build on one computer, put `scripts/cargo-slot.sh` in place of `cargo`. It queues commands so that two run at a time, each with half of the cores. Set `FEATHERDAW_CARGO_SLOTS` to change the number. It needs bash with `lockf` (part of macOS) or `flock` (part of util-linux).

```sh
scripts/cargo-slot.sh test -p studio-engine
```

## Checks

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

CI compiles the crates that render audio with optimisation, because their tests are several times slower without it. To test the way CI does, add its Cargo settings:

```sh
cargo test --locked --workspace --config .github/cargo/ci-tests.toml
```

CI runs the tests with [cargo-nextest](https://nexte.st), which runs every crate's tests side by side. If you have it installed, replace `cargo test` with `cargo nextest run`. It does not run doctests.

CI also checks dependency licences and sources against `deny.toml`. If you add or upgrade a crate, install [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and run `cargo deny check`.

Tests that save projects add temporary paths to the recent files of the active config directory. Point `FEATHERDAW_CONFIG_DIR` at a scratch folder to keep your own list clean.

### Old build output

Every worktree gets its own `target` folder of 5 to 20 GB. This lists the ones no build has touched for two days, and removes them with `--delete`:

```sh
scripts/prune-targets.sh
```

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

Whole-window frame timing on the dense demo song, headless, so it runs with the screen locked. It fakes 20 s of playback with the playlist, channel rack, piano roll and mixer open, then wheel scrolling and zooming over the playlist, then stops the engine, drags the piano roll around by its title bar (`drag`) and times ticks where nothing changes (`idle`) and where only the layer above the workspace does (`overlay`). It prints p50, p95, p99 and max per phase:

```sh
cargo test -p featherdaw --release frame_bench -- --ignored --nocapture
```

`frame_ms` is root render to the end of paint, the span `--debug-overlay` reports. `tick_ms` is all UI thread work of one 16 ms tick. Nothing is presented to a GPU. Set `FRAME_BENCH_PHASE=play` to run one phase, for example under `/usr/bin/time -l` to count its instructions. Set `FRAME_BENCH_PLUGINS=1` to have three plugin panels open whose displays move.

While you are still changing code, time tests and benchmarks with the `quick` profile. It is optimised like `release` but skips cross-crate optimisation and splits each crate into parts, so rebuilding after an edit takes about a third of the time:

```sh
cargo test -p studio-plugin --profile quick
```

Take the final numbers, and anything you quote in a pull request, with `--release`. That is what ships.

## Window captures

`window_shot` draws the whole main window to a PNG without opening one, so a layout change can be looked over before and after. It loads a demo song with the playlist, browser, channel rack and piano roll open:

```sh
WINDOW_SHOT=/tmp/window.png cargo test -p featherdaw window_shot -- --ignored --nocapture
```

| Variable | Sets |
| --- | --- |
| `WINDOW_SHOT` | The PNG file to write. Required |
| `WINDOW_SHOT_PANELS` | Open panels, as in `playlist,browser,mixer`. Names are those of `PanelKind`, in any case |
| `WINDOW_SHOT_THEME` | `dark` (default), `light`, `classic` or `lagoon` |
| `WINDOW_SHOT_SIZE` | Window size in logical pixels. Defaults to `2000x1125` |
| `WINDOW_SHOT_SCALE` | Picture pixels per logical pixel. Defaults to 1 |
| `WINDOW_SHOT_LAYOUT` | `default` puts the panels where a new project has them |
| `WINDOW_SHOT_PROJECT` | A project file to show, with its own panels, instead of the built-in demo. An absolute path |
| `WINDOW_SHOT_PATTERN` | Name of the pattern to select. The last one by default |
| `WINDOW_SHOT_PLUGINS` | Processor ids to add to the project and open, split by commas, as in `openstudio.synth,openstudio.eq` |
| `WINDOW_SHOT_DRAG` | A drag to hold while the picture is taken: `640,155,300,400` presses at the first point and moves to the second |

[design.md](design.md) has the measurements to hold a capture against. `plugin_gallery` does the same for the plugin editors: `cargo run -p studio-panels --example plugin_gallery -- <folder> [id words]`.

## Single views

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

## Plugin pictures

The pictures in `site/src/assets/plugins` are the editors of the built-ins, drawn without a window while a song plays through them. Regenerate them after an editor changes, or when you add a built-in:

```sh
cargo run -p studio-panels --example plugin_gallery -- site/src/assets/plugins --site
```

This needs `cwebp`. Add id words at the end to take only some of them. Each picture's preset, tab and sound are set in `crates/panels/examples/plugin_gallery/config.rs`, and the command fails when a built-in has no picture.
