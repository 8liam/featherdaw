# FL Studio project import

FeatherDAW opens FL Studio `.flp` files as a new, untitled project. Double-click one in the browser or pick it in File > Open. Dropping it on the browser works too. Save the result as `.osp` to keep it. Over MCP the same step is `import_flp` (see [mcp.md](mcp.md)).

After the import a notification lists what did not carry over, up to eight lines. `import_flp` returns the full list as `warnings`.

The reader lives in `crates/project/src/io/flp`. Event ids follow [PyFLP](https://github.com/demberto/PyFLP) and were checked against a project saved by FL Studio 9. It never panics: a file cut short keeps the part before the cut and says so in the warnings.

## What carries over

| FL Studio | FeatherDAW |
|---|---|
| Tempo (coarse and fine, or the FL 11+ tempo), time signature | Song tempo and time signature |
| Title, genre, artists, comments, creation date | Project name and info; artists become the author |
| Channel name, color, volume, pan, enabled, mixer insert | Channel settings. Volume 10000 (FL's 78%) is unity gain |
| Sampler channel and its sample | Sampler channel. The sample is looked for beside the `.flp` (FL's folder structure first, then the file name), then, in the app, in the library folders |
| Generator channels | The nearest built-in instrument, with default settings (table below) |
| Layer channels and their children | Layer channels |
| Patterns with their names and colors | Patterns. Notes keep position, length, key, velocity, pan, release, mod X/Y, color group and slide |
| Step-sequencer steps (FL 9 and older) | One-step notes at the channel's root key |
| Playlist pattern clips and audio clips | Clips on the same track rows. FL 9 pattern blocks become one track per pattern, named after it |
| Playlist track names | Track names |
| Mixer inserts with name, color, volume, pan, routing | Mixer tracks 1 to 32. The first route is the output, other routes become sends with their level |
| Effect slots with their enabled state and mix | The nearest built-in effect, with default settings (table below) |

## Plugin stand-ins

| FL plugin | Built-in id |
|---|---|
| 3x Osc | `triosc` |
| Sytrus | `hexfm` |
| Toxic Biohazard | `fm` |
| Fruity Kick, Kick | `kick` |
| BooBass, Fruity 808, TS404 | `stepbass` |
| Fruity Slicer, Slicex | `slicer` |
| FPC | `pads` |
| Fruity DrumSynth Live | `drums` |
| Fruity Granulizer | `grain` |
| SimSynth, SimSynth Live, WASP, WASP XT, PoiZone, Harmless | `synth` |
| Fruity Reverb, Fruity Reeverb (and 2) | `reverb` |
| Fruity Convolver | `convolver` |
| Fruity Delay, Delay 2, Delay 3, Delay Bank | `delay` |
| Fruity Parametric EQ (and 2), Fruity 7 Band EQualizer | `eq` |
| Fruity Limiter | `limiter` |
| Fruity Compressor | `compressor` |
| Fruity Multiband Compressor, Maximus | `multiband` |
| Soundgoodizer | `maximizer` |
| Fruity Chorus | `chorus` |
| Fruity Flanger, Fruity Flangus | `flanger` |
| Fruity Phaser | `phaser` |
| Fruity Filter, Fruity Love Philter | `filter` |
| Fruity Fast Dist, Fruity Blood Overdrive | `distortion` |
| Fruity Squeeze | `crusher` |
| Fruity WaveShaper | `waveshaper` |
| Fruity Soft Clipper | `soft_clipper` |
| Fruity Stereo Enhancer, Fruity Stereo Shaper | `stereo` |
| Fruity Vocoder, Vocodex | `vocoder` |
| Pitcher | `pitch_corrector` |
| Fruity Spectroman | `spectrum` |

Ids are shown without the `openstudio.` prefix. Any other plugin, VSTs included, stays as a silent placeholder with the id `flp:<name>`. The channel or slot keeps its name and shows as not installed, so it is easy to swap for something else.

## What does not carry over

- Plugin settings and presets: every stand-in starts at its defaults.
- Automation clips and automation data.
- Note fine pitch: FeatherDAW notes have no per-note detune, so these notes play in tune.
- Sampler settings beyond the sample and root key: envelopes, filters, time stretch, loop points.
- Audio clip start offsets: those clips start at the beginning of their sample.
- FL inserts above 32 and more than 10 effects per insert.
- Arrangements after the first (FL 20+).
- Insert mute and solo, channel swing, channel groups, display filters and window layout.
- Mixer fader values use an approximate curve: FL's 12800 is unity, and the top (16000) lands near +5.8 dB where FL shows +5.6 dB.

## Testing

`cargo test -p studio-project flp` runs the synthetic fixtures and a garbage-input test. Set `FLP_TEST_FILE` to a real `.flp` and add `-- --nocapture imports_a_real_file` to print a summary of the import.
