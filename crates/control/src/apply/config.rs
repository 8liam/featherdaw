//! Undo labels of commands and audio clip length rules.

/// Undo label per command.
pub(super) mod labels {
    pub const SET_TEMPO: &str = "Change tempo";
    pub const IMPORT_MIDI: &str = "Import MIDI file";
    pub const LINK_CONTROLLER: &str = "Link controller";
    pub const UNLINK_CONTROLLER: &str = "Unlink controller";
    pub const SET_TIME_SIGNATURE: &str = "Change time signature";
    pub const ADD_CHANNEL: &str = "Add channel";
    pub const SET_CHANNEL: &str = "Change channel";
    pub const DELETE_CHANNEL: &str = "Delete channel";
    pub const CREATE_PATTERN: &str = "Add pattern";
    pub const SET_PATTERN: &str = "Change pattern";
    pub const DELETE_PATTERN: &str = "Delete pattern";
    pub const MOVE_PATTERN: &str = "Move pattern";
    pub const SET_STEPS: &str = "Edit steps";
    pub const WRITE_NOTES: &str = "Add notes";
    pub const CLEAR_NOTES: &str = "Delete notes";
    pub const TRANSFORM_NOTES: &str = "Note tool";
    pub const ADD_TRACK: &str = "Add track";
    pub const SET_TRACK: &str = "Change track";
    pub const PLACE_CLIPS: &str = "Add clips";
    pub const PLACE_AUDIO_CLIP: &str = "Add audio clip";
    pub const MOVE_CLIPS: &str = "Move clips";
    pub const RESIZE_CLIPS: &str = "Resize clips";
    pub const DELETE_CLIPS: &str = "Delete clips";
    pub const DELETE_TRACK: &str = "Delete track";
    pub const CLONE_TRACK: &str = "Clone track";
    pub const MAKE_UNIQUE: &str = "Make unique";
    pub const CHOP_CLIPS: &str = "Chop clips";
    pub const SOLO_TRACK: &str = "Solo track";
    pub const TRANSPOSE_PATTERN: &str = "Transpose pattern";
    pub const AUTO_NAME_TRACK: &str = "Auto name track";
    pub const SET_CLIP_SOURCE: &str = "Change clip source";
    pub const SET_CLIP_FADES: &str = "Change clip fades";
    pub const SET_CLIP_STRETCH: &str = "Stretch clip";
    pub const SET_CLIP_GAIN: &str = "Change clip gain";
    pub const MUTE_CLIPS: &str = "Mute clips";
    pub const UNMUTE_CLIPS: &str = "Unmute clips";
    pub const ADD_MARKER: &str = "Add marker";
    pub const SET_MARKER: &str = "Change marker";
    pub const DELETE_MARKER: &str = "Delete marker";
    pub const SET_LOOP_REGION: &str = "Change time selection";
    pub const SET_LAUNCH_SLOT: &str = "Change launch slot";
    pub const SET_PERFORMANCE: &str = "Change performance mode";
    pub const SET_MIXER_TRACK: &str = "Change mixer";
    pub const SET_MIXER_SEND: &str = "Change sends";
    pub const ADD_EFFECT: &str = "Add effect";
    pub const REMOVE_EFFECT: &str = "Delete effect";
    pub const SET_EFFECT: &str = "Change effect";
    pub const MOVE_EFFECT: &str = "Move effect";
    pub const REPLACE_EFFECT: &str = "Replace effect";
    pub const SET_IMPULSE: &str = "Load impulse";
    pub const EDIT_CHAIN: &str = "Edit chain";
    pub const SET_STUTTER: &str = "Draw pattern";
    pub const UNMUTE_ALL: &str = "Unmute all tracks";
    pub const SET_PARAM: &str = "Change parameter";
    pub const LOAD_PRESET: &str = "Load preset";
    pub const RANDOMIZE: &str = "Randomize";
    pub const SET_SANDBOX: &str = "Change plugin sandbox";
    pub const CREATE_AUTOMATION: &str = "Add automation";
    pub const SET_AUTOMATION: &str = "Edit automation";
    pub const DELETE_AUTOMATION: &str = "Delete automation";
    pub const SET_SWING: &str = "Change swing";
    pub const SET_MPE: &str = "Change MPE input";
    pub const CREATE_PEAK_CONTROLLER: &str = "Add peak controller";
    pub const SET_PEAK_CONTROLLER: &str = "Change peak controller";
    pub const LINK_PEAK_CONTROLLER: &str = "Link peak controller";
    pub const UNLINK_PEAK_CONTROLLER: &str = "Unlink peak controller";
    pub const DELETE_PEAK_CONTROLLER: &str = "Delete peak controller";
    pub const CLONE_CHANNEL: &str = "Clone channel";
    pub const MOVE_CHANNEL: &str = "Move channel";
    pub const FILL_STEPS: &str = "Fill steps";
    /// `transform_steps`.
    pub const RENAME_CHANNEL_GROUP: &str = "Change filter group";
    pub const TRANSFORM_STEPS: &str = "Transform steps";
    pub const ASSIGN_FREE_MIXER_TRACK: &str = "Assign free mixer track";
    pub const LOAD_SLICER_LOOP: &str = "Load loop";
    pub const LOAD_DRUM_PAD: &str = "Load pad sample";
    pub const LOAD_GRAIN_SAMPLE: &str = "Load grain sample";
    pub const DUMP_SLICES: &str = "Dump slices to piano roll";
    pub const REPLACE_SAMPLE: &str = "Replace sample";
    pub const CHOP_PATTERN: &str = "Chop pattern";
    pub const SELECT_TAKE: &str = "Choose take";
    pub const CREATE_CONTROLLER: &str = "Add controller";
    pub const SET_CONTROLLER: &str = "Change controller";
    pub const LINK_CONTROLLER_TARGET: &str = "Link controller";
    pub const UNLINK_CONTROLLER_TARGET: &str = "Unlink controller";
    pub const DELETE_CONTROLLER: &str = "Delete controller";
}

/// Names and ranges of the loop slicing settings.
pub(crate) mod slicing {
    use std::ops::RangeInclusive;

    pub const SENSITIVITY: &str = "sensitivity";
    pub const SENSITIVITY_RANGE: RangeInclusive<f64> = 0.0..=1.0;
    pub const MIN_LENGTH: &str = "min_length_ms";
    pub const MIN_LENGTH_RANGE: RangeInclusive<f64> = 20.0..=5_000.0;
    pub const BEATS: &str = "beats";
    pub const BEATS_RANGE: RangeInclusive<f64> = 0.0625..=64.0;
    pub const MS_PER_SEC: f64 = 1_000.0;
}

/// The instruments `load_grain_sample` gives a file, as its error names them.
pub(super) const SAMPLE_READERS: &str = "openstudio.grain or openstudio.filament";

/// `openstudio.sampler` parameters a sampler channel sets when it becomes
/// one. Ids follow the order of the sampler's parameter list.
pub(super) mod sampler {
    /// "Root Key (MIDI)".
    pub const ROOT_KEY: u32 = 0;
    /// "Sustain", 0 to 1.
    pub const SUSTAIN: u32 = 3;
    /// "Level", 0 to 1.
    pub const LEVEL: u32 = 14;
    /// Sustain of a converted channel: the sample holds while the note does.
    pub const FULL_SUSTAIN: f64 = 1.0;
    /// Level of a converted channel: unity, like the sampler channel.
    pub const FULL_LEVEL: f64 = 1.0;
}

/// A clip covers every frame of its file: the last frame starts this many
/// frames after the first.
pub(super) const LAST_FRAME_OFFSET: f64 = 1.0;
/// Shortest audio clip in ticks.
pub(super) const MIN_CLIP_TICKS: u64 = 1;

/// Chop pattern limits and names.
pub(super) mod chops {
    use std::ops::RangeInclusive;

    use studio_core::Tick;

    /// Hit spacing when none is given: an eighth note.
    pub const DEFAULT_GRID: Tick = Tick(48);
    /// Most hits in one pattern.
    pub const MAX_HITS: usize = 1_024;
    pub const PITCHES: &str = "pitches";
    pub const SEMITONES_RANGE: RangeInclusive<f64> = -24.0..=24.0;
    pub const ROLLS: &str = "rolls";
    pub const REPEATS: &str = "repeats";
    pub const REPEATS_RANGE: RangeInclusive<f64> = 2.0..=64.0;
    pub const ROLL_SEMITONES: &str = "semitones";
    pub const ROLL_CHANCE: &str = "roll_chance";
    pub const ROLL_CHANCE_RANGE: RangeInclusive<f64> = 0.0..=1.0;
}
