//! Convolver constants.

/// Registry id.
pub const CONVOLVER_ID: &str = "openstudio.convolver";
/// Menu name.
pub(super) const NAME: &str = "Convolver";

/// Parameter ids. Saved in projects: never renumber.
pub const IMPULSE: u32 = 0;
pub(super) const PREDELAY: u32 = 1;
pub(super) const DRY: u32 = 2;
pub(super) const WET: u32 = 3;

/// Parameter names.
pub(super) const IMPULSE_NAME: &str = "Impulse";
pub(super) const PREDELAY_NAME: &str = "Pre-delay";
pub(super) const DRY_NAME: &str = "Dry";
pub(super) const WET_NAME: &str = "Wet";

/// Impulse labels, in value order. The last one plays the loaded file.
pub(super) const IMPULSE_LABELS: [&str; 6] = [
    "Booth",
    "Wood room",
    "Glass hall",
    "Tin plate",
    "Cistern",
    "Loaded file",
];
/// Value of the `Loaded file` choice.
pub const IMPULSE_FILE: usize = IMPULSE_LABELS.len() - 1;
pub(super) const IMPULSE_DEFAULT: usize = 1;

/// Ranges and defaults.
pub(super) const PREDELAY_RANGE: (f64, f64) = (0.0, 250.0);
pub(super) const PREDELAY_DEFAULT: f64 = 0.0;
pub(super) const DRY_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DRY_DEFAULT: f64 = 1.0;
pub(super) const WET_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WET_DEFAULT: f64 = 0.35;

/// Impulse stretch, a time factor saved in the blob: it changes the kernel,
/// so it applies when the processor is built, off the audio thread.
pub const STRETCH_RANGE: (f64, f64) = (0.5, 2.0);
pub const STRETCH_DEFAULT: f64 = 1.0;

/// Sets of space kernels kept, one per host rate and stretch in use lately.
/// A set takes about 9 MB at 48 kHz.
pub(super) const SPACE_KERNELS_KEPT: usize = 4;

/// Frames per partition. Also the latency.
pub(super) const PARTITION: usize = 512;
/// Longest impulse kept from a file, in seconds at its own rate.
pub(super) const MAX_FILE_SECONDS: f64 = 12.0;
/// Files with more channels than this fold into two.
pub(super) const FOLD_GAIN: f32 = 0.5;

/// One generated impulse: length and decay in seconds, early reflections,
/// brightness and noise seed.
pub(super) struct Space {
    /// Seconds of tail.
    pub length: f64,
    /// Time for the tail to fall by 60 dB.
    pub decay: f64,
    /// Early reflections as (delay seconds, gain) pairs.
    pub early: &'static [(f64, f32)],
    /// Low-pass cutoff of the tail at the start and at the end, in Hz.
    pub bright: (f64, f64),
    /// Seconds for the tail to build up.
    pub attack: f64,
    pub seed: u32,
}

/// Generated spaces, in `IMPULSE_LABELS` order.
pub(super) const SPACES: [Space; IMPULSE_FILE] = [
    Space {
        length: 0.3,
        decay: 0.22,
        early: &[(0.0019, 0.6), (0.0031, -0.45), (0.0047, 0.3)],
        bright: (12_000.0, 4_000.0),
        attack: 0.001,
        seed: 0x00b0_07a1,
    },
    Space {
        length: 1.1,
        decay: 0.8,
        early: &[
            (0.0071, 0.55),
            (0.0113, 0.4),
            (0.0167, -0.35),
            (0.0229, 0.25),
        ],
        bright: (9_000.0, 1_800.0),
        attack: 0.004,
        seed: 0x0000_70a1,
    },
    Space {
        length: 3.2,
        decay: 2.6,
        early: &[
            (0.0190, 0.45),
            (0.0270, 0.35),
            (0.0390, -0.3),
            (0.0530, 0.22),
            (0.0710, 0.15),
        ],
        bright: (14_000.0, 2_500.0),
        attack: 0.03,
        seed: 0x0061_a551,
    },
    Space {
        length: 2.0,
        decay: 1.7,
        early: &[],
        bright: (16_000.0, 7_000.0),
        attack: 0.0005,
        seed: 0x0007_1a7e,
    },
    Space {
        length: 4.5,
        decay: 4.0,
        early: &[(0.0410, 0.5), (0.0830, 0.32), (0.1240, 0.2)],
        bright: (5_000.0, 900.0),
        attack: 0.06,
        seed: 0x00c1_57e1,
    },
];

/// Decibels the loaded-file picture falls across its width: the file's
/// own shape is not known to the editor.
pub(super) const FILE_PICTURE_FALL_DB: f64 = 30.0;
