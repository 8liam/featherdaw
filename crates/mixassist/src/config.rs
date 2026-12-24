//! Crate-wide constants: mix targets, effect settings, set builder rules and
//! tool names.

/// Master peak the mix assistant aims for before the master limiter, in dBFS.
pub const TARGET_MASTER_PEAK_DBFS: f32 = -6.0;
/// Integrated loudness the master chain aims for, in LUFS (streaming level).
pub const TARGET_LOUDNESS_LUFS: f32 = -14.0;
/// Output ceiling of a suggested limiter, in dBFS.
pub const LIMITER_CEILING_DBFS: f64 = -1.0;
/// Most makeup gain a suggested limiter may add, in dB.
pub const LIMITER_MAX_GAIN_DB: f32 = 12.0;
/// Frames per second of the measurement renders.
pub const MEASURE_SAMPLE_RATE: u32 = 32_000;
/// Master fader of a measurement render, so the WAV writer never clamps.
/// Measured levels are corrected by the same amount.
pub const MEASURE_MASTER_GAIN: f32 = 0.1;
/// Most render passes the gain staging takes to reach its target.
pub const GAIN_STAGING_PASSES: usize = 3;
/// Gain staging stops once the master peak is this far under the target or closer, in dB.
pub const GAIN_STAGING_TOLERANCE_DB: f32 = 0.5;
/// A signal whose peak is at or below this is treated as silent, in dBFS.
pub const SILENT_DBFS: f32 = -90.0;
/// Linear sample value above which audio clips.
pub const CLIP_LEVEL: f32 = 1.0;
/// Level floor for decibel conversions.
pub const DB_FLOOR: f32 = -120.0;

/// Settings used when `mix_analyze` is given a genre.
pub mod genre_mode {
    /// Master peak before the limiter, in dBFS. Higher than the generic
    /// target, so hot kits keep their faders and the limiter does the rest.
    pub const TARGET_MASTER_PEAK_DBFS: f32 = -3.0;
    /// Most makeup gain the master limiter may add, in dB.
    pub const LIMITER_MAX_GAIN_DB: f32 = 18.0;
    /// Most renders the limiter gain search takes. Loud targets push the
    /// limiter hard, where each dB of gain adds less loudness.
    pub const LIMITER_PASSES: usize = 6;
    /// Gain staging never pulls a fader below this, so the master does not
    /// land far under the genre's loudness.
    pub const FADER_FLOOR: f32 = 0.3;
    /// A result this far under the loudness target or more gets a note, in dB.
    pub const SHORTFALL_DB: f32 = 1.0;
    /// Inserts whose name has a word starting with one of these stay centered
    /// in rap genres, whatever their sound class.
    pub const CENTER_NAME_PREFIXES: [&str; 8] = [
        "kick", "snare", "clap", "snap", "808", "bass", "vocal", "vox",
    ];
}

/// Starts of words that name a bass.
pub const BASS_NAME_PREFIXES: [&str; 4] = ["808", "bass", "reese", "subbass"];
/// The word that names a bass only when it stands alone: not "subtle".
pub const BASS_NAME: &str = "sub";
/// Starts of words that name a kick.
pub const KICK_NAME_PREFIXES: [&str; 2] = ["kick", "kik"];

/// Pan positions handed out in turn to classes that get spread.
pub const PAN_SPREAD: [f32; 6] = [-0.3, 0.3, -0.5, 0.5, -0.2, 0.2];
/// Share of energy in one band above which two tracks are said to compete.
pub const MASKING_BAND_SHARE: f32 = 0.45;

/// Low cut frequencies per class, in Hz. Classes not listed keep their lows.
pub mod low_cut {
    /// Hi-hats.
    pub const HAT_HZ: f64 = 300.0;
    /// Cymbals.
    pub const CYMBAL_HZ: f64 = 300.0;
    /// Other percussion.
    pub const PERC_HZ: f64 = 150.0;
    /// Snares.
    pub const SNARE_HZ: f64 = 100.0;
    /// Claps.
    pub const CLAP_HZ: f64 = 150.0;
    /// Pitched instruments and pads.
    pub const TONAL_HZ: f64 = 120.0;
    /// Vocals.
    pub const VOCAL_HZ: f64 = 100.0;
    /// Effects and textures.
    pub const FX_HZ: f64 = 150.0;
}

/// Gentle drum compression.
pub mod compression {
    /// Threshold in dB.
    pub const THRESHOLD_DB: f64 = -18.0;
    /// Ratio.
    pub const RATIO: f64 = 2.5;
    /// Attack in ms; slow enough to keep the transient.
    pub const ATTACK_MS: f64 = 15.0;
    /// Release in ms.
    pub const RELEASE_MS: f64 = 120.0;
}

/// Parameter names of the built-in processors, matched against their
/// descriptors so ids are never guessed.
pub mod param_names {
    /// Equalizer low cut frequency.
    pub const EQ_LOW_CUT_FREQ: &str = "Low cut freq";
    /// Equalizer low cut switch.
    pub const EQ_LOW_CUT_ON: &str = "Low cut on";
    /// Compressor threshold.
    pub const COMP_THRESHOLD: &str = "Threshold";
    /// Compressor ratio.
    pub const COMP_RATIO: &str = "Ratio";
    /// Compressor attack.
    pub const COMP_ATTACK: &str = "Attack";
    /// Compressor release.
    pub const COMP_RELEASE: &str = "Release";
    /// Limiter input gain.
    pub const LIMITER_GAIN: &str = "Gain";
    /// Limiter ceiling.
    pub const LIMITER_CEILING: &str = "Ceiling";
    /// Filter mode.
    pub const FILTER_MODE: &str = "Mode";
    /// Filter cutoff.
    pub const FILTER_CUTOFF: &str = "Cutoff";
    /// Filter resonance.
    pub const FILTER_RESONANCE: &str = "Resonance";
}

/// Plain value of a toggle that is on.
pub const TOGGLE_ON: f64 = 1.0;
/// Filter mode value of the high-pass mode.
pub const FILTER_HIGH_PASS: f64 = 1.0;
/// Filter resonance used for crossfades, so the open filter stays flat.
pub const FILTER_RESONANCE_FLAT: f64 = 0.0;

/// Crossfade length when the request gives none, in bars.
pub const DEFAULT_OVERLAP_BARS: f32 = 8.0;
/// Tempo assumed for a track whose tempo cannot be detected.
pub const DEFAULT_BPM: f32 = 120.0;
/// Detected tempos are folded into `BPM_FOLD_MIN..BPM_FOLD_MAX` by doubling
/// or halving, since detectors often return half or double the tempo.
pub const BPM_FOLD_MIN: f32 = 80.0;
/// Upper end of the fold band, excluded.
pub const BPM_FOLD_MAX: f32 = 160.0;
/// Neighbouring tracks further apart than this, in percent, are reported
/// as drifting during their crossfade.
pub const BPM_MISMATCH_PCT: f32 = 3.0;
/// A crossfade takes at most this share of the shorter of its two tracks.
pub const MAX_OVERLAP_SHARE: f64 = 0.5;
/// Points per fade when a curve is sampled into an envelope.
pub const CURVE_POINTS: u32 = 12;
/// Cutoff of the high-pass that holds back a track's bass in a bass swap, in Hz.
pub const BASS_SWAP_CUTOFF_HZ: f64 = 250.0;
/// Cutoff of the open high-pass, in Hz.
pub const BASS_OPEN_HZ: f64 = 20.0;
/// Most a set track is turned down to match loudness, in dB.
pub const SET_GAIN_MIN_DB: f32 = -24.0;
/// Names of the playlist tracks a set is laid on.
pub const SET_TRACK_NAMES: [&str; 2] = ["Set A", "Set B"];
/// Names of the playlist tracks that hold the set's fades.
pub const SET_FADE_TRACK_NAMES: [&str; 2] = ["Set A fades", "Set B fades"];
/// Decimal places kept of the set tempo.
pub const TEMPO_DECIMALS: i32 = 2;
/// Sample rate of `set_render` when the request gives none.
pub const DEFAULT_RENDER_SAMPLE_RATE: u32 = 48_000;
/// Window of the silence check, in seconds.
pub const GAP_WINDOW_SECS: f64 = 0.05;
/// A window quieter than this counts as silence, in dBFS RMS.
pub const SILENCE_DBFS: f32 = -60.0;

/// Ordering weights.
pub mod order {
    /// Cost of one step on the Camelot wheel.
    pub const KEY_WEIGHT: f32 = 1.0;
    /// Key distance assumed when a key is unknown.
    pub const UNKNOWN_KEY_DISTANCE: u8 = 3;
    /// Cost of one percent of tempo difference in harmonic order (a tie-break).
    pub const HARMONIC_BPM_WEIGHT: f32 = 0.01;
    /// Cost of one percent of tempo difference in combined order.
    pub const COMBINED_BPM_WEIGHT: f32 = 0.25;
    /// Cost of one dB of energy drop in combined order.
    pub const COMBINED_ENERGY_DROP_WEIGHT: f32 = 0.1;
    /// Energy gained per BPM above `DEFAULT_BPM`, in dB.
    pub const ENERGY_PER_BPM: f32 = 0.1;
    /// Energy of a track without a loudness reading, in LUFS.
    pub const UNKNOWN_LOUDNESS_LUFS: f32 = -20.0;
    /// Sets up to this many tracks are ordered by trying every order;
    /// longer ones greedily from every start.
    pub const EXACT_MAX_TRACKS: usize = 8;
    /// Camelot wheel size.
    pub const WHEEL: u8 = 12;
    /// Camelot number of C major.
    pub const C_MAJOR_NUMBER: u8 = 8;
    /// Fifths per semitone on the wheel: one semitone is seven wheel steps.
    pub const FIFTH_STEPS: u8 = 7;
    /// Semitones from a minor tonic to its relative major.
    pub const RELATIVE_MAJOR_SEMITONES: u8 = 3;
}

/// MCP tool names and descriptions.
pub mod tools {
    /// Measure the mix and suggest commands.
    pub const MIX_ANALYZE: &str = "mix_analyze";
    /// Apply a mix plan.
    pub const MIX_APPLY: &str = "mix_apply_suggestions";
    /// Plan a set.
    pub const SET_PLAN: &str = "set_plan";
    /// Plan and build a set.
    pub const SET_BUILD: &str = "set_build";
    /// Render a set.
    pub const SET_RENDER: &str = "set_render";

    /// `mix_analyze` description.
    pub const MIX_ANALYZE_DESCRIPTION: &str = "Render every mixer insert offline, report peak, loudness, clipping and masking, and suggest routing, pan, EQ, compression, fader levels and a master limiter as commands. A genre (such as jerk) sets the loudness target and keeps rap core parts centered. Changes nothing.";
    /// `mix_apply_suggestions` description.
    pub const MIX_APPLY_DESCRIPTION: &str = "Apply a plan returned by mix_analyze or set_plan, stage by stage. Parameter, volume and pan values may be edited and set_* commands dropped first; ids in later commands are predicted, so for any other change (dropping or reordering add_*, place_*, create_* commands) run the planner again. Commands have the fields apply_batch documents.";
    /// `set_plan` description.
    pub const SET_PLAN_DESCRIPTION: &str = "Analyze finished audio tracks (tempo, key, loudness), order them, and plan a prerecorded set: alternating playlist tracks, loudness matching, crossfade automation. No time-stretch: tempo mismatches are reported. Changes nothing.";
    /// `set_build` description.
    pub const SET_BUILD_DESCRIPTION: &str =
        "Plan a set like set_plan and apply it to the open project.";
    /// `set_render` description.
    pub const SET_RENDER_DESCRIPTION: &str =
        "Render the project to a WAV file and check it for clipping and silent gaps.";
}
