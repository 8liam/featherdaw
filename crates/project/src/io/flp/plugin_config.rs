//! Saved-state layouts of the FL plugins whose settings carry over, and the
//! FeatherDAW parameters they land on.
//!
//! FL saves a native plugin's settings as little-endian 32-bit fields.
//! Layouts follow PyFLP (github.com/demberto/PyFLP) for Fast Dist and Soft
//! Clipper, and the field tables Lemon Studio and Honeydew publish for the
//! others. None of them is documented by Image-Line, so values are mapped
//! to the nearest FeatherDAW setting and the rest is skipped with a warning.

/// Bytes of one saved-state field.
pub(crate) const FIELD_SIZE: usize = 4;

// FL plugin names, compared without case.
pub(crate) const THREE_OSC: &str = "3x Osc";
pub(crate) const PARAMETRIC_EQ: &str = "Fruity Parametric EQ";
pub(crate) const PARAMETRIC_EQ_2: &str = "Fruity Parametric EQ 2";
pub(crate) const REEVERB_2: &str = "Fruity Reeverb 2";
pub(crate) const DELAY_3: &str = "Fruity Delay 3";
pub(crate) const LIMITER: &str = "Fruity Limiter";
pub(crate) const SOFT_CLIPPER: &str = "Fruity Soft Clipper";
pub(crate) const FAST_DIST: &str = "Fruity Fast Dist";
pub(crate) const SOUNDGOODIZER: &str = "Soundgoodizer";

/// Decibels of an amplitude ratio: `DB_PER_DECADE * log10(ratio)`.
pub(crate) const DB_PER_DECADE: f64 = 20.0;

// 3x Osc: a version field, then the settings. Oscillator 1 has no mix.
/// Fields a state needs to hold the oscillators.
pub(crate) const OSC_FIELDS: usize = 23;
/// Per oscillator: mix, pan, shape, coarse and fine pitch fields.
pub(crate) const OSC_LAYOUT: [OscFields; 3] = [
    OscFields {
        mix: None,
        pan: 1,
        shape: 2,
        coarse: 3,
        fine: 4,
    },
    OscFields {
        mix: Some(7),
        pan: 8,
        shape: 9,
        coarse: 10,
        fine: 11,
    },
    OscFields {
        mix: Some(14),
        pan: 15,
        shape: 16,
        coarse: 17,
        fine: 18,
    },
];
/// Full scale of an oscillator's mix and pan.
pub(crate) const OSC_MIX_FULL: f64 = 128.0;
pub(crate) const OSC_PAN_FULL: f64 = 64.0;
/// FeatherDAW's level for an oscillator at full mix. Oscillator 1 always
/// plays at full mix in FL.
pub(crate) const OSC_LEVEL_FULL: f64 = 0.72;
/// FL shapes (sine, triangle, square, saw, rounded saw, noise, custom) as
/// FeatherDAW waves (sine, triangle, saw, square, noise).
pub(crate) const OSC_SHAPES: [f64; 7] = [0.0, 1.0, 3.0, 2.0, 2.0, 4.0, 2.0];
pub(crate) const OSC_SKIPPED: &str = "phase, detune, envelopes and filter";

/// Where one oscillator's settings sit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OscFields {
    pub mix: Option<usize>,
    pub pan: usize,
    pub shape: usize,
    pub coarse: usize,
    pub fine: usize,
}

// Parametric EQ: 7 band levels (0.01 dB), frequencies and widths (of
// 65536), types, then for EQ 2 the band orders and the main level.
pub(crate) const EQ_BANDS: usize = 7;
/// EQ 2 starts with a version field; EQ 1 does not.
pub(crate) const EQ2_FIRST: usize = 1;
pub(crate) const EQ1_FIRST: usize = 0;
/// Fields after the first band level: levels, frequencies, widths, types.
pub(crate) const EQ_LEVELS: usize = 0;
pub(crate) const EQ_FREQS: usize = 7;
pub(crate) const EQ_WIDTHS: usize = 14;
pub(crate) const EQ_TYPES: usize = 21;
/// EQ 2's main level, after the band orders.
pub(crate) const EQ2_MAIN: usize = 35;
/// Fields from the first band level to the last type, and to EQ 2's main
/// level.
pub(crate) const EQ1_SPAN: usize = 28;
pub(crate) const EQ2_SPAN: usize = 36;
pub(crate) const EQ_LEVEL_PER_DB: f64 = 100.0;
pub(crate) const EQ_POSITION_FULL: f64 = 65_536.0;
/// Frequency at position `n` of 0 to 1: `EQ_FREQ_LOW * EQ_FREQ_SPAN^n`.
pub(crate) const EQ_FREQ_LOW: f64 = 20.0;
pub(crate) const EQ_FREQ_SPAN: f64 = 1_000.0;
/// Q of a band of width `w` (of 1): `fit / w`. Cuts keep a flat Q.
pub(crate) const EQ_PEAK_FIT: f64 = 0.36;
pub(crate) const EQ_SHELF_FIT: f64 = 0.575;
pub(crate) const EQ_CUT_Q: f64 = 0.707;
/// FL band types: 0 is off.
pub(crate) const EQ_TYPE_OFF: i32 = 0;
pub(crate) const EQ_TYPE_LOW_PASS: i32 = 1;
pub(crate) const EQ_TYPE_BAND_PASS: i32 = 2;
pub(crate) const EQ_TYPE_HIGH_PASS: i32 = 3;
pub(crate) const EQ_TYPE_NOTCH: i32 = 4;
pub(crate) const EQ_TYPE_LOW_SHELF: i32 = 5;
pub(crate) const EQ_TYPE_PEAK: i32 = 6;
pub(crate) const EQ_TYPE_HIGH_SHELF: i32 = 7;
/// FeatherDAW band type choices (low cut, low shelf, peak, high shelf, high
/// cut, band-pass, notch), by FL type 1 to 7.
pub(crate) const EQ_TYPE_CHOICES: [f64; 7] = [4.0, 5.0, 0.0, 6.0, 1.0, 2.0, 3.0];
/// FeatherDAW band names, low to high, and the parameter suffixes.
pub(crate) const EQ_BAND_NAMES: [&str; EQ_BANDS] = [
    "Low cut",
    "Low shelf",
    "Peak 1",
    "Peak 2",
    "Peak 3",
    "High shelf",
    "High cut",
];
pub(crate) const EQ_FREQ_SUFFIX: &str = "freq";
pub(crate) const EQ_GAIN_SUFFIX: &str = "gain";
pub(crate) const EQ_Q_SUFFIX: &str = "Q";
pub(crate) const EQ_ON_SUFFIX: &str = "on";
pub(crate) const EQ_TYPE_SUFFIX: &str = "type";
pub(crate) const EQ_OUTPUT: &str = "Output";
pub(crate) const EQ_SKIPPED: &str = "band order (slope)";
pub(crate) const EQ1_SKIPPED: &str = "main level";

// Reeverb 2: a version field, 15 knobs, then two switch bytes.
pub(crate) const REVERB_VERSIONS: [i32; 2] = [10_000, 10_001];
pub(crate) const REVERB_FIELDS: usize = 16;
pub(crate) const REVERB_PREDELAY: usize = 3;
pub(crate) const REVERB_ROOM: usize = 4;
pub(crate) const REVERB_DIFFUSION: usize = 5;
pub(crate) const REVERB_DECAY: usize = 6;
pub(crate) const REVERB_DAMPING: usize = 7;
pub(crate) const REVERB_SEPARATION: usize = 10;
pub(crate) const REVERB_DRY: usize = 11;
pub(crate) const REVERB_EARLY: usize = 12;
pub(crate) const REVERB_WET: usize = 13;
pub(crate) const REVERB_MOD_DEPTH: usize = 15;
/// Byte set when the predelay counts tempo steps instead of time.
pub(crate) const REVERB_TEMPO_BYTE: usize = 64;
/// Predelay steps per second, decay steps per second.
pub(crate) const REVERB_PREDELAY_PER_SECOND: f64 = 384.0;
pub(crate) const REVERB_DECAY_PER_SECOND: f64 = 10.0;
pub(crate) const REVERB_ROOM_FULL: f64 = 100.0;
pub(crate) const REVERB_DIFFUSION_FULL: f64 = 100.0;
/// FeatherDAW's widest diffusion.
pub(crate) const REVERB_DIFFUSION_MAX: f64 = 0.8;
/// High damping runs from this to "off" in 100 Hz steps.
pub(crate) const REVERB_DAMPING_RANGE: (f64, f64) = (5.0, 221.0);
/// Separation either side of zero; positive merges the sides.
pub(crate) const REVERB_SEPARATION_FULL: f64 = 64.0;
/// Level knobs are `(LEVEL_BASE^(v / LEVEL_FULL) - 1) / (LEVEL_BASE - 1)`.
pub(crate) const REVERB_LEVEL_FULL: f64 = 128.0;
pub(crate) const REVERB_LEVEL_BASE: f64 = 11.0;
pub(crate) const REVERB_MOD_FULL: f64 = 2_048.0;
pub(crate) const REVERB_SKIPPED: &str = "low cut, high cut, bass multiplier and mod speed";

// Delay 3: a version field (0 or 1), then 26 settings.
pub(crate) const DELAY_VERSION_MAX: i32 = 1;
pub(crate) const DELAY_FIELDS: usize = 27;
pub(crate) const DELAY_TYPE: usize = 2;
pub(crate) const DELAY_SYNC: usize = 3;
pub(crate) const DELAY_TIME: usize = 5;
pub(crate) const DELAY_FEEDBACK: usize = 15;
pub(crate) const DELAY_WET: usize = 24;
pub(crate) const DELAY_DRY: usize = 26;
pub(crate) const DELAY_TYPE_PING_PONG: i32 = 2;
pub(crate) const DELAY_TIME_RANGE: (f64, f64) = (1.0, 768.0);
/// Level settings run 0 to this.
pub(crate) const DELAY_LEVEL_FULL: f64 = 6_000.0;
pub(crate) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Synced time counts steps of 1/192 beat.
pub(crate) const DELAY_STEPS_PER_BEAT: f64 = 192.0;
/// Free time in seconds at position `x` of 0 to 1: with `u = x * A + B`,
/// `((u^3 - C) * D) * E + F`.
pub(crate) const DELAY_CURVE: [f64; 6] =
    [0.94, 0.06, 0.000_216, 1.000_216_046_666_08, 0.999, 0.001];
pub(crate) const DELAY_FEEDBACK_MAX: f64 = 0.95;
pub(crate) const DELAY_SKIPPED: &str = "filter, modulation, diffusion and distortion";

// Limiter: a version field, then 18 settings.
pub(crate) const LIMITER_FIELDS: usize = 19;
pub(crate) const LIMITER_GAIN: usize = 1;
pub(crate) const LIMITER_CEILING: usize = 3;
pub(crate) const LIMITER_ATTACK: usize = 4;
pub(crate) const LIMITER_RELEASE: usize = 6;
/// Level knobs are `(base^(v / LEVEL_FULL) - 1) / (base - 1)`.
pub(crate) const LIMITER_LEVEL_FULL: f64 = 1_000.0;
pub(crate) const LIMITER_GAIN_BASE: f64 = 7.0;
pub(crate) const LIMITER_CEILING_BASE: f64 = 3.0;
/// Time knobs are `(TIME_BASE^(v / TIME_FULL) - 1) * TIME_SCALE` ms.
pub(crate) const LIMITER_TIME_FULL: f64 = 10_000.0;
pub(crate) const LIMITER_TIME_BASE: f64 = 501.0;
pub(crate) const LIMITER_TIME_SCALE_MS: f64 = 2.0;
pub(crate) const LIMITER_SKIPPED: &str = "saturation, compressor and gate";

// Soft Clipper: threshold and post gain, no version.
pub(crate) const CLIPPER_FIELDS: usize = 2;
pub(crate) const CLIPPER_UNITY: f64 = 128.0;
/// Quietest output setting, for a post gain of zero.
pub(crate) const CLIPPER_OUTPUT_FLOOR_DB: f64 = -12.0;

// Fast Dist: pre, threshold, type, mix, post; no version.
pub(crate) const FAST_DIST_FIELDS: usize = 5;
pub(crate) const FAST_DIST_PRE_UNITY: f64 = 128.0;
pub(crate) const FAST_DIST_THRESHOLD_FULL: f64 = 10.0;
pub(crate) const FAST_DIST_LEVEL_FULL: f64 = 128.0;
/// Type A clips hard, type B softly: FeatherDAW's shapes for each.
pub(crate) const FAST_DIST_SHAPES: [f64; 2] = [2.0, 1.0];
pub(crate) const FAST_DIST_OUTPUT_FLOOR_DB: f64 = -24.0;

// Soundgoodizer: a version field, the mode (A to D) and the amount. The
// layout was read from states FL Studio 9 saved.
pub(crate) const SOUNDGOODIZER_FIELDS: usize = 3;
pub(crate) const SOUNDGOODIZER_MODE: usize = 1;
pub(crate) const SOUNDGOODIZER_AMOUNT: usize = 2;
pub(crate) const SOUNDGOODIZER_AMOUNT_FULL: f64 = 1_000.0;
/// Modes A to D, as Loudness Maximizer styles in the same order.
pub(crate) const SOUNDGOODIZER_MODES: usize = 4;

// FeatherDAW parameter names.
pub(crate) const OSC_WAVE: &str = "Wave";
pub(crate) const OSC_COARSE: &str = "Coarse";
pub(crate) const OSC_FINE: &str = "Fine (cents)";
pub(crate) const OSC_LEVEL: &str = "Level";
pub(crate) const OSC_PAN: &str = "Pan";
pub(crate) const REVERB_SIZE_PARAM: &str = "Size";
pub(crate) const REVERB_DECAY_PARAM: &str = "Decay";
pub(crate) const REVERB_DAMPING_PARAM: &str = "Damping";
pub(crate) const REVERB_PREDELAY_PARAM: &str = "Predelay";
pub(crate) const REVERB_WIDTH_PARAM: &str = "Width";
pub(crate) const REVERB_MIX_PARAM: &str = "Mix";
pub(crate) const REVERB_DIFFUSION_PARAM: &str = "Diffusion";
pub(crate) const REVERB_MOD_DEPTH_PARAM: &str = "Mod depth";
pub(crate) const REVERB_EARLY_PARAM: &str = "Early";
pub(crate) const DELAY_TIME_PARAM: &str = "Time";
pub(crate) const DELAY_FEEDBACK_PARAM: &str = "Feedback";
pub(crate) const DELAY_MIX_PARAM: &str = "Mix";
pub(crate) const DELAY_PING_PONG_PARAM: &str = "Ping-pong";
pub(crate) const LIMITER_GAIN_PARAM: &str = "Gain";
pub(crate) const LIMITER_CEILING_PARAM: &str = "Ceiling";
pub(crate) const LIMITER_RELEASE_PARAM: &str = "Release";
pub(crate) const LIMITER_LOOKAHEAD_PARAM: &str = "Lookahead";
pub(crate) const CLIPPER_THRESHOLD_PARAM: &str = "Threshold";
pub(crate) const CLIPPER_OUTPUT_PARAM: &str = "Output";
pub(crate) const DIST_SHAPE_PARAM: &str = "Shape";
pub(crate) const DIST_DRIVE_PARAM: &str = "Drive";
pub(crate) const DIST_OUTPUT_PARAM: &str = "Output";
pub(crate) const DIST_MIX_PARAM: &str = "Mix";
pub(crate) const MAXIMIZER_AMOUNT_PARAM: &str = "Amount";
pub(crate) const MAXIMIZER_STYLE_PARAM: &str = "Style";
pub(crate) const TOGGLE_ON: f64 = 1.0;
pub(crate) const TOGGLE_OFF: f64 = 0.0;

/// How an automated FL plugin parameter's raw value becomes the stand-in's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RawUnit {
    /// `raw / full`.
    Fraction { full: f64 },
    /// Decibels of `raw / unity`, or `floor` when that has none (at zero).
    Decibels { unity: f64, floor: f64 },
    /// The choice at index `raw`.
    Choice(&'static [f64]),
}

/// An FL plugin parameter that automation can drive, with the stand-in's
/// parameter it lands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AutomatedParam {
    /// FL plugin name, compared without case.
    pub plugin: &'static str,
    /// FL's parameter number, its place in the saved state.
    pub index: u16,
    /// The stand-in's parameter name.
    pub param: &'static str,
    /// FL's raw range, at automation levels 0 and 1.
    pub raw: (f64, f64),
    pub unit: RawUnit,
}

/// Plugin parameters whose automation carries over. Only plugins whose
/// saved state is their parameter list in order, with no version field,
/// are here, so the state's field number is the automation's parameter
/// number. Ranges follow PyFLP.
pub(crate) const AUTOMATED_PARAMS: [AutomatedParam; 5] = [
    AutomatedParam {
        plugin: SOFT_CLIPPER,
        index: 0,
        param: CLIPPER_THRESHOLD_PARAM,
        raw: (1.0, 127.0),
        unit: RawUnit::Decibels {
            unity: CLIPPER_UNITY,
            floor: CLIPPER_OUTPUT_FLOOR_DB,
        },
    },
    AutomatedParam {
        plugin: SOFT_CLIPPER,
        index: 1,
        param: CLIPPER_OUTPUT_PARAM,
        raw: (0.0, 160.0),
        unit: RawUnit::Decibels {
            unity: CLIPPER_UNITY,
            floor: CLIPPER_OUTPUT_FLOOR_DB,
        },
    },
    AutomatedParam {
        plugin: FAST_DIST,
        index: 2,
        param: DIST_SHAPE_PARAM,
        raw: (0.0, 1.0),
        unit: RawUnit::Choice(&FAST_DIST_SHAPES),
    },
    AutomatedParam {
        plugin: FAST_DIST,
        index: 3,
        param: DIST_MIX_PARAM,
        raw: (0.0, FAST_DIST_LEVEL_FULL),
        unit: RawUnit::Fraction {
            full: FAST_DIST_LEVEL_FULL,
        },
    },
    AutomatedParam {
        plugin: FAST_DIST,
        index: 4,
        param: DIST_OUTPUT_PARAM,
        raw: (0.0, FAST_DIST_LEVEL_FULL),
        unit: RawUnit::Decibels {
            unity: FAST_DIST_LEVEL_FULL,
            floor: FAST_DIST_OUTPUT_FLOOR_DB,
        },
    },
];
