# FeatherDAW MCP design

An MCP server lets an AI client edit FeatherDAW projects. The client composes music from primitives: it creates patterns, writes notes, adds channels with samples from the user's library, arranges clips, sets mixer levels, pan and effects, draws automation and renders WAV files. FeatherDAW has no built-in one-shot generator. Sounds come only from the user's local library. Nothing is fetched from the network and no API keys are involved.

"Mix with AI" is offline work in two forms:

- Mixing a song's channels: gain staging, pan, EQ and other effects, automation.
- Building a prerecorded set from finished audio tracks: order them in the playlist, crossfade them with volume automation, render. There is no live DJ mode and no time-stretching.

## Contents

1. Crates
2. Live and headless modes
3. Conventions for clients
4. MCP tools
5. Wire protocol
6. Undo
7. Security
8. Work for later delegates
9. Known limits
10. Using featherdaw-mcp (with "Reference songs")

## 1. Crates

```
crates/control  studio-control   commands, queries, apply, headless session, protocol types (done)
crates/mcp      featherdaw-mcp   MCP server binary over stdio (later)
crates/app      featherdaw       gains a control socket server (later)
crates/mixassist studio-mixassist mix assistant and set builder plans; also exports Recorder and Params
crates/reference studio-reference reference song analysis, style profile, rebuild plan and comparison
```

Dependency graph:

```
mcp     -> control
app     -> control (new edge), state, ...
control -> project, engine, library, media, plugin, core, utils
```

`studio-control` has no gpui dependency and no socket code. It holds:

| Module | Public items | Purpose |
| --- | --- | --- |
| `command` | `Command`, settings and specs | Every project mutation, one enum variant each |
| `apply` | `plan`, `apply`, `apply_batch`, `apply_recorded`, `Planned`, `Applied`, `UndoStep` | Turns a command into one labelled `Edit::Batch` and applies it |
| `query` | `Query`, `query` | Reads of the open project, including the compact snapshot |
| `catalog` | `CatalogQuery`, `query_catalog`, `check_processors` | Processor kinds, their parameters, registry checks |
| `library` | `LibraryQuery`, `Library`, `query_library` | Library folders, search, browse, audio file info |
| `chop` | `AnalyzeAudioSpec`, `ChopAudioSpec`, `analyze_audio`, `plan_chop`, `ChopPlan` | Measure audio and cut it into a Loop Slicer channel |
| `render` | `RenderSettings`, `RenderOptions`, `StemSettings`, `render_wav`, `render_stems`, `render_song_file`, `plan_consolidation`, `plan_resample`, `Bounce`, `render_consolidation` | Offline export to WAV, FLAC, MP3 or Ogg over the song or a stretch, stems, and consolidate; same path as the app's export |
| `session` | `Session`, `SessionCommand`, `LiveCommand` | Headless session: project, file, history, registry, library |
| `protocol` | `Request`, `RequestPayload`, `ResponseEnvelope`, `Outcome`, `WireError`, `ErrorCode`, `socket_path`, `encode_line`, `decode_request`, `decode_response`, `protocol_config` | Live mode wire format |
| `view` | `Response` and the view structs | Everything a request returns |
| `schema` | `request_schema`, `command_schema`, `response_schema` | JSON Schemas for MCP tool definitions |

Each request kind has one handler that matches all of its variants:

| Request kind | Handler | Needs |
| --- | --- | --- |
| `Command` | `apply` (or `plan` in the app) | `&mut Project` |
| `Query` | `query` | `&Project` |
| `CatalogQuery` | `query_catalog` | `&Registry`, `&Project` |
| `LibraryQuery` | `query_library` | `&Library` |
| `SessionCommand` | `Session::handle` in headless mode, the app in live mode | file IO, history |
| `LiveCommand` | the app only | transport and workspace state |

## 2. Live and headless modes

Live mode: the app is running. The MCP server connects to the app's Unix socket and sends requests. Edits go through the app's project store, show up in the UI at once and can be undone with Cmd+Z.

Live mode needs a Unix socket, so it works on macOS and Linux. On Windows the app serves no control socket and the MCP server always runs headless.

Headless mode: no app is running. The MCP server holds a `studio_control::Session` in process. It edits `.osp` files and renders WAV files without a window.

Both modes run the same `apply` and `query` code, so a command behaves the same either way.

### Fallback rule

1. On its first tool call, the MCP server calls `socket_path()`, connects and sends `hello`. If the reply is `hello` with the same `protocol_version`, the server is in live mode.
2. If the socket file is missing or the connection is refused, the server is in headless mode with a new project from the default template (four channels, one pattern, 16 playlist tracks). A refused connection to an existing socket file means a stale socket from a crashed app; headless mode is allowed.
3. A version mismatch is an error, not a fallback. The tool result tells the user to update FeatherDAW or the MCP server.
4. The mode is fixed for the rest of the MCP session. If the app quits while the server is live, the next call fails with a clear error. The server then probes again, switches to headless, and requires the client to call `open_project` before it edits anything. Edits are never silently redirected to a different project.
5. While the app runs, headless mode must not write a file the app has open, and must not switch to live mid-session. Before every headless edit, session command, `save_project` or `render_wav`, the server checks the socket again. If it accepts a connection, the server refuses the call and keeps the headless project in memory, unsaved. It stays headless: a retried `save_project` never goes to the app. Once the app quits, calls work again. After a lost live session (step 4), no headless work exists, so the refusal asks the client to retry and the retry goes to the app.

## 3. Conventions for clients

The server sends the shared conventions once, in the `instructions` of its `initialize` result (`INSTRUCTIONS` in `crates/mcp/src/config.rs`): ticks, volume and pan ranges, master track, colors, ids, undo steps, readback and the mix assistant's mode rules. Tool descriptions do not repeat them, which keeps `tools/list` small; a test fails if a description carries one of the shared phrases. Field-level ranges stay in the `Command` schema docs.

- Time is in ticks: 96 per quarter note, 24 per step (a sixteenth), 384 per bar in 4/4. `project_info` returns `ppq`, `ticks_per_step` and `ticks_per_bar` for the current time signature.
- Where a time counts from: note starts and `clear_notes` ranges from the pattern start, clip starts from the song start, automation point times from the envelope's clip start, or from the pattern start for a pattern envelope.
- Every song position ends by tick 3 839 616, 9 999 bars of 4/4 (`MAX_SONG_TICKS` in `crates/control`): note and clip ends, automation points and clip placements, fixed pattern lengths, the loop region and render ranges. Past it a command fails with `invalid_argument` and the tick it would reach, so a mistyped tick never starts a render that runs for years. Renders, stems and bounces take a `sample_rate` from 8000 to 384000.
- Ids of built-in processors start with `openstudio.`, the app's first name. Every saved project and preset holds them, so they did not change with the rename to FeatherDAW.
- Ids are never guessed. Every id field says where its value comes from: `project_snapshot` or the result of the tool that created the item. An unknown id fails with `not_found` and lists valid ids.
- Volumes are linear gain. Channels go from 0 to 1.25, mixer tracks from 0 to 2 (about +6 dB). Pan goes from -1 (left) to 1 (right).
- Mixer track 0 is master. Inserts are 1 to 32. New channels feed master unless the command names an insert. Master feeds the output only: `route_to` and `set_mixer_send` on track 0 fail with `invalid_argument`.
- Each mixer track has stereo tools that run after its effects and before the fader, in FL's order: swap left and right, then stereo separation (-1 mono, 0 unchanged, 1 side doubled), then phase invert. The FX master switch (`effects_bypassed`) skips the whole chain and keeps each slot's own enabled state.
- Automation values are knob positions from 0 to 1, mapped onto the target's range. Tempo runs from 60 bpm at 0 to 180 bpm at 1, linear between, so 0.5 is 120 bpm.
- A step is a note one step long at the channel's root key, as in FL Studio. `set_steps` and `write_notes` edit the same notes. As with FL's graph editor note and shift lanes, a step may be pitched to another key or start late inside its step and still count as that step, in `set_steps` and in the snapshot's `steps`, as long as no step holds notes on two keys.
- Notes carry FL's Note Properties fields. `write_notes` takes optional `release`, `mod_x` and `mod_y` (0 to 1, default 0.5), `glide` (`off`, `slide` or `portamento`, default `off`) `color` (group 0 to 15, default 0), `fine_pitch` (cents, -120 to 120, default 0) `group` (a number shared by the notes of one piano roll group, like Shift+G; left out for an ungrouped note) and `accent` (default false; an accented note plays 0.25 louder, clamped to 1). `get_pattern` returns every field, and leaves `group` out of ungrouped notes and `accent` out of plain ones. Fine pitch detunes that note alone on samplers and every built-in instrument: the engine passes it to instruments as `NoteEvent::fine_pitch`. Hosted CLAP note plugins get it as a tuning expression and VST3 plugins as the note on's tuning; Audio Units and MIDI-only CLAP plugins ignore it (see `docs/plugins.md`). On a drum synth or drum pads it detunes the hit; the noise hats stay put. The engine sends `release` as the note-off velocity. A `portamento` note glides from the channel's previous key over the channel's `slide_ms` (default 100 ms; 0 turns glides off), whether or not the channel's `porta` is on. A `slide` note bends the newest sounding note to its key instead of starting one, and that note keeps its own note off; with nothing sounding it plays as a plain note. Samplers, Thump (`openstudio.thump`) and Synth (`openstudio.synth`) play both; samplers play a slide as a portamento, so on a sampler a slide still obeys `mono` and cut groups. On Thump and Synth a slide with a key to glide from skips `mono` and cut groups. Other instruments get the same skip, but they ignore the glide, so a slide there plays as a plain new note without the mono cut. The engine passes the glide to instruments as `NoteEvent::glide` (`NoteGlide::Portamento {from, frames}` or `NoteGlide::Slide {frames}`); other instruments and hosted plugins ignore it. Mod X/Y are stored and shown in the piano roll but not yet played.
- Notes can carry expression curves that play while they sound: `bend` (semitones, -96 to 96), `pressure` (0 to 1) and `timbre` (0 to 1, 0.5 is neutral, MPE slide or CC74). Each is a list of `[ticks after the note start, value]` points in rising tick order, at most 512, joined by straight lines and held before the first and after the last. `write_notes` sets them and `get_pattern` returns the ones that hold points. They are what the piano roll's Note bend, Note pressure and Note slide lanes draw and what recording an MPE controller writes. Wavetable (`openstudio.wavetable`), Synth and FM follow all three per voice; which plugins do is in `docs/plugins.md`. Arpeggiated notes, slide notes and sampler channels ignore them.
- `set_mpe` is a project setting. `auto` (the default) uses the zones a controller announces with an MPE Configuration Message and reads plain MIDI until then. `lower` and `upper` set a zone by hand with `members` channels (1 to 15). `bend_range` (1 to 96 semitones, default 48) is what a full bend on a note channel means; in `auto` a controller can change it. `project_info` reports the setting as `mpe`. It changes live input only: recorded curves are stored in semitones.
- A channel's `loop_steps` makes it repeat its first N steps through every pattern it plays in, so a 3-step hat against a 16-step kick is a polyrhythm. Steps past the loop stay in the pattern but are silent. The loop belongs to the channel, not the pattern, because a pattern lane disappears when its last note does and would lose the setting. `loop_bars` and `loop_beats` set the same length in bars or beats of the current time signature; it is stored in steps, so a later signature change does not move it. MIDI export writes the repeats as notes and leaves out steps past the loop, as playback does; importing such a file gives plain notes. Export also puts notes where playback starts them, with swing and `time_shift` applied (a layer takes the timing of its first child), and leaves out notes past a fixed pattern length. The piano roll draws the repeats faded. `set_channel` with `group` sorts channels into the rack's display filter; it changes nothing that plays. A group exists while a channel is in it. `rename_channel_group` renames one on all its channels in one undo step (the name of another group merges them), or deletes it with a null `name`.
- Swing is global and saved with the project. It delays notes that start on an odd step of the step grid by up to half a step at 1, and never past the pattern's end. Notes keep their written start; only playback, renders and exported MIDI move. Each channel follows its own share of it: the `swing_mix` channel setting (0 to 1, default 1, FL's channel Swing mix) scales the delay, so a mix of 0.5 at swing 1 delays odd steps by a quarter step. On a layer channel each child uses its own mix. FL's exact swing curve was not checked against a source.
- The channel rack graph editor edits step velocity, pan, release, Mod X and Mod Y. Clients write the same values with `write_notes` (`velocity`, `pan`, `release`, `mod_x`, `mod_y`) in `replace_lane` mode, so it has no tool of its own.
- The Loop Slicer (`openstudio.slicer`) and Drum Pads (`openstudio.pads`) are instrument processors added with `add_instrument_channel`. Their sample files live in the processor's saved state; every other setting is a parameter, set with `set_processor_param`.
- `load_slicer_loop` decodes the loop and cuts it at its transients (spectral-flux onsets moved to the steepest 2 ms energy rise, so each start is within a few ms of the hit) into 1 to 64 equal parts, every few beats, at given markers, by syllable or into given ranges (see [Sampling](#sampling)). In `onsets` mode `sensitivity` (0 to 1, default 0.5) sets how faint a hit still counts and `min_length_ms` (20 to 5000, default 20) the shortest slice. In `beats` mode `beats` is the slice length and `bpm` the loop's tempo; without `bpm` it is detected as for `fit_audio_clip_to_tempo`, and a loop with no steady beat takes the project tempo. The result returns the `bpm` used. In `markers` mode `starts_secs` lists every slice start. Omit `sample` to cut the loaded loop again: read its markers from the channel's `slices_secs` in `project_snapshot`, then send the list with a marker added, moved or removed. Pitch, gain and the other per-slice settings then stay with their audio: a split slice gives both halves its settings, and a removed one takes its own away. The other modes keep the settings by slice number. At most 64 slices; later transients are dropped. Slice n plays on the base key (parameter 0, default 60) + n, from its start to the next slice's start, at the loop's own speed. Each slice has Pitch, Gain, Pan and Reverse parameters ("Slice 3 Pitch"), plus Fine (cents) and Formant (-12 to 12 semitones). Pitch resamples, so a slice pitched down also plays slower. `Chop Mode` (id 261, off by default) keeps the formants where the loop had them while the pitch moves, for vocal chops and pitched-down tags; Formant then moves them from there. Slice n's Fine is id `262 + 2(n-1)` and its Formant the id after. From id `390 + 4(n-1)` come its Attack and Release (ms; 0 follows the loop's own), Cut Group (0 to 16, 0 for none) and Stretch (0.25 to 4 times the length at the same pitch). With Cut Itself on (the default), a new slice fades the sounding one out over 5 ms. A slice in a cut group cuts only that group, whether or not Cut Itself is on, and is not cut by slices outside it. Every slice fades in over at least 1 ms and out over its last 1.5 ms, so slice edges do not click.
- `dump_slices` replaces the slicer channel's lane in a pattern with one note per slice: start and length are the slice's frames converted to ticks at the current tempo, key is base key + n, velocity 1. At the tempo the loop was made for, the pattern replays the loop. Slices past key 127 are left out. `shuffle` takes a seed and plays every slice once, back to back, in a random order; the same seed gives the same order.
- To put one slice in the playlist, as the editor's To playlist button does, call `place_audio_clip` with the loop file and the slice's length, then `set_clip_source` with the slice's start as `offset_frames`.
- Drum Pads has 16 pads. Each pad has Key (default 36 + pad index), Tune, Gain, Pan, Attack, Decay, Sustain, Release and Choke Group parameters ("Pad 4 Choke Group"). A pad that triggers fades out every sounding pad in its nonzero choke group over 5 ms; pads 3, 4 and 15 (the hi-hats of the default kit) share group 1. With One Shot on (the default), note-offs are ignored and samples play to their end. `load_drum_pad` sets a pad's sample: without `layer` it replaces every velocity layer; with `layer` 0 to 3 it replaces that layer or adds the next one. Velocity splits evenly between a pad's layers, softest first.
- Eight more built-in instruments are registry data like Prism. `openstudio.hexfm` (Hex FM) has six sine operators: each has Ratio (or Fixed with Fixed Freq), Fine (cents), Level (its share of the output), Velocity, Ring and its own ADSR ("Op 3 Attack"). The matrix parameter "Op 2 to Op 1" is how far operator 2 phase-modulates operator 1, and "Op 1 Feedback" is operator 1 modulating itself; an operator modulated by itself or a higher-numbered one hears that operator's previous sample. Ring blends the operator's output toward its output times its modulation input, so Ring 1 with no input is silent. A filter with its own envelope follows the mix. `openstudio.strand` (Strand) is a string model: Mode 0 plucks (a Karplus-Strong loop with Decay, Damping, Pick Position and Pick Hardness), Mode 1 bows (a two-segment waveguide with Bow Pressure, Speed, Attack and Release); Body Mix and Body Size add resonances. `openstudio.grain` (Grain Cloud) is a granular sampler: Root Key (MIDI) plays the sample at its own pitch, and Position, Position Spread, Scan, Grain Size, Density, Spray, Pitch, Pitch Spread, Reverse (the chance a grain plays backwards), Window and Stereo Spread shape the grains under an ADSR. With no sample set it plays the bundled `Lead - Soft [A3].wav`; `load_grain_sample` sets its sample, kept in the processor's saved state like the Sampler's. `openstudio.stepbass` (Step Bass) is a monophonic bass voice with a 16-step sequencer: with Sequencer on, holding a key plays the pattern transposed to that key, following the song position while the transport plays and running from the key press when it is stopped. Each step has Note (semitones from the held key), On, Accent and Slide parameters ("Step 5 Slide"); a slide step glides into the next step without retriggering. Step Rate, Length and Gate shape the pattern. With Sequencer off, notes play directly; overlapping notes slide and velocities from 0.8 are accented. `openstudio.thump` (Thump) is a mono 808 and sub voice with last-note priority: Body (a soft attack of up to 80 ms), Shape (sine to triangle), Drop and Drop Time (a pitch fall onto the note), Hold, Decay, Release, Glide with Glide Mode (Legato glides only between overlapping notes, Always into every note), Drive (dB, before the Tone low-pass) and a kick layer (Kick Level, Kick Punch, Kick Offset of 0 to 30 ms after the note, Kick Pitch in semitones). Its factory presets are under `Instruments/Thump/`. `openstudio.tines` (Tines) is a 16-voice electric piano: each key strikes a tine that rings with its tonebar. Tine is the mix between them (0 is all tonebar, round and long; 1 is all tine through the pickup), Bark is how hard the pickup is driven at full velocity (velocity squared scales it, so soft notes stay clean), Pickup moves it off the tine's centre for even harmonics, and Hammer sets the strike click. Bell and Bell Decay add the tine's second mode near the seventh harmonic. Velocity sets how much velocity changes the level; Decay is the ring time at middle C, halving every 20 keys up; Release and Release Noise (a damper thump) shape the note off. Drive (dB, clean at 0) and Tone (a low-pass) follow the voice sum, then Tremolo with Tremolo Rate and Tremolo Mode (Tremolo pulses both sides, Autopan swings between them) and Chorus (0 is off) with Chorus Rate. Its factory presets are under `Instruments/Tines/`. `openstudio.drawbar` (Drawbar) is a tonewheel organ with full polyphony: every key from 0 to 127 sounds, with no voice stealing, and one bank of 91 sine wheels (C1 up) is shared by every key, so two keys on the same wheel add instead of beating. The nine drawbars ("Drawbar 16'", "Drawbar 5 1/3'", "Drawbar 8'", "Drawbar 4'", "Drawbar 2 2/3'", "Drawbar 2'", "Drawbar 1 3/5'", "Drawbar 1 1/3'", "Drawbar 1'") run 0 to 8 in whole steps, each step 3 dB; pitches past either end of the bank fold back by an octave. Percussion (a toggle) is single-trigger: it strikes only when a key goes down with every other key up, so legato notes get none. Perc Harmonic picks Second (4') or Third (2 2/3'), Perc Decay Fast or Slow, Perc Volume Soft or Normal. Key Click adds a contact burst on press and release; Leakage bleeds a faint share of each sounding wheel into its neighbours. Vibrato picks the scanner: Off, V1 to V3 (pitch vibrato) or C1 to C3 (chorus: the vibrato mixed with the dry signal), at Vibrato Rate. Drive (dB, clean at 0) and Tone follow. Rotary (a toggle) splits at 800 Hz into a horn and a drum. Speed is the Slow/Fast switch, to automate or link to a pedal or mod wheel with `link_controller`; each rotor ramps between Horn Slow and Horn Fast (or Drum Slow and Drum Fast) with its own time constant, Horn Ramp or Drum Ramp, and slowing down takes 1.4 times as long. Balance sets horn against drum and Spread the angle between the two microphones. Its factory presets are under `Instruments/Drawbar/`. `openstudio.bellwood` (Bellwood) is modal mallet percussion with 24 voices: Model picks the body (`Wood Bar`, `Metal Bar`, `Free Bar`, `Bell`, `Tine`, `Glass`), Hardness the mallet (a shorter contact reaches higher modes), Position where it strikes, and Decay, Damping and Stretch how the eight modes ring. Resonator adds a tube that swells the fundamental, Motor a vibraphone wobble at Motor Rate. Striking a key that still rings adds to it. Sustain is a toggle that holds every body past its note off; link it to CC 64 with `link_controller` for a pedal. Its factory presets are under `Instruments/Bellwood/`.
- `openstudio.xenology` (Xenology) is a workstation-style synth, also registry data, so the generic instrument tools (`add_instrument_channel`, `get_processor_params`, `set_processor_param`, `load_preset`, `list_presets`) cover it with no tools of its own. Each note plays up to four partials, each a whole synth voice. Partial n's 45 parameters are named `"Pn Field"` and start at id `45(n-1)`: On, Wave, Wave Mod, Level, Pan, Coarse, Fine (cents), Key Low, Key High, Vel Low and Vel High (1 to 127; a partial sounds only for keys and velocities inside both ranges), Vel Sens, the pitch envelope (Pitch Depth in semitones, Pitch Attack, Pitch Decay, Pitch Release), the filter (Filter Type `Off`, `Low Pass`, `High Pass`, `Band Pass`, `Peak` or `Ladder`, Cutoff, Resonance, Key Follow, Filter Env and the Filter Attack to Filter Release ADSR), the Amp ADSR and two LFOs (`"P2 LFO 1 Rate"`: Shape, Rate, Sync, Fade, then the depths Pitch in semitones, Filter, Amp and Pan). Waves are Saw, Square (Wave Mod is the pulse width), Triangle, Sine, Super Saw (Wave Mod is the detune), the generated waves Tine, Bell, Organ, Strings, Choir, Brass, Pluck, Sine Body and Bass (each morphs from an attack to a body timbre; Wave Mod holds it brighter) and Noise (Wave Mod is the colour). The generated waves are built from formulas when first used; nothing is sampled or bundled. LFO Sync takes a note length and follows the transport tempo; `Off` uses Rate. `Structure 1-2` and `Structure 3-4` (ids 180 and 182) pair the partials: `Ring` multiplies the second by the first, `Cross FM` phase-modulates the second by the first and `Sync` restarts the second at each cycle of the first and raises it up to 24 semitones; the `Amount` after each sets how far. Then come Voice Mode (`Poly`, `Mono`, `Legato`), Portamento, Unison (1 to 4 copies per note), Unison Detune (cents), Analog Feel (slow per-voice drift), Level, Macro 1 to 4 and an eight-slot matrix (`"Mod 3 Source"`, Target, Destination, Amount): sources are the macros, velocity and key, targets all partials or one, destinations Level, Pitch, Cutoff, Resonance, Pan, Wave Mod and Filter Env. `FX Type` (id 226) picks one multi-effect (`Chorus`, `Phaser`, `Flanger`, `Rotary`, `Overdrive`, `Bitcrush`, `Tape Echo`, `Stereo Delay`, `Lo-Fi`), driven by FX Rate, Depth, Feedback, Tone, Time and Mix; Chorus Send and Reverb Send follow it. Choice parameters take their labels as values. Its 28 factory presets are under `Instruments/Xenology/`, tagged for trap, plugg, jerk, rage, pluggnb and rnb.
- `openstudio.wavetable` (Wavetable) is a two-oscillator wavetable synth, also registry data, so the generic instrument tools cover it with no tools of its own. `"Osc 1 Field"` and `"Osc 2 Field"` (ids 0 to 23): On, Table, Position (0 to 1 morphs through the table's 16 frames), Octave, Semi, Fine (cents), Unison (1 to 8 copies), Detune (cents, the spread between the outer copies), Spread (stereo), Level, Pan and Random Phase. Tables are `Basic Shapes`, `Saw to Square`, `Pulse Width`, `Vowels`, `Harmonic Sweep`, `Digital Steps`, `Hard Sync`, `Wavefold`, `Drawbars` and `Comb Sweep`, all generated from formulas and band-limited per octave. Then Sub Level, Sub Octave, Sub Shape, Noise Level, Noise Color; the filter (Filter Mode `Low Pass`, `High Pass` or `Band Pass`, Filter Slope `12 dB` or `24 dB`, Cutoff, Resonance, Drive, Key Track and Env Amount, which follows Env 2); the `Amp` and `Env 2` ADSRs; `LFO 1` and `LFO 2` (Shape `Sine`, `Triangle`, `Saw`, `Square` or `Random`, Rate, Sync as a note length that follows the transport tempo, Retrigger); an eight-slot matrix (`"Mod 3 Source"`, Destination, Amount from -1 to 1): sources Env 1, Env 2, LFO 1, LFO 2, Velocity, Key and Random (per note), destinations each oscillator's Position, Pitch, Level and Detune, Pitch, Sub Level, Noise Level, Cutoff, Resonance, Drive, Amp and Pan; and Voice Mode (`Poly`, `Mono`, `Legato`), Glide, Polyphony, Velocity and Level. Choice parameters take their labels as values. Ids 81 to 101 were added later: per oscillator Imported, Warp Mode (`Off`, `Bend +`, `Bend -`, `Sync`, `Mirror` or `FM`, which reads the other oscillator), Warp and Blend; Filter 2 (On, then the same fields as the first) with Filter Routing (`Serial` or `Parallel`); and the `Env 3` ADSR. The matrix gained the source Env 3 and the destinations Osc 1 Warp, Osc 2 Warp, Cutoff 2 and Resonance 2. Its 18 factory presets are under `Instruments/Wavetable/`. To play a WAV as a table use `set_channel` with setting `prism_wavetable`, as for Prism: oscillator `a` is Osc 1 and `b` is Osc 2, and setting a file also turns that oscillator's Imported on. The setting kept its name so the wire format did not change.
- In live mode `load_slicer_loop` decodes and slices the file on the app's main thread before the edit; a long loop stalls the UI for that time. The audio thread never decodes.
- Colors are `#rrggbb` strings.
- Every response returns the ids a command created. Clients chain calls with them.
- Every editing tool's result also carries `state`: the resulting state of what it changed, so the client needs no follow-up query. See "Readback" in section 10.
- Processor parameters use plain units. `get_processor_params` lists each parameter's id and range with its current value, so the client never guesses. Choice and on/off parameters also list `choices`, their labels in value order from `min`. Numeric parameters with a unit list `unit`: `db`, `hz`, `ms`, `semitones` or `percent`. Percent values are 0 to 1 fractions (0.6 shows as 60%); bare numbers and choices have no `unit`. `set_processor_param` takes a label in place of a number (`"sine"`, `"On"`, any case) and sets the matching index; the MCP server looks the label up with `get_processor_params`, so the wire command still carries a number. `batch` commands take numbers only.
- A sampler channel (`add_sampler_channel`) plays its file without a processor. With `owner` set to it, `get_processor_params` lists the `openstudio.sampler` parameters it would have: root key from the channel, Sustain and Level at full, the rest at defaults. The first `set_processor_param` on it turns it into an `openstudio.sampler` instrument channel playing the same file, in the same undo step. A sampler channel without a sample has no parameters.
- Built-in processors are registry data, so `list_processors` and `get_processor_params` pick up new ones with no tool changes. The `openstudio.prism` wavetable synth has 370 parameters: three scanning oscillators with warp and unison, sub, noise, two filters with per-source routing, four envelopes with hold and curves, eight LFOs (tempo sync reads the transport), eight macros, a 16-row modulation matrix, voicing and a ten-effect rack. Ids 143 to 369 were appended for the flagship engine: oscillator C (143 to 160), macros (161 to 168), LFOs 5 to 8 (169 to 188), LFO extras (189 to 228), matrix rows 9 to 16 (229 to 252), row extras (253 to 300), envelope holds and curves (301 to 316), routes (317 to 321), sub and noise extras (322 to 325), filter extras (326 to 331), voicing (332 to 335), Hyper, Flanger, Phaser, Compressor, EQ and FX Filter (336 to 366), `Distortion Mode` (367), `Mod Wheel` (368) and `Aftertouch` (369). `docs/plugins.md` describes what each block does. They are ordinary parameters, so `get_processor_params` and `set_processor_param` reach them with no new tools; look ids up by name. Ids 136 and 137 are `A Detune Curve` and `B Detune Curve` (0 Linear up to the detune range, 1 Exponential and 2 Supersaw up to twice it with the inner voices packed near the centre). Ids 141 and 142 are `A Detune Range (cents)` and `B Detune Range (cents)`, 0 to 200 cents at full detune, default 100 (the old fixed range). `A Blend` sets the centre voice against the sides. LFO shapes are Sine, Triangle, Saw Up, Saw Down, Square, Random (sample and hold), Smooth Random, Steps 4, Steps 8, then the gates Gate 50%, Gate 25%, Trance 1, Trance 2 and Trance 3: 16 steps per cycle that read 0 while open and -1 while closed, so a gate routed to `Amp` at amount 1 chops the sound (a trance gate is a gate shape with `Sync` on, `Division` 1/1 and `Retrigger` on). Divisions run 1/64 to 4/1 with triplets and dotted values; the newer ones (1/64, 1/32T, 1/32D, 1/16T, 1/16D, 1/2T, 1/2D, 1/1T, 1/1D) come after 4/1 in value order, so saved values keep their meaning. `Retrigger` restarts the LFO at each note. Ids 138 to 140 are the pitch envelope, shared with Tri Osc (ids 38 to 40 there): `Pitch Env Amount` (-48 to +48 semitones, 0 is off), `Pitch Env Decay` (1 to 2000 ms, the time back to the note) and `Pitch Env Curve` (0 a straight fall, 1 the steepest). A digicore "zap" pluck is about +24 to +36 semitones over 20 to 60 ms. Its choice parameters, such as tables and warp modes, take the label index or the label itself as the value. Each oscillator can import its own wavetable file: `set_channel` with setting `prism_wavetable`, value `{"oscillator": "a" | "b" | "both", "file": absolute library path | null}` (oscillator C's `Imported` table plays A's file). A file is cut into frames of 2048 samples (Serum's layout, up to 256 frames); a file shorter than one frame is one cycle, resampled to fit. Each frame is normalized and band-limited like the built-in tables. Loading a file also selects that oscillator's `Imported` table (value 10); null clears the file, and its `Imported` table then plays the first built-in. The command decodes the file first, so an unreadable file or a path outside the library folders fails with the reason. The project keeps the path (a `pack:/` reference inside the packs folder); if the file goes missing later, the project still loads and that oscillator plays the first built-in table. `project_snapshot` lists the file names of A and B under the channel's `source.layers`, null for none.
- Sample paths are absolute paths to audio files (wav, aiff, flac, mp3, ogg). Clients get them from the library tools.

## 4. MCP tools

The MCP server exposes one tool per row. Tool input schemas come from `command_schema()` and the other schema functions, narrowed to the variant. "Live" marks tools that fail with `live_only` in headless mode.

### Session and project

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `status` | Mode, file, unsaved changes, undo depth | `RequestPayload::Status` |
| `new_project` | Start a new project from the default template | `SessionCommand::New` |
| `open_project` | Open a `.osp` file | `SessionCommand::Open` |
| `save_project` | Save to the current file or a new path | `SessionCommand::Save` |
| `project_info` | Tempo, swing, time signature, tick sizes, counts | `Query::Info` |
| `project_snapshot` | Compact summary of channels, patterns, clips, mixer, automation | `Query::Snapshot` |
| `pattern_stats` | Groove density: hits per bar, velocity, stacked hits and common steps per pattern and lane, and what plays in each song section | `Query::PatternStats` |
| `undo` | Undo one step | `SessionCommand::Undo` |
| `redo` | Redo one step | `SessionCommand::Redo` |
| `render_wav` | Render the song, a stretch or one pattern to WAV (16, 24 or 32-bit float), FLAC, MP3 or Ogg, at 8000 Hz or above, with a leave, cut or wrap tail, dither, and normalize or a loudness target; reports BS.1770 loudness and true peak | `SessionCommand::Render` |
| `render_stems` | Render the master and one file per mixer track into a folder, with the same settings; every stem takes the master's level gain | `SessionCommand::RenderStems` |
| `render_report` | Peak and loudness per song section, for the master and every mixer track | `Query::PatternStats` for the sections, then `SessionCommand::RenderStems` into a temp folder |
| `consolidate_clips` | Render clips to a WAV and swap them for one audio clip, one undo step | `SessionCommand::Consolidate` |
| `bounce_pattern` | Render a pattern to a WAV and place it as an audio clip, keeping the pattern, one undo step | `SessionCommand::BouncePattern` |
| `analyze_audio` | Tempo, key, loudness, onsets and segments with pitch and level of a file, clip or channel sample | `SessionCommand::AnalyzeAudio` |
| `chop_audio` | Cut audio into a Loop Slicer channel with per-slice settings, one undo step | `SessionCommand::ChopAudio` |
| `resample` | Render a range of the song, a mixer track or a channel to a WAV and place it, or put it in its source's place, one undo step | `SessionCommand::Resample` |
| `edit_audio_file` | Apply audio editor operations to a sample and save the result as a new WAV, optionally placing it on the playlist or pointing a clip or sampler at it | `SessionCommand::EditAudioFile` |
| `edit_pitch` | Find the notes sung in an audio clip or file, move, tune, stretch, split or join them, and list them (`detect`), render them to a new WAV (`render`) or write them to a pattern (`to_midi`) | `SessionCommand::EditPitch` |
| `apply_batch` | Run several commands as one undo step, all or nothing; at most 10,000 commands | `RequestPayload::Batch` |
| `export_package` | Write the project and every sample, impulse and patch file it uses to one `.zip` with relative paths | `SessionCommand::ExportPackage` |
| `open_package` | Unpack a `.zip` package into a new or empty folder and open its project | `SessionCommand::OpenPackage` |
| `import_flp` | Read an FL Studio `.flp` into a new, untitled project, with warnings for what did not carry over | `SessionCommand::ImportFlp` |
| `new_from_template` | Replace the project with an untitled one from a built-in or user template | `SessionCommand::NewFromTemplate` |
| `save_template` | Save the project as a user template | `SessionCommand::SaveTemplate` |
| `list_templates` | Built-in template ids and names, and user template names | `SessionCommand::ListTemplates` |

`export_package` is FL's File > Export > Zipped loop package. It collects every file the project points at: the sample list (sampler channels and audio clips), and the paths built-in processors keep in their blobs (Sampler, Prism and Wavetable tables, Slicer loop, Drum pads, convolver impulse, Atlas SFZ or SF2 patch). Audio goes to `samples/`, impulses to `impulses/` and patches to `patches/`; an SFZ patch gets its own folder with its samples in their original layout, so its relative sample paths still work. One file used twice is stored once; two files with one name become `kick.wav` and `kick (2).wav`. The project file inside, named after the zip, points at these entries with relative paths, and `load_project` resolves relative blob paths against the project folder, so the unpacked folder also opens with `open_project`. Missing files keep their old path and are listed in `missing`. `pack:/` references to the installed sounds stay as they are. Hosted plugin state is opaque, so files a hosted plugin loads are not bundled.

`open_package` unpacks into `dir`, or into a folder named after the zip beside it, and then opens the project like `open_project`. The folder must be missing or empty.

`import_flp` reads an FL Studio project (absolute `.flp` path, which may be outside the library folders) into a new, untitled project; save it with `save_project` and a `.osp` path. It replies with `channels`, `patterns`, `clips`, `missing_samples` and `warnings`, one line for each plugin replaced or kept as a silent `flp:<name>` placeholder and for each thing dropped. An FL factory drum sample that is not on this computer plays a bundled stand-in of the same kind: it is not in `missing_samples`, and its warning names the stand-in. Like `new_from_template` it takes `discard_unsaved` and fails without it when there are unsaved changes. In live mode the app opens the result untitled, as File > Open of a `.flp` does. What maps is in [flp-import.md](flp-import.md).

Templates: the built-ins (`empty`, `basic`, `trap`, `house`, `hip_hop`) are built in code from built-in processors, so they always match the current project format. `empty` has no channels and no patterns; it keeps the 16 empty playlist tracks, since they are the rows clips are placed on (delete them with `delete_playlist_track` if wanted). Trap, house and hip hop have a Drum Synth and a bass synth on inserts 1 and 2 with their effects, a one-bar beat in pattern 1 looped over four bars, and EQ plus limiter on the master. User templates are `.osp` files in the `templates` folder of the config directory, named by file stem. `save_template` writes a copy there and leaves the project's own file and unsaved state alone. `open_package` fails with `unavailable` when the project has unsaved changes, like `open_project`. `new_project` and `new_from_template` take `discard_unsaved` (default false): without it they fail the same way, and the error names the flag; with it they drop the changes. Both work in live mode, where they replace the app's project with an untitled one. In the app the same steps are File > New from template, File > Save as template, File > Open zipped project and File > Export > Zipped loop package.

### Song

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `set_tempo` | Set beats per minute | `Command::SetTempo` |
| `set_time_signature` | Set beats per bar and beat unit | `Command::SetTimeSignature` |
| `set_swing` | Set the global channel rack swing, 0 to 1 | `Command::SetSwing` |
| `set_mpe` | Set how MIDI input reads MPE controllers: `mode` (`auto`, `off`, `lower`, `upper`), `members`, `bend_range`; fields left out keep their value | `Command::SetMpe` |

### Channels

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `add_sampler_channel` | Add a channel that plays a library sample | `Command::AddSamplerChannel` |
| `add_instrument_channel` | Add a channel played by a synth or other instrument, optionally starting from a `preset` (factory id or file) | `Command::AddInstrumentChannel` |
| `add_layer_channel` | Add a layer channel that plays each note on its child channels | `Command::AddLayerChannel` |
| `set_channel` | Change name, color, volume, pan, mute, mixer insert, sample, root key, an Atlas layer's patch, the voice rules (cut, cut by, cut itself, mono, porta, slide, time shift, arpeggiator), the note target, a layer's children, the channel button icon, the mute lock (`mute_locked`, which rack solos skip), the loop length (`loop_steps`, 1 to 512, null follows the pattern; or `loop_bars`, `loop_beats`) or the rack filter group (`group`, up to 32 characters, null or blank is unsorted) | `Command::SetChannel` |
| `delete_channel` | Delete a channel with its notes and audio clips | `Command::DeleteChannel` |
| `clone_channel` | Clone a channel with its notes, right below it | `Command::CloneChannel` |
| `move_channel` | Move a channel to another rack position | `Command::MoveChannel` |
| `assign_free_mixer_track` | Route a channel to the lowest unused mixer insert | `Command::AssignFreeMixerTrack` |

Atlas (`openstudio.atlas`) is the built-in multisample instrument. It has four layers, and each plays one patch: an SFZ or SF2 file from the library, or a built-in patch (`Glass Keys`, `Soft Pad`, `Round Bass`, `Nylon Pluck`, `Drawbar Organ`, `Music Box`, `Tine EP`, `Tubular Bell`, `Air Choir`, `Breath Flute`). The built-ins are original sounds generated in memory when first used; nothing is bundled or fetched. A new Atlas plays `Glass Keys` on layer 0. Set a layer with `set_channel` and setting `atlas_layer`, value `{"layer": 0-3, "patch": {"kind": "builtin", "name": ...} | {"kind": "file", "path": ..., "preset": n} | null}`. `preset` picks the SF2 preset in file order and defaults to 0. The command checks the patch before it changes anything: the path must be in a library folder, an SFZ must parse and every sample it names must exist, and an SF2 must have the preset. `project_snapshot` lists each layer's patch under the channel's `source.layers`. Per-layer volume, pan, transpose, tune, key range, envelope, ADSR and filter, plus voice mode, glide, polyphony and the chorus, delay and reverb, are parameters for `get_processor_params` and `set_processor_param`. A layer whose envelope is `Patch` uses each region's own envelope (SFZ `ampeg_*`, the SF2 volume envelope, or the built-in's); `Layer` uses the layer ADSR for every region. SFZ support covers `sample`, `lokey`/`hikey`/`key`/`pitch_keycenter`, `lovel`/`hivel`, `loop_mode`/`loop_start`/`loop_end`, `offset`/`end`, `ampeg_*`, `tune`/`transpose`/`volume`/`pan`, `pitch_keytrack`, `seq_length`/`seq_position`, `group`/`off_by`, `default_path` and `#define`. `#include`, release triggers and other opcodes are ignored. SF2 modulators are ignored.

Channel voice rules follow FL's channel settings Misc and Arp tabs and work on sampler and instrument channels. Each is one `set_channel` setting:

- `cut` and `cut_by` (0 to 99, 0 is none): a note on a channel with `cut` N releases every channel whose `cut_by` is N, sampler voices and instrument notes alike. Give an open and a closed hi-hat both `cut` 1 and `cut_by` 1 and each chokes the other. Audio clips are never cut.
- `cut_itself` (bool, FL's Cut itself): each note silences the channel's earlier notes, so an 808 or a long sample never overlaps itself. On puts `cut` and `cut_by` on the lowest group no other channel uses, or keeps a group the two already share; it fails with `invalid_argument` when all 99 groups are taken. Off sets both to 0 when they match and changes nothing otherwise. Channel summaries report `voice.cut_itself`.
- `mono` (bool): a new note releases the channel's sounding notes first. Instruments get a note off before the next note on.
- `porta` (bool) and `slide_ms` (0 to 5000, default 100): each new note on a sampler channel glides in pitch from the previous key, and so does each note on a Thump or Synth channel, which read the glide from the note event. Other instruments get no engine glide (a pitch bend only reaches 2 semitones); use the instrument's own glide parameter.
- `swing_mix` (0 to 1, default 1): the share of the global swing the channel's notes follow. 0 keeps the channel straight under a swung rack.
- `time_shift` (0 to 1, default 0): how late the channel's notes play, as a share of a step (FL's channel Time Shift). It applies after swing, to pattern notes only, and never moves a note past the end of its pattern. On a layer each child uses its own.
- `arp`: `{"direction": "off"|"up"|"down"|"up_down"|"sticky"|"random", "range": 1-4, "time_ticks": 3-384, "gate": 0.05-1, "repeat": 1-16, "chord": "off"|"major"|"minor"|"major7"|"minor7"|"power"}`. Fields left out keep their value. `up_down` plays the top and bottom keys once per turn, `sticky` twice. `range` adds octaves above, `time_ticks` is the step length (24 is one sixteenth) and follows the tempo, `gate` is the share of a step each note sounds, `repeat` plays each key that many times, and `chord` builds a chord on each held key. The arpeggio runs in the engine on the notes of patterns, in playback and renders; live keyboard notes are not arpeggiated.
- `note_target` (a mixer track index, or null; instrument channels only): the channel's notes, from patterns and from a live keyboard, also go to the note-reading effects on that mixer track, like FL's channel MIDI out into Pitcher. Today the pitch corrector reads them when its `Target` is `MIDI`, and the vocoder when its `Carrier source` is `MIDI` (id 12, value 2): its carrier plays them, up to eight voices; and Reelcut reads them to switch patterns. The notes arrive on their own frames inside each block. The channel's instrument still plays them; mute the channel to hear only the corrected voice (a muted instrument still forwards its notes). Moving or clearing the target, or removing the instrument, sends all notes off to the old track. Setting it on a sampler or layer channel fails with `invalid_argument`. Channel summaries report `voice.note_target`.

`project_snapshot` shows a channel's rules under `voice` once any differs from its default.

A layer channel (`add_layer_channel`, FL's Layer) plays each note on its `children` and makes no sound of its own. Children are existing channels that are not layers; change them with `set_channel` and setting `layer_children`. Each child keeps its own voice rules, so a layer of an arpeggiated channel and a mono bass plays both. A layer has no voice rules of its own: setting `cut`, `cut_by`, `cut_itself`, `mono`, `porta`, `slide_ms`, `swing_mix`, `time_shift` or `arp` on it fails with `invalid_argument`. Ids of children deleted later are skipped. Live notes on a layer reach its children too. `project_snapshot` shows a layer as `source: {"type": "layer", "children": [...]}`. Random and crossfade layering are not supported.

Built-in instruments are registry data, so `list_processors` and `get_processor_params` pick up new ones with no tool change. Stack (`openstudio.stack`) has about 150 parameters with group prefixes in their names ("Osc 2", "Filter 1", "Env 3", "Mod 5", "Arp", "Reverb"); look ids up by name, since they are positions and only grow. `Unison Voices` stacks up to 8 copies of each note (16 voice slots are shared, so 8 copies leave room for 2 notes). The supersaw group at the end of the list holds `Hyper Curve` (0 Classic, up to 1 semitone; 1 Wide, up to 2 semitones with uneven spacing), `Unison Mix` (0.5 plays every copy at full level, lower keeps the centre copies, higher the outer ones), `Unison Drift` (a slow random pitch wander per voice, up to 6 cents) and `Random Phase` (scatters every oscillator's start phase). Stereo spread is `Unison Width` and the per-oscillator `Hyper Spread`. Its arpeggiator and synced LFOs follow the song tempo and position, so a headless `render_wav` of a pattern with a held chord and "Arp On" set plays the arpeggio in time.

### Patterns and notes

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `create_pattern` | Create an empty pattern, at the end or at `index` | `Command::CreatePattern` |
| `move_pattern` | Move a pattern to another list position | `Command::MovePattern` |
| `set_pattern` | Rename, recolor or set the length in steps | `Command::SetPattern` |
| `transpose_pattern` | Move every note of a pattern by semitones, like the picker's Transpose; keys are held inside 0 to 127 | `Command::TransposePattern` |
| `delete_pattern` | Delete a pattern with its clips | `Command::DeletePattern` |
| `select_pattern` | Show a pattern in the channel rack and piano roll (live) | `LiveCommand::SelectPattern` |
| `set_steps` | Turn step sequencer steps on or off | `Command::SetSteps` |
| `fill_steps` | Replace a lane's steps with one every N steps from step `offset` (default 0, below N). `key` picks the note they play (default the lane's key, else the sampler root or 60) and only steps on it are replaced, so one Drum Synth channel holds kick (36), snare (38) and hat (42) lanes. `set_channel` `root_key` is for samplers only | `Command::FillSteps` |
| `transform_steps` | Shift (`{kind: shift, by}`), reverse (`{kind: reverse}`) or randomize (`{kind: randomize, seed, density, velocity}`) a lane's steps on `key`, inside the channel's `loop_steps` or the pattern. Randomize is seeded: one seed always draws the same steps. Piano roll notes stay | `Command::TransformSteps` |
| `rename_channel_group` | Rename a rack filter group on every channel in it, or delete it with `name` null. An unknown group fails and lists the groups in use | `Command::RenameChannelGroup` |
| `write_notes` | Add piano roll notes or replace a lane | `Command::WriteNotes` |
| `clear_notes` | Delete all notes, a time range or notes by id | `Command::ClearNotes` |
| `transform_notes` | Run a piano roll tool on a lane as one undo step: `quantize` (start, end, length or both, with strength and swing), `humanize` (timing, velocity, pan and fine pitch, seeded), `chop` (by grid or a cycled pattern of lengths), `glue`, `strum` (time, tension curve, velocity curve, up or down), `arpeggiate` (step, gate, direction, octaves), `legato`, `flip` (time or pitch), `snap_to_scale` and `limit` (keys folded into a range by octaves, velocities clamped). `selection` picks notes; `where` narrows them by key range, velocity range or odd and even starts, the MCP form of the piano roll's select tools | `Command::TransformNotes` |
| `get_pattern` | Every note of a pattern | `Query::Pattern` |

### Sample kits

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `load_slicer_loop` | Load a loop into a Loop Slicer and slice it by transients, grid, beats, markers, syllables or ranges; also recuts the loaded loop | `Command::LoadSlicerLoop` |
| `chop_pattern` | Replace a slicer lane with chops in order, in a sequence or from a seed, with rolls and pitches | `Command::ChopPattern` |
| `dump_slices` | Replace a slicer lane with one note per slice, replaying the loop or shuffling it | `Command::DumpSlices` |
| `load_drum_pad` | Set a Drum Pads pad's sample or one velocity layer | `Command::LoadDrumPad` |
| `load_grain_sample` | Set the sample a Grain Cloud channel sprays grains from | `Command::LoadGrainSample` |

Kits save and load as processor presets in the app (the preset holds the sample paths and every pad parameter). `load_preset` loads one over MCP (see Presets below).

### Presets

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `list_presets` | Factory presets filtered by processor, role, genre and text; with a role, ranked best first plus the role's insert chain recipe. `source` (`factory`, `user`, `all`) adds the user's saved presets by path with their tags; `favourites` keeps starred ones and `tag` filters by tag | Answered in the MCP server from `studio_plugin` tables and the user preset folder; no request |
| `load_preset` | Replace an instrument channel's or effect slot's state with a factory preset or a user `.ospreset` file for the same processor | `Command::LoadPreset` |
| `save_preset` | Save a channel's or slot's current state as a user preset with a name and tags | `SessionCommand::SavePreset` |
| `edit_preset` | Rename or delete a user preset, or star or unstar any preset | `SessionCommand::EditPreset` |
| `randomize_processor` | Randomize a built-in processor's parameters, `subtle` or `wild`, with an optional seed | `Command::RandomizeProcessor` |
| `set_plugin_sandbox` | Run a CLAP, VST3 or Audio Unit plugin in its own process (`true`), in the app (`false`), or by the app default (omitted) | `Command::SetPluginSandbox` |

User presets live in `presets/<processor>/` inside the config folder, the same folder the plugin editor's preset browser saves to, and a saved preset keeps its tags in the file (`tags`, absent in older files). Favourites are a list of keys in `presets/favourites.json` beside them: `factory:<id>` for a factory preset and `user:<processor folder>/<name>` for a user one. A rename moves the star with the file and a delete drops it. Rename and delete refuse files outside the user folder, so factory presets stay read-only. In live mode `save_preset` asks a hosted plugin for its state first, as the editor's own save does.

`set_plugin_sandbox` is saved in the project and is one undo step. A built-in processor fails with `invalid_argument`. The effect summary and the instrument channel source report the choice as `sandbox`; it is absent while the plugin follows the app default. It works in headless mode too: `featherdaw-mcp` starts itself again as the helper process for the render. Headless mode reads the app default from `settings.json`. Windows keeps the choice in the project but runs every plugin in the app. A render in which a sandboxed plugin crashes fails and leaves no file. See "Sandbox" in `docs/plugins.md`.

`randomize_processor` needs a built-in's parameter ranges, so a hosted plugin fails with `invalid_argument`. `subtle` moves each continuous knob up to a tenth of its travel and now and then steps a stepped one; choices and switches stay. `wild` picks any value, but parameters named feedback, resonance or Q stay below 80% of their travel so they cannot run away. Both skip parameters whose name has the word gain, output, out, volume, vol, level, master, makeup, trim or ceiling, so a randomize never makes the sound much louder. The same seed gives the same result in live and headless mode.

The editor's A/B compare slots are not exposed. They hold two unsaved states of one open editor for listening back and forth, and an agent gets the same result by reading `get_processor_params`, changing parameters and loading a saved preset again.

A channel made by `add_instrument_channel` plays default parameters, which rarely suit a song. Pick a sound with `list_presets`, then pass it as `preset` to `add_instrument_channel` or load it later with `load_preset`. Both take the same `PresetSpec`: a factory id string, `{"kind": "factory", "id": ...}` or `{"kind": "file", "path": ...}`; a bare string is shorthand for the factory form. A factory id is the preset's folder and name, such as `Instruments/Synth/Clean Sine Sub`; ids are stable. A preset for another processor fails with `invalid_argument`, and the message lists the factory ids that fit the target. `load_preset` is one undo step and reads back the owner's parameters. A file path must be absolute and end in `.ospreset`; it may be outside the library folders, like a MIDI file.

Every factory instrument preset carries a palette row (`crates/plugin/src/preset/palette/config.rs`): a role (`kick`, `snare`, `clap`, `hat`, `perc`, `sub_bass`, `bass`, `pad`, `keys`, `pluck`, `lead`, `arp`, `bell`, `stab`, `fx`), the genres it suits (`lofi`, `trap`, `house`, `techno`, `drill`, `pop`, `cinematic`, `ambient`, `rnb`, `dnb`, `jerk`, `plugg`, `pluggnb`, `rage`, `jersey_club`, `uk_jerk`, matching the song planner), a brightness from 0 (dark) to 1 (bright) and, for kit instruments, the `key` that plays the role (Drum Synth kits are tuned per part: 38 snare, 39 clap, 42 closed hat, 46 open hat; Bass Drum presets sound right on 36). `list_presets` with a `role` ranks by genre match first, then by closeness to `brightness`, and returns `fx_chain`: the role's recommended insert effects as `{processor, params: {name: value}}`, in chain order. Apply it with `add_effect` per step and `set_processor_param` per parameter, looking ids up by name with `get_processor_params`. In Rust, `studio_plugin::palette(role, genre_hint, brightness)` returns the same ranking and `fx_recipe(role)` the chain. The role-tagged bank (`crates/plugin/src/preset/bank.rs`) keeps single-note peaks under -3 dBFS, so stacked parts leave the master headroom. The underground bank adds presets for jerk, plugg, pluggnb and rage: a rompler set for Atlas under `Instruments/Atlas/` (`crates/plugin/src/preset/atlas.rs`: bells, music box, tine EP, organ, choir, strings, poly saw, pizzicato, flute and bass, each layer playing a built-in patch, so no library is needed) and synth presets for Stack, Prism and Hex FM (`crates/plugin/src/preset/underground.rs`). Fifteen more Prism presets for rage live in `crates/plugin/src/preset/prism_rage.rs`: supersaw and detuned hyper leads, distorted portamento leads with legato glide, bright and zap plucks, a bell pluck and a bell lead, chords with a 30 ms release that a Shift step gate cuts cleanly, a stack gated on 1/16 by its own LFO, pitch-bend stabs and dark buzzy leads. Each is tagged rage first and trap second, under `lead`, `pluck`, `stab` or `arp`. Every one peaks between -30 and -3 dBFS on one note, and jerk, plugg and rage each have at least three presets for `lead`, `bell`, `keys`, `pad`, `pluck` and `bass`. Loading an Atlas preset also sets its layer patches, which `project_snapshot` shows under `source.layers`. Fifteen more Prism presets for jerk, plugg and pluggnb live in `crates/plugin/src/preset/prism_jerk.rs`: glassy sine, square, flute, whistle and vowel leads, music-box and snow-globe bells, a sugar-glass pluck, two chiptune arps, two airy detuned pads and three dreamy keys (`Instruments/Prism/Halo Sine Lead` to `Instruments/Prism/Wobble Tape Keys`). Each peaks between -30 and -3 dBFS on C4, and a render test checks its attack, sustain and brightness against its role. The genre pack (`crates/plugin/src/preset/genre_pack.rs`) adds three to six presets led by each of the 16 genres, on Thump, Stack, Hex FM and Bass Drum, named after their genre (such as `Instruments/Thump/Drill Slide 808`, `Instruments/Stack/DnB Reese Bass` and `Instruments/Bass Drum/Jersey Club Kick`). Its render test plays each on three keys across its role's range and checks a peak between -30 and -6 dBFS, no DC, no non-finite or denormal samples, and silence within 5 s of the release (12 s for three drones). Four Shift presets under `Effects/Shift/` turn on the step gate with patterns for chopped leads and pads (straight, 1/32 stutter, 1/16 triplet and swung); load one onto a Shift effect slot with `load_preset`. Floorline, Undertow and Grain Haze each ship three presets under `Effects/Floorline/`, `Effects/Undertow/` and `Effects/Grain Haze/` (`crates/plugin/src/preset/character.rs`), such as `Rage 808 Grit`, `Lofi Cassette` and `Plugg Shimmer Dust`. Effect presets made for a style take their genres from the palette's effect table (`EFFECT_GENRES`; `studio_plugin::genres_of(id)` covers instruments and effects), so `list_presets` with a `genre` and no role finds them and lists their `genres`. With a `genre`, `fx_chain` uses that genre's own chain for the role where it has one (`GENRE_FX_RECIPES`; `studio_plugin::fx_recipe_for(role, genre)`), and the role's chain otherwise. Rage runs sub bass through hard Floorline drive, bass through the distortion's Thicken shape and leads through a shimmer plate; jerk and uk_jerk chop leads with the Shift step gate and jerk gives sub bass a gentle Floorline; plugg sends bells and keys (pluggnb keys too) through Undertow Submerge and a Cloud reverb, with a smeared delay on bells; lo-fi keys get Undertow Age and ambient pads a Grain Haze bed under a Cloud reverb. Drill gives sub bass a harder Floorline, uk_jerk the jerk sub chain, jersey_club kicks glue compression, techno kicks saturation and a small room, dnb bass the Thicken shape with glue, house keys an eighth echo, rnb keys glue before the plate, and cinematic pads a big space. `fx_recipe(role)` is unchanged, so `studio-reference` plans keep the role chains.

The Prism bass bank (`crates/plugin/src/preset/prism_bass.rs`) adds 15 Prism presets for trap, drill, rage and jerk: reese, growl, table-sweep, FM-warp and wobble basses and two mono subs with harmonics (roles `bass` and `sub_bass`), dark, vowel, drone and pulsing pads (`pad`), and an atmosphere, a riser, a downlifter impact and a glitch texture (`fx`). The basses keep every voice centred with no chorus or reverb, so their low end stays mono and most of their energy sits under 120 Hz, which suits layering with Thump's 808s. Their tests render each preset through a short phrase and check its peak, low end and stereo width, and that the riser rises, the impact falls and the pulses pulse.

Every factory instrument preset carries a palette row (`crates/plugin/src/preset/palette/config.rs`): a role (`kick`, `snare`, `clap`, `hat`, `perc`, `sub_bass`, `bass`, `pad`, `keys`, `pluck`, `lead`, `arp`, `bell`, `stab`, `fx`), the genres it suits (`lofi`, `trap`, `house`, `techno`, `drill`, `pop`, `cinematic`, `ambient`, `rnb`, `dnb`, `jerk`, `plugg`, `pluggnb`, `rage`, `jersey_club`, `uk_jerk`, matching the song planner), a brightness from 0 (dark) to 1 (bright) and, for kit instruments, the `key` that plays the role (Drum Synth kits are tuned per part: 38 snare, 39 clap, 42 closed hat, 46 open hat; Bass Drum presets sound right on 36). `list_presets` with a `role` ranks by genre match first, then by closeness to `brightness`, and returns `fx_chain`: the role's recommended insert effects as `{processor, params: {name: value}}`, in chain order. Apply it with `add_effect` per step and `set_processor_param` per parameter, looking ids up by name with `get_processor_params`. In Rust, `studio_plugin::palette(role, genre_hint, brightness)` returns the same ranking and `fx_recipe(role)` the chain. The role-tagged bank (`crates/plugin/src/preset/bank.rs`) keeps single-note peaks under -3 dBFS, so stacked parts leave the master headroom. The underground bank adds presets for jerk, plugg, pluggnb and rage: a rompler set for Atlas under `Instruments/Atlas/` (`crates/plugin/src/preset/atlas.rs`: bells, music box, tine EP, organ, choir, strings, poly saw, pizzicato, flute and bass, each layer playing a built-in patch, so no library is needed) and synth presets for Stack, Prism and Hex FM (`crates/plugin/src/preset/underground.rs`). Every one peaks between -30 and -3 dBFS on one note, and jerk, plugg and rage each have at least three presets for `lead`, `bell`, `keys`, `pad`, `pluck` and `bass`. Loading an Atlas preset also sets its layer patches, which `project_snapshot` shows under `source.layers`. Four Shift presets under `Effects/Shift/` turn on the step gate with patterns for chopped leads and pads (straight, 1/32 stutter, 1/16 triplet and swung); load one onto a Shift effect slot with `load_preset`. Floorline, Undertow and Grain Haze each ship three presets under `Effects/Floorline/`, `Effects/Undertow/` and `Effects/Grain Haze/`, and Dust Deck ships six under `Effects/Dust Deck/` (`crates/plugin/src/preset/character.rs`), such as `Rage 808 Grit`, `Lofi Cassette`, `Plugg Shimmer Dust` and `Dusty Vinyl`. Effect presets made for a style take their genres from the palette's effect table (`EFFECT_GENRES`; `studio_plugin::genres_of(id)` covers instruments and effects), so `list_presets` with a `genre` and no role finds them and lists their `genres`. With a `genre`, `fx_chain` uses that genre's own chain for the role where it has one (`GENRE_FX_RECIPES`; `studio_plugin::fx_recipe_for(role, genre)`), and the role's chain otherwise. Rage runs sub bass through hard Floorline drive, bass through the distortion's Thicken shape and leads through a shimmer plate; jerk and uk_jerk chop leads with the Shift step gate and jerk gives sub bass a gentle Floorline; plugg sends bells and keys (pluggnb keys too) through Undertow Submerge and a Cloud reverb, with a smeared delay on bells; lo-fi keys get Undertow Age, lo-fi plucks a worn Dust Deck with crackle, trap bells light Dust Deck tape, and ambient pads a Grain Haze bed under a Cloud reverb. `fx_recipe(role)` is unchanged, so `studio-reference` plans keep the role chains.

### Playlist

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `add_playlist_track` | Add a playlist track at the bottom, or at row `index` | `Command::AddPlaylistTrack` |
| `set_playlist_track` | Rename, recolor, mute, mute-lock (`mute_locked`, FL's Shift+click), set the header `icon`, group with the track above (`grouped`) or set the track mode of a track | `Command::SetPlaylistTrack` |
| `auto_name_playlist_track` | Name and color a track after its first clip, like the track menu's Auto name; no change on an empty track | `Command::AutoNamePlaylistTrack` |
| `solo_playlist_track` | Solo a track like Ctrl+clicking its mute switch: every other track without a mute lock mutes; on a soloed track it unmutes them all | `Command::SoloPlaylistTrack` |
| `place_pattern_clips` | Place pattern clips, many per call | `Command::PlacePatternClips` |
| `place_audio_clip` | Place an audio file; length defaults to the whole file | `Command::PlaceAudioClip` |
| `move_clips` | Move clips in time or to other tracks | `Command::MoveClips` |
| `resize_clips` | Set clip lengths; a pattern clip longer than its pattern repeats it | `Command::ResizeClips` |
| `chop_clips` | Cut clips on every bar, beat or step line, like the playlist clip menu's Chop; refuses when no clip crosses a line | `Command::ChopClips` |
| `delete_clips` | Delete clips | `Command::DeleteClips` |
| `clone_playlist_track` | Insert a copy of a track below it, with its settings and copies of its clips | `Command::ClonePlaylistTrack` |
| `delete_playlist_track` | Delete a track with its clips | `Command::DeletePlaylistTrack` |
| `make_clips_unique` | Copy the pattern, audio channel or envelope clips play, one copy per source | `Command::MakeClipsUnique` |
| `set_clip_source` | Point a clip at another source, or change its offset (slip edit) | `Command::SetClipSource` |
| `set_audio_clip_fades` | Set an audio clip's fade in, fade out and their curves | `Command::SetAudioClipFades` |
| `set_audio_clip_stretch` | Time stretch (ratio or fit to tempo, keeping the pitch or resampling), pitch shift (semitones and cents), varispeed and reverse an audio clip, declare its own tempo and follow the song tempo | `Command::SetAudioClipStretch` |
| `set_audio_clip_gain` | Set an audio clip's own gain in dB, -60 to 24 | `Command::SetAudioClipGain` |
| `set_clips_muted` | Mute or unmute clips of any kind | `Command::SetClipsMuted` |
| `fit_audio_clip_to_tempo` | Fit an audio clip to the song tempo from a given or detected source tempo | `Command::SetAudioClipStretch` after a local tempo detection |
| `add_time_marker` | Add a named marker to the playlist ruler | `Command::AddTimeMarker` |
| `set_time_marker` | Rename or move a marker, or set its `action`: `skip` jumps song playback to the next marker, `pause` stops playback on the marker, `none` clears it; `project_snapshot` lists each marker's action. Offline renders ignore actions. `signature` ("3/4", or "none" to clear) makes it a time signature marker: the playlist grid, bar numbers and snap follow that signature from the marker on, with a bar cut short by the marker counted whole. Pattern lengths, the metronome and MIDI export keep the song signature | `Command::SetTimeMarker` |
| `delete_time_marker` | Delete a marker | `Command::DeleteTimeMarker` |
| `set_loop_region` | Set the ruler time selection | `Command::SetLoopRegion` |
| `clear_loop_region` | Clear the ruler time selection | `Command::ClearLoopRegion` |

These mirror the playlist's clip menu (Make unique, Select source), the Slip tool, time markers (Alt+T), Ctrl+drag on the ruler and the track header menu (insert, delete, Track mode). `make_clips_unique` names copies like FL Studio does, as in "Pattern 1 #2", and returns each clip with its new source. `project_snapshot` lists `markers`, `loop_region` and each track's `mode`. The time selection is saved with the project. Song playback loops over it, as in FL Studio: at its end the playhead jumps back to its start. Renders ignore it unless their range is `loop_region`.

Audio clip settings mirror the playlist: dragging an audio clip's top corners sets its fades, dragging the handle in the middle of its top edge up or down sets its gain, Alt+drag on its body slips the content, and the clip menu has the stretch, pitch, gain and tempo entries. Fades are ticks with a curve each: `linear`, `equal_power`, `exponential`, `logarithmic` or `s_curve`. Audio clips that overlap on one track crossfade without a command: the earlier clip fades out and the later fades in over the overlap with an equal power curve, unless a longer fade is already set. Crossfades are worked out when the song is compiled and are not saved. `stretch` is `{mode: off}`, `{mode: ratio, ratio}` from 0.25 to 4, or `{mode: tempo, source_bpm}`, which fits a loop recorded at that tempo to the song tempo. `semitones` and `cents` shift the pitch by up to an octave either way without changing the length. With `varispeed` true the shift also changes the speed, as on a tape machine: +12 semitones plays twice as fast, an octave up, and the clip length follows unless `resize` is false. `reverse` plays the sample backwards; `offset` then counts from the end of the file. The clip menu has Varispeed and Reverse toggles in the stretch submenu. `stretch_mode` is `keep_pitch` (the default, a time stretch) or `resample`, which changes the speed instead, as on tape: a ratio of 2 plays twice as long and an octave down, and `semitones` still shift on top without changing the length. The clip menu's Resample toggle sets it. `set_audio_clip_gain` sets a clip gain in dB from -60 to 24, stored in hundredths of a dB and multiplied with the fades; the clip menu's Gain entries step it by 3 dB. `set_clips_muted` mutes clips of any kind; muted audio clips do not crossfade. `fit_audio_clip_to_tempo` sends a `{mode: tempo}` stretch. Without `source_bpm` the MCP server decodes the clip's file and detects its tempo from the onset envelope (`studio_analysis::loop_tempo`), folded by octaves toward the song tempo and nudged by up to 4% so the loop lasts whole bars. In live mode the detection reads the project from its saved file, so the project must be saved; pass `source_bpm` otherwise. The clip menu's Fit to tempo uses the same detection and falls back to the nearest whole number of bars at the song tempo when the audio has no steady beat. Stretch and pitch use a WSOLA time stretch computed off the audio thread when the song compiles and cached per sample and ratio; the first compile after a change to a long clip can take a moment. `project_snapshot` and the tools' results show these settings as a clip's `audio` field, left out when every setting is at its default. A tempo fit follows the song's base tempo, not tempo automation.

`source_bpm` declares the tempo a clip was recorded at and stays with the clip; `follow_tempo` true stretches it from that tempo to the song's, and false returns it to its original speed. Following without a known source tempo fails with `invalid_argument`. `fit_audio_clip_to_tempo` detects the tempo and follows it in one call. The clip menu's Detect tempo entry runs the same detector and only declares the result.

Clip edges do not click. A clip that starts partway into its audio with no fade in rises over 2 ms, the mirror of the 2 ms release at a clip's end, so two halves of a sliced clip sum to the original. A clip that starts at its sample's first frame keeps its attack, and one that outlasts its sample fades over the sample's last 2 ms. A clip that ends with its sample is not faded, so loops placed back to back stay seamless; add a fade out when such a file ends on a loud frame.

### Mixer and effects

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `set_mixer_track` | Change name, color, volume, pan, mute, solo, output route, phase invert, stereo swap, stereo separation, the FX master switch, record arm, audio input pair, input monitoring, dry/wet recording or the `icon` by the name (the channel icon set; `none` clears it) | `Command::SetMixerTrack` |
| `set_mixer_send` | Set or remove a post-fader send; `sidechain: true` makes it a sidechain send | `Command::SetMixerSend` |
| `get_mixer_track` | One track with the channels that feed it and its effects | `Query::MixerTrack` |
| `list_processors` | Built-in and hosted instruments and effects that can be added, with ids | `CatalogQuery::Processors` |
| `get_processor_params` | Parameters of a processor kind or of an existing slot or channel | `CatalogQuery::ProcessorParams`, `CatalogQuery::OwnerParams` |
| `add_effect` | Add an effect to a track's chain | `Command::AddEffect` |
| `remove_effect` | Remove an effect slot | `Command::RemoveEffect` |
| `set_effect` | Enable, bypass, set the wet mix or rename the slot | `Command::SetEffect` |
| `move_effect` | Move a slot to another position in its chain | `Command::MoveEffect` |
| `replace_effect` | Swap a slot's processor, keeping position, mix and enabled state | `Command::ReplaceEffect` |
| `unmute_all_mixer_tracks` | Unmute every track and end every solo | `Command::UnmuteAllMixerTracks` |
| `set_processor_param` | Set an instrument or effect parameter | `Command::SetProcessorParam` |
| `set_pitch_correction` | Set a pitch corrector's key, scale or custom notes, retune speed, humanize, formants, low latency, voice range, mix, target (`scale` or `midi`) and `no_note` fallback (`scale` or `pass_through`) by name, in one undo step | `RequestPayload::Batch` of `Command::SetProcessorParam` |
| `set_effect_impulse` | Load an impulse response file into a convolver slot and set its stretch | `Command::SetEffectImpulse` |
| `set_stutter_pattern` | Draw the volume and time curves of one Reelcut pattern | `Command::SetStutterPattern` |

A sidechain send is FL's "Sidechain to this track": it feeds the destination's sidechain input and adds nothing to its audio. Effects that declare a sidechain input read it; on the compressor and gate, set the `Sidechain` parameter (id 7) to 1 (External) with `set_processor_param`; on the ducker, set `Trigger` (id 0) to 1 (Sidechain). All sidechain sends into one track sum into a single key, and an External selector with no send hears silence. Sidechain sends count for loop checks, so `set_mixer_send` still rejects a route that would loop. Leaving `sidechain` out keeps an existing send's kind; a new send defaults to audio. `project_snapshot` and `get_mixer_track` list `sidechain_sends` apart from `sends`.

Shift (`openstudio.shift`) needs no tool of its own. Its time and volume envelopes are plain parameters: `Time Shape` (id 1) and `Volume Shape` (id 2) pick a preset, where value 0 is Custom and 1 is the neutral shape. Custom plays eight breakpoints per envelope: X, Y and Tension of time point n (1 to 8) are ids `16 + 3(n-1)` to `18 + 3(n-1)`, and volume points start at id 48 in the same layout. `Time Points` (10) and `Volume Points` (11) set how many are used. `get_processor_params` shows the selected preset's name in `display` and lists every preset name in `choices`.

The reverb (`openstudio.reverb`) and delay (`openstudio.delay`) need no tools of their own either. Reverb `Decay scale` (id 14, 1 to 5) multiplies `Decay`, for tails up to 100 s. `Shimmer` (15, 0 to 1) feeds a pitch-shifted copy of the tail back in, at the interval `Shimmer pitch` (16) picks: 0 is +12, 1 is +7, 2 is -12 semitones. `Mode` (17) is 0 for Classic, the comb reverb, or 1 for Cloud, a diffuse, always-drifting 16-line network for huge spaces. Delay `Smear` (id 14, 0 to 1) runs each repeat through a long all-pass chain, so the repeats blur into a pad. All four default to the old sound.

Shift's step gate is plain parameters too, so it also needs no tool. `Gate` (id 72) turns it on; it is off by default. `Gate Steps` (73) is 1 to 32, `Gate Rate` (74) picks the step length (0 `1/8`, 1 `1/16`, 2 `1/32`, 3 `1/8T`, 4 `1/16T`, 5 `1/32T`), `Gate Depth` (75) and `Gate Swing` (76) are 0 to 1. Step n (1 to 32) has `Step n On` at id `80 + 2(n-1)` and `Step n Level` (0 to 1) at `81 + 2(n-1)`. The pattern starts on beat 0 of the song and multiplies the volume envelope; the Attack and Release parameters smooth its edges. To make the gate follow a drum part, read the channel's steps with `get_pattern` and set the matching `Step n On` parameters. Swing delays every second step by up to half a step.

### Automation

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `create_automation` | Create an envelope and optionally place its clip, or give `pattern` for a pattern envelope that plays with the pattern. Without `points` it holds the target's current value for a bar | `Command::CreateAutomation` |
| `set_automation_points` | Replace an envelope's points and/or draw an LFO over a stretch of it | `Command::SetAutomationPoints` |
| `delete_automation` | Delete an envelope with its clips | `Command::DeleteAutomation` |
| `get_automation` | An envelope with its points | `Query::Automation` |

Targets are `channel_volume`, `channel_pan`, `channel_pitch` (`channel`), `mixer_volume`, `mixer_pan` (`track`), `send_level` (`track`, `to`), `effect_mix`, `effect_enabled` (`slot`), `processor_param` (`owner`, `param`) and `tempo`. A `send_level` envelope drives the level of an existing send (`set_mixer_send`) from 0 to 2 linear gain; creating one for a missing send fails with `invalid_argument`, and a lane whose send was removed later does nothing. `effect_mix` drives a slot's wet share from 0 to 1. `effect_enabled` switches the slot on from 0.5 up. Both ramp over 10 ms in the engine, so a mix move does not zipper and switching a slot on or off crossfades between wet and dry instead of clicking. A disabled slot stays in the engine chain so it can fade back in; once faded out it does not run. Added in protocol 44; older projects load unchanged.

Each point's `curve` shapes the segment after it, as FL's point modes: `single` (tension bends it, 0 is straight), `double` (two mirrored single curves meeting half way, an S at positive tension), `hold`, `stairs` (2 to 16 equal steps, more at higher tension), `smooth` (a half-sine ease) and `pulse` (a square wave between the two values, 2 to 16 pulses by tension, ending on the end value). `import_flp` maps FL's double curve modes (1, 8, 12) to `double` and pulse (5) to `pulse`; other FL modes it has no shape for stay `single`. The engine plays every curve at its analytic value: values are read at each 64-frame control step and every point, stairs step and pulse edge lands on the first sample at or after it, for plugin parameters as well as gains and the tempo. Before protocol 48 a jump on a plugin parameter waited for the next control step.

`create_automation` without `points` starts the envelope at the target's current setting (its knob position on the automation scale), flat for one bar, as FL's "init from current value". For a processor parameter the server reads the parameter's range from the registry, so a parameter the registry does not know fails with `invalid_argument`. `set_automation_points` takes an optional `lfo` `{start, end, shape, rate, amplitude, center, phase, tension}`, drawn after `points` (or over the current points when `points` is omitted). It replaces every point from `start` to `end` (envelope ticks) with a wave: `shape` `sine` (default), `triangle`, `square` or `saw`; `rate` in beats per cycle, at most 1024 cycles per fill; `amplitude` peak to peak (default 1) around `center` (default 0.5), clamped to 0..1; `phase` in cycles, 0 starting a sine at its center, rising; `tension` -1 to 1 bends the ramps, and makes sine segments `double` curves. The wave is drawn from points and curves, so it plays exactly: triangles, squares and saws match the analytic wave at every tick, and a sine matches between its peaks. Both added in protocol 48.

A pattern envelope is FL's event editor data: `create_automation` with `pattern` (and no `place`) makes an envelope that belongs to that pattern. It plays under every clip of the pattern, following the clip's pattern offset and each loop of the pattern inside the clip, so it needs no automation clip; giving both `pattern` and `place` is an error. Its point times count from the pattern start. The piano roll's event lane edits the same envelopes on its Channel volume, Channel panning and Channel pitch targets (drag draws events on the snap grid, right-drag erases them), and `project_snapshot` lists them with their `pattern`. Deleting the pattern (`delete_pattern`, or the app) deletes its envelopes too, and undo brings both back. Cloning a pattern in the app copies its envelopes. A file whose envelope names a missing pattern loads without that envelope. `import_flp` turns FL pattern control points into pattern envelopes.

### Recording

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `select_take` | Make one take of a take group the active one | `Command::SelectTake` |
| `set_record_filter` (live) | Choose what recording captures (notes, audio, automation, quantize, loop takes), the punch range, the count-in and the latency offset | `LiveCommand::SetRecordFilter` |

Recording itself needs the running app, audio hardware and a person at the controls, so no tool starts a take. The tools cover what recording leaves behind and the settings it reads. `set_mixer_track` takes `armed` (bool), `input` (a stereo input pair from 0, or null for none, below 16) and `monitor` (`off`, `on` or `auto`, where auto monitors while the track is armed). The master track takes none of these and fails with `invalid_argument`. Monitoring sends the input pair through the track's effects and fader with the audio device's buffer as the only extra latency. Recording audio reads the input pair of the first armed track that has one, or the first pair when none does.

`record_wet` (bool, inserts only) picks what an audio take keeps. False (the default) records the dry input, and the track's effects stay live on playback, so a correction can be changed after the take. True prints the track after its effects and stereo tools, before its fader: the take holds the corrected vocal and its clip plays to the track's output route, past the effects it already has. Printing reads the engine's monitor path, so the track must be monitoring while it records; otherwise the take falls back to dry with a hint. The printed file drops the track's effect latency, the master latency, the input waiting in the monitor ring and the time to the output, so it lines up with the song the singer heard. A printed take never takes the user latency offset below, since it never leaves the engine.

Live vocal pitch correction: add `openstudio.pitch_corrector` to the armed, monitored track and call `set_pitch_correction` with `low_latency: true`. Low latency mode uses an 8 ms shifter window (192 frames of latency at 48 kHz) and a 256-frame formant frame when formants are kept, 448 frames (9.3 ms) in all, against 3008 frames (62.7 ms) in normal mode; the corrector reports it as its latency. `key` takes C to B with sharps or flats, `scale` one of the Scale choices (chromatic, major, minor, harmonic minor, the pentatonics, blues and the dorian, phrygian, lydian, mixolydian and locrian modes) and `notes` a list of pitch classes that becomes the custom scale. `range` (wide, bass, tenor, alto, soprano) limits detection to that voice, which also shortens the detector window for higher voices. MIDI target mode (FL Pitcher's MIDI control): call `set_pitch_correction` with `target: "midi"`, then `set_channel` `note_target` on an instrument channel (any synth) to the corrector's track and write the melody on that channel, or play it live on a MIDI keyboard while recording. The corrector pulls the voice to the newest held note (absolute pitch, so the octave matters) at the retune speed, with humanize kept; a release falls back to the next newest held note. With no note held it snaps to the key and scale (`no_note: "scale"`, the default) or leaves the voice alone (`no_note: "pass_through"`). The parameters are `Target` (id 21: 0 Scale, 1 MIDI) and `No note` (id 22: 0 Scale, 1 Pass through), appended after the note switches, so older projects load in scale mode.

With loop takes on, each pass of a loop becomes a take. Note takes are kept per pattern: the pattern plays the last pass and the earlier passes are stored in the group. Audio takes are clips on a new playlist track, one per pass, with every pass but the last muted. `project_snapshot` lists groups under `takes` as `{id, active, kind: "notes", pattern, note_counts}` or `{id, active, kind: "audio", clips}`. `select_take` swaps the pattern's recorded channels to the chosen take, or unmutes the chosen clip and mutes the rest; it is one undo step. In song mode with loop takes on and a loop region set, playback keeps looping the region while it records, and each pass becomes a take. Recording may start before the region as a pre-roll: the first pass then runs from the record start to the region end. A playhead at or past the region end records straight through. Note takes in song mode count from the earlier of the record start and the region start, where the pattern clip goes.

`punch` takes `off`, `selection` (the loop region when the recording starts) or `range` with `punch_start` and `punch_end` in ticks; `describe_ui` reports it as `{"mode": "range", "start": 384, "end": 768}`. Only song mode punches; pattern mode records the whole pass with a hint. Audio clips are cut to the range and the cut part stays in the WAV, so a clip edge can be dragged back out. A take wholly outside the range adds nothing and its file is deleted. Notes that start outside the range are dropped and notes that run past it are shortened. Automation is not punched. A `range` without both ends, or with `punch_end <= punch_start`, fails with `invalid_argument`.

`count_in` turns the count-in on for recordings started from a stop, and `count_in_bars` (1 to 4, default 1) sets its length; the first beat of every bar is accented. Starting a recording while playing never counts in.

Audio takes line up with the grid through the device timestamps: cpal stamps each input buffer with its capture time and each output buffer with its playback time, both including the latency the devices report (on macOS, the CoreAudio device latency and safety offset). The take's frame 0 is the input sampled when the first recorded transport frame was heard, so a click played on the grid and looped back lands on it. Converters can add latency the devices do not report. `latency_offset_us` (-500000 to 500000, default 0) corrects it: measure how late a looped-back click lands and pass that many microseconds. Positive values move takes earlier. It is saved in the settings file (`audio.record_offset_us`) and shown in Settings > Audio as milliseconds. `describe_ui` reports `punch`, `count_in`, `count_in_bars` and `latency_offset_us` in `record_filter`. Audio records from the first armed track with an input; channels have no record arm of their own, and notes record on the channels played.

With automation in the record filter, moving a plugin parameter, mixer volume or pan, a send level, an effect slot's mix or on/off switch, or the tempo while the song plays in song mode writes points into an automation clip. A missing envelope and clip are created, the points are thinned, and the recorded stretch replaces what was there. Changes from a plugin's own window are not captured. `set_record_filter` refuses a change that would turn notes, audio and automation all off. `describe_ui` reports `record_armed` and the current `record_filter`.

### Peak controllers

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `create_peak_controller` | Create a controller that follows a mixer track's level, optionally with targets | `Command::CreatePeakController` |
| `set_peak_controller` | Change name, source, base, volume, tension, attack or release | `Command::SetPeakController` |
| `link_peak_controller` | Add a target: any automation target, such as a processor parameter or a mixer volume | `Command::LinkPeakController` |
| `unlink_peak_controller` | Remove a target | `Command::UnlinkPeakController` |
| `delete_peak_controller` | Delete a controller | `Command::DeletePeakController` |

A peak controller is FL's Fruity Peak Controller as a project object, not a plugin slot. It follows the source track's pre-fader level after its effects, with `attack_ms` and `release_ms` (0 to 5000) smoothing. Each target gets `base + volume * shaped(level)` on its 0 to 1 automation scale, clamped. `base` and `volume` are knob positions, never plain units. The output (0 to 1) goes through the link's `min` to `max` range (the full range for `link_peak_controller` links) and then the target's own knob mapping: a mixer or channel volume runs 0 to its maximum gain, and a processor parameter runs from the `min` to the `max` that `get_processor_params` lists, logarithmically when the range is (frequencies, for example). So to sit a processor parameter at a plain value in silence, set `base` to that value's knob position: `(value - min) / (max - min)` for a linear range, `ln(value / min) / ln(max / min)` for a log one. An output gain from -24 to 12 dB rests at 0 dB with base 0.667, and `volume` -0.25 then dips it to -9 dB at full level. `volume` runs from -1 to 1, so a negative value ducks. `tension` (-1 to 1) bends the curve as automation tension does. A project holds up to 32 controllers of all kinds with up to 16 targets each. Linking a target a controller already drives is a no-op; use `link_internal_controller` to change its range. `set_peak_controller` refuses controllers of other kinds. Controllers run in song and pattern mode and in renders; when one drives a target that automation also drives, the controller wins while it runs. `project_snapshot` lists them under `controllers`.

### Internal controllers

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `create_internal_controller` | Create a peak, envelope, keyboard, formula or xy controller, optionally with targets | `Command::CreateInternalController` |
| `set_internal_controller` | Change name, lfo, channel, points, sustain, key_low, key_high, expression, a, b, c, x or y | `Command::SetInternalController` |
| `link_internal_controller` | Link an output to a target with min, max and curve; relinking changes the range | `Command::LinkInternalController` |
| `unlink_internal_controller` | Remove a target | `Command::UnlinkInternalController` |
| `delete_internal_controller` | Delete a controller of any kind | `Command::DeleteInternalController` |

Every controller kind shares the peak controller's list, limits and links: up to 32 controllers per project and 16 targets per controller. A link maps an output (0 to 1) onto the target's knob from `min` to `max` along `curve` (-1 to 1, bent like automation tension); `max` below `min` inverts. Links made by `link_peak_controller` and links in files saved before protocol 19 cover the full range. Keyboard and xy controllers have two outputs, so a link names `output` 0 or 1; the other kinds have one. The kinds:

- `peak` follows a mixer track's level, as below.
- `envelope` plays a drawn envelope (up to 64 points, times in ticks from the note start, up to 64 beats) each time a note starts on its channel. With `sustain` set, it holds at that point while the note is held and runs on after the note ends. Before the first note it rests at its last value.
- `keyboard` outputs the pitch of its channel's last note, mapped from `key_low` to `key_high`, and its velocity.
- `formula` evaluates `expression` over knobs `a`, `b`, `c` (0 to 1), `time` (seconds since the engine started) and `beat` (playhead beats). The full grammar and examples are under "Formula expressions" below.
- `xy` holds two knobs, `x` (output 0) and `y` (output 1).

Peak and envelope controllers have an `lfo`: `shape` (sine, triangle, saw, square), `speed_hz` (0.01 to 40), optional `sync_beats` (1/16 to 64) and `amount` (-1 to 1, 0 off). A synced LFO follows the playhead while the song plays and runs at the tempo while stopped. The LFO is added to the output before the links map it. `project_snapshot` lists every controller under `controllers` with its `kind` and settings flattened in, its `lfo` when it has one and its `targets` as `{target, output, min, max, curve}`. The app opens a controller editor from the mixer track menu (create peak, formula or X-Y) and the channel menu (create envelope or keyboard), and lists every controller under "Edit controller".

#### Formula expressions

A formula controller's `expression` is plain arithmetic. It is parsed into a postfix program and evaluated on a fixed stack, never run as code. The parser lives in `crates/core/src/controller/formula.rs`.

Grammar, loosest binding first:

```text
expr  = term  (("+" | "-") term)*
term  = unary (("*" | "/" | "%") unary)*
unary = "-" unary | power
power = atom  ("^" unary)?                 right associative
atom  = number | name | name "(" expr ("," expr)* ")" | "(" expr ")"
```

- Numbers are decimal, with an optional fraction and exponent: `2`, `0.25`, `.5`, `1e-3`. There are no comparison or logic operators.
- `%` is the remainder and is never negative: `-1 % 4` is 3. `^` is power and binds tighter than unary minus, so `-2^2` is -4 and `2^3^2` is 512.
- Whitespace is ignored. Names are lower case and case sensitive.

| Name | Meaning |
| --- | --- |
| `a`, `b`, `c` | The controller's three knobs, 0 to 1, set with `set_internal_controller` |
| `time` | Seconds since the engine started; runs while the transport is stopped |
| `beat` | Playhead position in beats (quarter notes) |
| `pi` | 3.14159... |

| Function | Result |
| --- | --- |
| `sin(x)`, `cos(x)`, `tan(x)` | Trigonometry in radians |
| `abs(x)`, `sqrt(x)`, `exp(x)`, `log(x)` | Absolute value, square root, e to the x, natural log |
| `floor(x)`, `ceil(x)` | Round down, round up |
| `frac(x)` | Fractional part, always 0 to 1 (`frac(-0.25)` is 0.75) |
| `min(x, y)`, `max(x, y)`, `pow(x, y)` | Smaller, larger, x to the power y |
| `clamp(x, lo, hi)` | x kept between lo and hi (either order) |

The result is clamped to 0..1 and a result that is not a finite number (`0 / 0`, `log(0)`) reads 0. A link then maps that output onto the target knob from `min` to `max` along `curve`. Limits: 256 bytes of text, 128 compiled steps, a 16-deep value stack and 32 levels of brackets and calls. A bad expression is refused with the problem and its byte offset, such as `unknown name 'beats' at 6` for `0.5 * beats`, or `clamp takes 3 argument(s), got 2`.

Examples (one beat is a quarter note):

| Effect | Expression | Link it to |
| --- | --- | --- |
| Auto-pan, one sweep left and right every 2 beats | `0.5 + 0.5 * sin(beat * pi)` | A channel or mixer pan knob |
| Tremolo in sixteenths, depth on knob `a` | `1 - a * (0.5 + 0.5 * sin(beat * 8 * pi))` | A channel or mixer volume knob |
| Sine at a rate set by knob `a` (1 to 8 cycles per beat) | `0.5 + 0.5 * sin(beat * 2 * pi * (1 + 7 * a))` | Any knob |
| Rising saw, one ramp per 4/4 bar | `frac(beat / 4)` | A filter cutoff |
| Gate in eighths, on for the second half of each eighth | `floor(frac(beat * 2) * 2)` | A volume knob |
| Free-running sine at 0.25 Hz, ignores tempo | `0.5 + 0.5 * sin(time * 2 * pi * 0.25)` | Any knob |
| Mix of knobs `b` and `c` by `a` | `b + (c - b) * a` | Any knob |

To build an auto-pan: `create_internal_controller` with `kind` `formula` and the expression above, then `link_internal_controller` to the pan target with `min` 0 and `max` 1. Narrow the sweep by narrowing the link range, such as `min` 0.25 and `max` 0.75.

### MIDI files and controllers

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `export_midi` | Write a pattern, or the arrangement, to a type 1 `.mid` file at 96 PPQ with the tempo and time signature | `SessionCommand::ExportMidi` |
| `import_midi` | Import a type 0 or 1 `.mid` file into new instrument channels and a new pattern, or into one channel's piano roll | `Command::ImportMidi` |
| `link_controller` | Link a MIDI CC, note or pitch bend (optionally on one MIDI channel) to an automation target, mixer send or transport button, with range, curve, pickup, encoder mode and MIDI feedback; saved with the project | `Command::LinkController` |
| `unlink_controller` | Remove the link on one control: source, number and channel | `Command::UnlinkController` |
| `list_controller_links` | Every project controller link with its settings, target and whether the target still exists | `Query::ControllerLinks` |
| `dump_score_log` (live) | Write the notes played on MIDI inputs in the last minutes into the current pattern for the selected channel | `LiveCommand::DumpScoreLog` |

`export_midi` writes one track per channel with notes, after a tempo track holding the time signature and tempo. Without `pattern` it exports the playlist: pattern clips loop over their length, clip offsets and ends apply, and muted clips, tracks and notes are left out. The file is written by the server in headless mode and by the app in live mode, on a background thread. `import_midi` rescales any PPQ to 96 ticks with rounding and ends overlapping notes of one key first-in first-out. Without `channel`, each type 1 track (split further by MIDI channel when a track uses several) or each type 0 MIDI channel becomes a new channel playing `openstudio.synth` unless `processor` names another instrument, and the song takes the file's first tempo and time signature (`set_tempo` overrides this). Later tempo changes are read but not imported, since the project has one tempo. With `channel`, every note goes into that channel's lane; `replace` clears the lane first. The import is one undo step.

Controller links (`Project.controller_links`, `studio_core::ControllerLink`) store a source (`cc`, `note` or `pitch_bend`), a number (CC or key; 0 for pitch bend), an optional MIDI channel, a target and the Remote control settings: `min` and `max` knob positions (max below min inverts), a `curve` (`linear`, `inverted`, `log`, `inverted_log`), `pickup`, an `encoder` mode and `feedback`. Targets are automation targets (saved exactly as `AutomationTarget`, so older files load unchanged), `mixer_send {track, to}` and the transport buttons `transport_play`, `transport_stop` and `transport_record`. Every setting field is optional in the file and reads as a whole-range CC link when absent. A link on the same source, number and channel replaces the old one. In the running app an absolute control maps its value through the curve onto min..max of the target's range with the same scale as automation clips (`automation_scale`; sends 0 to 2); relative encoders (`twos_complement`, `sign_magnitude`, `binary_offset`, source `cc` only) move 1/128 of the range per tick from the current value. With `pickup` (soft takeover) the control moves the value only once it comes within 2% of it or crosses it, and lets go again when something else moves the value. Note sources give velocity while the key is held and zero on release; transport buttons press when the control turns on (CC at or above 64, any note on). Changes from one control less than 750 ms apart are one undo step, and moves are recorded as automation while automation recording runs. Links whose channel, mixer track or processor was deleted stay saved, do nothing, and report `target_exists: false`. Learning a link from hardware (right-click a control or transport button > "Link to controller...", or Tools > "Last tweaked: link to controller...", then move a control with Auto detect on) needs a physical controller, so MCP clients set links with `link_controller`. Global links live in the app settings (`AppSettings.controller_links`, "Accept as global" in the dialog, Tools > "Controller links..." to edit or remove); project links on the same control override them. They are not exposed over MCP: they belong to the user's machine, not the project, and headless mode has no app settings to act on. Editing a link in the dialog (Tools > "Controller links..." > Edit) replaces it, even when the control, channel or target changed, as one undo step; moving a global link into the project, or back, removes it from where it was. MCP clients edit a link by `unlink_controller` on the old control and `link_controller` on the new one, or by `link_controller` on the same control, which replaces it.

With `feedback` on (off by default, refused for transport targets) the running app sends the value back to the controller whenever it moves, by automation playback, the mouse, a tool such as `set_mixer_track`, or anything else, so motorised faders and LED rings follow. It sends the control's own message kind: a CC, a note on with the value as velocity (note off at zero), or a 14-bit pitch bend, mapped back through min, max and the curve, on the link's MIDI channel or else the channel the control was last heard on (channel 1 before that). The message goes to the MIDI output named like the input the control was last heard on, or to every connected device that has an output when it was not heard yet. Feedback is checked on the UI thread about 30 times a second and only changed values are sent, so automation never floods the port and the audio thread never touches MIDI; for 300 ms after the control itself moves the value it stays quiet, so a motorised fader does not fight the hand. During song playback the value is the automation clip's at the playhead. Headless mode has no MIDI ports, so the flag is saved and listed there but sends nothing.

`dump_score_log` is live only: the app keeps every note played on its MIDI inputs for 30 minutes (at most 100000 presses and releases), whether or not it records. The dump times notes at the song tempo, puts the first note on the pattern start, ends keys still held at the moment of the dump, and is one undo step. It fails with `invalid_argument` when no selected channel can take notes.

### Library

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `library_folders` | Folders the user added to the browser | `LibraryQuery::Folders` |
| `search_library` | Files whose name or folder path contains every word | `LibraryQuery::Search` |
| `browse_library` | Subfolders, audio files and Atlas patches (`.sfz`, `.sf2`, kind `patch`) of a library folder | `LibraryQuery::Browse` |
| `sample_info` | Duration and format of an audio file | `LibraryQuery::SampleInfo` |

### Transport (live)

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `play` | Start playback | `LiveCommand::Play` |
| `stop` | Stop playback | `LiveCommand::Stop` |
| `set_play_mode` | Pattern or song playback | `LiveCommand::SetPlayMode` |
| `set_position` | Move the playhead | `LiveCommand::SetPosition` |

### Navigation (live)

These move the app's view the way the FL Studio gestures do. They change nothing in the saved song and add no undo step.

| Tool | Purpose | Maps to |
| --- | --- | --- |
| `show_panel` | Open a panel in front with the focus; an open panel stays open (F5 to F9 toggle instead). Panels include `audio_editor` and `pitch_editor` | `LiveCommand::ShowPanel` |
| `open_audio_editor` | Load a library sample into the audio editor and show it | `LiveCommand::OpenAudioEditor` |
| `open_pitch_editor` | Load an audio clip or library file into the pitch editor and show it | `LiveCommand::OpenPitchEditor` |
| `read_visualizer` | Peak and RMS meters and log-spaced spectrum bands from a Visualizer or Spectrum Analyzer effect slot | `LiveCommand::ReadVisualizer` |
| `read_effect_meters` | Input and output peaks, gain reduction, correlation and width from a built-in effect slot | `LiveCommand::ReadEffectMeters` |
| `select_channel` | Make a channel the only selected one, which the piano roll shows | `LiveCommand::SelectChannel` |
| `open_piano_roll` | Show a channel's notes in the piano roll, optionally making a pattern current first (channel menu "Piano roll"); `at` and `key` scroll it to a pattern tick and center a key, as the mini preview right-click does | `LiveCommand::OpenPianoRoll` |
| `edit_pattern` | Open a pattern like double-clicking its playlist clip; `alternate` is Alt+double-click; `at` is the clicked pattern tick the piano roll scrolls to | `LiveCommand::EditPattern` |
| `set_edit_patterns_in` | Choose where patterns open: `automatic`, `channel_rack` or `piano_roll`, like the playlist's "Edit patterns in" menu; `scroll_to_position` (on at startup) turns its "Scroll to position" toggle on or off | `LiveCommand::SetEditPatternsIn` |
| `set_ghost_notes` | Show or hide the piano roll's ghost notes (Alt+V) and set `hidden_channels`, the channels left out of them, like the ghost channel menu; omitted fields keep their value; session only | `LiveCommand::SetGhostNotes` |
| `describe_ui` | Current pattern, selected channels, open panels, play mode, play state, playhead, tempo, record arm, record filter, engine health, color theme, ghost notes and crashed plugins | `LiveCommand::DescribeUi` |
| `set_theme` | Switch the color theme: `dark`, `light`, `classic`, `lagoon` or `system`, like Settings > Appearance | `LiveCommand::SetTheme` |
| `reload_plugin` | Start a hosted plugin again from its last state, like the "Crashed: reload" button | `LiveCommand::ReloadPlugin` |
| `set_sandbox_default` | Whether plugins without a `set_plugin_sandbox` choice run in their own process, like Options > Plugins | `LiveCommand::SetSandboxDefault` |

`edit_pattern` follows the playlist's "Edit patterns in > Automatic" rule from the FL Studio manual. A pattern with piano roll notes opens in the piano roll. The selected channel stays the target when it has piano roll notes in the pattern; otherwise the first channel that does becomes the target. An empty or step-only pattern opens in the channel rack. Unknown pattern or channel ids fail with `not_found` and list the valid ids. `set_edit_patterns_in` overrides the rule for double-clicks and `edit_pattern` until the app quits; it is not saved with the project.

`describe_ui` returns `Response::Ui` so a client can act on what the user sees: `current_pattern` and its name, `selected_channels` (the piano roll edits the first), `open_panels`, `play_mode`, `playing`, `playhead` in ticks, `tempo_bpm` after tempo automation, `record_armed`, `record_filter`, `audio_editor_file` and `pitch_editor_file` (the files those editors were last asked to open), `engine` and `theme`. `playing` and `playhead` come from the engine's last poll, a few milliseconds old.

`plugins` holds `sandbox_default` and `crashed`, a list of `{owner, channel or slot, reason}` for the sandboxed plugins whose process ended. They play silence until `reload_plugin`. Reloading changes no project data, so it is not an undo step. `set_sandbox_default` saves `sandbox_plugins` in `settings.json` and restarts the plugins it moves, with their state. Both are live only, since headless mode starts fresh plugins for every render.

`theme` holds `choice` (what the user picked) and `shown` (the theme on screen). They differ only for `system`, where `shown` is `dark` or `light` and follows the operating system while the app runs. `set_theme` repaints every window at once and saves the choice as `theme` in `settings.json`, so it lasts past the session. It does not touch the project, its undo history or its colors. Headless mode has no window, so it fails with `live_only` instead of editing a settings file behind a closed app.

`engine` (`EngineHealth`) is also in the live `Response::Status`, so `connection_status` shows it; headless status leaves it out. The app polls the engine first, then reports `device` (output device name, null without audio), `running` (the device asked for audio within the last second), `sample_rate`, `last_callback_ms` (since the device last asked for audio, null if never) `master_peak_db` (the master meter's louder side, -160 for silence), `xruns` (underruns since the app started, over every engine) and `missing_device` (the output device from the settings while it is not connected and `device` plays in its place, else null). When a device fails the app replaces the stream by itself, so there is no command for it. Playback that shows `playing: true` with `running: false` or a master stuck at -160 is not reaching the speakers. A sample that an edit adds (`add_sampler_channel`, `place_audio_clip`, undo of a removal) decodes in the background as soon as the edit lands, so it plays without reopening the project; until the decode finishes its channel is silent. Keyboard focus is not reported, since the app state does not track which panel has it. The navigation tools (`set_play_mode`, `select_pattern`, `show_panel`, `select_channel`, `open_piano_roll`, `edit_pattern`) and `set_theme` return this view as `state`, read right after the change.

## 5. Wire protocol

Live mode uses newline-delimited JSON over a Unix stream socket at `socket_path()`: `<config dir>/control.sock`. The config dir is `FEATHERDAW_CONFIG_DIR` when set, otherwise the platform config dir plus `featherdaw` (see `crates/utils/src/paths.rs`).

Rules:

- Each request and each response is one JSON object on one line, ended by `\n`. `encode_line` never emits a raw newline inside a message.
- A line is at most `MAX_LINE_BYTES` (16 MiB). Longer lines fail with `protocol`.
- The app serves at most 16 connections at once. It closes one that sends nothing for 30 minutes, or that leaves a reply unread for 60 seconds, so a stalled client cannot hold a slot for good.
- The client sends `hello` first. The server answers with its `protocol_version` and `live: true`.
- The client picks `id`. The server echoes it. The app answers requests on one connection in order.
- A failed request changes nothing and returns `error` with a code and message.
- The piano roll's note tools and `transform_notes` run the same code (`studio_core::transform_notes`), so the same settings give the same notes in the app and over MCP. The note tool fields carry no schema descriptions; the `transform_notes` description documents them.
- `PROTOCOL_VERSION` is 60. Version 2 added the navigation live commands; 3 added `move_pattern` and the `index` of `create_pattern`; 4 added the mixer stereo tools, the FX master switch, slot names, `move_effect`, `replace_effect` and `unmute_all_mixer_tracks`; 5 added the note expression fields to `NoteSpec` and `NoteView`; 6 added `describe_ui` and `Response::Ui`; 7 added `set_swing`, `clone_channel`, `move_channel`, `fill_steps`, `assign_free_mixer_track`, the `mixer_track_assigned` response and `swing` in `project_info`; 8 added time markers, the loop region, track modes, make unique, clip sources, track insert and delete, and `set_edit_patterns_in`; 9 added the `atlas_layer` channel setting, the `patch` library entry kind and `layers` in instrument channel sources; 10 added `load_slicer_loop`, `load_drum_pad`, `dump_slices` and the `loop_sliced` response; 11 added `set_effect_impulse`; 12 made `SessionCommand::Render` take a format, float32, a tail mode, a range and encoder settings, and added `render_stems`, `consolidate`, `Response::StemsRendered` and `Response::Consolidated`; 16 added `set_audio_clip_fades`, `set_audio_clip_stretch`, `Response::AudioClipSet` and the `audio` field of clip summaries. Any breaking change to the request or response shape bumps it; 13 added `export_midi`, `import_midi`, the controller link commands and query, `dump_score_log` and their responses; 14 added the sidechain flag on mixer sends and the peak controller commands; 15 added `export_package`, `open_package`, `new_from_template`, `save_template`, `list_templates`, `Response::PackageExported`, `Response::Templates` and `Response::TemplateSaved`; 17 added `add_layer_channel`, the `cut`, `cut_by`, `mono`, `porta`, `slide_ms`, `arp` and `layer_children` channel settings, `voice` in channel summaries and the `layer` channel source; 18 added `select_take`, `set_record_filter`, the `armed`, `input` and `monitor` mixer settings, `takes` in the snapshot and the recording fields of `describe_ui`; 19 added the internal controller commands, `Response::ControllerCreated`, controller kinds and LFOs in the snapshot, and link ranges (`targets` entries became `{target, output, min, max, curve}`); 20 added `load_grain_sample`; 21 added `edit_audio_file`, `open_audio_editor`, `read_visualizer`, the `audio_editor` panel, `Response::AudioFileEdited`, `Response::VisualizerReadout` and `audio_editor_file` in `describe_ui`; 22 added the `cut_itself` channel setting and `cut_itself` in channel voice views; 23 added `load_preset`, `PresetSpec` and the optional `preset` of `add_instrument_channel`; 24 added `EngineHealth` as `engine` in the live `Response::Status` and in `describe_ui`; 25 added `choices` to `ParamView`, `discard_unsaved` to `new` and `new_from_template`, `new` in live mode, and made `PresetSpec` (also the `preset` of `add_instrument_channel`) accept a bare factory id string; 26 added `reverse` and `varispeed` to `set_audio_clip_stretch` and to clip `audio` views, and `bounce_pattern`; 27 added `offset` to `fill_steps`, the `swing_mix` channel setting and `swing_mix` in channel voice views; 28 added `Query::PatternStats` and `Response::PatternStats`. 29 added `unit` to `ParamView`; 30 added `key` to `fill_steps`; 31 added the `prism_wavetable` channel setting and Prism wavetable names in `source.layers`; 32 added `resize_clips`; 33 added `set_theme` and `theme` in `describe_ui`; 34 added `import_flp` and `Response::FlpImported`. 35 added `read_effect_meters` and `Response::EffectMeters`. 36 added the `record_wet` mixer setting and `record_wet` in mixer track views. 37 added `fine_pitch` to `NoteSpec` and `NoteView`. 38 added `source`, `min`, `max`, `curve`, `pickup` and `encoder` to `link_controller` and controller link views, `source` to `unlink_controller`, and mixer send and transport link targets. 39 added the `icon` and `mute_locked` channel settings, `icon` and `mute_locked` in channel summaries, `at` and `key` on `open_piano_roll`, `at` on `edit_pattern` and `scroll_to_position` on `set_edit_patterns_in`, plus `chop_clips`, `Response::ClipsChopped`, `solo_playlist_track`, `auto_name_playlist_track`, `transpose_pattern`, the `mute_locked`, `icon` and `grouped` track settings and the same fields in track summaries. 40 added `dither`, `level` and `pattern` to `render_wav` and `render_stems`, and `loudness` to `RenderReport` and `StemReport`. 41 added `set_audio_clip_gain`, `set_clips_muted`, `stretch_mode` on `set_audio_clip_stretch`, and `gain_db` and `stretch_mode` in clip `audio` views. 42 added the `note_target` channel setting and `note_target` in channel voice views. 43 added `feedback` to `link_controller` and controller link views. 44 added the `send_level`, `effect_mix` and `effect_enabled` automation targets. 45 added `group` to `NoteSpec` and `NoteView`, plus `set_ghost_notes`, `ghost_notes` in `describe_ui`, and `action` on `set_time_marker` and in marker summaries. 46 added `pattern` on `create_automation` and in automation summaries, and `signature` on `set_time_marker` and in marker summaries. 47 added `set_stutter_pattern`. 48 added `transform_notes` and `Response::NotesTransformed`. 49 added `randomize_processor`, the `save_preset` and `edit_preset` session commands and the `preset_saved` response. 50 added `punch`, `punch_start`, `punch_end`, `count_in`, `count_in_bars` and `latency_offset_us` to `set_record_filter`, and `punch`, `count_in`, `count_in_bars` and `latency_offset_us` to the `record_filter` of `describe_ui`. 51 added the `icon` mixer setting and `icon` in mixer track views. 52 added the `double` and `pulse` curves, `lfo` on `set_automation_points`, made its `points` optional, and made `points` optional on `create_automation`. 53 added `transform_steps`, the `loop_steps` and `group` channel settings and summary fields, and `accent` on `NoteSpec` and `NoteView`. 54 made `sample` optional in `load_slicer_loop`, added its `beats` and `markers` modes and its `sensitivity` and `min_length_ms`, and added `shuffle` to `dump_slices`, `bpm` to `Response::LoopSliced` and `slices_secs` to channel summaries. 55 added `source_bpm` and `follow_tempo` to `set_audio_clip_stretch` and `source_bpm` to clip `audio` views. 56 added `xruns` and `missing_device` to `EngineHealth`. 57 added `set_plugin_sandbox`, `reload_plugin`, `set_sandbox_default`, `plugins` in `describe_ui`, and `sandbox` in effect summaries and instrument sources. 58 added `set_mpe`, `mpe` in the info view, and `bend`, `pressure` and `timbre` on `NoteSpec` and `NoteView`. 59 added `rename_channel_group` and the `loop_bars`, `loop_beats` and `time_shift` channel settings. 60 added the `replace_sample` command; in `edit_audio_file` it added `snap`, `replace`, `lufs` on `normalize`, `curve` on the fades and the `remove_dc`, `crossfade_loop`, `learn_noise` and `reduce_noise` ops, and made `source` and `output` optional.

Request:

```json
{"id": 1, "payload": {"hello": {"protocol_version": 24}}}
{"id": 2, "payload": {"command": {"op": "add_sampler_channel", "sample": "/Users/me/Samples/kick.wav", "mixer_track": 1}}}
{"id": 3, "payload": {"command": {"op": "set_steps", "pattern": 5, "channel": 6, "steps": [true, false, false, false, true, false, false, false]}}}
{"id": 4, "payload": {"command": {"op": "set_channel", "channel": 6, "setting": {"setting": "volume", "value": 0.8}}}}
{"id": 5, "payload": {"batch": {"label": "Drop", "commands": [{"op": "set_tempo", "bpm": 128}, {"op": "add_playlist_track"}]}}}
{"id": 6, "payload": {"query": {"query": "snapshot"}}}
{"id": 7, "payload": {"library": {"query": "search", "text": "kick 808"}}}
{"id": 8, "payload": {"session": {"op": "render", "path": "/Users/me/Music/song.wav"}}}
{"id": 9, "payload": {"live": {"op": "play"}}}
{"id": 10, "payload": {"live": {"op": "describe_ui"}}}
```

Response:

```json
{"id": 2, "result": {"ok": {"kind": "channel_added", "channel": 6, "sample": 7}}}
{"id": 9, "result": {"error": {"code": "live_only", "message": "this request needs the running app"}}}
{"id": 10, "result": {"ok": {"kind": "ui", "current_pattern": 5, "current_pattern_name": "Pattern 1", "selected_channels": [2], "open_panels": ["channel_rack", "piano_roll"], "play_mode": "pattern", "playing": false, "playhead": 0, "tempo_bpm": 130.0}}}
```

Error codes: `not_found`, `invalid_argument`, `live_only`, `io`, `invalid_project`, `protocol`, `unavailable`, `internal`. `ControlError::code()` maps every error to one.

Unknown fields in commands and queries are rejected, so a misspelled field fails instead of being ignored.

Error messages are written so a client can fix the call without another query:

- An unknown id names the kind, the bad id and the valid ids, up to `NEARBY_IDS_SHOWN` (12) closest to the bad one: `channel 99 not found; valid channel ids: 1, 2, 3, 4`. Mixer tracks give the valid range, unknown parameters list the processor's parameter ids, and unknown note ids point at `get_pattern`.
- A value out of range names the field, the value and the range: `volume 3 is outside 0..=2`. A bad entry in a list argument names the list and the index: `notes[1]: length must be at least one tick`.
- In the MCP server, argument errors start with the tool name (``set_tempo: unknown field `tempo`, expected `bpm` ``), and an unknown tool name suggests close names. A value that breaks the input schema also gets its place and a pointer to the schema: `(at notes[1].start)`. A value the schema allows but the tool refuses gets neither.

## 6. Undo

`studio_core::apply` returns the inverse of every edit, and `History::record` stores it. The control layer builds on that without changing `crates/project`:

- `plan(&mut Project, Command)` validates the command, allocates the ids it needs and returns one `Edit::Batch` labelled after the command, plus the `Response`. Only the id counter changes.
- `apply(&mut Project, Command)` plans and applies, and returns `Applied { response, undo: Option<UndoStep> }`. `UndoStep` holds the label and the inverse edit, ready for `History::record`.
- `apply_batch` applies several commands as one undo step. Later commands see the effects of earlier ones. If one fails, the earlier ones are rolled back. A batch holds at most `MAX_BATCH_COMMANDS` (10,000) commands; a longer one fails with `invalid_argument` before anything changes. The app applies a batch on its main thread in one go, and a full 16 MiB line of small commands held it for over 30 seconds.
- `apply_recorded(&mut Project, &mut History, Command)` applies and records in one call. The headless session calls `apply` and records the step itself, so it can also mark the project dirty.

In the app, one command becomes one undo step, labelled like "Undo: Add channel".

## 7. Security

- The socket is local only. There is no TCP listener and no network access anywhere in the control path.
- The app creates the socket with mode `SOCKET_MODE` (0600), so only the user can connect. A new socket takes its mode from the umask, so the app binds it as `.<pid>/s` inside a new folder of mode 0700, sets 0600, and only then hard-links it to `control.sock` and removes the folder. No other user can connect at any point. The config dir itself stays user-owned.
- On startup the app removes a stale socket file only after a connection attempt to it fails. If another instance answers, the new app does not take over the socket.
- `socket_path()` rejects paths of 104 bytes or more, the macOS limit for Unix socket addresses.
- The MCP server talks to its client over stdio only.
- Every path the MCP server takes must be absolute and, on Windows, on a local drive. A UNC share (`\\server\share\...`, `\\?\UNC\...`), a device path (`\\.\pipe\...`) or another verbatim prefix fails with `invalid path ...: must be on a local drive, not a network share or device` before anything looks at the path, because even checking that a file on a share exists makes Windows connect to its host and offer the user's credentials. This covers sample, project, render, MIDI, package, consolidate and bounce folder, resample folder, analyzed and chopped audio, reference and user preset paths.
- Sample paths must be absolute paths to existing audio files with a known extension. `browse_library` lists only folders inside a library folder. The MCP server also rejects sample and Atlas patch paths outside the library folders, since sounds come only from the user's library. `apply` itself does not enforce this, because the app accepts samples dropped from anywhere.
- Reelcut (`openstudio.stutter`) keeps its sixteen patterns in the processor blob, so they save with the project without a parameter per point. `set_stutter_pattern` takes `pattern` 1 to 16 and `volume`, `time` or both, each 2 to 64 `[x, y]` points with both values 0 to 1 and `x` never falling. It checks them before the edit, replaces that pattern's curves through `Edit::SetProcessor` and keeps every parameter and every other pattern. A curve it refuses names the fault (`time curve: x falls from 0.5 to 0.2`). The Pattern parameter (`set_processor_param`, automation) picks the pattern that plays with no note held. To switch patterns from notes, like FL's Gross Beat, set `note_target` on an instrument channel to Reelcut's track with `set_channel` and write the notes there: `Base note` (id 5, MIDI key 0 to 112, default 60) plays pattern 1 and each key above it the next pattern, `Hold` (id 6: 0 Follow, 1 Restart) restarts the cycle on each note-on, `Latch` (id 7) keeps the last pattern after its release until all notes off, and `Velocity mix` (id 8) scales the mix by the note's velocity. All four are plain `set_processor_param` values, so no new tool or wire change was needed.
- The convolver keeps its impulse file and stretch in the processor blob, not in parameters, because changing either rebuilds the kernels. That work happens when the processor is created, off the audio thread, so `set_effect_impulse` replaces the slot's processor state through `Edit::SetProcessor` and keeps every parameter. Loading a file also selects the `Loaded file` impulse. Before the edit, the command creates a convolver from the new state, so a file that does not decode fails with `invalid_argument` and leaves the project unchanged.
- Render, save, MIDI export and package export paths come from the client. The MCP server requires absolute paths, a `.wav`, `.osp`, `.mid` or `.zip` extension, and an existing parent folder, and never overwrites the file the app has open (see the fallback rule).
- Package paths must be absolute `.zip` paths; `open_package` also needs an existing file, and its `dir` must be absolute. Unpacking checks every entry before writing anything: an entry with a leading root, a drive prefix or a `..` that climbs out of the folder, a symbolic link, or a zip without exactly one top-level `.osp` file is refused with `invalid_argument`. Files are created new, never over existing ones, in a folder that is missing or empty, and at most 16 GiB is unpacked. On failure the folder is left empty. Packaged files may come from outside the library folders, since they arrive with the project.
- Template names are file names: not empty, at most 64 characters, no `/`, `\`, `:` or other reserved characters, and no leading dot. Templates are written only inside the templates folder.
- MIDI import paths must be absolute paths to existing `.mid` or `.midi` files. They may be outside the library folders, since a MIDI file adds notes, not sounds.
- Reference song paths (`analyze_reference`, `plan_from_reference`, `build_from_reference`, `compare_to_reference`, and its `rendered_path`) must be absolute paths to existing audio files with a known extension (wav, aiff, flac, mp3, ogg). They may be outside the library folders, as for MIDI import, since the file is only read and analyzed: these tools never place it on the playlist or copy it into the project. The comparison render goes to a temporary folder through the normal render path rules.
- `load_preset` file paths must be absolute paths to existing `.ospreset` files; the command checks this in `apply`, so live and headless agree. They may be outside the library folders, since a preset holds parameters, and a preset whose processor differs from the target's is refused before any edit.
- No API keys, accounts or online sources.

## 8. Work for later delegates

### a. `crates/mcp` (binary `featherdaw-mcp`)

- New crate depending on `studio-control`. Add an MCP server library with stdio transport to the workspace, pinned like every other dependency.
- One tool per row in section 4. Build input schemas from `command_schema()` and the other schema functions, one variant per tool. Descriptions repeat the conventions in section 3.
- Mode selection per section 2. Headless mode owns a `Session` with `Registry::with_builtins()`; the library is scanned on the first library tool call.
- Live client: connect, `hello`, then one request per tool call, matched by id. Reconnect once on a broken pipe, then follow the fallback rule.
- Enforce the path rules in section 7 before a request leaves the server.
- Long work (render, library scan) runs off the stdio reader so the server keeps answering cancellation.
- Tests: tool list matches section 4; headless end-to-end over an in-memory stdio pair; live mode against a fake socket server that answers with `Session`.

### b. App socket server (`crates/app`, plus a small `crates/state` addition)

- Start a listener at `socket_path()` with the permissions in section 7, on a background thread. Remove the socket on exit.
- Read lines with a bounded reader (`MAX_LINE_BYTES`), decode with `decode_request`, and hand each request to the UI thread. Answer with `ResponseEnvelope::new` and `encode_line`.
- Commands: add a `ProjectStore` method that runs `studio_control::plan` (or `apply_batch` for batches) on its project, applies the edit through its normal path so `History` records it and `ProjectEvent::Changed` fires, and returns the `Response`. Call `check_processors` first with the app's registry, which includes hosted plugins.
- Queries and catalog reads use the store's project and the app's registry. Library reads use `LibraryStore`'s config and index through `Library { config, index }`.
- Session commands map to the app's existing file, export and history paths, including the unsaved-changes prompt for `new` and `open`. Prefer refusing with an error over a modal dialog the client cannot answer.
- Live commands map to the transport actions and `WorkspaceState::current_pattern`.
- `hello` replies with `live: true`.
- Tests: a scenario test that sends lines through the handler and checks the UI state and undo.

### c. Mix assistant and set builder tools

Done in `crates/mixassist` with other tool names; see "Mix assistant and set builder" in section 10. The plan below is the original design.

Both run offline and compose existing commands. They live in `studio-control` (pure functions that return `Vec<Command>` plus analysis types) so both modes share them, and the MCP server exposes them as tools.

Mix assistant:

- `measure_mix`: render each mixer insert solo through `render_wav` into a temp folder and report peak and integrated loudness per insert and for master. Needs a solo render helper and a loudness meter in `studio-engine` or `studio-media`.
- `suggest_gain_staging`: from `measure_mix`, propose `set_mixer_track` volume commands that bring inserts to a target loudness with headroom on master. The client reviews and applies them with `apply_batch`.
- EQ and effects stay client-driven through `list_processors`, `get_processor_params` and `set_processor_param`.
- Mastering needs no tools of its own: `openstudio.multiband`, `openstudio.trisquash`, `openstudio.maximizer`, `openstudio.soft_clipper` and `openstudio.transient` are registry processors, added with `add_effect` and set by parameter name through `get_processor_params`. `crates/mcp/tests/mastering.rs` renders each one headlessly (for the multiband also Upward, Solo, Mix and Output), and `crates/mcp/tests/live.rs` sets Tri-Squash parameters through the fake app and reads them back. The lead and sub bass `fx_chain` recipes from `list_presets` include Tri-Squash. The same holds for the upgraded delay, EQ, filter, stereo, reverb and transient parameters (band types and slopes, filter slots and LFOs, freeze, split and so on): they are plain parameters, and `crates/mcp/tests/character_fx.rs` sets each group by name and checks the render changes. `openstudio.undertow` (Undertow, lo-fi tape with Age and Submerge macros) is the same: `character_fx.rs` sets its macros and automates Submerge across a render, and `live.rs` checks that adding it, setting Submerge and automating it reach the app as commands. `openstudio.dustdeck` (Dust Deck, tape and vinyl aging with a Wear macro) works the same way: `character_fx.rs` sets its tape and vinyl parameters, reads the Tape speed choices and automates Wear across a render, and `live.rs` sets Wear and Crackle, reads them back and automates Wear through the fake app. The multiband's gain meter per band is editor-only too; `read_effect_meters` reports the deepest cut of any band plus the limiter's. The EQ's live spectrum is editor-only: an agent gets the same information from `mix_analyze` or a render.
- Tape (`openstudio.tape`), Ducker (`openstudio.ducker`) and Grit (`openstudio.grit`) need no tools of their own either: they are registry effects, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param`. `character_fx.rs` renders each one headlessly, `headless.rs` checks the ducker's Gate shape follows the 120 BPM grid in Tempo mode, does nothing in Sidechain mode with no key, and ducks on every kick once a sidechain send arrives, and `live.rs` adds all three through the fake app and reads back a parameter of each. Their live meters and the ducker's playhead (`Readout::Gain`) are editor-only; an agent hears the effect in a render. No `Command` changed, so `PROTOCOL_VERSION` stays 33.
- The vocal pack, De-esser (`openstudio.deesser`), Doubler (`openstudio.doubler`) and Vocal Rider (`openstudio.rider`), needs no tools of its own: each is a registry effect, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param`. All three carry live meters, so `read_effect_meters` works on them in the app; the de-esser and rider report their cut in `reduction_db`. The Vocal Chain preset group (`list_presets` with `text` `vocal chain`) lists one preset per insert in chain order: `Effects/Vocal Chain/1 Tune` (pitch corrector), `2 De-ess`, `3 Compress`, `4 Tone` (EQ) and `5 Double Send` (doubler at Mix 1, for a send track). Build it with `add_effect` and `load_preset` per step. `character_fx.rs` renders each effect headlessly, `headless.rs` builds the whole chain on a track from `list_presets`, renders it and rides it down with the rider set by name, and `live.rs` adds all three through the fake app and reads back a parameter of each. No `Command` changed, so `PROTOCOL_VERSION` stays 35.
- The Formant Shifter (`openstudio.formant`) needs no tools of its own: it is a registry effect, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param` (Formant, Pitch, Character, Throat, Mix, and Mode 0 Quality or 1 Low latency). Its latency reaches the host like any effect's. `character_fx.rs` renders it headlessly with the formants moved, and sets Pitch, Throat and Mode by name before a render; `live.rs` adds it through the fake app and reads back every parameter it sets. Its envelope picture and meters are editor-only. No `Command` changed, so `PROTOCOL_VERSION` stays the same.
- The reverb pack, Plate (`openstudio.plate`), Spring (`openstudio.spring`) and Shimmer (`openstudio.shimmer`), needs no tools of its own: they are registry effects, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param`. `character_fx.rs` sets parameters of each by name and checks the render changes, and reads Shimmer's Pitch back by its label (`+12`, `+7`, `+5`, `-12`); `live.rs` adds all three through the fake app and reads back a parameter of each. Their decay pictures and meters are editor-only; an agent hears the tail in a render. No `Command` changed, so `PROTOCOL_VERSION` stays 36.
- The vocoder (`openstudio.vocoder`) needs no tools of its own: it is a registry effect, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param`. Set `Carrier source` to 1 (Sidechain) and add a `set_mixer_send` with `sidechain: true` from a synth's insert to make the synth the carrier. `character_fx.rs` renders it headlessly; the shared check `vocoder_talks_through_a_sidechain_synth`, run headless in `consistency.rs` and through the fake app in `live.rs`, renders silence with Sidechain and no send, sound once the send arrives, and sound again on the internal carrier. Set `Carrier source` to 2 (MIDI) and `set_channel` `note_target` on an instrument channel to the vocoder's track to make its internal carrier play that channel's notes; `Glide` (id 14), `Note release` (id 15) and `Detune` (id 16, the Supersaw carrier's spread) shape it. `a_note_target_plays_a_vocoder_in_midi_mode` in `headless.rs` renders the carrier's pitch from a routed note and silence once the target is cleared; `a_vocoder_in_midi_mode_takes_a_note_target_live` in `live.rs` sends the same calls to the fake app. Its band meters are editor-only. No `Command` changed, so `PROTOCOL_VERSION` stays the same.
- Rotary (`openstudio.rotary`) and Tremolo (`openstudio.tremolo`) need no tools of their own: they are registry effects, added with `add_effect` and set by name through `get_processor_params` and `set_processor_param`. The rotary's `Fast` switch (id 0) is a plain toggle, so `set_processor_param` and automation flip it; the rotors then ramp on their own. Tremolo's `Sync` (id 1) takes the synced note choices (0 is Off, which uses `Rate`). `character_fx.rs` renders each one headlessly, `headless.rs` checks that a 1/4 hard square tremolo opens for the first half of every beat at 120 BPM and shuts for the second, and that the rotary on Fast keeps the pad's level but changes it, and `live.rs` adds both through the fake app and reads back `Fast`, `Horn ramp` and `Sync`. No `Command` changed, so `PROTOCOL_VERSION` stays 42.
- Floorline (`openstudio.floorline`) and the distortion's Thicken shape (`Shape` 4) need no tools either. `character_fx.rs` renders both headlessly, and `live.rs` adds Floorline and sets its `Drive` through the fake app. The `sub_bass` chain that `list_presets` returns as `fx_chain` now runs through Floorline and then Tri-Squash between the EQ and the clipper.
- `openstudio.grainhaze` (Grain Haze, live granular input) is a registry processor too, with no tools of its own. Freeze, Pitch, Scale Lock and the rest are set by name through `get_processor_params` and `set_processor_param`. `crates/mcp/tests/character_fx.rs` sets Freeze and Pitch headlessly and renders, and `crates/mcp/tests/live.rs` sets them through the fake app and reads them back.
- `crates/mcp/tests/song_e2e.rs` builds a whole song headlessly through the tools: every built-in instrument on its own insert, every built-in effect on an insert, a bus, a send, a sidechain, notes with `fine_pitch`, and automation of tempo, channel pitch, pan, mixer volume and a filter cutoff. It renders the song to 32-bit float WAV and reads the samples back: the length must match the tempo ramp, and the audio must be finite, never subnormal, free of DC offset and clipping, sounding on every beat that has notes and silent once the tails die. A second test plays held notes across back-to-back and cut clips and looks for clicks; a third checks the wording of errors for bad input. Verse notes carry `fine_pitch` from -50 to +50 cents and the synth also gets `channel_pitch` automation, so both detune paths are in the render.

Set builder:

- `build_set`: input is an ordered list of library audio files and a crossfade length in bars. It places each file with `place_audio_clip` on alternating playlist tracks, overlapping by the crossfade, gives each its own mixer insert, and adds volume automation that fades out the outgoing track and fades in the incoming one. All of it goes out as one `apply_batch`, so it is one undo step.
- Tracks keep their own tempo. Without time-stretching, beat alignment across the crossfade is not guaranteed, and the tool says so in its result.
- `render_wav` produces the finished set.

## 9. Known limits

- Headless sessions host plugins too: every Audio Unit, plus the CLAP and VST3 plugins in the app's scan cache (`plugin-cache.json` in the config directory). They do not scan, so a plugin the app has not scanned yet is missing until the app runs. Hosted plugins load in the server's process, so one that crashes takes the server down.
- `add_instrument_channel` takes only instruments, and `add_effect` and `replace_effect` take only effects. The wrong kind fails with `invalid_argument`.
- Commands in one batch cannot refer to ids created earlier in the same batch, since the client does not know them yet. Clients run the creating command first, then batch the rest.
- The project name can be set only when a project is created (`new_project`).
- `dirty` follows the undo history: undo or redo back to the depth of the last save or open clears it, so undoing every step of a fresh project leaves `dirty` false with `undo_steps` 0. Undoing past the save and then editing drops the way back, and the project stays dirty until saved.
- Live input, monitoring audio and knob-gesture automation recording need audio hardware and a person moving controls, so the MCP tools set up recording and manage takes but cannot record.
- Audio clip lengths default to the whole file at the tempo when the clip is placed. Changing the tempo later does not resize the clip, as in the app.

## 10. Using featherdaw-mcp

### Build and register

```sh
cargo build --release -p studio-mcp
# binary: target/release/featherdaw-mcp
```

Claude Code:

```sh
claude mcp add featherdaw -- /path/to/featherdaw/target/release/featherdaw-mcp
```

Claude Desktop, in `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "featherdaw": {
      "command": "/path/to/featherdaw/target/release/featherdaw-mcp"
    }
  }
}
```

The server speaks MCP over stdio through the official Rust SDK (`rmcp`). Logs go to stderr only; set `FEATHERDAW_MCP_LOG=debug` for more. `FEATHERDAW_CONFIG_DIR` and `FEATHERDAW_CACHE_DIR` move the config dir (library folders, control socket) and the cache dir (analysis results), as they do for the app.

Before the first session, add at least one sample folder in the FeatherDAW browser. Sample paths outside the library folders are refused.

### One tool from a shell

`featherdaw-mcp call <tool> '<json>'` runs one tool and prints its result as one line of JSON on stdout, for shell scripts. It uses the same tool table, backend and path rules as the MCP server. The JSON argument is optional and defaults to `{}`.

```sh
featherdaw-mcp call project_info '{}'
featherdaw-mcp call set_tempo '{"bpm": 124}'
```

A failed tool prints its error on stderr and exits 1; wrong arguments to `call` itself exit 2. Logs go to stderr at `warn` unless `FEATHERDAW_MCP_LOG` says otherwise.

Each `call` is its own process with its own mode probe. With the app running, every call goes to the app, so edits add up there. In headless mode nothing carries over between calls: each starts from a new template project, so a script that edits headless must chain the work inside one `apply_batch` call.

### Mode

The mode is picked on the first tool call (section 2). `connection_status` reports it. In headless mode the server starts with a new project from the default template; use `open_project` to edit a file and `save_project` to keep the work. Library tools (`library_folders`, `browse_library`, `search_samples`, `analyze_folder`, `sample_analysis`) always read the library locally, in both modes, since it is the same folder list on the same machine.

### Tools

`tools/list` is kept small. Each tool's input schema carries only the `$defs` it reaches through `$ref`, directly or through other definitions (`prune_defs` in `crates/mcp/src/tools/registry.rs`, run for every tool on registration). Registration also shortens every schema without changing what it accepts (`compact_schema`), so new tools need no extra work:

- `format` goes. It held Rust number widths such as `uint32`, which JSON Schema does not define. `type`, `minimum` and `maximum` stay, and a number too large for its Rust type still fails when the call is parsed.
- `default: null` goes. A field missing from `required` can be left out.
- A `oneOf` of string constants without descriptions becomes one `enum`.
- The doc comment on an argument struct goes (`object_schema`), so put facts about the whole call in the tool description, not on the struct.

`apply_batch` takes other tools' arguments, so its `$defs` drop description text (`strip_def_descriptions`) and keep the shapes; each command tool describes its own fields. `mix_apply_suggestions` takes back a plan that `mix_analyze`, `set_plan` or `plan_from_reference` returned, so its schema asks only for an `op` on each command (`replace_def`); the server still checks every field when it parses the plan. `analyze_reference` describes the reference song loop and the other three reference tools point to it.

Shared conventions live in the server instructions (section 3). A test fails if any schema holds an unreferenced definition or if the serialized tool list grows past `TOOL_LIST_BUDGET_BYTES` in `crates/mcp/src/config.rs`; raise the budget on purpose when adding tools.

Changes from the table in section 4: `status` is `connection_status` (it also reports the mode), `search_library` is `search_samples` (with analysis filters), and `sample_info` is folded into `sample_analysis`. The compose, bulk and `analyze_folder` tools are new.

| Group | Tools |
| --- | --- |
| Project | `connection_status`, `new_project`, `open_project`, `save_project`, `undo`, `redo`, `project_info`, `project_snapshot`, `get_pattern`, `get_mixer_track`, `get_automation`, `pattern_stats` |
| Packages and templates | `export_package`, `open_package`, `import_flp`, `new_from_template`, `save_template`, `list_templates` |
| Library | `library_folders`, `browse_library`, `search_samples`, `analyze_folder`, `sample_analysis` |
| Compose (pure, no edits) | `scale_info`, `genre_profile`, `chord_progression`, `voice_chords`, `drum_groove`, `bassline`, `arpeggio`, `motif`, `song_plan` |
| Build | `set_tempo`, `set_time_signature`, `set_swing`, `set_mpe`, `add_sampler_channel`, `add_instrument_channel`, `add_layer_channel`, `set_channel`, `delete_channel`, `clone_channel`, `move_channel`, `assign_free_mixer_track`, `create_pattern`, `move_pattern`, `set_pattern`, `transpose_pattern`, `delete_pattern`, `set_steps`, `fill_steps`, `transform_steps`, `rename_channel_group`, `write_notes`, `clear_notes`, `transform_notes`, `load_slicer_loop`, `load_drum_pad`, `load_grain_sample`, `load_preset`, `dump_slices`, `chop_audio`, `chop_pattern`, `add_playlist_track`, `set_playlist_track`, `clone_playlist_track`, `delete_playlist_track`, `solo_playlist_track`, `auto_name_playlist_track`, `place_pattern_clips`, `place_audio_clip`, `move_clips`, `resize_clips`, `chop_clips`, `delete_clips`, `make_clips_unique`, `set_clip_source`, `set_audio_clip_fades`, `set_audio_clip_stretch`, `set_audio_clip_gain`, `set_clips_muted`, `fit_audio_clip_to_tempo`, `add_time_marker`, `set_time_marker`, `delete_time_marker`, `set_loop_region`, `clear_loop_region` |
| Bulk (one undo step each) | `write_drum_groove`, `arrange_sections`, `apply_batch` |
| Mix | `set_mixer_track`, `set_mixer_send`, `list_processors`, `get_processor_params`, `list_presets`, `save_preset`, `edit_preset`, `randomize_processor`, `set_plugin_sandbox`, `add_effect`, `remove_effect`, `set_effect`, `move_effect`, `replace_effect`, `unmute_all_mixer_tracks`, `set_processor_param`, `set_pitch_correction`, `set_stutter_pattern`, `set_effect_impulse`, `create_automation`, `set_automation_points`, `delete_automation`, `create_peak_controller`, `set_peak_controller`, `link_peak_controller`, `unlink_peak_controller`, `delete_peak_controller`, `select_take`, `create_internal_controller`, `set_internal_controller`, `link_internal_controller`, `unlink_internal_controller`, `delete_internal_controller` |
| Render | `render_wav` (returns path, duration, peak, RMS, loudness, the project tempo and tempo and key estimates), `render_stems`, `render_report`, `consolidate_clips`, `bounce_pattern`, `resample`, `analyze_audio`, `edit_audio_file`, `edit_pitch` |
| MIDI | `export_midi`, `import_midi`, `link_controller`, `unlink_controller`, `list_controller_links` |
| Mix assistant and set builder | `mix_analyze`, `mix_apply_suggestions`, `set_plan`, `set_build`, `set_render` |
| Reference songs | `analyze_reference`, `plan_from_reference`, `build_from_reference`, `compare_to_reference` |
| Live only | `play`, `stop`, `set_play_mode`, `set_position`, `select_pattern`, `show_panel`, `select_channel`, `open_piano_roll`, `edit_pattern`, `set_edit_patterns_in`, `set_ghost_notes`, `describe_ui`, `dump_score_log`, `set_record_filter`, `open_audio_editor`, `open_pitch_editor`, `read_visualizer`, `read_effect_meters`, `set_theme`, `reload_plugin`, `set_sandbox_default` |

`search_samples` filters by name words and by analysis: class, one-shot or loop, tempo range and key. Analysis filters only see files that `analyze_folder` has analyzed; results are cached by path, size and modification time. The cache carries an analysis version, so after an upgrade that changes analysis every file reads as unanalyzed until `analyze_folder` runs again.

Sample classes are `kick`, `snare`, `clap`, `hat`, `open_hat`, `cymbal`, `rim`, `perc`, `bass`, `808`, `tonal`, `vocal`, `chant`, `fx`, `riser` and `loop`.

- Names come first. The file stem, then up to three parent folders (innermost first), are split into words at punctuation, spaces and letter-digit boundaries. A word matches a known word directly, without a plural ending, or by starting or ending with a known word of 4 or more letters: `snares/`, `Cclaps/`, `hats/`, `chants/`, `808s/`, `Open Hat 2.wav`, `rim`, `fx`, `riser`, `scratch`, `vox` and `tag` all count. The first name with a class word decides, so `Bass/rain.wav` is `fx`. Inside one name the more specific class wins: `808 Kick` is a kick, `Snare Rim` a rim. The word tables live in `crates/analysis/src/path_class/config.rs`.
- Without a class word, the audio decides. A quiet start with a late peak is a riser, a low pitched hit is a kick (short) or an 808 (rings on), and a one-shot with three or more onsets is fx. Hits split by low energy, noisiness (spectral flatness inside the sound's own band), brightness and 150 to 500 Hz body into kick, hat, open hat, snare, clap, rim and perc. Low sounds without a steady pitch (rain, wooshes) are fx, not bass.
- Every analysis reports `class`, `audio_class` (the audio guess alone) and `class_source` (`path` or `audio`).
- Filters match families: `hat` also returns `open_hat`, `perc` returns `rim`, `bass` returns `808`, `vocal` returns `chant`, `fx` returns `riser`, and `loop` returns anything that plays as a loop.

Loops report a `key`. One-shots report `root_pitch` instead (`key` is null): `midi` (60 is C4, the sampler's default root key), `name` such as `A1`, `hz`, `cents` (-50 to 50) and `confidence`. It comes from YIN on the first 1.5 s, taking the median of the longest run of frames that hold one pitch within 35 cents, so an 808's opening glide is skipped. Noisy hits get none. Pass `root_pitch.midi` as `root_key` to `add_sampler_channel` or `set_channel` so the sample plays in tune. A `key` filter matches loops by key and one-shots by root note (the tonic, or the relative key's tonic when `relative` is on).

The compose helpers return `notes` arrays in the shape `write_notes` takes, so a client passes them through unchanged.

The helpers aim for notes a producer would write. Velocities follow the beat (downbeat, backbeat, beat, offbeat, sixteenth) scaled by each genre's dynamics, so nothing comes out as flat 1.0 hits. Every note generator applies a subtle humanize by default, seeded by `seed`, that keeps each note's end in place and never overlaps a note on the same key. Pass `"humanize": {"timing_ticks": 0, "velocity": 0}` to turn it off. Every new argument below is optional; older calls still work.

| Tool | Optional arguments | Behaviour |
| --- | --- | --- |
| `chord_progression`, `voice_chords` | `voice_leading` (default true), `rhythm` (`sustained`, `stabs`, `pumps`, `broken`), `extension` (`none`, `sevenths`, `ninths`), `voicing`, `velocity`, `humanize`; `voice_chords` also takes `key`, `genre` and `seed` | Each chord takes the voicing with the least movement from the one before, holding common tones, with a pull toward the genre's register. With a key, the genre's 7ths and 9ths are added diatonically to plain triads (lofi and rnb 9ths, house and dnb 7ths); `chords` returns the extended chords and `chord_names` their symbols. Genres pick a rhythm (house stabs, techno and pop pumps, rnb broken chords) and cinematic and ambient spread the voicing. `numerals` already takes explicit roman numerals. `b` and `#` move the major scale's degree, so `bII` is a semitone above the tonic in phrygian too, and `bVI` equals `VI` in a minor key. |
| `drum_groove`, `write_drum_groove` | `seed`, `variant`, `fills` (default true), `crash`, `swing`, `grid`, `humanize` | Two pattern variants per genre with ghost notes and open hats that choke the closed hat. Trap and drill roll their hats (`ratchets` per step). Grooves of 4 bars or more fill the last beat of every 4th bar and the last two beats of every 8th; `fill_bars` lists them. `crash` adds a crash lane at the start and after each 8-bar fill; `write_drum_groove` also adds it when a channel is mapped to the `crash` lane. `grid` takes reference lanes, `[{"lane": "kick", "steps": [16 values 0-1]}]`: 1 always plays, 0 never does, values between are drawn per bar from the seed and play softer. Jerk and UK jerk stay sparse: 6 to 10 notes a bar at double time, enforced per bar (every hit of a roll counts; a crowded bar first loses its rolls, then its softest perc, hat, clap or snare hits, while kicks, crashes and `grid` lanes stay), snare or snap on beat 3, a ghost snare before every second bar, open hats on beats 1 and 3. Their 8-bar fill is a half-bar drum cut. Jersey club plays the five-kick bounce, plugg and pluggnb a half-time clap on beat 3, rage sparse hats. `drum_groove` notes sit at key 60, and each lane reports its Drum Synth `kit_key` (null for crash). `write_drum_groove` maps each lane to `{lane, channel, key?}`: several lanes may share one kit channel (they are merged into one write, so none replaces another), and a lane plays its `key`, else a sampler's root key, else the General MIDI key on Drum Synth (36 kick, 38 snare, 39 clap, 42 closed hat, 46 open hat, 37 perc; it has no crash, so a crash lane there is refused), else 60. `written` reports each lane's key. |
| `bassline` | `genre`, `kick`, `beats`, `busyness`, `approach`, `seed`, `humanize`; `rhythm` adds `glide808`, `rolling` and `stabs` | Without a rhythm the genre picks one: 808 glides for trap and drill, offbeat for house and techno, rolling for dnb, sustained sub for ambient and cinematic. `kick` locks hits to a kick grid. `beats` is a per-beat list of semitones above each chord root, null for a rest. `busyness` 0 to 1 thins or splits hits. `approach` (`none`, `chromatic`, `fifth`, `octave`) leads into each new root. 808 notes carry `"glide": "portamento"`, which `write_notes` accepts. `stabs` plays short root hits on the one, its pickup and the off-beats, the jerk bass without an 808; pass a `song_plan` section's `bass` as `rhythm`. |
| `arpeggio` | `genre`, `humanize` | Metric accents and humanize. |
| `motif` | `chords`, `steps_per_chord`, `genre`, `humanize` | Call and response phrases of up to two bars on one rhythm, with rests closing each half. Strong beats land on chord tones (the tonic triad without chords), motion is mostly stepwise and leaps resolve by step. Later phrases repeat the first with new endings, and the last note lands on the tonic or a tone of the last chord. |
| `song_plan` | | Each section also lists `entering` and `exiting` parts, `fill_at_end` and `crash_at_start`, and the plan has a per-bar `energy` curve. Intros are sparse, builds add a riser, breaks drop the drums and drops and choruses play every part. Jerk, UK jerk, rage and jersey club sections also carry `bass` (a `bassline` rhythm: `stabs` or an 808 rhythm, alternating by section) and `moves` (`drum_cut`, `pause`, `melody_mute`, `underwater`, `clap_switch`), each with its bar, step and length in ticks. Older genres leave both out. |

### Readback

The MCP server adds a `state` key to the result of every tool that maps to one `Command`. It reads it right after the edit with the same queries a client would send (`project_snapshot`, `project_info`, `get_mixer_track`, `get_processor_params`), so it looks the same in live and headless mode. The wire protocol does not change.

| Tools | `state` |
| --- | --- |
| `set_tempo`, `set_time_signature`, `set_swing`, `set_mpe` | the `project_info` view |
| `add_sampler_channel`, `add_instrument_channel`, `add_layer_channel`, `set_channel`, `clone_channel`, `assign_free_mixer_track`, `load_slicer_loop`, `load_drum_pad`, `load_grain_sample`, `chop_audio` | the channel's snapshot entry (the clone's for `clone_channel`) |
| `move_channel` | `{channels: [...]}`: channel ids in rack order |
| `create_pattern`, `set_pattern` | the pattern's snapshot entry with its lanes |
| `rename_channel_group` | `{groups}`: each filter group in use with its channel ids |
| `set_steps`, `fill_steps`, `transform_steps`, `write_notes`, `clear_notes`, `transform_notes`, `dump_slices` | `{pattern, length, lane}`; `lane` is the touched channel's lane summary, null when it has no notes left |
| `add_playlist_track`, `set_playlist_track` | the track's snapshot entry |
| `place_pattern_clips`, `place_audio_clip`, `move_clips`, `resize_clips`, `chop_clips` | `{clips: [...]}` with the placed, moved, resized or chopped clips (chop lists every piece, left to right per clip) |
| `set_audio_clip_fades`, `set_audio_clip_stretch`, `set_audio_clip_gain` | the clip's snapshot entry with its `audio` settings |
| `set_clips_muted`, `set_clip_source` | the clips' snapshot entries |
| `set_mixer_track`, `set_mixer_send`, `add_effect`, `remove_effect`, `move_effect`, `replace_effect` | the mixer track as `get_mixer_track` returns it |
| `move_pattern` | `{patterns: [...]}`: pattern ids in selector order |
| `set_effect` | `{mixer_track, effect}` |
| `set_plugin_sandbox` | `{mixer_track, effect}` for an effect, the channel's snapshot entry for an instrument |
| `set_processor_param` | `{owner, param}` with the parameter's id, range and new value |
| `set_effect_impulse` | `{owner, params}` with every parameter of the convolver slot |
| `set_stutter_pattern` | `{owner, params}` with every parameter of the Reelcut slot |
| `load_preset`, `randomize_processor` | `{owner, params}` with every parameter of the channel or slot |
| `create_automation`, `set_automation_points` | `{automation, clip}` with the envelope summary and its clip, if placed |
| `create_peak_controller`, `set_peak_controller`, `link_peak_controller`, `unlink_peak_controller`, `create_internal_controller`, `set_internal_controller`, `link_internal_controller`, `unlink_internal_controller` | `{controller}` with the controller's snapshot entry |
| `delete_*`, `delete_clips`, `unmute_all_mixer_tracks` | none; read `project_snapshot` for the mixer after an unmute |

`arrange_sections` repeats each part's pattern across every section its element plays in. A section may carry `patterns: [{element, pattern}]` to play another pattern for that element there only (a busier drum loop in the drop, say) on the part's track; an element named there needs a part. song_plan sections pass through unchanged.

`apply_batch`, `write_drum_groove`, `arrange_sections` and the mix assistant tools return their own results without `state`; read back with `project_snapshot`.

A failed readback never fails the tool, since the edit is already applied and a retry would apply it twice. The result then has `state: null` and a `state_error` message.

### Sampling

`analyze_audio`, `chop_audio`, `chop_pattern` and `resample` make a loop: measure a sound, put its parts on keys, play them in a new order, render that to audio, and start again from the new clip.

- A source is `{"from": "file", "path"}` (a library file), `{"from": "clip", "clip"}` (only the part the clip plays) or `{"from": "channel", "channel"}` (the sample of a sampler, audio clip or slicer channel). Times in requests and results are seconds from the start of the file.
- `slicing` takes the modes of `load_slicer_loop` and defaults to `syllables`: the audio is split at its onsets and at pitch changes, and the pauses are left out, so a slice ends where its sound does. `ranges` takes `[start, end]` pairs that may leave gaps or overlap. Both keep each slice's own end; the other modes run to the next slice.
- `analyze_audio` returns `segments` with RMS level and, where the part holds a steady pitch, the nearest MIDI `note` and its offset in `cents`. Tempo, key and pitch are estimates.
- `chop_audio` adds a Loop Slicer channel, or reloads `channel`. `keys: "pitch"` puts each slice on the key it was sung on, tuned to it; when two slices share a note, the later one takes the nearest free key and is transposed to it, and slices without a pitch go above the others. An entry of `slices` without `slice` sets every slice, and later entries win. Reloading resets the slice settings and keeps the channel's base key and envelope. Drum Pads cannot play part of a file, so the slicer is the only target.
- `chop_pattern` replaces the channel's lane. Hits come every `grid` ticks or on the ticks of `rhythm`; `order` picks the slice of each hit, and `pitches` cycles over the hits. A roll repeats one hit until the next hit at most, and its `semitones` are added per repeat. The Loop Slicer has no per-note pitch, so a pitched hit gets a key of its own in the slicer's key map.
- `resample` renders at unity through the insert effects with a neutral master, as `consolidate_clips` does, with the tail cut by default so the file fills the range. A mixer track is rendered soloed, with the tracks that feed it. A channel is rendered alone, so sidechains from other channels do not duck it.
- Mode `replace` takes the source out of the range: clips are cut at the edges, clips that hold nothing else are deleted, and a clip whose pattern also plays other channels gets a copy of that pattern without the source. The original pattern stays. `replaced` lists the clips it touched. It fails with nothing changed when the source has no clips there.
- Without `dir` the file goes to `Rendered` next to the saved project. Mode `file` and unsaved projects use the `Renders` library folder instead, so the other tools can read the result.
- The app has the same command: "Resample to audio" and "Replace with audio" in the channel and mixer track menus, over the loop region or the whole song. The Loop Slicer's Slice menu cuts at syllables.

### Render, stems and consolidate

- `render_wav` measures the file it wrote: sample peak, RMS and BS.1770 integrated loudness with channel power summed before gating, the same code `render_report` and `mix_analyze` use, so they agree on the same span. `measured.tempo_bpm` is the project tempo. `tempo_estimate_bpm` is the tempo heard in the audio, halved or doubled toward the project tempo so a 190 BPM song does not read as 95. `key_estimate` is the key heard in the audio, with `key_estimate_relative` (A major for F# minor) and `key_confidence`, because a chromagram cannot always tell a key from its relative. The project stores no key, so both are guesses.
- `render_wav` picks the format from the path extension (`.wav`, `.flac`, `.mp3`, `.ogg`); `format` must agree with it when given. `bit_depth` is `pcm16` (default), `pcm24` or `float32`; float32 is WAV only, and FLAC takes pcm16 or pcm24. MP3 is constant bitrate (`mp3_kbps`, default 320) and stores 8 to 48 kHz only. Ogg Vorbis uses `ogg_quality` -1 to 10 (default 6). The encoders are pure Rust: flacenc, rusty_mp3 and oxivorbis.
- `tail`: `leave` keeps one second after the end (the old behaviour), `cut` stops at the end, `wrap` mixes the tail onto the start and keeps the file as long as the stretch, for loops.
- `range`: `song` (default), `loop_region` (the playlist time selection; an error when none is set), or `{"ticks": {"start", "end"}}`.
- WAV with a leave or cut tail and no level setting streams to disk. Wrap, a level setting and the compressed formats hold the render in memory first, about 23 MB per stereo minute at 48 kHz.
- `pattern` renders that pattern alone from tick 0 (FL's pattern mode): a copy of the project whose playlist holds only one clip of it, on the first track, unmuted, with no song automation and no loop region. `range` then counts from the pattern start.
- `dither` (default true) adds triangular (TPDF) dither of one LSB peak before rounding to `pcm16` or `pcm24`, in WAV and FLAC. `float32` is not a reduction and is never dithered; MP3 and Ogg take the float mix and are not dithered either. The noise has a fixed seed, so a render repeats bit for bit.
- `level` runs once the whole render is measured. `off` (default) leaves it. `{"normalize": {"ceiling_dbfs"}}` scales the sample peak to the ceiling (default 0 dBFS). `{"loudness": {"lufs", "true_peak_dbtp"}}` scales toward the integrated loudness (-70 to 0 LUFS) but never past the true-peak ceiling (default -1 dBTP). It is gain only, with no limiter, so a loud target under a low ceiling stops short: read `loudness` to see where it landed.
- `loudness` in the reply is the export's own ITU-R BS.1770-4 meter: K-weighted, 400 ms blocks with 75% overlap, -70 LUFS absolute and -10 LU relative gates, channel power summed, and true peak from 4x oversampling (2x from 96 kHz, none from 192 kHz). It reads the float mix after the level gain and before dither and encoding, so MP3 and Ogg can land a little off in true peak. `measured.loudness_lufs` comes from decoding the file and agrees within a fraction of a LU. A 1 kHz sine at -20 dBFS peak on both channels reads -20.0 LUFS (each channel -23.01 LUFS, summed +3.01 dB).
- `render_stems` writes `<name> - Master.<ext>` and `<name> - NN <track>.<ext>` into an existing folder. `name` defaults to the project name. Inserts fed by a channel get a file, plus the inserts they route or send to; muted inserts are skipped. Each track file is that insert soloed through the master, so it carries master effects, and a bus file also holds the inserts that feed it. With flat routing and no master effects the track files sum to the master; master effects that are not linear, such as a limiter or compressor, break the sum. A `level` setting is worked out on the master file, and every track file gets the same gain, so the sum still holds. Each file reports its own `loudness`.
- `consolidate_clips` renders the chosen pattern or audio clips (plus all automation) over the stretch they cover, as 32-bit float WAV with the chosen tail, then deletes them and places one audio clip at the earliest clip's start on its track. Insert effects are baked in. The master strip is neutral in the render because the new clip plays through it, except for a 3 dB lift that cancels the centre pan law the clip's voice applies, so the clip plays at the level of what it replaced. The file is `Consolidated N.wav` in `dir`, or in a `Rendered` folder next to the saved project; an unsaved project needs `dir`. The swap is one undo step; undo leaves the file on disk.
- `bounce_pattern` renders one pattern as if a clip of it sat at `start` on `track`, with the same settings and file naming as `consolidate_clips`, then places the audio clip there. Nothing is deleted: the pattern and its clips stay, so mute or delete them yourself. The track is unmuted in the render copy only. The placement is one undo step.
- Headless, these all use the session's registry, so hosted plugins from the scan cache play. Live, `render_wav` and `render_stems` render a copy of the app's project with the built-in processors only. `consolidate_clips`, `bounce_pattern` and `resample` in live mode render through the app's own processors and loaded samples at the engine rate, the same way the playlist's Consolidate menu item does, so plugin channels are not bounced to silence.

### Groove density and section loudness

`pattern_stats` and `render_report` let an agent check a beat without listening to it, for example to catch a drum part with 20 hits per bar.

- `pattern_stats` reads the project only. Per pattern it reports `bars` (whole bars of the pattern length), total `hits` and `hits_per_bar` (mean, min, max; empty bars count). A hit is an unmuted note that starts inside the pattern length. A channel with `loop_steps` counts what plays: its first steps repeat to the end of the pattern, and notes after them are silent. `overlaps` counts the ticks where two or more lanes start a hit (`stacked_ticks`, `per_bar`) and the most lanes on one tick (`max_lanes`). Per lane: `hits`, `hits_per_bar`, `velocity` (mean, population standard deviation as `spread`, min and max; null without hits) and the four most used `common_steps` of the bar (sixteenths from 0, most hits first).
- Sections are the marker ranges: each marker runs to the next one, the last to the end of the last clip, and an unnamed section covers the stretch before the first marker. Without markers the song is cut into unnamed 8-bar blocks. Each section has its ticks, its song seconds (following tempo automation), the pattern and audio clip names that play in it, `elements` (channels that hit, most hits first, with hits per bar), `hits_per_bar` and `drum_hits_per_bar`. Pattern clips loop their pattern the way the engine plays them. Muted clips, playlist tracks and channels count as silent.
- `drum` is a heuristic: a channel is a drum when its name or its sampler's sample file name contains a drum word (kick, snare, clap, hat, cymbal, crash, ride, perc, tom, rim, shaker, snap, drum, conga, bongo, cowbell, tamb). A layer channel is a drum when its own name or one of its children's names is. Audio clip channels never are. The query has only the project, so it does not use the library's sample classes. `drum_only: true` drops other lanes from the pattern figures and other channels from section `elements` and `hits_per_bar`; `drum_hits_per_bar` is always drum-only. `pattern` limits the pattern list to one pattern; sections still cover the whole song.
- `render_report` reads the sections from `pattern_stats`, renders the song with `render_stems` (32-bit float WAV, cut tail, whole song) into a temp folder, and measures each file over each section's seconds: sample peak in dBFS and integrated loudness in LUFS (BS.1770 as in `render_wav`, summing channel power). Loudness is null for a stretch under 400 ms or one gated to silence. Each track also has `playing`: whether a channel feeding it (directly, through a layer, or through `route_to` and non-sidechain sends) has notes or audio clips in the section, read from `pattern_stats` elements and the project snapshot. A track with `playing: false` gets null loudness even when its stem is not silent, since each stem runs through the master chain and noisy master effects or tails would otherwise read as about -45 LUFS. `whole_song` is the master over the full render. `tracks: false` renders the master alone, one pass instead of one per track. The temp folder is removed afterwards and the project is not changed. It renders the way `render_stems` does, so live mode uses the built-in processors only.

### Audio editor and visualizers

- `edit_audio_file` loads `source` (a library sample) at its native rate, applies `ops` in order and writes `output` as 32-bit float WAV through a `.partial` file and a rename. Ops: `cut`, `copy`, `paste`, `delete`, `trim`, `silence`, `normalize`, `remove_dc`, `crossfade_loop`, `learn_noise`, `reduce_noise`, `reverse`, `fade_in`, `fade_out`, `gain`, `isolate`, `insert_silence`. Ranges are in frames; `silence`, `normalize`, `remove_dc`, `crossfade_loop`, `reduce_noise`, `reverse`, `gain` and `isolate` without a range cover the whole file. `copy` and `cut` fill a clipboard that a later `paste` in the same call uses. An edit that would leave no frames fails.
- `isolate` keeps one `part` of the sound and drops the rest. `harmonic` (held tones) and `percussive` (hits, consonants, noise) come from median filtering the spectrum, and add up to the original. `mid` is what left and right share and `side` how they differ; both need a stereo file. This is arithmetic on the spectrum, not a trained model: it thins drums out of a chord loop or finds the wide part of a mix, but it does not pull a clean vocal out of a full song. It works offline only. The app's audio editor has no button for it.
- `normalize` aims at `peak_db` (default 0 dBFS) or at `lufs`, the BS.1770 integrated loudness of the range, but not both. Loudness normalizing does not limit, so a high target can push peaks past 0 dBFS; the reply's `peak` shows it. The fades take the clip fade `curve` names.
- `learn_noise` measures a range of 2048 or more frames that holds only noise, and a later `reduce_noise` in the same call subtracts that spectrum. `amount` 1 lowers the noise by up to 36 dB; the default 0.7 lowers steady noise by about 16 dB.
- `crossfade_loop` blends `fade` frames from before the loop into its end, so the loop repeats without a click. A loop that starts at frame 0 has nothing before it, so its own first frames are used and it gets `fade` shorter.
- `snap` moves every range end and position to the nearest zero crossing within 10 ms.
- `replace` points an audio clip (`{"clip": id}`) or a sampler, Grain Cloud or audio clip channel (`{"channel": id}`) at the written file in one undo step. Without `source` the edit reads the file that target plays now. A clip that shares its channel with other clips gets its own channel, so the others keep their sound, and clips that run past the end of the new audio are cut to it. `replace` and `place` cannot be used together.
- `replace_sample` does the same swap for a file that already exists. It has no tool of its own: send it through `apply_batch`.
- With `replace` and no `output`, the file goes to a `Samples` folder beside the project as `<source stem> edit.wav`, so the project needs to be saved first. Without either, `edit_audio_file` writes `<source stem> edit.wav` (then `edit 2.wav` and so on) into a `Renders` folder in the cache directory (`FEATHERDAW_CACHE_DIR` or the platform cache). The server registers that folder in the library folder list on first use, so `add_sampler_channel` and the samplers accept the file and nothing is written into the user's kits. The running app reads the folder list at start, so its browser shows the folder after a restart; MCP tools read it fresh on every call.
- `output` must be an absolute `.wav` path. It may not be the source unless `overwrite` is true. With `place`, the new file goes on the playlist as an audio clip at `start` on `track`, one undo step; if placing fails, a file the call created is removed.
- The app's audio editor panel does the same edits on background threads, with undo and redo. "Save to project" writes to the `Samples` folder and points the clip or channel the audio was opened from at the new file. "Save as" replaces the original only when the user picks it in the system dialog. It opens from the playlist clip menu ("Edit audio..."), a sampler's menu in the channel rack ("Edit sample") and the sampler's Edit button. `open_audio_editor` opens it on a library file with no target; `describe_ui` reports the open file as `audio_editor_file`. Unsaved panel edits are not visible over MCP, and neither is the panel's Record button, which records the audio input into the open file: an agent has nothing to play into it.
- `openstudio.visualizer` and `openstudio.spectrum` pass audio through unchanged. They write into a lock-free ring that the effect editor reads every frame to draw the scope, spectrum, spectrogram and meters. `read_visualizer` reads the same ring in the app: peak and RMS in dBFS per channel and `bands` log-spaced spectrum bands (default 16, max 128). It is live only, since a headless session has no running engine; headless, the effects still render as pass-through.
- Every other built-in effect except the Tuner and Pitch Corrector carries live meters that its editor draws: input and output peaks, gain reduction for dynamics, and the output's correlation and width. The processor writes them into atomics after each block (`MeterTap`). `read_effect_meters` reads them in the app: peaks in dBFS per channel, `reduction_db` (0 or more), `correlation` (-1 to 1) and `width` (0 to 1). It is live only for the same reason as `read_visualizer`; a slot without meters returns `invalid_argument`.

### Pitch editor

- `edit_pitch` works on one voice at a time: chords and full mixes give no useful notes. Detection (`crates/media/src/pitch/`) runs the pitch detector of the Pitch Corrector every 5 ms and splits the pitch into notes, so vibrato and scoops stay inside a note. The same file always gives the same notes, so note indexes from `detect` hold in the next call.
- A `render` with `clip` saves the edited notes in the project, next to the clip. Later calls on that clip start from the original recording with those edits, whoever made them, so `edits` add to them and nothing is processed twice. `detect` and `to_midi` save nothing, and calls with `source` start clean each time and carry every edit. To take everything back, `undo`, or render with one edit `{"reset": true}`. `edits` run in order on the notes as earlier edits left them: a split or join renumbers the notes after it. Without `note`, an edit applies to every note.
- Give `clip` or `source`. Saved edits count only while the clip plays the file they were saved for. If the clip was pointed at another file, or the recording is missing, a call starts from the file the clip plays. If the recording was replaced by one of another length, its notes are detected again. A copy of a rendered clip shares its edits until it gets its own.
- The project file keeps the edits in `pitch_edits`, and panels newer than the first six in `more_panels`. Older builds skip both fields: they open the project, play the renders and drop the note edits when they save.
- `semitones` counts from the pitch as sung and `key` names the target. `root`, `scale` and `correction` pull every note's centre towards the scale; a note's own `correction` wins. `drift` and `vibrato` scale the slow and fast movement around the centre. `start` and `end` are seconds in the result and stretch the audio: a touching neighbour gives or takes the time.
- `render` uses pitch-synchronous overlap-add, which moves the pitch and leaves the formants where they were; `formant` moves them on their own. It writes `<source name> tuned.wav`, numbered when taken, as 32-bit float at the source's rate. It never replaces a file. The folder is `dir`, else `Rendered` next to the project file, else, for an unsaved project, the server's Renders library folder.
- With `clip`, `render` points that clip at the new file in one undo step. If other clips play the same channel, the clip gets a copy of the channel, so they keep their sound. If the swap fails, the new file is removed.
- `to_midi` writes the edited notes to a new pattern on `channel`, or on a new synth channel. With `clip`, times follow the clip's offset, stretch and pitch, and notes outside the clip are left out: put the pattern where the clip starts to double it. A clip that plays in reverse is refused.
- The app's pitch editor, Plume, does the same work by hand with its own undo history. It opens from the playlist clip menu ("Edit pitch...") and the sampler's Pitch button. For an unsaved project it renders beside the source. `open_pitch_editor` opens it on a clip or library file. Each edit of a clip in the panel is saved in the project as one undo step, so `edit_pitch` on that clip sees it before it is rendered. Edits of a file opened without a clip are not saved.

### Mix assistant and set builder

These tools come from `crates/mixassist` through the adapter in `crates/mcp/src/tools/mixassist.rs`, which is listed in `extension::registered()`. Names, descriptions and input schemas come from `studio_mixassist::tool_specs()`.

| Tool | What it does | Changes the project |
| --- | --- | --- |
| `mix_analyze` | Renders each mixer insert offline, measures it and returns a plan of routing, pan, EQ, compression, fader and master limiter commands, with a report and a text summary | No |
| `mix_apply_suggestions` | Applies a plan from `mix_analyze` or `set_plan` | Yes, one undo step per stage |
| `set_plan` | Analyzes library audio files, orders them and plans a set with loudness matching and crossfade automation | No |
| `set_build` | Plans like `set_plan` and applies the plan | Yes, one undo step per stage |
| `set_render` | Renders the project to a WAV file and reports peak, clipping and silent gaps | No (writes the WAV) |

A plan is a list of stages, each a list of commands with an undo label. Later stages use ids that earlier stages create, predicted from the project's id counter. The apply tools first apply the whole plan to a copy of the project, so a bad plan fails before anything changes. Then each stage goes out as one `Batch` request through the same path as `apply_batch`, so path rules apply and each stage is one undo step. If a stage is refused, or returns other ids than planned, the stages before it are undone and the tool fails. If the connection to the app breaks, nothing is undone, since the state is unknown.

`mix_analyze` takes optional `genre` and `target_lufs`. Without a genre the generic rules apply as before: master peak -6 dBFS before the limiter, -14 LUFS. A genre (any `genre_profile` genre) aims the limiter at the genre's loudness from `genre_profile`'s `mix` (jerk and rage about -10.5 LUFS), stages faders to a -3 dBFS peak and never below 0.3, so hot kits keep their level and the limiter does the rest, and adds a note when the output still falls 1 dB or more short. For rap genres (`mix.center_core`) inserts, or channels feeding them, named with a word starting kick, snare, clap, snap, 808, bass, vocal or vox stay centered whatever their sound class. An explicit `target_lufs` or `target_peak_dbfs` wins over the genre. With or without a genre, a low-band masking hint between two inserts is dropped, with a note, when one already ducks under the other through a sidechain send into a compressor or a peak controller. A peak controller counts when it follows one insert and turns down anything on the other's path to master: a fader, a channel, or a parameter of an instrument or effect there, such as Floorline's Output. The tool adds no `Command`, so `PROTOCOL_VERSION` stays 23.

Set tracks must be inside the library folders, as for `place_audio_clip`. `set_render` follows the render path rules: an absolute `.wav` path in an existing folder.

Mode rules:

- Headless: the tools read the session's project directly.
- Live: the wire protocol has no full project read, so the tools load the project from its file. They fail while the app's project has no file or has unsaved changes, and when the file names missing samples. Call `save_project` first, and again after `set_build` or `mix_apply_suggestions` before the next tool of this group. Applying still goes to the app, one batch per stage.
- Plans, measurements and `set_render` use the built-in processors only, in both modes. Channels that play hosted plugins measure as silent, and `set_render` does not include them; use `render_wav` in live mode for a render through the app.
- Processor checks run against the project as it is before each batch, in the session and in the app. The planner already splits plans so that a stage never sets a parameter of an effect added in the same stage.

### Reference songs

These tools come from `crates/reference` through the adapter in `crates/mcp/src/tools/reference.rs`, listed in `extension::registered()` after the mix assistant. Names, descriptions and input schemas come from `studio_reference::tool_specs()`. They give a client one loop for "make a song like this one":

1. `analyze_reference` on the reference file. Read the confidences and pass `overrides` for anything you know better.
2. `new_project`, then `build_from_reference`.
3. `compare_to_reference` renders the project and scores it.
4. Apply its suggestions, or rebuild with other overrides or another `seed`.
5. `compare_to_reference` again.

| Tool | What it does | Changes the project |
| --- | --- | --- |
| `analyze_reference` | Runs the song analyzer and returns the raw `SongAnalysis`, a `StyleProfile` and a text summary | No |
| `plan_from_reference` | Returns the profile and a staged command plan that rebuilds the reference's style on the open project | No |
| `build_from_reference` | Plans like `plan_from_reference` and applies the plan stage by stage, like `mix_apply_suggestions`. With `mix: true` the `mix_analyze` plan (aimed at the reference's loudness) is appended | Yes, one undo step per stage |
| `compare_to_reference` | Renders the open project with `SessionCommand::Render` (or reads `rendered_path`), analyzes the render and returns a 0 to 100 score, per-dimension scores, raw diffs and suggestions phrased as tool calls | No (writes a temporary WAV) |

Style, not copy. The tempo, meter, key, chord loop (as numerals), drum grid, bass movement (busyness and a per-beat pattern relative to each chord root), section structure (which parts play where), sound roles and mix targets carry over. Melodies are new: the lead is a `motif` generated in the key over the loop, never transcribed. The chords and bass are regenerated from the loop with the compose helpers, and the reference audio never enters the project.

The profile has one field per aspect, each `{value, confidence, source}`. `confidence` runs from 0 to 1. `source` is `analyzed` (the song analyzer measured it), `override` (the client gave it; confidence 1), `derived` (worked out from analyzed values, such as the genre guess, the sound roles, or a key read from the chord loop when the analyzer finds none) or `default` (nothing usable was found and a genre default stands in; confidence 0). `compare_to_reference` scores a `default` key as 0, so a guess never counts as a match. `warnings` lists what the analyzer and the profile were unsure about.

The profile corrects known analyzer weak spots:

- Drum grid leakage between bands. A kick step under 0.8 of the step before is a tail. A snare step under half the hat value on that step is hat leakage. A hat step under 0.9 of the kick or snare on that step is leakage too. Values under 0.15 are dropped.
- The relative major or minor swap. Both keys are scored by how long their tonic chords last, by bass notes on the tonic, and by the chords that open phrases (song start and end, section starts), each weighted as one loop length. The relative key wins only by a margin of 1.25.
- The 4/4 assumption and double tempo, through overrides. `time_signature` sets the project meter. `half_time` halves the tempo, the bar counts and the chord lengths, and stretches the drum grid over two analyzed bars.

`overrides` takes `bpm`, `key` (`{"root": "A", "scale": "minor"}`), `genre`, `progression` (numerals in the key), `time_signature` and `half_time`. `options` takes:

- `seed`: same seed, same song.
- `similarity`: `close` (default) or `loose`. `close` plays the cleaned grid with solid hits always on, keeps the reference bass pattern, and leaves out fills and extensions. When the reference is sustained, chords are held. `loose` treats the grid as probabilities and uses genre fills, rhythms and extensions.
- `bars`: build at most this many bars.
- `parts`: any of `kick`, `snare`, `hats`, `bass`, `chords`, `lead`. A part the reference never plays goes into its drops. Left out, the rebuild plays every part the reference has, plus a lead in the drops when the analyzer heard none, so every rebuild has a new melody.
- Meters other than 4/4 (`time_signature` override) cut or wrap the reference's one-bar drum grid to the new bar length. They plan and apply cleanly but are not checked by ear.
- `master`: defaults to true.

The plan has these stages:

1. Tempo and meter.
2. One instrument channel per part, each with the palette preset ranked first for its role. Brightness comes from the reference's spectral centroid, the genre from the override or the guess. Each part gets its own mixer insert, name and fader.
3. One pattern per section variant (group, length and parts).
4. One playlist track with a clip per section.
5. Insert chains from the palette's FX recipes.
6. Their settings, plus a master EQ (shelves and three peaks on at 0 dB), a soft clipper and a limiter.
7. Limiter gain toward the reference's integrated loudness, measured from a render of the planned project.

Sidechain pumping is not planned yet.

Comparison weights, out of 100: tempo 15, key 15, chord loop 20 (best rotation, root and minor or major family), drum grid 15, section energy curve 10 (correlation of per-bar energy resampled to 64 points), band balance 10, loudness 10 and width 5.

Suggestions name the master EQ band and limiter slot with absolute values when the project can be read. Otherwise they say which effect to add. When the key, loop or drums drift, the suggestion is a `build_from_reference` call with them pinned.

Mode rules:

- Headless: the tools read the session's project directly.
- Live: `plan_from_reference` and `build_from_reference` load the project from its file, as the mix assistant does. They fail while the app's project has no file or has unsaved changes, so call `save_project` first. Applying goes to the app, one batch per stage. `compare_to_reference` renders through the app, so hosted plugins are heard. It names master effects only when the project is saved; otherwise it suggests generic moves.
- Plans and the loudness measurement use the built-in processors only.

`studio-reference` reuses `studio_mixassist::Recorder` (now public) to predict ids, and `Params` to look up parameters by name. Applying uses the mix assistant adapter's `run_plan`, so drift checks and rollback match `mix_apply_suggestions`. The tools add no `Command` and no wire format change, so `PROTOCOL_VERSION` stays 23. Song analyses are cached in memory by path, size and modification time. Overrides apply after the cache lookup.

### Example session

A client asked for "a dark 4-bar house groove" might call:

1. `connection_status` returns `{"mode": "headless", ...}`.
2. `analyze_folder {}`, then `search_samples {"class": "kick"}` and `search_samples {"class": "bass"}` to pick sample paths.
3. `genre_profile {"genre": "house"}` for a tempo, then `set_tempo {"bpm": 124}`.
4. `chord_progression {"key": {"root": "A", "scale": "minor"}, "vibe": "dark", "genre": "house"}` returns `chords` and voice-led house stab `notes`.
5. `bassline {"chords": <chords>, "genre": "house"}` returns an offbeat bassline with lead-in notes.
6. `add_sampler_channel {"sample": "<kick path>"}` and the same for the bass sample return channel ids.
7. `create_pattern {"name": "Groove", "length_steps": 64}` returns a pattern id.
8. `write_drum_groove {"pattern": 5, "genre": "house", "steps": 64, "channels": [{"lane": "kick", "channel": 6}]}`.
9. `write_notes {"pattern": 5, "channel": 7, "notes": <bassline notes>}`.
10. `project_snapshot` for a playlist track id, then `arrange_sections {"sections": [{"start": 0, "length": 1536}], "parts": [{"element": "drums", "pattern": 5, "track": 1}]}`.
11. `set_mixer_track {"track": 0, "setting": {"setting": "volume", "value": 0.9}}`.
12. `render_wav {"path": "/Users/me/Music/groove.wav"}` returns the duration and levels; `save_project {"path": "/Users/me/Music/groove.osp"}`.

### Extension point

`crates/mcp/src/extension.rs` defines `ToolProvider` and `registered()`. The mix assistant and set builder (`crates/mixassist`) and the reference song tools (`crates/reference`) expose pure functions over `studio-control` types. An adapter in `crates/mcp` implements `ToolProvider` for them and is added to `registered()`. `studio-mcp` depends on `mixassist`, never the reverse, so there is no package cycle.
