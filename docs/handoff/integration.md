# Integration handoff

All four slices are merged into `main` and wired into the app. Nothing was pushed.

The Mac's screen was locked for the whole run. No step below was done by hand with a real mouse or keyboard, and nobody listened to any audio.

## Merge notes

Order: A (`882b016`), D (`bdcbaf9`), C (`34b1566`), B (`406cd5a`). None conflicted, and the workspace built and tested after each.

Slice requests applied:

- Mixer order (A): `RenderSong::mixer` is indexed by track number with master at 0. Slice D already compiled it that way; the core doc comment and architecture now say so.
- Metronome (A): `RenderSong::beats_per_bar` follows the project's time signature.
- Pattern length (B): `Pattern::length_ticks` in core replaces three copies of the rule.
- Shift and digit keys (B): gpui reports the shifted symbol without Shift, so the editors bind both forms.
- Preview strip (C): `SampleStore::preview_peaks` and `preview_error`.
- Sample naming: a dropped sample names its channel after the file.
- Audio global, startup, device error and restart (A), panel mounting and events (B, C, D), global actions and metronome (D): in `crates/app`.

Skipped: slice C's gpui-component `Root` wrapper. `gpui::open_window` already adds it.

## Changes to files a slice did not own

| Area | Change |
| --- | --- |
| `core` | `beats_per_bar`, `Pattern::length_ticks`, mixer doc comment, two unused dependencies removed |
| `engine` | Metronome uses `beats_per_bar`; `play_test_song` takes seconds, buffer size and gain |
| `state` | Preview peaks and error; `ProjectStore::sync_panel_visibility`; opening a project adds it to recent files |
| `editors` | Shift and digit symbols; an audio file that runs under one sample past a bar keeps that length (it got 769 ticks for two bars before) |
| `panels` | Channel naming on drop; preview strip |
| Manifests | `unused_dependencies = "warn"`; unused dependencies removed from `core`, `library`, `ui` and `app` (the cargo lint did not report the three in `app`); `assert_no_alloc` optional in `app` |

## Scenario

Automated means `end_to_end_scenario` in `crates/app/src/components/workspace/tests/scenario.rs`: simulated pointer, key, file drop and file dialog events on the real workspace view, with a recording fake engine. The WAV files it exports come from the real renderer and were measured with a script. "Real binary" means the release build opened with the saved project while the screen was locked.

| Step | By hand | Checked by | Result |
| --- | --- | --- | --- |
| 1. Drop sample folder, background scan | Not run | Automated file drop on the browser; folder listed, rows clickable afterwards | Passed (simulated) |
| 2. Folder persists after relaunch | Not run | Real binary started on the config the test wrote; `demo-pack` listed. The first session was the test, not a quit of the real app | Passed with that limit |
| 3. Click kick, Shift+Down previews | Not run | Automated click and key; one `Preview` command each. Preview strip waveform not checked | Passed (simulated, not heard) |
| 4. Drag kick onto the Kick row | Not run | Automated drag; row renamed `kick` (snare the same) | Passed (simulated) |
| 5. Steps 1, 5, 9, 13; Space; 130 BPM; playhead and meters | Not run | Automated clicks give ticks 0, 96, 192, 288; Space sends `Play`. Export: kick spacing 22,152 to 22,156 frames (expected 22,153.85). Real binary: playhead advanced, master meter lit in a screenshot | Passed (not heard, motion not watched) |
| 6. F7 melody; Cmd+Z, Cmd+Z, Cmd+Opt+Z, Cmd+Shift+Z | Not run | Automated; note count 4, 3, 4, 3, 4 | Passed (simulated) |
| 7. Pattern 1 four times, L, Space, stops at end | Not run | Automated clicks give clips at 0, 384, 768, 1152. Real binary: playhead 1031 at 5 s, then 0 and still 0 at 15 s. Engine test `song_mode_stops_at_the_end` | Passed |
| 8. Drag loop into playlist; waveform; in sync | Not run | Automated drag: one 768-tick audio clip, peaks loaded. Export: loop hits at 0 frames error. Screenshot shows the waveform | Passed (not heard) |
| 9. Lower kick insert fader without zipper noise; S solo | Not run | Kick on insert 1, snare on insert 2. Drag sends live `SetMixerParam`; kick peak ratio 0.51; solo takes the snare from 0.270 to 0.003 (kick tail). Smoothing: engine test `volume_changes_ramp` (10 ms) | Passed for levels. Zipper noise not listened for |
| 10. Cmd+S, quit, relaunch, Cmd+O restores all | Not run | Automated Cmd+S and Cmd+O with simulated dialogs: project equal, moved mixer position and open panels restored. Real binary opened the file from the command line and showed it | Passed with that limit |
| 11. Cmd+R export matches | Not run | Automated; export after reload is byte-identical to the export before it. Not compared with a capture of live output | Passed with that limit |
| 12. Typing "p d c" in browser search | Not run | Automated: Cmd+F, then `p d c e l space backspace`; tool, mode, snap and transport unchanged | Passed (simulated) |

Channels left on master keep playing when an insert is soloed. That follows the architecture's solo rule; it was not compared with FL Studio.

Other automated app tests cover panel keys, typing keyboard notes, pattern keys and rename, one undo step per panel drag, the unsaved changes dialog on open and quit, Cmd+N, export, help and menu actions.

A bogus device name in settings was tried with the real binary: it started without audio and showed a notification with "Restart audio". The button was not pressed, and a device error during playback was not produced.

Screenshots are in `/Volumes/predator/openstudio/assets/screenshots/`.

### How the screenshots and frame timings were taken

A locked screen stops the window's display link, so the app draws its first frame and nothing more. For screenshots and timings, a temporary local build asked AppKit for a frame on a timer (`setNeedsDisplay`, or a one pixel resize). That code was never committed. `full-window-rack-pianoroll-mixer.png` came from the resize variant.

## Performance

Apple Silicon Mac mini, release build.

| Check | Target | Measured | Result |
| --- | --- | --- | --- |
| Render cost, 256 frames, 32 channels, 64 voices, 16 inserts | p99 under 1.07 ms | mean 25.9 µs, p99 30.8 µs, max 48.0 µs | Pass |
| No allocation in render | zero | `no_alloc` test (60 s of audio) passed in release | Pass |
| Soak, 128 frames, 10 min | 0 xruns | 600 s, 0 xruns, load 0.09% (worst 0.14%), builds running alongside | Pass. Ran `play_test_song` after the A merge, before the metronome change, not through the app |
| UI frame time, playback, all panels | p99 under 6 ms | forced frames at about 30 per second: p50 4.1 ms, p99 4.7 to 5.4 ms | Pass for forced frames only. Not measured on the display link or by watching |
| Same, full redraw on window resize | no target | p50 12.3 ms, p99 19.7 ms | Over the 6 ms figure, see open issues |
| Idle | 0 fps | 3 frames while loading, then 0 per 5 s while frames were requested every 16 ms | Pass |
| Scan 50,000 files | first batch under 200 ms, full under 5 s | 0.25 ms, 25.8 ms (no UI time) | Pass |
| Startup to first frame | under 1 s | 140 to 311 ms | Pass, with 0 or 1 library folders, not 10 |
| `alloc-check` build, song playback 60 s | no abort | 36-bar song ran 64 s, 0 xruns. Slice A showed an injected allocation aborts this build mode | Pass |
| Decode and resample 10 s | under 50 ms | 5.9 ms | Pass |
| Peaks, 5 min: compute, cached load | 150 ms, 5 ms | 10.1 ms, 0.33 ms | Pass |
| Project save, load | under 50 ms each | 14.3 ms, 8.6 ms | Pass |
| Playlist and piano roll paint | under 3 ms | 1.5 ms and 0.7 ms in slice B's handoff | Not re-run |
| Browser, 100,000 entries scrolling | no frame over 8.3 ms | none | Not run |

The overlay figure is CPU time from the start of the workspace render to its last paint. It leaves out GPU work and presentation.

## Open issues

- Real input is untested: mouse feel, F-keys, Shift and digit symbols, Cmd+H and Cmd+M against the macOS defaults, native file dialogs, menu bar clicks, Finder drag.
- Nothing was listened to.
- UI frame time needs measuring with the screen unlocked. A full redraw (window resize) took about 12 ms at the median.
- "Restart audio" retries the same saved device. With a saved device that is gone, change `settings.json`; there is no device picker.
- M4A files keep AAC priming and padding (about 68 ms on a 1 s file). MP3 and Ogg decoding is untested.
- The typing keyboard layout was not checked against FL Studio.
- Moving or resizing a panel is an undo step, as the spec asks, so Cmd+Z after a drag moves the panel back before it touches notes. It also marks the project unsaved.
- Export shows a "running" notification without a percentage and cannot be cancelled.
- Tests that save projects add temporary paths to the recent files of whatever config directory is set.
