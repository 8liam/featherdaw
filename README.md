<img src="assets/icon.svg" width="64" height="64" alt="">

# openstudio

A small pattern-based DAW laid out like FL Studio, with a browser, channel rack, piano roll, playlist and mixer. You can build beats and melodies from the included sounds, built-in synths, your own samples or your CLAP, VST3 and AU plugins, arrange them into a song and export a WAV.

**openstudio is alpha software.** Expect bugs, and keep copies of anything you care about. Read [what it does not do yet](#not-in-this-alpha) before you start.

![Playlist with the Night drive demo song: drums, 808, chords, pluck and lead patterns, the break filter and outro fade automation clips](assets/screenshots/playlist.png)

![Channel rack with sample channels, instrument channels and a step pattern](assets/screenshots/channel-rack.png)

![Mixer with the Chords insert selected and its Filter, Chorus and Reverb effect slots](assets/screenshots/mixer.png)

![The knob editor of a Tri Osc instrument channel](assets/screenshots/knob-editor.png)

## What you can do

Help > Open demo song loads Night drive, an 83 second song at 140 BPM that uses only the included packs, the built-in instruments and effects, and three automation clips. It opens as an unsaved copy.

### Browse your samples

- Add folders with "Add folder" or by dropping them on the browser. They are still there next launch.
- Open the built-in Packs folder for drums, tuned 808s, percussion, effects, bass and synth one-shots, and three 140 BPM drum loops. The WAV files are synthesized, and the pitched sounds include their root note in the filename.
- WAV, AIFF, FLAC, MP3 and Ogg files show up in a folder tree, scanned in the background.
- Search by name.
- Click a file to hear the first 5 seconds and see its waveform. Alt+click (Opt+click on a Mac) plays it to the end. Shift+Up and Shift+Down step through files as you listen.
- Drag a sample onto the channel rack or the playlist, or press Enter to swap it into the selected channel.

### Program drums in the channel rack

- A new project starts with Kick, Clap, Hat and Snare loaded from Packs. Turn on steps and press Space to hear them. Drag a sample onto a channel to replace it, or onto empty rack space to add a channel.
- Click or drag across steps to turn them on. Right-click erases.
- Patterns start at 16 steps. Drag the "Steps" number to change the length.
- Each channel has mute, pan, volume and a mixer track. Double-click a name to rename it.
- Solo, clone, delete and reorder channels from the keyboard, and copy, paste or shift their steps.

### Write melodies in the piano roll

- A sample plays at its own pitch on C4 and is repitched on other keys.
- Seven tools: draw, paint, delete, select, slice, mute and zoom.
- Drag velocities in the lane under the notes.
- Quantize, legato, octave shifts, copy and paste.
- Click the on-screen keys to audition, or turn on the typing keyboard (Cmd+T) and play from your computer keys.

### Arrange in the playlist

- Draw pattern clips, or drag patterns in from the list on the left.
- Drag a sample from the browser onto a track to place it as an audio clip with its waveform.
- Move, resize, slice, mute and duplicate clips. Mute whole tracks.
- Click the ruler to move the playhead.

### Mix

- A master and 32 inserts, each with a fader, pan, mute, solo and peak meters.
- Route an insert to the master or into another insert.
- Rename and reorder tracks.
- Each insert has 10 effect slots with bypass and a dry/wet mix. Pick the slots' track in the mixer and add effects from the list beside it.
- Built-in effects: a 7-band EQ, compressor, limiter, gate, filter, distortion, reverb, delay with tempo sync and ping-pong, chorus, flanger, phaser and a stereo tool.

### Play instruments

- Add an instrument channel from the channel rack instead of a sample.
- Built-in instruments: Stack, a four-oscillator synth for leads, plucks and pads with hyper-saw stacks, two filters, a modulation matrix, a tempo-synced arpeggiator and its own effects; a three-oscillator synth with unison and glide, a kick and 808 synth, a drum synth with one sound per key, a sampler with envelopes and looping, an FM synth and a simple starter synth.
- The gear button on an instrument row opens its knobs. Dragging a knob changes the sound live, and letting go saves one undo step.
- Each editor has a preset menu with previous and next arrows. Save preset writes an `.ospreset` file to your config folder, and Load preset reads one back. Loading a preset is one undo step.
- Every built-in instrument ships with factory presets, and so do the reverb, delay, compressor, EQ and distortion. They also show up under Presets in the browser. Click one to add an instrument with it, or to apply it to the selected channel when it plays the same instrument.
- Load any audio file into the Sampler: drag it from the browser onto the Sampler's channel row, or use Load sample in its editor. The editor shows the file name, and the project keeps the file with the song.

### Use your plugins

- openstudio finds CLAP and VST3 plugins in the standard folders, and Audio Units on macOS. They show up next to the built-ins when you add an instrument or effect, grouped by format and maker.
- Options > Plugins lists everything that was found and rescans on request. Each plugin is checked in a separate process, so a broken one cannot crash the scan.
- Open a plugin's own window from its channel or effect slot, or use the knob editor instead.
- A project that uses a plugin you don't have keeps its settings, so it still works on a machine that has it.

### Automate

- Right-click a mixer fader or pan knob, a channel's volume or pan knob, a knob in an instrument's or effect's parameter editor, or the tempo display, and choose "Create automation clip". On sample channels, the volume knob also offers pitch. The clip covers four bars from the playhead (or the song start) on the first free playlist track.
- The clip draws its envelope. Double-click it to edit: click to add a point, drag to move it (Alt turns off snapping), right-click to delete, and drag the small handle between two points to bend the curve. Each segment can be a single curve, hold, smooth or stairs.
- Move, resize, slice and duplicate automation clips like pattern clips.
- Where two clips overlap on the same target, the later one wins. Outside every clip the target keeps the last value it was given.
- The built-in synth and effects ramp gain, output, makeup, mix and cutoff changes over 10 ms, so knob moves and automation do not click.

### Keep time

- Pattern mode loops the current pattern. Song mode plays the playlist and stops at the end.
- Tempo from 10 to 522 BPM, with three decimals.
- Metronome, song position, snap settings and a CPU meter in the toolbar.

### Record notes and audio

- Play the selected channel from a MIDI controller. Note velocity and the sustain pedal are supported.
- Arm recording in the toolbar and press Play. MIDI and typing-keyboard notes go into the current pattern. Song mode places that pattern in the playlist at the recording start.
- Turn on Count in for a bar of metronome clicks before recording. Enable note quantization in audio and MIDI settings to snap note starts to the toolbar grid.
- Enable audio input recording in audio and MIDI settings to add a WAV take to the playlist. Takes go in a recordings folder next to the project, or in the config directory for an unsaved project.
- Open Options > Audio and MIDI settings to choose the output, input, preferred sample rate, buffer size, and MIDI ports.

### Save and export

- Projects are `.osp` files. Save, save as, save a numbered new version, and reopen recent ones.
- File > Open recent lists the last 10 projects. A project that is gone from disk shows greyed out, and Clear list empties the list.
- openstudio asks before throwing away unsaved changes.
- Projects point to your samples and do not copy them. If a sample has moved, openstudio looks for it next to the project and then in your browser folders.
- Projects find Packs samples in the installed copy of openstudio, even after you move the app.
- Undo and redo cover project edits, up to 500 steps.
- Export the song to a 16-bit stereo WAV. A 24-bit export is in the File menu.
- Export runs in the background and shows a progress bar. Cancel stops the render and deletes the partial file.
- openstudio saves a backup of an edited project every 5 minutes to the `autosave` folder in the config directory. It keeps the last 10 and never writes to your own file. To change the interval, edit the number in `autosave-minutes` in the config directory.
- If openstudio did not close cleanly, it offers to open the latest backup as an unsaved copy on the next start.

## Download

Alpha builds for macOS, Windows and Linux are on the [releases page](https://github.com/8liam/openstudio/releases). The first one is tagged `v0.1.0-alpha.1`.

The builds are not signed, so your system will warn you the first time:

- macOS: try to open the app once, then go to System Settings > Privacy & Security and click "Open Anyway".
- Windows: in the SmartScreen box, click "More info", then "Run anyway".

## Not in this alpha

- Plugin hosting is new and only tested on macOS. Plugin windows open on macOS. On Windows and Linux only CLAP plugins with their own floating window open one, and other plugins get the knob editor.
- Plugin latency compensation stops at about 340 ms (16,384 frames at 48 kHz). Longer latencies are only partly compensated. Plugins get stereo audio only, with no sidechain.
- A plugin that crashes while playing takes openstudio down with it. Scanning runs in a separate process, so a crash there is safe.
- Pitch bend from a MIDI keyboard plays live on the selected channel but is not recorded. A VST3 plugin bends only if it maps MIDI pitch bend to a parameter.
- Automation plays in Song mode only. Pattern mode ignores it.
- Automated plugin parameters and tempo update every 64 samples, not every sample. Mixer and channel volume and pan are smoothed between updates.
- Pitch automation only affects sample channels.
- Tempo automation changes playback and export speed, but the toolbar tempo, song position and playlist ruler still assume a constant tempo.
- Effect mix knobs on mixer inserts cannot be automated.
- No time stretching. There is no time signature control, and new projects are 4/4.
- Moving or resizing a panel counts as an undo step, so Cmd+Z may move a window before it undoes your last note.
- MP3 and Ogg loading has not been tested.
- openstudio was built on macOS, and testing so far is mostly automated. Treat the Windows and Linux builds as the least proven.

## Shortcuts

Keys are written for macOS. On Windows and Linux, use Ctrl for Cmd and Alt for Opt, except where a row says otherwise. F1 or ? opens the full list in the app, grouped by area and read from the same bindings the app uses. Cmd+Shift+P opens the command palette: type part of any menu command or key action, then press Return to run it or Esc to close. Mac laptops need fn for the F-keys unless System Settings treats them as standard function keys.

| Keys | Action |
| --- | --- |
| Cmd+Shift+P | Command palette |
| Space | Play or stop |
| Cmd+Space | Play or pause (on a Mac, Spotlight takes this unless you change its shortcut) |
| L | Pattern or song mode |
| Cmd+M | Metronome |
| R | Arm recording (when typing keyboard to piano is off) |
| Cmd+P | Toggle recording count-in |
| F10 | Audio and MIDI settings |
| Cmd+H (Ctrl+Shift+H on Windows and Linux) | Stop all sound |
| Cmd+T | Typing keyboard to piano (editor tools then need Shift) |
| Cmd+Z | Undo or redo the last edit |
| Cmd+Opt+Z, Cmd+Shift+Z | Step back, redo |
| Cmd+O, Cmd+S, Cmd+Shift+S | Open, save, save as |
| Cmd+N | Save a numbered new version |
| Opt+1 to Opt+9 | Open a recent project |
| Cmd+R | Export WAV |
| =, - | Next, previous pattern |
| Cmd+F4 | Next empty pattern |
| Cmd+Shift+C, F2 | Clone, rename pattern (in the mixer, F2 renames the track) |
| Backspace (Delete on a Mac) | Snap on or off |
| F5, F6, F7, F9 | Playlist, channel rack, piano roll, mixer |
| Opt+F8 (F8 on Linux) | Browser |
| Enter | Maximize or restore the playlist |
| Esc, F12 | Close the focused panel, close all |
| Tab | Next panel |

In the playlist and piano roll:

| Keys | Action |
| --- | --- |
| P, B, D, E, C, T, Z | Draw, paint, delete, select, slice, mute, zoom |
| Right-click | Delete |
| Cmd+drag | Select |
| Shift+drag | Clone (with the draw tool) |
| Delete (fn+Delete on a Mac) | Delete the selection |
| Cmd+A, Cmd+D, Cmd+B | Select all, select none, duplicate |
| Cmd+C, Cmd+X, Cmd+V | Copy, cut, paste |
| Shift+arrows | Move the selection |
| Cmd+scroll, Page Up, Page Down | Zoom |
| Cmd+Opt+Q, Shift+Q | Quantize notes, quantize note starts (piano roll) |
| Cmd+L | Legato (piano roll) |
| Cmd+Up, Cmd+Down | Octave up, down (piano roll) |

In the channel rack, mixer and browser:

| Keys | Action |
| --- | --- |
| 1 to 9 and 0 | Mute channels 1 to 10. Add Cmd to solo |
| Opt+C, Opt+Delete (Opt+fn+Delete on a Mac) | Clone, delete channels |
| Cmd+L | Rack: route to free mixer tracks. Mixer: link selected channels to this track |
| Cmd+K | Rack: show or hide the graph editor |
| Shift+scroll | Rack: move the selected channels. Over the rack title bar: change pattern |
| S | Solo the mixer track |
| Cmd+F | Search samples |
| Shift+Up, Shift+Down | Step through samples and preview |

## Development

Building from source, tests and command line flags are covered in [docs/development.md](docs/development.md). The design is in [docs/architecture.md](docs/architecture.md).

Run `python3 scripts/generate-packs.py` to regenerate the included WAV files. The recordings are released under [CC0 1.0](assets/packs/LICENSE.txt).

## License

MIT. See [LICENSE](LICENSE). The included sample packs are CC0.
