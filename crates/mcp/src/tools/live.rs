//! Transport and selection tools; they need the running app.

use studio_control::{LiveCommand, RequestPayload};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};

const LIVE_NOTE: &str = " Live mode only: fails with live_only when no app is running.";

const LIVE: &[VariantSpec] = &[
    ("play", "play", "Start playback in the app.", Effect::Edit),
    (
        "stop",
        "stop",
        "Stop playback and return to the start.",
        Effect::Edit,
    ),
    (
        "set_play_mode",
        "set_play_mode",
        "Loop the selected pattern or play the song.",
        Effect::Edit,
    ),
    (
        "set_position",
        "set_position",
        "Move the playhead, in ticks.",
        Effect::Edit,
    ),
    (
        "select_pattern",
        "select_pattern",
        "Make a pattern current: the channel rack and piano roll show it and pattern mode loops it. \
         Pattern ids come from project_snapshot.",
        Effect::Edit,
    ),
    (
        "show_panel",
        "show_panel",
        "Open a panel (playlist, channel_rack, piano_roll, mixer, browser, audio_editor, pitch_editor, performance) in front with the focus. An open panel stays open.",
        Effect::Edit,
    ),
    (
        "launch",
        "launch",
        "Play the launch grid while performance mode is on: press or release a slot (track and \
         scene) or a whole scene (no track), stop one track or all, or record launches into the \
         playlist until end_record. describe_ui shows what plays and waits.",
        Effect::Edit,
    ),
    (
        "select_channel",
        "select_channel",
        "Make a channel the only selected one; the piano roll shows the selected channel.",
        Effect::Edit,
    ),
    (
        "open_piano_roll",
        "open_piano_roll",
        "Show a channel's notes in the piano roll, optionally in another pattern. at scrolls to a pattern tick, centering key (default: the note there).",
        Effect::Edit,
    ),
    (
        "edit_pattern",
        "edit_pattern",
        "Open a pattern like double-clicking its playlist clip: the piano roll if it has notes (selected channel first, else the first with notes), else the channel rack. alternate opens the other. at: clicked pattern tick.",
        Effect::Edit,
    ),
    (
        "describe_ui",
        "describe_ui",
        "What the user sees in the app now: current pattern (id and name), selected channel ids \
         (the piano roll edits the first), open panels, play mode, whether it is playing, the \
         playhead in ticks, the tempo playing now, the record arm, the record filter and engine health (device, running, sample_rate, \
         last_callback_ms, master_peak_db, xruns, missing_device; running false or master_peak_db -160 while playing \
         means nothing is heard) and the color theme. Read this before acting on \"this pattern\" \
         or \"the selected channel\". Keyboard focus is not reported.",
        Effect::Read,
    ),
    (
        "read_visualizer",
        "read_visualizer",
        "What a Visualizer or Spectrum Analyzer effect in the running app shows now, while audio \
         plays through it: decaying peak and smoothed RMS per channel in dBFS and the spectrum \
         of the last 4096 frames in bands log-spaced bands from 20 Hz to 20 kHz (default 16, at \
         most 128; a full-scale sine reads about 0 dB). Add the effect with add_effect \
         (openstudio.visualizer or openstudio.spectrum) and play first; silence reads -160.",
        Effect::Read,
    ),
    (
        "read_effect_meters",
        "read_effect_meters",
        "What a built-in effect's meters in the running app show now, while audio plays through \
         it: decaying input and output peaks per channel in dBFS, the gain reduction in dB (0 or \
         more; compressor, limiter, gate, maximizer, multiband and other dynamics), the output \
         correlation (1 mono, -1 out of phase) and width (side share, 0 to 1). Every built-in \
         effect has meters except the Visualizer, Spectrum Analyzer, Tuner and Pitch Corrector \
         (use read_visualizer for the first two). Ducker and Grit also list the gain meters of \
         their editors in gains: {label, db}, below zero is reduction. Play first; silence \
         reads -160.",
        Effect::Read,
    ),
    (
        "open_audio_editor",
        "open_audio_editor",
        "Open an audio file from a library folder in the app's audio editor panel and show it: \
         waveform with zoom and selection, cut, copy, paste, delete, trim, silence, normalize, \
         reverse, fades, gain, insert silence, undo, save as a new WAV and send to playlist. \
         describe_ui reports the open file as audio_editor_file. For scripted edits use \
         edit_audio_file, which works headless too.",
        Effect::Edit,
    ),
    (
        "open_pitch_editor",
        "open_pitch_editor",
        "Show an audio clip, or a library file by path, in the pitch editor panel for the user to edit by hand. edit_pitch does the same work without it.",
        Effect::Edit,
    ),
    (
        "dump_score_log",
        "dump_score_log",
        "Write the notes played on the app's MIDI inputs into the current pattern for the selected channel, like FL's Tools > Dump score log to selected pattern. The app keeps the last 30 minutes; minutes limits how far back to look. The first note lands on the pattern start, timed at the song tempo. Returns the pattern, channel and note count (0 when nothing was played).",
        Effect::Edit,
    ),
    (
        "set_edit_patterns_in",
        "set_edit_patterns_in",
        "Choose where double-clicked pattern clips and edit_pattern open, like the playlist's Edit patterns in menu: automatic, channel_rack or piano_roll. scroll_to_position (default on) honors edit_pattern's at. Session only.",
        Effect::Edit,
    ),
    (
        "set_ghost_notes",
        "set_ghost_notes",
        "Show or hide the piano roll's ghost notes (Alt+V) and set the channels left out of \
         them. describe_ui reports ghost_notes. Session only.",
        Effect::Edit,
    ),
    (
        "set_record_filter",
        "set_record_filter",
        "Set the next recording: notes, audio, automation (song mode), quantize, loop_takes (a \
         take per loop pass, see select_take; song mode loops the loop region), punch, count_in, \
         count_in_bars (1-4), latency_offset_us (saved). Omitted fields keep; notes, audio or \
         automation stays on.",
        Effect::Edit,
    ),
    (
        "reload_plugin",
        "reload_plugin",
        "Restart a hosted plugin from its last state, after a crash. describe_ui lists crashed ones under plugins.",
        Effect::Edit,
    ),
    (
        "set_sandbox_default",
        "set_sandbox_default",
        "Whether plugins without a set_plugin_sandbox choice run in their own process. Saved.",
        Effect::Edit,
    ),
    (
        "set_theme",
        "set_theme",
        "Switch the app's color theme at once, like Settings > Appearance: dark, light, classic, \
         lagoon, or system (dark or light, following the operating system). Kept for the next \
         launch. describe_ui reports it as theme: choice, and the theme shown now.",
        Effect::Edit,
    ),
];

/// Registers the live tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<LiveCommand>(registry, "op", LIVE, LIVE_NOTE, RequestPayload::Live);
}
