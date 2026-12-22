//! Settings window strings and sizes.

use studio_core::{MpeMode, ThemeChoice};

pub(super) const TITLE: &str = "Settings";
pub(super) const WIDTH: f32 = 620.0;
/// Every tab gets the same body height, so the window does not jump.
pub(super) const BODY_HEIGHT: f32 = 380.0;
pub(super) const LABEL_WIDTH: f32 = 218.0;
pub(super) const PORT_LIST_HEIGHT: f32 = 140.0;
pub(super) const FOLDER_LIST_HEIGHT: f32 = 200.0;
pub(super) const INFO_TEXT_HEIGHT: f32 = 120.0;

pub(super) const SAMPLE_RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
pub(super) const BUFFER_FRAMES: [u32; 8] = [32, 64, 128, 256, 512, 1024, 2048, 4096];
pub(super) const AUTOSAVE_MINUTES: [u32; 6] = [1, 2, 5, 10, 15, 30];
pub(super) const DENOMINATORS: [u32; 6] = [1, 2, 4, 8, 16, 32];
/// Member bend ranges controllers offer; MCP can set any other.
pub(super) const MPE_BEND_RANGES: [u32; 6] = [2, 12, 24, 36, 48, 96];
pub(super) const COUNT_IN_BAR_CHOICES: [u32; 4] = [1, 2, 3, 4];

pub(super) const CANCEL: &str = "Cancel";
pub(super) const APPLY: &str = "Apply";

// MIDI
pub(super) const MIDI_INPUTS: &str = "MIDI inputs";
pub(super) const MIDI_ALL: &str = "All available MIDI inputs";
pub(super) const MIDI_NONE: &str = "No MIDI inputs detected";
pub(super) const MIDI_DISCONNECTED: &str = "(disconnected)";
pub(super) const RECORD_NOTES: &str = "Record notes";
pub(super) const RECORD_QUANTIZE: &str = "Snap recorded note starts to the toolbar grid";
pub(super) const RECORD_AUTOMATION: &str =
    "Record automation from control moves during song playback";
pub(super) const RECORD_LOOP_TAKES: &str =
    "Keep each loop pass as a separate take (song mode loops the time selection)";
pub(super) const RECORD_PUNCH: &str = "Punch in and out at the playlist time selection";
pub(super) const COUNT_IN_BARS: &str = "Count-in (bars)";

// Audio
pub(super) const OUTPUT_DEVICE: &str = "Output device";
pub(super) const INPUT_DEVICE: &str = "Input device";
pub(super) const SAMPLE_RATE: &str = "Preferred sample rate (Hz)";
pub(super) const BUFFER: &str = "Preferred buffer (frames)";
pub(super) const RECORD_AUDIO: &str = "Record audio input to playlist";
pub(super) const LATENCY_OFFSET: &str = "Recording offset (ms, + if takes land late)";
pub(super) const SYSTEM_DEFAULT: &str = "System default";

// General
pub(super) const AUTOSAVE_EVERY: &str = "Autosave every (minutes)";
pub(super) const AUTOSAVE_NOTE: &str = "A new interval takes effect at the next launch.";
pub(super) const DEBUG_OVERLAY: &str = "Show debug overlay";

// File
pub(super) const LIBRARY_FOLDERS: &str = "Browser folders";
pub(super) const NO_FOLDERS: &str = "No folders yet";
pub(super) const ADD_FOLDER: &str = "Add folder...";
pub(super) const REMOVE_FOLDER: &str = "Remove";
pub(super) const PICK_FOLDERS: &str = "Add to browser";
pub(super) const FOLDERS_NOTE: &str = "Folder changes apply at once.";
pub(super) const BACKUP_LOCATION: &str = "Backup location";
pub(super) const UNKNOWN_LOCATION: &str = "Unavailable";

// Project
pub(super) const TEMPO: &str = "Tempo (BPM)";
pub(super) const NUMERATOR: &str = "Beats per bar";
pub(super) const DENOMINATOR: &str = "Beat value";
pub(super) const MPE_MODE: &str = "MPE controllers";
pub(super) const MPE_MEMBERS: &str = "MPE note channels (manual zones)";
pub(super) const MPE_BEND_RANGE: &str = "MPE note bend range (semitones)";
pub(super) const PPQ: &str = "Timebase (PPQ)";

/// The mode's name in the choice.
pub(super) const fn mpe_label(mode: MpeMode) -> &'static str {
    match mode {
        MpeMode::Auto => "Auto (as the controller announces)",
        MpeMode::Off => "Off",
        MpeMode::Lower => "Lower zone (master channel 1)",
        MpeMode::Upper => "Upper zone (master channel 16)",
    }
}

// Info
pub(super) const INFO_TITLE: &str = "Title";
pub(super) const INFO_GENRE: &str = "Genre";
pub(super) const INFO_AUTHOR: &str = "Author";
pub(super) const INFO_TEXT: &str = "Info";

// About
pub(super) const VERSION_PREFIX: &str = "Version ";
pub(super) const VERSION: &str = env!("CARGO_PKG_VERSION");

// Appearance
pub(super) const THEME: &str = "Theme";
/// Finds the theme choice in tests.
pub(super) const THEME_SELECTOR: &str = "settings-theme";

/// The theme's name in the choice.
pub(super) const fn theme_label(choice: ThemeChoice) -> &'static str {
    match choice {
        ThemeChoice::Dark => "Dark",
        ThemeChoice::Light => "Light",
        ThemeChoice::Classic => "Classic",
        ThemeChoice::Lagoon => "Lagoon",
        ThemeChoice::System => "System",
    }
}

// Errors
pub(super) const NO_RECORDING: &str = "Enable notes, audio or automation recording.";
pub(super) const BAD_OFFSET: &str = "Enter a recording offset from -500 to 500 ms.";
/// Microseconds in a millisecond, for the recording offset field.
pub(super) const MICROS_PER_MS: f64 = 1_000.0;
pub(super) const BAD_TEMPO: &str = "Enter a tempo in BPM from";
pub(super) const BAD_TEMPO_TO: &str = "to";
pub(super) const SAVE_FAILED: &str = "Could not save settings.";
pub(super) const AUTOSAVE_FAILED: &str = "Could not save the autosave interval.";
pub(super) const THEME_FAILED: &str = "Could not save the theme.";
pub(super) const PROJECT_FAILED: &str = "Could not change the project.";
