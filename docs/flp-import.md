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
| Sampler channel and its sample | Sampler channel. The sample is looked for beside the `.flp` (FL's folder structure first, then the file name), then, for FL's factory samples, in an FL Studio install on this computer, then, in the app, in the library folders |
| FL factory drum samples that are not on this computer | A bundled FeatherDAW sample of the same kind (kick, snare, clap, hat, open hat, ride, crash, rim, tom, shaker, conga), picked by a word in the file name. The warning names it. Other missing factory samples stay missing |
| Generator channels | The nearest built-in instrument. 3x Osc keeps its settings (below); others start at defaults |
| Layer channels and their children | Layer channels |
| Patterns with their names and colors | Patterns. Notes keep position, length, key, velocity, pan, release, mod X/Y, color group, slide and fine pitch |
| Step-sequencer steps (FL 9 and older) | One-step notes at the channel's root key |
| Playlist pattern clips and audio clips | Clips on the same track rows, with their start offsets. FL 9 pattern blocks become one track per pattern, named after it |
| Automation clips linked to channel volume, pan or pitch, mixer volume or pan, a send level, an effect slot's on state or mix, or tempo | Automation envelopes and clips. Points keep their position, value and tension; FL's hold and stairs curves become Hold and Stairs, other curves Single (Smooth for FL's smooth) |
| Automation clips linked to a parameter of an effect that has a stand-in, where the parameter is known (below) | Envelopes on the stand-in's parameter |
| Pattern control points (FL 9 "event" data for channel volume, pan and pitch) | One Hold pattern envelope per pattern, channel and setting, owned by the pattern so it plays under each of its clips with no automation clip |
| Playlist track names | Track names |
| Mixer inserts with name, color, volume, pan, routing | Mixer tracks 1 to 32. The first route is the output, other routes become sends with their level. Inserts above 32 that are used move to unused tracks, and the warnings say where |
| Effect slots with their enabled state and mix | The nearest built-in effect, with its settings where the layout is known (below) |
| Arrangements (FL 20+) | The first becomes the song; the warnings name the others |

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
| Fruity Soundfont Player | `atlas`, playing the same `.sf2` (looked for like a sample). One that is not found plays the built-in patch closest to its file name, such as Soft Pad for strings |
| Fruity Reverb, Fruity Reeverb (and 2 of each) | `reverb` |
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

## Plugin settings

The reader decodes a plugin's saved state where its layout is documented, and sets the stand-in's parameters by name. Each warning names the fields it could not map. A state in an unknown version keeps the defaults and says so.

| FL plugin | What carries over | What does not |
|---|---|---|
| 3x Osc | Shapes, coarse and fine tune, oscillator 2 and 3 mix, pans | Phase, detune, envelopes, filter |
| Fruity Parametric EQ 2, Fruity Parametric EQ | Each band's type, frequency, gain, width (as Q) and on state, main level (EQ 2) | Slope order, the EQ 1 main level |
| Fruity Reeverb 2 | Room size, decay, predelay (unless tempo-synced), diffusion, damping, stereo separation (as width), wet and dry (as mix), early reflections, mod depth | Low and high cut, bass multiplier, mod speed |
| Fruity Delay 3 | Time (synced or free, read at the song tempo), feedback, ping-pong, wet and dry (as mix) | Filter, modulation, diffusion, distortion |
| Fruity Limiter | Gain, ceiling, attack (as lookahead), release | Compressor, gate and saturation sections |
| Fruity Soft Clipper | Threshold, post gain | |
| Fruity Fast Dist | Type, pre gain (as drive), mix, post gain | Threshold |
| Soundgoodizer | Mode A to D (as style), amount | |
| Fruity Soundfont Player | The `.sf2` file | Patch number (Atlas plays the first preset), reverb, chorus, envelopes |

Layouts come from PyFLP (Fast Dist, Soft Clipper), from notes in the GPL Lemon Studio project (3x Osc, Reeverb 2, Delay 3, Limiter; facts only, no code) and from projects saved by FL 9 (Parametric EQ 1, Soundgoodizer, Soundfont Player). No public source documents Fruity Compressor, Delay Bank, Reeverb 1, Sytrus or the other plugins, so their settings stay at the defaults.

## Plugin parameter automation

FL names an automated plugin parameter by its number in the plugin. The reader maps a number only where the plugin saves its parameters in that order, so the saved state's field number is the parameter's number. Ranges come from PyFLP. A clip's level of 0 to 1 spans FL's range, then goes through the same conversion as the saved settings.

| FL plugin | FL parameter | FeatherDAW parameter |
|---|---|---|
| Fruity Soft Clipper | 0 Threshold (1 to 127) | Threshold, in dB of 128 |
| Fruity Soft Clipper | 1 Post gain (0 to 160) | Output, in dB of 128 |
| Fruity Fast Dist | 2 Type (A or B) | Shape |
| Fruity Fast Dist | 3 Mix (0 to 128) | Mix |
| Fruity Fast Dist | 4 Post (0 to 128) | Output, in dB of 128 |

Fast Dist's pre and threshold set one FeatherDAW drive together, so automating either one alone does not map. Every other plugin parameter, VSTs included, is dropped, and the warning names the plugin and the parameter number.

## What does not carry over

- Settings of plugins not in the table above, and of every VST.
- Automation of plugin parameters not in the table above, of instrument (channel) plugins, and of the level of an insert's main output route, which becomes the track's output rather than a send. A send level of FL's full scale imports as unity gain, and a slot's on state switches at half way. An automation clip linked to more than one target follows the first one FeatherDAW can automate, and the warnings name the links it dropped.
- Tempo automation outside 60 to 180 BPM, the range of FeatherDAW tempo envelopes: it is held at the nearest end.
- Fine pitch: samplers and built-in instruments play it. Plugins with no built-in stand-in ignore it, and the warnings count those notes.
- Sampler settings beyond the sample and root key: envelopes, filters, time stretch, loop points.
- FL inserts above 32 when all 32 FeatherDAW tracks are taken, and more than 10 effects per insert.
- Arrangements after the first (FL 20+).
- Audio clip offsets use the sample's own rate; a missing sample is assumed to be 44.1 kHz.
- Insert mute and solo, channel swing, channel groups, display filters and window layout.
- Mixer fader values use an approximate curve: FL's 12800 is unity, and the top (16000) lands near +5.8 dB where FL shows +5.6 dB.

## Testing

`cargo test -p studio-project flp` runs the synthetic fixtures and a garbage-input test. Set `FLP_TEST_FILE` to a real `.flp` and add `-- --nocapture imports_a_real_file` to print a summary of the import.
