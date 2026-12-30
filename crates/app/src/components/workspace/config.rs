//! Workspace constants and strings.

use std::time::Duration;

use studio_control::{MidiModeSpec, ScaleSpec, TailSpec};
use studio_core::PanelKind;
use studio_engine::LevelMode;

use super::types::{ExportFormat, MidiPlayOn};

/// Key context of the root view.
pub(super) const KEY_CONTEXT: &str = "Workspace";
/// Context set by text inputs.
pub(super) const INPUT_CONTEXT: &str = "Input";
/// Element id of the browser split.
pub(super) const SPLIT_ID: &str = "workspace-split";
/// Half of the gap between the browser and the playlist. The resize handle
/// straddles the middle of the gap and covers all of it.
pub(super) const SPLIT_HALF_GAP: f32 = 4.0;
/// Narrowest browser, in pixels.
pub(super) const BROWSER_MIN_WIDTH: f32 = 180.0;
/// Widest browser, in pixels.
pub(super) const BROWSER_MAX_WIDTH: f32 = 520.0;

/// The floating panels, back to front in a new window.
pub(super) const FLOATING: [PanelKind; 6] = [
    PanelKind::PitchEditor,
    PanelKind::AudioEditor,
    PanelKind::Performance,
    PanelKind::Mixer,
    PanelKind::PianoRoll,
    PanelKind::ChannelRack,
];
/// Every panel, those a floating panel can cover last.
pub(super) const PANELS: [PanelKind; 8] = [
    PanelKind::PitchEditor,
    PanelKind::AudioEditor,
    PanelKind::Performance,
    PanelKind::Mixer,
    PanelKind::PianoRoll,
    PanelKind::ChannelRack,
    PanelKind::Playlist,
    PanelKind::Browser,
];
/// Order Tab walks through.
pub(super) const CYCLE: [PanelKind; 5] = [
    PanelKind::Playlist,
    PanelKind::ChannelRack,
    PanelKind::PianoRoll,
    PanelKind::Mixer,
    PanelKind::Performance,
];

/// How far down and right the next plugin panel opens, in pixels.
pub(super) const PLUGIN_CASCADE: f32 = 28.0;
/// Border of a floating panel, on each side.
pub(super) const PANEL_BORDER: f32 = 1.0;
pub(super) const PERFORMANCE_TITLE: &str = "Performance";

/// Project file extension.
pub(super) const PROJECT_EXTENSION: &str = "osp";
/// Zipped project package extension.
pub(super) const PACKAGE_EXTENSION: &str = "zip";
pub(super) const PACKAGE_EXPORTED: &str = "Packaged";
pub(super) const PACKAGE_FILES_SUFFIX: &str = "files";
pub(super) const PACKAGE_MISSING: &str = "Files not found:";
pub(super) const PACKAGE_EXPORT_FAILED: &str = "Could not export the zipped package";
pub(super) const PACKAGE_OPEN_FAILED: &str = "Could not open the zipped project";
pub(super) const TEMPLATE_PROMPT: &str = "Use template";
pub(super) const TEMPLATE_FAILED: &str = "Could not open the template";
pub(super) const TEMPLATE_SAVED: &str = "Saved template";
pub(super) const TEMPLATE_SAVE_FAILED: &str = "Could not save the template";
/// MIDI file extension.
pub(super) const FLP_IMPORTED: &str = "Imported from FL Studio. Save it as .osp to keep it";
pub(super) const FLP_IMPORT_FAILED: &str = "Could not import the FL Studio project";
/// Warnings listed after an FL Studio import; the rest are counted.
pub(super) const FLP_WARNINGS_SHOWN: usize = 8;
pub(super) const FLP_WARNINGS_MORE: &str = "more did not carry over";
pub(super) const MIDI_EXTENSION: &str = "mid";
pub(super) const MIDI_IMPORT_PROMPT: &str = "Import";
pub(super) const MIDI_EXPORTED: &str = "Exported";
pub(super) const MIDI_IMPORTED: &str = "Imported";
pub(super) const MIDI_NOTES_SUFFIX: &str = "notes";
pub(super) const MIDI_EXPORT_FAILED: &str = "MIDI export failed";
pub(super) const MIDI_IMPORT_FAILED: &str = "MIDI import failed";
pub(super) const MIDI_NO_CHANNEL: &str = "Select a channel to import into first.";
pub(super) const SCORE_LOG_DUMPED: &str = "Dumped";
pub(super) const SCORE_LOG_EMPTY: &str =
    "The score log has no notes yet. Play on a MIDI keyboard first.";
/// Marks unsaved changes in the window title.
pub(super) const DIRTY_MARK: &str = " *";
/// Between the project name and the app name in the title.
pub(super) const TITLE_SEPARATOR: &str = " - ";
/// Added to the name of a cloned pattern.
pub(super) const CLONE_SUFFIX: &str = " copy";

pub(super) const OPEN_PROMPT: &str = "Open";
pub(super) const OPEN_FAILED: &str = "Could not open the project";
pub(super) const SAVE_FAILED: &str = "Could not save the project";
pub(super) const DIALOG_FAILED: &str = "The file dialog failed";
pub(super) const NO_DEMO: &str = "The demo song is not installed.";
pub(super) const NO_RECENT: &str = "There is no such recent project.";
pub(super) const CLEAR_RECENT_FAILED: &str = "Could not clear the recent projects";
pub(super) const NO_AUDIO: &str = "Running without audio";
pub(super) const AUDIO_FAILED: &str = "Could not restart audio";
pub(super) const RESTART_AUDIO: &str = "Restart audio";
/// After the name of a device that went away, before the one that plays now.
pub(super) const AUDIO_FELL_BACK: &str = "is not connected. Playing on";
pub(super) const AUDIO_UNTIL_BACK: &str = "until it is back.";
pub(super) const AUDIO_BACK: &str = "Audio is back on";
pub(super) const AUDIO_RESTARTED: &str = "Audio was restarted on";
pub(super) const AUDIO_PANICKED: &str = "The audio engine crashed:";
/// After the panic message.
pub(super) const AUDIO_PANIC_RESTARTED: &str = "It was restarted, with playback paused.";
pub(super) const AUDIO_GAVE_UP: &str = "Audio keeps failing, so it was not restarted.";
/// Time between looks for a missing output or input device.
pub(super) const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(2);
/// Times a failing stream is restarted within `RESTART_WINDOW` before the
/// user has to do it.
pub(super) const MAX_AUTO_RESTARTS: usize = 3;
pub(super) const RESTART_WINDOW: Duration = Duration::from_secs(30);
pub(super) const INPUT_LOST: &str =
    "The audio input was disconnected. The take is kept up to that point.";
pub(super) const INPUT_LOST_MONITORING: &str =
    "The audio input was disconnected. Monitoring resumes when it is back.";
pub(super) const EXPORTING: &str = "Exporting...";
pub(super) const EXPORT_TITLE: &str = "Export";
pub(super) const CONSOLIDATE_UNSAVED: &str =
    "Save the project first: consolidated audio goes next to it.";
pub(super) const RESAMPLE_UNSAVED: &str = "Save the project first: the audio goes next to it.";
pub(super) const RESAMPLE_FAILED: &str = "Resample failed";
pub(super) const CONSOLIDATE_FAILED: &str = "Consolidate failed";
pub(super) const MIDI_TITLE: &str = "Convert to MIDI";
pub(super) const MIDI_START: &str = "Convert";
pub(super) const MIDI_FAILED: &str = "Convert to MIDI failed";
pub(super) const MIDI_DONE: &str = "Notes written";
pub(super) const MIDI_MODE: &str = "Audio holds";
pub(super) const MIDI_GRID: &str = "Quantize";
pub(super) const MIDI_MIN_NOTE: &str = "Shortest note";
pub(super) const MIDI_VOICE_COUNT: &str = "Notes per chord, at most";
pub(super) const MIDI_SENSITIVITY: &str = "Sensitivity";
pub(super) const MIDI_SCALE: &str = "Snap to scale";
pub(super) const MIDI_ROOT: &str = "Root";
pub(super) const MIDI_PLAY_ON: &str = "Play on";
pub(super) const MIDI_BENDS: &str = "Keep slides and vibrato as note bends";
pub(super) const MIDI_CURRENT_PATTERN: &str = "Add to the current pattern";
/// Conversion modes and their labels, in the order shown.
pub(super) const MIDI_MODES: [(MidiModeSpec, &str); 3] = [
    (MidiModeSpec::Melodic, "Melody"),
    (MidiModeSpec::Chords, "Chords"),
    (MidiModeSpec::Drums, "Drums"),
];
/// Quantize grids in ticks and their labels; `None` is steps for drums and
/// off for the rest.
pub(super) const MIDI_GRIDS: [(Option<u64>, &str); 5] = [
    (None, "Auto"),
    (Some(0), "Off"),
    (Some(12), "1/32"),
    (Some(24), "1/16"),
    (Some(48), "1/8"),
];
/// Shortest notes kept and their labels; `None` is the default.
pub(super) const MIDI_MIN_NOTES: [(Option<f64>, &str); 4] = [
    (Some(30.0), "30 ms"),
    (None, "60 ms"),
    (Some(120.0), "120 ms"),
    (Some(250.0), "250 ms"),
];
/// Chord sizes and their labels; `None` is the default.
pub(super) const MIDI_VOICES: [(Option<u8>, &str); 5] = [
    (Some(2), "2"),
    (Some(3), "3"),
    (None, "4"),
    (Some(6), "6"),
    (Some(8), "8"),
];
/// Onset sensitivities and their labels; `None` is the default.
pub(super) const MIDI_SENSITIVITIES: [(Option<f32>, &str); 3] =
    [(Some(0.2), "Low"), (None, "Normal"), (Some(0.8), "High")];
/// Scales to snap to and their labels.
pub(super) const MIDI_SCALES: [(Option<ScaleSpec>, &str); 7] = [
    (None, "Off"),
    (Some(ScaleSpec::Major), "Major"),
    (Some(ScaleSpec::Minor), "Minor"),
    (Some(ScaleSpec::Dorian), "Dorian"),
    (Some(ScaleSpec::PentatonicMajor), "Pentatonic major"),
    (Some(ScaleSpec::PentatonicMinor), "Pentatonic minor"),
    (Some(ScaleSpec::HarmonicMinor), "Harmonic minor"),
];
/// Scale roots and their names.
pub(super) const MIDI_ROOTS: [(u8, &str); 12] = [
    (0, "C"),
    (1, "C#"),
    (2, "D"),
    (3, "D#"),
    (4, "E"),
    (5, "F"),
    (6, "F#"),
    (7, "G"),
    (8, "G#"),
    (9, "A"),
    (10, "A#"),
    (11, "B"),
];
/// What can play a melody or chords.
pub(super) const MIDI_TARGETS: [(MidiPlayOn, &str); 2] = [
    (MidiPlayOn::New, "New synth"),
    (MidiPlayOn::Selected, "Selected channel"),
];
/// What can play drums.
pub(super) const MIDI_DRUM_TARGETS: [(MidiPlayOn, &str); 3] = [
    (MidiPlayOn::Rack, "Kick, snare and hat channels"),
    (MidiPlayOn::New, "New Drum Synth"),
    (MidiPlayOn::Selected, "Selected channel"),
];
pub(super) const EXPORT_FORMAT: &str = "Format";
pub(super) const EXPORT_TAIL: &str = "Tail";
pub(super) const EXPORT_LOOP_ONLY: &str = "Loop region only";
pub(super) const EXPORT_STEMS: &str = "Split mixer tracks";
pub(super) const EXPORT_START: &str = "Export";
pub(super) const EXPORT_FOLDER_PROMPT: &str = "Export stems here";
/// Export dialog formats and their labels, in the order shown.
pub(super) const EXPORT_FORMATS: [(ExportFormat, &str); 7] = [
    (ExportFormat::Wav16, "WAV 16"),
    (ExportFormat::Wav24, "WAV 24"),
    (ExportFormat::WavFloat, "WAV 32f"),
    (ExportFormat::Flac16, "FLAC 16"),
    (ExportFormat::Flac24, "FLAC 24"),
    (ExportFormat::Mp3, "MP3"),
    (ExportFormat::Ogg, "OGG"),
];
/// Tail modes and their labels, in the order shown.
pub(super) const EXPORT_TAILS: [(TailSpec, &str); 3] = [
    (TailSpec::Leave, "Leave remainder"),
    (TailSpec::Cut, "Cut remainder"),
    (TailSpec::Wrap, "Wrap remainder"),
];
pub(super) const EXPORT_RATE: &str = "Sample rate";
/// Sample rates and their labels; `None` is the audio engine's rate.
pub(super) const EXPORT_RATES: [(Option<u32>, &str); 5] = [
    (None, "Engine"),
    (Some(44_100), "44.1 kHz"),
    (Some(48_000), "48 kHz"),
    (Some(88_200), "88.2 kHz"),
    (Some(96_000), "96 kHz"),
];
pub(super) const EXPORT_BITRATE: &str = "MP3 bitrate";
/// MP3 bitrates in kbps and their labels.
pub(super) const EXPORT_BITRATES: [(u32, &str); 4] =
    [(128, "128"), (192, "192"), (256, "256"), (320, "320")];
pub(super) const EXPORT_LEVEL: &str = "Level";
/// Level settings and their labels: FL's normalize, plus loudness targets
/// with a -1 dBTP ceiling.
pub(super) const EXPORT_LEVELS: [(LevelMode, &str); 5] = [
    (LevelMode::Off, "Off"),
    (LevelMode::Normalize { ceiling_db: 0.0 }, "Normalize"),
    (
        LevelMode::Loudness {
            lufs: -14.0,
            true_peak_db: -1.0,
        },
        "-14 LUFS",
    ),
    (
        LevelMode::Loudness {
            lufs: -16.0,
            true_peak_db: -1.0,
        },
        "-16 LUFS",
    ),
    (
        LevelMode::Loudness {
            lufs: -23.0,
            true_peak_db: -1.0,
        },
        "-23 LUFS",
    ),
];
pub(super) const EXPORT_DITHER: &str = "Dither (16 and 24-bit)";
pub(super) const EXPORT_PATTERN_ONLY: &str = "Current pattern only";
/// Loudness of the exported file in the result notice.
pub(super) const EXPORT_LUFS: &str = "LUFS";
/// True peak of the exported file in the result notice.
pub(super) const EXPORT_DBTP: &str = "dBTP";
pub(super) const EXPORT_CANCEL: &str = "Cancel";
pub(super) const EXPORT_CANCELLING: &str = "Cancelling";
pub(super) const EXPORT_CANCELLED: &str = "Export cancelled";
/// Progress is shared as whole thousandths so an atomic integer can carry it.
pub(super) const PERMILLE_SCALE: f32 = 1000.0;
pub(super) const EXPORT_REFRESH_MS: u64 = 100;
pub(super) const EXPORTED: &str = "Exported";
pub(super) const EXPORT_FAILED: &str = "Export failed";
pub(super) const EXPORT_BUSY: &str = "An export is already running.";
pub(super) const EXPORT_EMPTY: &str =
    "The project has no clips or patterns, so there is nothing to export.";
pub(super) const EXPORT_ANALYZING: &str =
    "A file is still being analyzed. Export again once it is done";
pub(super) const EXPORT_MISSING: &str = "Some samples are not loaded and will be silent";

pub(super) const RENAME_PATTERN_TITLE: &str = "Rename pattern";
pub(super) const CLONE_PATTERN_LABEL: &str = "Clone pattern";
pub(super) const LAST_PATTERN_KEPT: &str = "The last pattern cannot be deleted.";
pub(super) const TYPING_ON: &str = "Typing keyboard to piano on. Tools need Shift.";
pub(super) const TYPING_OFF: &str = "Typing keyboard to piano off.";
pub(super) const ADDED_CHANNEL_PREFIX: &str = "Sampler";
pub(super) const FIRST_HINT: &str =
    "F1 lists the shortcuts. On Mac laptops, hold fn for the F-keys.";

pub(super) const RECOVERY_TITLE: &str = "Recover an autosave?";
pub(super) const RECOVERY_BODY: &str =
    "FeatherDAW did not close cleanly. Open the latest backup as an unsaved copy?";
pub(super) const RECOVERY_OPEN: &str = "Open backup";
pub(super) const RECOVERY_SKIP: &str = "Skip";

pub(super) const AUTOMATION_SONG_ONLY: &str =
    "Automation records in song mode only. Notes and audio still record.";
pub(super) const PUNCH_SONG_ONLY: &str =
    "Punch in and out works in song mode only. The whole pass records.";
pub(super) const MONITOR_FAILED: &str = "Could not open the audio input for monitoring.";
/// Shown when the audio editor asks to record during a song take.
pub(super) const SONG_TAKE_RUNNING: &str = "Stop recording the song first.";
pub(super) const NOTHING_CAPTURED: &str = "No notes, audio or automation captured";
/// Shown when a track set to record wet is not monitoring its input.
pub(super) const PRINT_NEEDS_MONITOR: &str =
    "Record wet needs the input monitored; recording the dry input";

/// How long the app runs before it asks for a GitHub star.
pub(super) const STAR_PROMPT_DELAY: Duration = Duration::from_secs(15 * 60);
/// Wait before trying again when a dialog or a recording is in the way.
pub(super) const STAR_PROMPT_RETRY: Duration = Duration::from_secs(60);
pub(super) const STAR_PROMPT_WIDTH: f32 = 340.0;
pub(super) const STAR_PROMPT_LOGO: &[u8] =
    include_bytes!("../../../../../assets/icons/featherdaw-256.png");
pub(super) const STAR_PROMPT_LOGO_SIZE: f32 = 44.0;
pub(super) const STAR_PROMPT_TITLE: &str = "Enjoying FeatherDAW?";
pub(super) const STAR_PROMPT_BODY: &str =
    "It's free and open source. A star on GitHub helps other producers find it.";
pub(super) const STAR_PROMPT_DISMISS: &str = "No thanks";
pub(super) const STAR_PROMPT_OPEN: &str = "Star on GitHub";
/// How often controller feedback checks linked values and sends the ones
/// that moved: about 30 messages a second per link at most.
pub(super) const LINK_FEEDBACK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);

/// Colors F2 steps through while the pattern rename dialog is open, after
/// the default pattern green.
pub(super) const PATTERN_COLOR_CYCLE: [studio_core::Rgb; 8] = [
    studio_core::DEFAULT_PATTERN_COLOR,
    studio_core::Rgb(0xb5_4a_4a),
    studio_core::Rgb(0xc0_7a_3a),
    studio_core::Rgb(0xb8_a4_3c),
    studio_core::Rgb(0x3e_94_8e),
    studio_core::Rgb(0x4a_6e_b0),
    studio_core::Rgb(0x8a_5a_b0),
    studio_core::Rgb(0x9a_9a_9a),
];
