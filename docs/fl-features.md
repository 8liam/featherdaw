# FL Studio feature inventory

FL Studio's stock instruments, stock effects and features outside the six main panels, compared with FeatherDAW. [fl-parity.md](fl-parity.md) covers the Playlist, Channel rack, Piano roll, Mixer, Browser and Toolbar gestures. This file does not repeat them.

FL facts come from the Image-Line online manual, fetched 2026-12-12. Function text in sections 1 and 2 is the manual's own one-line description from its [instrument](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/generator_plugins.htm) and [effect](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/effects_plugins.htm) indexes. FeatherDAW state comes from the source at commit `b8c48d8`. The FeatherDAW columns of fl-parity.md may predate later merges.

Priority is a judgment, since the manual does not rank features. P0: used in most modern productions. P1: frequent. P2: niche. The effect index names EQ, reverb and compression as the three most common effects.

"partial" means part of the job is covered. "in progress" means the wavetable synth, supersaw synth, SFZ/SF2 ROMpler or tempo-synced time/volume effect work, which is being built separately. Plugin equivalence is judged from each builtin's purpose and parameter list, not by listening.

## Stock generators

59 entries.

| # | Name | Function | Src | FeatherDAW | Pri |
|---|---|---|---|---|---|
| G1 | 3x Osc | Subtractive 3 Osc synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/3x%20Osc.htm) | `openstudio.triosc` | P0 |
| G2 | Audio Clip Generator | Holds recorded audio | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_audioclip.htm) | audio clip channel (section 3) | P0 |
| G3 | Automation Clip Generator | Holds automation shapes for display in the Clip Track area of the Playlist | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_automationclip.htm) | automation clips (section 3) | P0 |
| G4 | Channel Sampler | Basic single sample playback channel | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_sampler.htm) | `openstudio.sampler` partial: no time stretch | P0 |
| G5 | Channel Settings | Channel settings controls | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings.htm) | see fl-parity.md Channel rack | P0 |
| G6 | FLEX | Advanced preset based synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FLEX.htm) | missing (preset-based synth) | P0 |
| G7 | FPC | Advanced Drum Sampler | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FPC.htm) | present: `openstudio.pads` (Drum Pads): 16 sample pads with key, tune, gain, pan, ADSR, choke group and 4 velocity layers; kits save as presets | P0 |
| G8 | Fruity Wrapper | Hosts VST & AU plugins | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/wrapper.htm) | plugin hosting (section 3) | P0 |
| G9 | Slicex | Advanced sample slicer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Slicex.htm) | missing | P0 |
| G10 | DirectWave | Advanced sampler | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/DirectWave.htm) | in progress (SFZ/SF2 ROMpler) | P1 |
| G11 | Fruit Kick | Kick simulation | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruit%20Kick.htm) | `openstudio.kick` | P1 |
| G12 | Fruity Slicer | Slices samples for playback, particularly useful for drum loops | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Slicer.htm) | missing | P1 |
| G13 | Fruity Slicer 2 | Slices samples for playback. Also particularly useful for drum loops | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Slicer%202.htm) | missing | P1 |
| G14 | Fruity SoundFont Player | SoundFont ROMpler | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/SoundFont%20Player.htm) | in progress (SFZ/SF2 ROMpler) | P1 |
| G15 | Harmor | Additive synthesis, Image synthesis & Resynthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Harmor.htm) | done: `openstudio.filament` (Filament), 512 partials per voice, resynthesis of audio files with separate pitch, time and formants, PNG import, partial filter, phaser and comb, blur, unison and harmonic stretch; no picture export or per-partial editing | P1 |
| G16 | Layer Channel | Stack channels to play in unison | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_layer.htm) | missing (section 3) | P1 |
| G17 | MiniSynth | Subtractive synthesis stolen from FL Studio Mobile | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/MiniSynth.htm) | `openstudio.synth` partial: one oscillator | P1 |
| G18 | Sawer | Subtractive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Sawer.htm) | in progress (supersaw VA synth) | P1 |
| G19 | Sytrus | Advanced FM/RM/Subtractive/Hybrid synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Sytrus.htm) | done: `openstudio.hexfm` (Hex FM), six operators with an any-to-any FM/RM matrix and feedback, per-operator ADSR, ratio, fine and fixed frequency, filter, 16 presets; `openstudio.fm` stays as the 2-operator synth | P1 |
| G20 | Transistor Bass | Subtractive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Transistor%20Bass.htm) | done: `openstudio.stepbass` (Step Bass), mono saw or square into a resonant ladder with accent and slide, built-in tempo-synced 16-step sequencer (note, accent, slide per step), 8 presets | P1 |
| G21 | Autogun | Additive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Autogun.htm) | missing | P2 |
| G22 | BassDrum | Percussion modeling | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/BassDrum.htm) | `openstudio.kick` partial | P2 |
| G23 | BeepMap | Image based synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/BeepMap.htm) | missing | P2 |
| G24 | BooBass | Bass guitar simulation | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/BooBass.htm) | missing | P2 |
| G25 | Control Surface | Design your own internal controllers | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Control%20Surface.htm) | missing | P2 |
| G26 | Dashboard | Design your own internal controllers | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Dashboard.htm) | missing | P2 |
| G27 | Drumaxx | Percussion modeling instrument | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Drumaxx.htm) | `openstudio.drums` partial | P2 |
| G28 | Drumpad | Percussion modeling pad | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Drumpad.htm) | `openstudio.drums` partial | P2 |
| G29 | FL Keys | ROMpler | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FL%20Keys.htm) | in progress (SFZ/SF2 ROMpler) | P2 |
| G30 | FL Slayer | Electric guitar simulation | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FL%20Slayer.htm) | missing | P2 |
| G31 | FL Studio Mobile Rack | FL Studio Mobile instruments and effects in a rack | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FL%20Studio%20Mobile%20Rack.htm) | missing | P2 |
| G32 | Fruity Dance | FL Chan visual effect, Kawaii! | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Dance.htm) | missing | P2 |
| G33 | Fruity DrumSynth Live | Percussion Synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20DrumSynth%20Live.htm) | `openstudio.drums` partial | P2 |
| G34 | Fruity DX10 | Basic FM Synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20DX10.htm) | `openstudio.fm` partial | P2 |
| G35 | Fruity Envelope Controller | Play back user-specified envelopes as a control source | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Envelope%20Controller.htm) | done: envelope controller with a drawn envelope restarted by a channel's notes, sustain point, LFO, linked targets with min/max/curve | P2 |
| G36 | Fruity Granulizer | Sample based granular synthesizer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Granulizer.htm) | done: `openstudio.grain` (Grain Cloud), grain size, density, position and spread, scan, pitch and pitch spread, spray, reverse chance, four windows, ADSR, 6 presets on bundled samples; `load_grain_sample` over MCP. `openstudio.grainhaze` (Grain Haze) granulates live input as an effect | P2 |
| G37 | Fruity Keyboard Controller | Use MIDI performances as a control source | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Keyboard%20Controller.htm) | done: keyboard controller; last note pitch (over a key range) and velocity of a channel as two outputs | P2 |
| G38 | Fruity Vibrator | Use force-feedback devices as control sources | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Vibrator.htm) | missing | P2 |
| G39 | Fruity Video Player | Play videos in sync with FL Studio Projects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Video%20Player.htm) | missing | P2 |
| G40 | Groove Machine | Sampler/Synthesizer Groove Box | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Groove%20Machine.htm) | missing | P2 |
| G41 | Groove Machine Synth | FM/RM Synthesizer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/GMS.htm) | `openstudio.fm` partial | P2 |
| G42 | Harmless | Additive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Harmless.htm) | missing | P2 |
| G43 | Kepler | Vintage synth emulation | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Kepler.htm) | `openstudio.synth` partial | P2 |
| G44 | Kepler Exo | A vintage synth re imagined | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Kepler%20Exo.htm) | `openstudio.synth` partial | P2 |
| G45 | MIDI Out | Control MIDI hardware and/or VST / AU plugins | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/MIDI%20Out.htm) | missing | P2 |
| G46 | Morphine | Additive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Morphine.htm) | missing | P2 |
| G47 | Ogun | Additive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Ogun.htm) | missing | P2 |
| G48 | Patcher | Chain instruments & effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Patcher.htm) | done: Weave (`openstudio.weave`, `openstudio.weave_synth`) | P2 |
| G49 | Plucked! | Plucked string modeling synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Plucked!.htm) | done: `openstudio.strand` (Strand) pluck mode, a tuned Karplus-Strong loop with decay, damping, pick position and hardness, body resonance | P2 |
| G50 | PoiZone | Subtractive synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/PoiZone.htm) | `openstudio.synth` partial | P2 |
| G51 | Sakura | String modeling synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Sakura.htm) | done: `openstudio.strand` (Strand) bow mode, a bowed waveguide with pressure, speed and bow envelope; 10 presets across both modes | P2 |
| G52 | SimSynth | Subtractive synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/SimSynth.htm) | `openstudio.synth` partial | P2 |
| G53 | Speech Synthesizer | Talking synthesizer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Speech%20Synth.htm) | missing | P2 |
| G54 | SynthMaker | It's anything you want it to be! | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Synthmaker.htm) | missing | P2 |
| G55 | Toxic Biohazard | FM synthesis | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Toxic%20Biohazard.htm) | `openstudio.fm` partial | P2 |
| G56 | VFX Sequencer | Advanced sequencing plugin. Use in Patcher | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/VFX%20Sequencer.htm) | missing | P2 |
| G57 | Wasp | Subtractive synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Wasp.htm) | `openstudio.synth` partial | P2 |
| G58 | Wasp XT | Subtractive synth | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Wasp%20XT.htm) | `openstudio.synth` partial | P2 |
| G59 | Wave Traveller | Sample warper and slicer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Wave%20Traveller.htm) | missing | P2 |

## Stock effects

80 entries.

| # | Name | Function | Src | FeatherDAW | Pri |
|---|---|---|---|---|---|
| E1 | Fruity Compressor | Control volume peaks and fatten sounds | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Compressor.htm) | `openstudio.compressor` | P0 |
| E2 | Fruity Delay 3 | Create tempo synced echoes as BPM changes, with filtering options | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Delay%203.htm) | `openstudio.delay`: sync, ping-pong, stereo offset, resonant feedback filters, modulation, diffusion, smear, drive, ducking; wet/dry is one Mix control | P0 |
| E3 | Fruity Limiter | Single-band maximizer, compressor and limiter | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Limiter.htm) | `openstudio.limiter` + `openstudio.compressor` + `openstudio.gate` (compressor and gate take a sidechain key) | P0 |
| E4 | Fruity Parametric EQ2 | Control bandwidth and target frequency of EQ bands in style! | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Parametric%20EQ%202.htm) | `openstudio.eq`: 7 bands, any type per band (cuts, shelves, peak, band-pass, notch), 12 to 48 dB/oct slopes, live spectrum behind the curve; `openstudio.tideline` (Tideline) adds 8 dynamic bands with mid/side, sidechain keys, linear phase and draggable nodes | P0 |
| E5 | Fruity Peak Controller | Generate controller data based on audio input and LFO settings | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Peak%20Controller.htm) | done: project-level peak controller (base, volume, tension, attack, release) with an LFO (shape, speed or tempo sync, amount) and per-link min/max/curve | P0 |
| E6 | Fruity Reeverb 2 | An even better way to simulate acoustic spaces | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Reeverb%202.htm) | `openstudio.reverb` | P0 |
| E7 | Fruity Soft Clipper | Easy-to-use volume limiter | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Soft%20Clipper.htm) | `openstudio.soft_clipper` (threshold, knee, 2x/4x oversampling) | P0 |
| E8 | Fruity Wrapper | Integrate VST/AU  FX with FL Studio | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/wrapper.htm) | plugin hosting (section 3) | P0 |
| E9 | Gross Beat | Play with time (scratching, stuttering, glitch, gating, etc) | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Gross%20Beat.htm) | `openstudio.slackline` (36 time and 36 volume slots, tension curves, 4 bar buffer, MIDI switching) and `openstudio.stutter` | P0 |
| E10 | Maximus Multiband Maximizer | Heavy weaponry for the loudness war | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Maximus.htm) | `openstudio.multiband` partial: 3 to 5 bands, per-band compress or limit, upward compression, solo and bypass, sidechain, lookahead, no per-band low/high stages or curve editor | P0 |
| E11 | Soundgoodizer | It's shiny, it's good! | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Soundgoodizer.htm) | `openstudio.maximizer` (amount, 4 styles, ceiling) | P0 |
| E12 | Edison | A wave editor | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Edison.htm) | done: audio editor panel (waveform zoom and scroll, selection, cut, copy, paste, delete, trim, silence, normalize to a peak or LUFS, DC removal, reverse, fades with curves, gain, insert silence, crossfade loop, noise reduction from a learned profile, snap to zero crossings, record from the input, undo and redo, save to the project and update the clip or sampler, save as WAV, send to playlist); MCP `edit_audio_file`, `open_audio_editor` | P1 |
| E13 | Fruity Balance | Position sounds in the stereo field | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Balance.htm) | `openstudio.stereo` (pan) | P1 |
| E14 | Fruity Chorus | Create multiple detuned copies of the original sound, adding depth and weight | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Chorus.htm) | `openstudio.chorus` | P1 |
| E15 | Fruity Convolver | 'Borrow' rare and exotic recording locations and use their sound as your own | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Convolver.htm) | `openstudio.convolver` | P1 |
| E16 | Fruity Delay 2 | Create echoes with echo filtering options | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Delay%202.htm) | `openstudio.delay` | P1 |
| E17 | Fruity Fast Dist | Easy-to-use distortion plugin | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Fast%20Dist.htm) | `openstudio.distortion`, with a Thicken shape (soft clip into a glue compressor, makeup capped at 6 dB); `openstudio.floorline` (Floorline) for split-band bass drive that keeps the sub clean and mono | P1 |
| E18 | Fruity Fast LP | Easy-to-use low pass filter which cuts high frequencies | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Fast%20LP.htm) | `openstudio.filter` | P1 |
| E19 | Fruity Filter | Easy-to-use filter | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Filter.htm) | `openstudio.filter` | P1 |
| E20 | Fruity Free Filter | Easy-to-use variable state filter | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Free%20Filter.htm) | `openstudio.filter` | P1 |
| E21 | Fruity Love Philter | Advanced filter plugin | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Love%20Philter.htm) | `openstudio.filter`: 1 to 4 slots in series, type, cutoff and resonance per slot, input envelope and tempo-synced LFO on each cutoff, drive, mix | P1 |
| E22 | Fruity Multiband Compressor | Control volume peaks and fatten sounds in three independent frequency bands | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Multiband%20Compressor.htm) | `openstudio.multiband`; `openstudio.trisquash` adds upward and downward compression per band with Depth and Time macros | P1 |
| E23 | Fruity Phaser | Make sounds like a jet passing at high altitude (phase cancelling) | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Phaser.htm) | `openstudio.phaser` | P1 |
| E24 | Fruity Stereo Enhancer | Simulate or enhance stereo effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Stereo%20Enhancer.htm) | `openstudio.stereo`: width, low and high width around a split, mid and side gain, Haas delay, polarity, pan LFO, mono bass | P1 |
| E25 | Fruity Stereo Shaper | Mid/Side stereo enhancer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Stereo%20Shaper.htm) | `openstudio.stereo`: mid and side gain, width per band | P1 |
| E26 | Fruity WaveShaper | Define your own distortion curves | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20WaveShaper.htm) | `openstudio.waveshaper` | P1 |
| E27 | LuxeVerb | Advanced algorithmic reverb | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/LuxeVerb.htm) | `openstudio.reverb`: size, decay up to 100 s, diffusion, modulation, high and low damping, predelay with sync, early and late levels, freeze, shimmer, Cloud mode | P1 |
| E28 | Newtone | Pitch editor and correction | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Newtone.htm) | done: Plume panel (monophonic detection, note feathers on a key grid, move with scale snap or free, split, join, centre correction, drift, vibrato, formant, stretch, gain, global scale, correction and glide, listen, render into the clip, notes to a pattern); MCP `edit_pitch`, `open_pitch_editor` | P1 |
| E29 | Pitch Shifter | Alter the pitch and formant of input audio | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Pitch%20Shifter.htm) | `openstudio.pitch_shifter`: pitch, fine tune, and Keep formants with an independent formant shift | P1 |
| E30 | Pitcher | Pitch correction and harmonization | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Pitcher.htm) | `openstudio.pitch_corrector` partial: key, scale and modes, custom notes, speed, humanize, keep formants, low latency, voice range, mix, A4 reference; MIDI note targets; `openstudio.descant` adds up to four harmony voices by interval or MIDI note | P1 |
| E31 | Transient Processor | Control attack and release dynamics | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Transient%20Processor.htm) | `openstudio.transient`: attack, sustain, sensitivity, low or high band around a split frequency, drive, output | P1 |
| E32 | Wave Candy | A flexible audio analysis and Visualization tool | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Wave%20Candy.htm) | `openstudio.visualizer` partial: oscilloscope, spectrum, peak and RMS meters, pass-through; no vectorscope or video export; MCP `read_visualizer` | P1 |
| E33 | Control Surface | Design your own internal controllers | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Control%20Surface.htm) | missing | P2 |
| E34 | Distructor | Multi-model, multi-fx distortion | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Distructor.htm) | `openstudio.distortion` partial | P2 |
| E35 | Effector | 12 Multiple performance oriented effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Effector.htm) | several builtins, partial | P2 |
| E36 | Emphasis | Multi-stage mastering compressor/limiter | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Emphasis.htm) | `openstudio.compressor` + `openstudio.limiter` partial: no multi-stage | P2 |
| E37 | Emphasizer | Emphasis simplified | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Emphasizer.htm) | `openstudio.compressor` + `openstudio.limiter` partial | P2 |
| E38 | EQUO | Graphic EQ | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/EQUO.htm) | `openstudio.eq` partial: no graphic or morphing | P2 |
| E39 | FL Studio Mobile Rack | FL Studio Mobile effects in a rack | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/FL%20Studio%20Mobile%20Rack.htm) | missing | P2 |
| E40 | Fruity 7 Band EQ | Seven 'tone controls' at fixed frequencies | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%207%20Band%20EQ.htm) | `openstudio.eq` partial | P2 |
| E41 | Fruity Bass Boost | Specialized bass EQ plugin | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Bass%20Boost.htm) | `openstudio.eq` (low shelf) partial | P2 |
| E42 | Fruity Big Clock | Show the bar/beat/time of the song | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Big%20Clock.htm) | missing | P2 |
| E43 | Fruity Blood Overdrive | Create distorted guitar effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Blood%20Overdrive.htm) | `openstudio.distortion` partial | P2 |
| E44 | Fruity Center | Remove DC offset from waves/plugins | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Center.htm) | missing | P2 |
| E45 | Fruity dB Meter | Show volume in a nerdy way | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20dB%20Meter.htm) | mixer meters partial | P2 |
| E46 | Fruity Delay | Create echoes | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Delay.htm) | `openstudio.delay` | P2 |
| E47 | Fruity Delay Bank | Create complex echoes and filtering | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Delay%20Bank.htm) | `openstudio.delay` partial: one line | P2 |
| E48 | Fruity Flanger | A more intense version of Fruity Phaser | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Flanger.htm) | `openstudio.flanger` | P2 |
| E49 | Fruity Flangus | Advanced flanger effect | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Flangus.htm) | `openstudio.flanger` partial | P2 |
| E50 | Fruity Formula Controller | Define your own controller functions using mathematical formula | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Formula%20Controller.htm) | done: formula controller; expression of knobs a, b, c, time and beat, parsed safely to a bounded program | P2 |
| E51 | Fruity HTML NoteBook | Make notes in your project using HTML synced to the playback position | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20HTML%20NoteBook.htm) | missing | P2 |
| E52 | Fruity LSD | Access the synthesizer built into your computer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20LSD.htm) | missing | P2 |
| E53 | Fruity Mute 2 | Turn noises off | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Mute%202.htm) | mixer mute | P2 |
| E54 | Fruity NoteBook | Make notes in your project synced to the playback position | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20NoteBook.htm) | missing | P2 |
| E55 | Fruity PanOMatic | Move sounds in the stereo field automatically | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20PanOMatic.htm) | `openstudio.stereo`: pan LFO with free or synced rate | P2 |
| E56 | Fruity Parametric EQ | Control bandwidth and target frequency of EQ bands | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Parametric%20EQ.htm) | `openstudio.eq` | P2 |
| E57 | Fruity Phase Inverter | Invert the direction of a wave relative to the original | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Phase%20Inverter.htm) | `openstudio.stereo` (invert left/right) | P2 |
| E58 | Fruity Reeverb | Simulate acoustic spaces such as a concert hall or bathroom | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Reeverb.htm) | `openstudio.reverb` | P2 |
| E59 | Fruity Scratcher | Simulate turntables | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Scratcher.htm) | missing | P2 |
| E60 | Fruity Send | Siphon a sound from any point in the FX chain to a 'send' track | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Send.htm) | mixer sends, see fl-parity.md MX8 | P2 |
| E61 | Fruity Spectroman | See what your sounds look like (sonograph) | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Spectroman.htm) | `openstudio.spectrum` (spectrum and scrolling spectrogram, range, tilt, speed); MCP `read_visualizer` | P2 |
| E62 | Fruity Squeeze | A Bit-reduction and sample skipping plugin | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Squeeze.htm) | `openstudio.crusher`, `openstudio.distortion`, `openstudio.undertow` (bit crush, rate reduction) | P2 |
| E63 | Fruity Vocoder | Sound like a robot or make a synth 'talk' | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Vocoder.htm) | `openstudio.vocoder`: internal, sidechain or MIDI note carrier (8 voices, supersaw, glide), 8 to 32 bands, formant shift, sibilance | P2 |
| E64 | Fruity X-Y Controller | Control two parameters simultaneously with your mouse | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20X-Y%20Controller.htm) | done: X-Y controller; a pad with X and Y outputs | P2 |
| E65 | Hardcore | Multi-effect guitar rack | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Hardcore.htm) | `openstudio.distortion` and modulation builtins, partial | P2 |
| E66 | Hyper Chorus | Extreme Chorus effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Hyper%20Chorus.htm) | `openstudio.chorus` partial | P2 |
| E67 | Low Lifter | Low frequency enhancer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Low%20Lifter.htm) | missing | P2 |
| E68 | Multiband Delay | Delay frequency bands individually for creative effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Multiband%20Delay.htm) | `openstudio.delay` partial: one band | P2 |
| E69 | Newtime | Time warping and correction | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Newtime.htm) | missing | P2 |
| E70 | Patcher | Chain instruments & effects | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Patcher.htm) | done: Weave (`openstudio.weave`, `openstudio.weave_synth`) | P2 |
| E71 | PitchHiker | Pitch correction and voice variation | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/PitchHiker.htm) | missing | P2 |
| E72 | Pressure | Stereo compressor with selectable detector and algorithm | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Pressure.htm) | `openstudio.compressor` partial | P2 |
| E73 | Spreader | Mono compatible stereo enhancer | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Spreader.htm) | `openstudio.stereo` (width) partial | P2 |
| E74 | Transmitter | Independently effect the transient and sustained parts of a sound | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Transmitter.htm) | missing | P2 |
| E75 | Transporter | Automatic relooping and retriggering | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Transporter.htm) | missing | P2 |
| E76 | Tuner | Instrument tuning plugin | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Tuner.htm) | `openstudio.tuner`: passes audio through, shows note, cents and Hz in its editor, A4 reference | P2 |
| E77 | Vintage Chorus | 'Juno 6' style chorus | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Vintage%20Chorus.htm) | `openstudio.chorus` partial | P2 |
| E78 | Vintage Phaser | Modelled after the Electro-Harmonics™ 'Small Stone Phaser' | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Vintage%20Phaser.htm) | `openstudio.phaser` partial | P2 |
| E79 | Vocodex | The last word in vocoding | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Vocodex.htm) | missing | P2 |
| E80 | ZGameEditor Visualizer | Visualization effect with movie render capability | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/ZGameEditor%20Visualizer.htm) | missing | P2 |

## Non-panel features

45 entries. Line references are to this repository.

| # | Feature | Function | Src | FeatherDAW | Pri | Current state |
|---|---|---|---|---|---|---|
| F1 | Edison audio editor | Record and edit audio inside a mixer effect slot | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Edison.htm) | missing | P1 | No audio editor. Clips only move, trim and slip |
| F2 | Slicex / Fruity Slicer | Beat-detect a loop and play slices from notes | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Slicex.htm) | present | P0 | `openstudio.slicer` (Loop Slicer): transient (sensitivity, minimum length), grid or beat slicing, markers dragged on the waveform, per-slice pitch/gain/pan/reverse/attack/release/cut group/stretch, dump slices in order or shuffled to the piano roll, send a slice to the playlist |
| F3 | Audio recording | Record inputs to the Playlist as audio clips | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/recording_audio.htm#PlaylistRecording) | partial | P0 | One input capture: `crates/app/src/audio/input.rs:50`; clip built at `crates/app/src/components/workspace/recording.rs:319` |
| F4 | Recording filter | Choose automation, notes, audio and clips to record | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#transport) | partial | P1 | Notes, audio, automation, quantize, loop takes, punch in/out: `crates/state/src/workspace_state/types.rs`. No clips |
| F5 | Input monitoring and per-track arm | Hear and arm inputs per mixer track | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/recording_audio.htm#recording_monitor) | present | P1 | Mixer strip R / input / M row; input pair through the track's inserts: `crates/engine/src/renderer/renderer/monitor.rs`. MCP: `set_mixer_track` armed, input, monitor. Latency unverified on hardware |
| F6 | Loop recording and takes | Record repeated passes, then compile takes | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/recording_audio.htm#PlaylistLoopRecording) | partial | P1 | Loop takes record filter option: note take groups per pattern, audio takes on a new track, `select_take`. Song mode loops the loop region while recording, with pre-roll. No comping |
| F7 | Count-in and metronome | Count before recording | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#recordingoptions_panel) | present | P1 | `crates/state/src/workspace_state/types.rs:21` |
| F8 | Performance mode | Trigger Playlist clips live | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_performance.htm) | partial | P2 | Launch grid of looping patterns and audio clips per playlist track, with scenes: `crates/panels/src/performance`. Slots are filled by hand, not from the Playlist |
| F9 | Score logger dump | Rolling log of played notes (last 30 min) dumped to a pattern | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm#midi_scorelogger) | present | P1 | Tools > Dump score log to selected pattern; MCP `dump_score_log` |
| F10 | Audio logger | Rolling in-memory log of master output | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm#audio_logger) | missing | P2 |  |
| F11 | Wave export | Render to WAV with bit depth and tail options | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_save_export.htm#tail) | present | P0 | 16/24-bit and 32-bit float: `crates/engine/src/types.rs`; leave, cut and wrap tails: `crates/engine/src/export/wav.rs`; File > Export dialog |
| F12 | MP3/OGG/FLAC/M4A export | Compressed and lossless formats | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_save_export.htm) | partial | P1 | FLAC, MP3 and Ogg Vorbis via pure-Rust encoders: `crates/media/src/encode`. No M4A |
| F13 | Stem export | One file per mixer track (Split mixer tracks) | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_save_export.htm#export_splitmixertracks) | present | P0 | `render_stems` in `crates/control/src/render/render.rs`; export dialog "Split mixer tracks"; MCP `render_stems`. Bus files include the inserts that feed them |
| F14 | Consolidate / render in place | Bounce tracks or selection to audio clips and mute sources | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#bouncing_audio) | partial | P0 | Clip menu Consolidate and MCP `consolidate_clips`: clips or selection to one audio clip, sources deleted, one undo step (`crates/app/src/bounce`). No per-track bounce |
| F15 | Render timeline selection | A time selection sets the render length | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_save_export.htm#render_length) | present | P1 | Loop region or tick range: `resolve_range` in `crates/control/src/render/render.rs`; export dialog "Loop region only" |
| F16 | MIDI export | Save patterns or song as .mid | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_save_export.htm) | present | P0 | Type 1 at 96 PPQ; File > Export > MIDI file, MCP `export_midi` |
| F17 | MIDI import | Open .mid files | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/fformats_open.htm) | present | P0 | Type 0 and 1; File > Import, file drop on the browser, MCP `import_midi`. Later tempo changes ignored |
| F18 | MIDI note input | Play instruments from a controller | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_midi.htm) | present | P0 | Notes, sustain, pitch bend: `crates/app/src/audio/midi.rs:24` |
| F19 | Controller linking and learn | Right-click a control, Link to controller; project and global links | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/automation_linking.htm#per-project_links) | partial | P0 | Per-project links with learn and MCP `link_controller`; no global links |
| F20 | Multilink controllers | Link several controls at once | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#multi-links) | missing | P2 |  |
| F21 | Automation clips | Envelopes in the Playlist that drive any control | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_automationclip.htm#create_automationclip) | present | P0 | Targets: `crates/core/src/automation/types.rs:55`; editor in `crates/editors/src/automation/` |
| F22 | Automation clip LFO mode | Clip acts as an LFO | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_automationclip.htm#AutomationClip_Options) | missing | P1 |  |
| F23 | Automation recording | Record knob moves during playback | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/recording_automation.htm) | present | P0 | Plugin params, mixer volume and pan, tempo, song mode: `crates/state/src/project_store/store/automation_record.rs`. Plugin GUI moves not captured |
| F24 | Event editor | Per-pattern controller data lane | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm#link) | present | P2 | Note property and channel volume, panning and pitch lanes; channel targets store pattern envelopes. fl-parity.md PR15 |
| F25 | Tempo automation | Automation clip on the tempo | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/toolbar_panels.htm#tempo_automation) | present | P0 | `crates/core/src/automation/types.rs:78`. Tempo display: fl-parity.md TB14 |
| F26 | Sidechain routing | Silent send from one mixer track into a plugin on another | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#mixer_sidechainsends) | present | P0 | `MixerSend::sidechain` in `crates/core/src/project/types.rs`; one summed key per track; hosted plugins get no sidechain bus |
| F27 | Plugin delay compensation | Align tracks with latent plugins | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/mixer.htm#PDC) | present | P0 | `crates/engine/src/mixer/delay.rs:1`. Manual per-track delay offset: missing. Mixer menu: fl-parity.md MX20 |
| F28 | Patcher | Graph of instruments and effects in one slot | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Patcher.htm) | present | P2 | Weave: `crates/plugin/src/chain`, `crates/plugin/src/builtin/weave` |
| F29 | Wrapper and Plugin Manager | Host VST/AU/CLAP; scan, verify, favorite | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_files.htm#pluginmanager) | partial | P0 | Hosting in `crates/hosting/src/`; rescan dialog `crates/app/src/components/plugins_dialog/component.rs:126`. No favorites or custom folders found |
| F30 | Time stretch and pitch modes | Change audio clip length and pitch independently | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_sampler.htm#Sampler_Beatmatching) | partial | P0 | WSOLA stretch by ratio or fit to tempo, pitch shift in semitones and cents: `crates/core/src/audio_clip/fade.rs`, `crates/media/src/stretch/wsola.rs`. A clip keeps its own tempo (typed or detected) and can follow the project tempo. One algorithm, no FL stretch modes; following ignores tempo automation |
| F31 | Clip fades and crossfades | Fade handles, automatic crossfades, declick | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist.htm#fade_editoptions) | done | P0 | Fade handles, a curve per fade and a gain handle on audio clips, equal power crossfades on overlaps, 2 ms declick on clip edges: `crates/core/src/audio_clip/fade.rs`, `crates/editors/src/playlist/fades.rs` |
| F32 | Sampler declicking modes | Selectable ramps at sample edges | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_sampler.htm#ChannelSampler_Declick) | missing | P2 | Modes not found |
| F33 | Cut groups | One channel silences another (hat chokes) | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_misc.htm#CutGroups) | present: per-channel cut and cut by groups (0 to 99) choke sampler voices and instrument notes; Cut itself (channel menu and Misc "Self" switch, `cut_itself`) shares a free group; channel settings Misc section and `set_channel` | P0 |  |
| F34 | Mono, portamento, max polyphony | Channel voice rules | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_misc.htm#Polyphony) | partial: channel mono for every channel kind, portamento with slide time on sampler channels; no channel max polyphony, no engine glide for instrument plugins | P1 | Channel voice rules: `crates/core/src/project/voice.rs`, engine: `crates/engine/src/voice/rules.rs` |
| F35 | Arpeggiator | Non-destructive arpeggio per channel | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_misc.htm#Arp) | present: direction (up, down, up-down, sticky, random), range, tempo-synced time, gate, repeat and chord presets, in the engine on pattern notes; live notes are not arpeggiated | P1 | `crates/engine/src/voice/arp.rs` |
| F36 | Echo delay (note echoes) | Echoing note events per channel | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_misc.htm#EchoDelay) | missing | P2 |  |
| F37 | Layer channel | One channel plays several child channels | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/chansettings_layer.htm) | partial: layer channel kind with Set children; no random or crossfade layering | P1 | `ChannelKind::Layer` in `crates/core/src/project/types.rs` |
| F38 | Macros | One-click project cleanup actions | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_tools.htm) | missing | P2 | Command palette exists: `crates/app/src/components/command_palette/` |
| F39 | Browser search | Search all browser folders | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/browser.htm) | see fl-parity.md | P1 | Covered by fl-parity.md BR5 |
| F40 | Templates | New from template, save as template | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_file.htm) | present | P1 | Built-ins Empty, Basic with limiter, Trap, House, Hip hop in code, user templates in the config folder: `crates/project/src/templates/` |
| F41 | Zipped project package | Project plus samples in one .zip | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/menu_file.htm) | present | P1 | Samples, slicer loops, pads, wavetables, impulses and Atlas patches with relative paths; zip-slip guarded unpack: `crates/project/src/package/` |
| F42 | Autosave backups | Timed backup copies | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/envsettings_files.htm#Filesettings_Autosave) | present | P1 | `crates/app/src/autosave.rs:21` |
| F43 | Video Player | Video synced to the Playlist | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Fruity%20Video%20Player.htm) | missing | P2 |  |
| F44 | ZGameEditor Visualizer | Music visuals with movie render | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/ZGameEditor%20Visualizer.htm) | missing | P2 |  |
| F45 | NewTone pitch editor | Correct and warp recorded vocals | [manual](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/plugins/Newtone.htm) | present | P1 | See E28. DSP in `crates/media/src/pitch/`, panel in `crates/editors/src/pitch_editor/` |

## Ranked build list

The top 30. Work already in progress is left out.

| Rank | Item | Rows | Group |
|---|---|---|---|
| 1 | Sidechain send and plugin sidechain input | F26 | A |
| 2 | Sidechain input on the compressor | E3 | A |
| 3 | Stem export, one file per mixer track | F13 | B |
| 4 | MIDI export | F16 | D |
| 5 | MIDI import | F17 | D |
| 6 | Clip fades and crossfades | F31 | C |
| 7 | Time stretch and pitch shift | F30 | C |
| 8 | Link to controller (learn) | F19 | D |
| 9 | Record automation from knob moves | F23 | H |
| 10 | Cut groups | F33 | E |
| 11 | Consolidate / render in place | F14 | B |
| 12 | Slicer with beat detection | F2 | G |
| 13 | Drum pad sampler | G7 | G |
| 14 | Multiband compressor / maximizer | E10 | F |
| 15 | Soft clipper | E7 | F |
| 16 | One-knob maximizer | E11 | F |
| 17 | Peak controller (audio level drives a parameter) | E5 | A |
| 18 | Tail modes, 32-bit float, render selection | F11, F15 | B |
| 19 | FLAC/MP3/OGG encoders | F12 | B |
| 20 | Arpeggiator | F35 | E |
| 21 | Layer channel | F37 | E |
| 22 | Transient shaper | E31 | F |
| 23 | Score logger dump to pattern | F9 | D |
| 24 | Loop recording with takes | F6 | H |
| 25 | Input monitoring | F5 | H |
| 26 | Convolution reverb | E15 | J |
| 27 | Zipped project package | F41 | I |
| 28 | Templates | F40 | I |
| 29 | Mono and portamento | F34 | E |
| 30 | WaveShaper | E26 | J |

### Delegate groups

One delegate per group. Each owns the code listed.

| Group | Scope | Crates it owns | Items (rank) |
|---|---|---|---|
| A | Sidechain and dynamics routing | core, engine, plugin (compressor), panels (mixer) | 1, 2, 17 |
| B | Render and bounce | engine, app (export), media | 3, 11, 18, 19 |
| C | Audio clips | core, media, engine, project, editors (playlist) | 6, 7 |
| D | MIDI files and controllers | new .mid module in project, app/src/audio, state | 4, 5, 8, 23 |
| E | Channel voice features | core (rack), engine, project, panels (channel_rack) | 10, 20, 21, 29 |
| F | Mastering and dynamics builtins | plugin (new folders only) | 14, 16, 15, 22 |
| G | Sample instruments | plugin (new folders), analysis (onsets), panels (param_editor) | 12, 13 |
| H | Recording workflow | app (recording), engine, state, project | 9, 24, 25 |
| I | Project files | project, app (menus, files) | 27, 28 |
| J | Character effects | plugin (new folders), media (impulse loading) | 26, 30 |

### Shared files

Groups own separate features, not separate files. [AGENTS.md](../AGENTS.md) requires MCP support with each user-facing feature, so most groups add to:

- `crates/control` (`Command`, and `PROTOCOL_VERSION` for wire changes)
- `crates/app/src/control_server`
- `crates/mcp` tools and `docs/mcp.md`

The conflicts that matter are in the model. A changes `MixerSend`, C changes `ClipSource` and E changes `ChannelKind`, all in `crates/core/src/project/types.rs`, with matching changes to project migrate and compile. D, H and I also work in `crates/project`, and B and H in `crates/engine`. F, G and J are plugin-side and share `crates/plugin/src/builtin/mod.rs` with each other and with A, so their edits there must stay additive.

Run order: F, G and J in parallel. Run the others (A, B, C, D, E, H, I) one at a time.

## Unverified

- "Comping" as a named FL feature. The recording pages describe loop-record takes and compiling them.
- FeatherDAW gaps marked "missing" or "not found" rest on text search of `crates/`, not on running the app.
- Edison's individual tools (denoise, equalize, convolve) were not read page by page. Its equalize and convolution reverb tools are not listed as stock effects.
