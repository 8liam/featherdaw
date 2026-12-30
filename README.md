<div align="center">
  <img src="assets/icon.svg" width="80" height="80" alt="">
  <h1>FeatherDAW</h1>
  <p>A free, open-source music workstation for making beats and songs from patterns.</p>
  <p>
    <a href="https://github.com/8liam/featherdaw/actions/workflows/ci.yml"><img src="https://github.com/8liam/featherdaw/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <a href="https://github.com/8liam/featherdaw/releases"><img src="https://img.shields.io/github/v/release/8liam/featherdaw?include_prereleases" alt="Latest release"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
  </p>
  <p>
    <a href="https://featherdaw.unsurf.sh">Website</a> ·
    <a href="#install">Install</a> ·
    <a href="#features">Features</a> ·
    <a href="#control-it-from-an-ai-client-mcp">MCP</a> ·
    <a href="#keyboard-shortcuts">Shortcuts</a> ·
    <a href="https://github.com/8liam/featherdaw/releases">Releases</a> ·
    <a href="CONTRIBUTING.md">Contributing</a>
  </p>
</div>

You program drums in a step-sequencer channel rack, write melodies in a piano roll, arrange patterns in a playlist and mix them on a 32-insert mixer. Sounds come from the included packs, the built-in synths, your own samples or your CLAP, VST3 and AU plugins, and the finished song exports to WAV. The workflow will feel familiar if you've used pattern-based DAWs.

> [!WARNING]
> FeatherDAW is alpha software. Expect bugs, and keep copies of anything you care about. Read the [known limitations](#known-limitations) before you start.

![Playlist with the Black ice demo song: melody, chord, 808 and drum patterns arranged into an intro, verse and hook](site/src/assets/playlist.png)

<table>
  <tr>
    <td><img src="site/src/assets/rack.webp" alt="Channel rack with a step pattern"></td>
    <td><img src="site/src/assets/mixer.webp" alt="Mixer with a master, inserts and the effect slots of the selected track"></td>
    <td><img src="site/src/assets/piano.webp" alt="Piano roll with a chord progression and its velocity lane"></td>
  </tr>
</table>

> FeatherDAW was called openstudio up to 0.1.0-alpha.7. Your projects and presets open as before, and your settings are copied over on first launch. If you use the MCP server, build and register it again as `featherdaw-mcp`.

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/8liam/featherdaw/main/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/8liam/featherdaw/main/install.ps1 | iex
```

Or download an archive from the [Releases page](https://github.com/8liam/featherdaw/releases).

Builds are published for:

| Platform | Installs to |
| --- | --- |
| macOS, Apple Silicon | `~/Applications/FeatherDAW.app` |
| Windows x64 | `%LOCALAPPDATA%\Programs\featherdaw`, with a Start menu shortcut |
| Linux x64 (Ubuntu 24.04 or compatible) | `~/.local`, with the binary at `~/.local/bin/featherdaw` |

First launch:

- macOS: the app bundle is ad-hoc signed, so Gatekeeper may block the first launch. Right-click the app and choose Open.
- Windows: if SmartScreen warns you, click "More info", then "Run anyway".
- Linux: you need a Wayland or X11 session, a working GPU driver and a few runtime libraries. The list is in [docs/releasing.md](docs/releasing.md#release-archives). `~/.local/bin` must be on your PATH.

To try it out, choose Help > Open demo song. It loads Night drive, an 83 second song at 140 BPM built only from the included packs, the built-in instruments and effects, and three automation clips. It opens as an unsaved copy.

## Features

### Sample browser

- Add sample folders with "Add folder" or by dropping them on the browser. They stay there between launches.
- WAV, AIFF, FLAC, MP3 and Ogg files show up in a folder tree, scanned in the background. Search by name.
- Built-in Packs: drums, tuned 808s, percussion, effects, bass and synth one-shots, and three 140 BPM drum loops. The pitched sounds have their root note in the filename.
- Click a file to hear the first 5 seconds and see its waveform. Alt+click (Opt+click on a Mac) plays it to the end, and Shift+Up and Shift+Down step through files.
- Drag a sample onto the channel rack or the playlist, or press Enter to swap it into the selected channel.

### Channel rack

- A new project starts with Kick, Clap, Hat and Snare from Packs. Turn on some steps and press Space.
- Click or drag across steps to turn them on, right-click to erase. Patterns start at 16 steps; drag the "Steps" number to change the length.
- Each channel has mute, pan, volume and a mixer track. Solo, clone, delete, rename and reorder channels, and copy, paste or shift their steps.

### Piano roll

- Draw, paint, delete, select, slice, mute and zoom tools.
- Drag either end of a note to change its length. Selected notes change together. Hold Opt (Alt) to ignore the grid.
- Velocity lane, quantize, legato, octave shifts, copy and paste.
- A sample plays at its own pitch on C4 and is repitched on other keys.
- Click the on-screen keys to audition, or turn on the typing keyboard (Cmd+T) and play from your computer keys.

### Playlist

- Draw pattern clips, or drag patterns in from the list on the left.
- Drop a sample on a track to place it as an audio clip with its waveform.
- Move, slice, mute and duplicate clips. Mute whole tracks.
- Drag an audio clip's top corners for fades and the bar in the middle of its top edge for gain. Alt+drag slides the audio inside the clip.
- The menu in the top-left corner of an audio clip has fade curves, reverse, pitch shift, time stretch and consolidate. A clip can detect its tempo and follow the project's.
- Drag either end of a clip to resize it. A pattern clip longer than its pattern repeats it.

### Mixer and effects

- A master and 32 inserts, each with a fader, pan, mute, solo and peak meters. Route an insert to the master or into another insert.
- 10 effect slots per insert, with bypass and a dry/wet mix.
- Built-in effects: 7-band EQ, compressor, limiter, gate, filter, distortion, reverb, delay with tempo sync and ping-pong, chorus, flanger, phaser and a stereo tool.
- Mastering and character effects: multiband dynamics, Tri-Squash, loudness maximizer, soft clipper, transient shaper, Tape, Ducker, Grit, Rotary, Tremolo, Dust Deck, Undertow, Grain Haze, and Plate, Spring and Shimmer reverbs.
- Vocal effects: pitch corrector, pitch shifter, formant shifter, vocoder, de-esser, doubler and vocal rider, with a Vocal Chain preset group.

### Instruments and presets

- Stack, a four-oscillator synth for leads, plucks and pads, with hyper-saw stacks, two filters, a modulation matrix, a tempo-synced arpeggiator and its own effects.
- Prism and Wavetable, two wavetable synths, and Xenology, a four-partial workstation synth.
- Hex FM (six operators), Tines (electric piano), Drawbar (tonewheel organ with rotary speaker), Bellwood (modal mallets and bells), Strand (plucked and bowed strings), Thump (808 and sub), Step Bass (with a 16-step sequencer), Grain Cloud (granular) and Filament (additive, resynthesizes audio files).
- A three-oscillator synth with unison and glide, a kick and 808 synth, a drum synth with one sound per key, an FM synth and a simple starter synth.
- A sampler with envelopes and looping. Drag any audio file onto its channel row; the project keeps the file with the song.
- Loop Slicer, Drum Pads (16 pads with velocity layers) and Atlas (SFZ and SF2 multisamples).
- Every built-in instrument has factory presets, as do most effects. Save your own as `.ospreset` files.
- Knob changes are heard live, and each knob drag is one undo step.

### Plugins

- CLAP and VST3 plugins are found in the standard folders, plus Audio Units on macOS. They appear next to the built-ins, grouped by format and maker.
- Each plugin is scanned in a separate process, so a broken plugin cannot crash the scan. Options > Plugins lists what was found and rescans on request.
- Run a plugin in its own process on macOS and Linux, so a crash only silences that plugin and a click on its slot reloads it.
- Editors of built-in instruments and effects open as panels in the main window, several at a time. They move, resize, minimize, stick and close like the piano roll.
- Open a third-party plugin's own window, or use the generic knob editor. On macOS the window stays above FeatherDAW and out of the way of other apps.
- The typing keyboard plays the instrument whose editor is in front, in plugin windows too (macOS).
- A project keeps the settings of plugins you don't have, so it still works on a machine that has them.

### Automation

- Right-click a mixer fader or pan knob, a channel's volume or pan, any instrument or effect parameter, or the tempo display, and choose "Create automation clip". Sample channels can also automate pitch.
- Edit the envelope point by point, with single curve, hold, smooth or stairs segments.
- Move, resize, slice and duplicate automation clips like pattern clips.
- Built-in synths and effects ramp gain, output, makeup, mix and cutoff changes over 10 ms, so automation does not click.

### Recording

- Play the selected channel from a MIDI controller, with velocity and sustain pedal.
- Right-click a control and choose "Link to controller..." to drive it from a MIDI knob, fader, note or pitch bend.
- Arm recording to capture MIDI and typing-keyboard notes into the current pattern, with an optional one-bar count-in and note quantization.
- Record audio input as a WAV take on the playlist.
- Choose the output, input, sample rate, buffer size and MIDI ports in Options > Audio and MIDI settings.

### Transport

- Pattern mode loops the current pattern. Song mode plays the playlist.
- Tempo from 10 to 522 BPM, with three decimals. Metronome, song position, snap settings and a CPU meter in the toolbar.

### Projects and export

- Projects are `.osp` files. Save, save as, save a numbered new version, and reopen one of the last 10 projects.
- Projects point to your samples instead of copying them. A moved sample is looked for next to the project and in your browser folders.
- Open FL Studio `.flp` projects as new projects. FL plugins become the nearest built-in, and a notification lists what did not carry over. See [docs/flp-import.md](docs/flp-import.md).
- Undo and redo up to 500 steps.
- Export to a 16-bit or 24-bit stereo WAV, in the background with a progress bar.
- An edited project is backed up every 5 minutes to the `autosave` folder in the config directory, which keeps the last 10. Your own file is never touched. After a crash, FeatherDAW offers to open the latest backup.

## Control it from an AI client (MCP)

The repository includes `featherdaw-mcp`, an [MCP](https://modelcontextprotocol.io) server you build from source. It lets an AI client such as Claude Code or Claude Desktop edit projects. The client can create patterns, write notes, add channels with samples from your library, arrange clips, set mixer levels and effects, draw automation and render WAV files. It works with the app running or headless on project files.

Sounds come only from your local library. Nothing is fetched from the network and no API keys are involved.

See [docs/mcp.md](docs/mcp.md#10-using-featherdaw-mcp) to build the server and register it with your client, and for the full tool list.

Agent skills for FeatherDAW are in [featherdaw-skills](https://github.com/8liam/featherdaw-skills/).

## Keyboard shortcuts

Keys are written for macOS. On Windows and Linux, use Ctrl for Cmd and Alt for Opt, except where a row says otherwise. Press F1 or ? in the app for the full list, and Cmd+Shift+P for the command palette. Mac laptops need fn for the F-keys unless System Settings treats them as standard function keys.

<details>
<summary>General</summary>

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
| Cmd+Shift+M | Export MIDI |
| =, - | Next, previous pattern |
| Cmd+F4 | Next empty pattern |
| Cmd+Shift+C, F2 | Clone, rename pattern (in the mixer, F2 renames the track) |
| Backspace (Delete on a Mac) | Snap on or off |
| F5, F6, F7, F9 | Playlist, channel rack, piano roll, mixer |
| Shift+F5 | Performance mode: launch clips live from a grid |
| Opt+F8 (F8 on Linux) | Browser |
| F8 (not on Linux) | Plugin picker: click an instrument to add a channel, or an effect to add it to the selected channel's mixer track |
| Enter | Maximize or restore the playlist |
| Esc, F12 | Close the focused panel, close all |
| Tab | Next panel |
| Drag a panel | It sticks to the sides and to other panels. Drop it at the left or right side to fill half, near a corner a quarter |
| Opt while dragging a panel | No sticking, no halves |

</details>

<details>
<summary>Playlist and piano roll</summary>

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

</details>

<details>
<summary>Channel rack, mixer and browser</summary>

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

</details>

## Known limitations

<details>
<summary>What this alpha does not do yet</summary>

- Plugin hosting is new and only tested on macOS. Plugin windows open on macOS. On Windows and Linux only CLAP plugins with their own floating window open one, and other plugins get the knob editor. In those floating windows the typing keyboard does not play, and neither does it in plugins that show a web page.
- Plugin latency compensation stops at about 340 ms (16,384 frames at 48 kHz). Longer latencies are only partly compensated. Plugins get stereo audio only, with no sidechain.
- A plugin that crashes while playing takes FeatherDAW down with it, unless you turn on "Run sandboxed" for it (macOS and Linux, off by default). Scanning runs in a separate process, so a crash there is safe.
- Pitch bend from a MIDI keyboard plays live on the selected channel but is not recorded. A VST3 plugin bends only if it maps MIDI pitch bend to a parameter.
- Automation plays in Song mode only. Pattern mode ignores it.
- Automated plugin parameters and tempo update every 64 samples, not every sample. Mixer and channel volume and pan are smoothed between updates.
- Pitch automation only affects sample channels.
- Moving or resizing a panel counts as an undo step, so Cmd+Z may move a window before it undoes your last note.
- FeatherDAW was built on macOS, and testing so far is mostly automated. Treat the Windows and Linux builds as the least proven.

</details>

## Building from source

See [docs/development.md](docs/development.md) for requirements, build commands and tests.

## Contributing

Bug reports, plugin test results and pull requests are welcome, above all from Windows and Linux. [CONTRIBUTING.md](CONTRIBUTING.md) covers setup, the code rules and how pull requests are reviewed. Look for [good first issues](https://github.com/8liam/featherdaw/labels/good%20first%20issue) if you want somewhere to start, and open an issue before you build anything larger than a fix.

Ask questions in [Discussions](https://github.com/8liam/featherdaw/discussions). Report security holes privately, as described in [SECURITY.md](SECURITY.md).

## License

FeatherDAW is released under the [MIT license](LICENSE). The included sample packs are released under [CC0 1.0](assets/packs/LICENSE.txt).
