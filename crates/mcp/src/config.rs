//! Server-wide constants.

use std::time::Duration;

/// Name the server reports in `initialize`.
pub const SERVER_NAME: &str = "featherdaw-mcp";
/// Version the server reports in `initialize`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Environment variable holding the tracing filter, such as `debug`.
pub const LOG_ENV: &str = "FEATHERDAW_MCP_LOG";
/// Subcommand that runs one tool and prints its JSON result.
pub const CALL_SUBCOMMAND: &str = "call";
/// Printed when `call` gets the wrong arguments.
pub const CALL_USAGE: &str = "usage: featherdaw-mcp call <tool> ['<json arguments>']";
/// Tracing filter when `LOG_ENV` is unset.
pub const DEFAULT_LOG_FILTER: &str = "info";
/// Tracing filter of the `call` subcommand when `LOG_ENV` is unset, so
/// stderr stays quiet in scripts.
pub const CALL_LOG_FILTER: &str = "warn";
/// How long a live request may wait for the app. Renders take the longest.
pub const LIVE_READ_TIMEOUT: Duration = Duration::from_secs(600);
/// How long a live request may wait to be written.
pub const LIVE_WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// Project file extension.
pub const PROJECT_EXTENSION: &str = "osp";
/// Render file extension.
pub const RENDER_EXTENSION: &str = "wav";
/// MIDI file extension of exports.
pub const MIDI_EXTENSION: &str = "mid";
/// Picture file extension.
pub const PICTURE_EXTENSION: &str = "png";
/// Folder in the cache directory that edited audio goes to when the call
/// names no output. Registered as a library folder on first use.
pub const RENDERS_DIR: &str = "Renders";
/// Zipped project package extension.
pub const PACKAGE_EXTENSION: &str = "zip";
/// Result key that holds the state an edit left behind.
pub const STATE_KEY: &str = "state";
/// Result key that says why the readback failed after an applied edit.
pub const STATE_ERROR_KEY: &str = "state_error";
/// Result key that lists picture files; the server attaches each one as an
/// image for the client to look at.
pub const IMAGES_KEY: &str = "images";
/// Media type of the attached pictures.
pub const IMAGE_MIME: &str = "image/png";
/// Tool names an unknown-tool error suggests.
pub const SIMILAR_TOOLS_SHOWN: usize = 5;
/// A tool name is similar when its edit distance is at most the unknown
/// name's length divided by this.
pub const SIMILAR_TOOL_DISTANCE_DIVISOR: usize = 3;
/// Results `search_samples` returns when the client gives no limit.
pub const SEARCH_DEFAULT_LIMIT: usize = 50;
/// Most results `search_samples` returns.
pub const SEARCH_MAX_LIMIT: usize = 200;
/// Library entries `search_samples` looks at before filtering.
pub const SEARCH_CANDIDATE_LIMIT: usize = 1_000_000;
/// MIDI notes per octave, to turn a one-shot's root note into a pitch class.
pub const NOTES_PER_OCTAVE: u8 = 12;
/// `analyze_folder` logs progress every this many files.
pub const ANALYZE_LOG_EVERY: usize = 25;
/// Failed files listed in an `analyze_folder` result.
pub const ANALYZE_FAILED_SHOWN: usize = 10;
/// Steps of a drum groove when the client gives none (one 4/4 bar).
pub const DEFAULT_GROOVE_STEPS: u32 = 16;
/// Steps each chord lasts when the client gives none (one 4/4 bar).
pub const DEFAULT_STEPS_PER_CHORD: u32 = 16;
/// Key a step plays when a channel is not a sampler.
pub const DEFAULT_STEP_KEY: u8 = studio_core::DEFAULT_ROOT_KEY;
/// Key each drum lane plays on a Drum Synth channel (General MIDI). Drum
/// Synth has no crash, so a crash lane needs another channel or a `key`.
pub const DRUM_SYNTH_KEYS: [(studio_compose::DrumLane, u8); 6] = {
    use studio_compose::DrumLane;
    use studio_plugin::builtin as kit;
    [
        (DrumLane::Kick, kit::GM_KICK),
        (DrumLane::Snare, kit::GM_SNARE),
        (DrumLane::Clap, kit::GM_CLAP),
        (DrumLane::ClosedHat, kit::GM_CLOSED_HAT),
        (DrumLane::OpenHat, kit::GM_OPEN_HAT),
        (DrumLane::Perc, kit::GM_RIM),
    ]
};
/// Undo label of `write_drum_groove`.
pub const GROOVE_UNDO_LABEL: &str = "Write drum groove";
/// Most pattern clips one `arrange_sections` call places.
pub const ARRANGE_MAX_CLIPS: usize = 10_000;
/// Undo label of `arrange_sections`.
pub const ARRANGE_UNDO_LABEL: &str = "Arrange sections";

/// Sent to the client in `initialize`. Conventions every tool shares live
/// here once instead of in each tool description.
pub const INSTRUCTIONS: &str = "FeatherDAW is a DAW in the style of FL Studio. \
These tools edit the open project: in the running app when it is up (live mode), \
otherwise in a project held by this server (headless mode). Call connection_status first. \
Sounds come only from the user's local sample library: find them with search_samples \
(run analyze_folder once so class, tempo and key filters work). \
Workflow for a song: pick a genre and key (genre_profile, scale_info), get chords \
(chord_progression), drums (drum_groove), bass (bassline), melody (motif, arpeggio) and a \
structure (song_plan). Then add sampler channels, create patterns, write the compose notes \
straight into them (write_notes, write_drum_groove), place clips (arrange_sections), mix \
(set_mixer_track, add_effect, create_automation) and render_wav (WAV, FLAC, MP3 or Ogg), \
render_stems for one file per mixer track, or consolidate_clips to bounce clips to audio. \
While you work, look and listen: audition_sounds compares presets and samples before you pick \
one, check_notes proofreads patterns that play together, view_audio draws a spectrogram of the \
song next to a reference, and check_mix says what is buried, pumping or harsh. Fix, check again, \
and repeat until nothing marked fix is left. These tools measure and cannot judge taste, so say \
what you could not check and let the user listen. \
To flip a sample: analyze_audio, chop_audio, chop_pattern, resample, then chop the result again. \
Conventions for every tool: \
Time is in ticks: 96 per quarter note, 24 per step, 384 per 4/4 bar. Volumes are linear gain: \
channel volume 0 to 1.25, mixer volume 0 to 2. Pan runs -1 to 1. Mixer track 0 is master. \
Colors are #rrggbb. Never guess ids: read them from project_snapshot or from the result of the \
tool that created them; unknown ids fail with not_found and list the valid ones. \
Every editing call is one undo step and returns the ids it created plus `state`, the changed \
item as it is now, so no follow-up query is needed. \
The mix assistant and set builder tools (mix_analyze, mix_apply_suggestions, set_plan, \
set_build, set_render) plan with built-in processors only; channels playing third-party plugins measure as silent. In live mode they read the project \
from its file, so they fail while the app's project has unsaved changes or no file: call \
save_project first (again after set_build or mix_apply_suggestions). \
In live mode describe_ui reports what the user sees (current pattern, selected channel, open \
panels, transport).";

/// Phrases that belong in `INSTRUCTIONS` only. A tool description holding
/// one fails the size test.
pub const SHARED_CONVENTION_PHRASES: [&str; 4] = [
    "96 per quarter note",
    "is one undo step",
    "Colors are #rrggbb",
    "third-party plugins measure as silent",
];

/// Budget for the serialized `tools/list` result, in bytes. The size test
/// fails past it; raise it on purpose when tools are added.
/// Raised from 400_000 for the controller link settings (source, range,
/// curve, pickup, encoder, send and transport targets), then from 410_000
/// for clip gain, clip mute and the resample stretch mode, then from 415_000
/// for the note target channel setting, then from 416_000 for controller
/// link feedback, then from 417_000 for the send level and effect slot
/// automation targets, which every tool that takes an automation target
/// repeats, then from 426_000 for note groups, ghost notes and marker
/// actions, then from 428_000 for `set_stutter_pattern`. Lowered from
/// 431_000 once `apply_batch` and `mix_apply_suggestions` stopped repeating
/// the command field descriptions in their `$defs`: about 10_000 over the
/// measured size. Raised from 367_000 for `transform_notes`, then from
/// 382_000 for `save_preset`, `edit_preset`, `randomize_processor` and the
/// user preset filters of `list_presets`, then from 389_000 for the
/// `double` and `pulse` curves and LFO fills of `set_automation_points`, then
/// from 393_000 for the plugin sandbox tools (394_553 bytes measured).
/// Lowered from 405_000 once schemas were compacted on registration and
/// `mix_apply_suggestions` stopped repeating every command (320_660 bytes
/// measured), then raised from 331_000 for `replace_sample` and the new
/// `edit_audio_file` ops (323_411 bytes measured), then from 334_000 for
/// the final feature wave: chop, resample, pitch editor, Slackline and
/// `edit_chain` (356_244 bytes measured), then from 367_000 for
/// `audio_to_midi` and the performance mode tools (367_010 bytes measured), then from
/// 378_000 for the listening tools and `set_processor_params` (378_034 bytes
/// measured).
pub const TOOL_LIST_BUDGET_BYTES: usize = 389_000;

/// Appended to every mix assistant and set builder tool description; the
/// full mode rules are in `INSTRUCTIONS`.
pub const MIXASSIST_LIVE_HINT: &str = " Live mode: call save_project first.";

/// Log name of the mix assistant and set builder tools.
pub const MIXASSIST_PROVIDER: &str = "mixassist";
/// Start of the temp folder name `render_report` renders into.
pub const RENDER_REPORT_DIR_PREFIX: &str = "featherdaw-report";
/// Start of every file name `render_report` renders.
pub const RENDER_REPORT_STEM_NAME: &str = "report";

/// Undo label of `set_processor_params`.
pub const SET_PARAMS_UNDO_LABEL: &str = "Set parameters";
/// Most names an unknown parameter error lists.
pub const PARAM_NAMES_LISTED: usize = 12;

/// Undo label of `set_pitch_correction`.
pub const PITCH_CORRECTION_UNDO_LABEL: &str = "Set pitch correction";
/// Pitch corrector parameter names `set_pitch_correction` sets.
pub const PITCH_KEY_PARAM: &str = "Key";
pub const PITCH_SCALE_PARAM: &str = "Scale";
pub const PITCH_SPEED_PARAM: &str = "Speed";
pub const PITCH_HUMANIZE_PARAM: &str = "Humanize";
pub const PITCH_FORMANTS_PARAM: &str = "Keep formants";
pub const PITCH_LOW_LATENCY_PARAM: &str = "Low latency";
pub const PITCH_RANGE_PARAM: &str = "Range";
pub const PITCH_MIX_PARAM: &str = "Mix";
pub const PITCH_TARGET_PARAM: &str = "Target";
pub const PITCH_NO_NOTE_PARAM: &str = "No note";
/// The scale choice that takes its notes from the note switches.
pub const PITCH_CUSTOM_SCALE: &str = "Custom";
/// Prefix of the twelve note switch names, "Note C" to "Note B".
pub const PITCH_NOTE_PREFIX: &str = "Note ";
/// Sharp names of the pitch classes from C, as the Key choice lists them.
pub const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// Flat spellings and the sharp names they stand for.
pub const PITCH_FLAT_NAMES: [(&str, &str); 7] = [
    ("Db", "C#"),
    ("Eb", "D#"),
    ("Gb", "F#"),
    ("Ab", "G#"),
    ("Bb", "A#"),
    ("Cb", "B"),
    ("Fb", "E"),
];
