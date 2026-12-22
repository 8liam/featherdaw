//! Values read from the parameters once per render, shared by every voice.

use super::config::*;
use super::map::GRID;
use super::params::*;
use crate::builtin::dsp::{note_index, synced_rate};
use crate::builtin::instrument::Adsr;

/// The drawn partial filter: log2 gain at even steps across its octaves.
pub(super) type Shape = [f32; SHAPE_STEPS + 1];

#[derive(Clone, Copy, Default)]
pub(super) struct LfoPatch {
    pub shape: usize,
    /// Cycles per sample.
    pub step: f64,
    pub retrigger: bool,
}

/// One matrix row that does something.
#[derive(Clone, Copy, Default)]
pub(super) struct Route {
    pub source: usize,
    pub dest: usize,
    pub amount: f64,
}

/// Everything a voice reads while rendering.
pub(super) struct Patch {
    pub rate: f64,
    pub source: usize,
    pub scan: f64,
    /// Seconds of the source per second played.
    pub speed: f64,
    pub scan_mode: usize,
    /// Log2 hertz of the root, or `None` for the source's own.
    pub root: Option<f64>,
    /// Octaves.
    pub transpose: f64,
    pub follow: f32,
    pub formant_keep: f32,
    /// Octaves.
    pub formant_shift: f64,
    /// Octaves of harmonics that sound.
    pub harmonics: f32,
    pub stretch: f64,
    pub noise: f64,
    pub blur_ms: f64,
    pub phase_random: f64,
    /// Log2 hertz.
    pub cutoff: f64,
    pub resonance: f32,
    /// Poles of the filter; need not be whole.
    pub poles: f32,
    pub key_track: f64,
    /// Octaves.
    pub filter_env: f64,
    pub shape_amount: f64,
    pub shape: Shape,
    pub comb: bool,
    pub ripple_depth: f64,
    pub ripple_density: f32,
    pub ripple_rate: f64,
    pub ripple_offset: f64,
    pub unison: usize,
    pub detune: f64,
    pub spread: f64,
    pub amp: Adsr,
    pub env2: Adsr,
    pub lfos: [LfoPatch; LFOS],
    pub routes: [Route; MOD_SLOTS],
    pub velocity: f64,
    pub pan: f64,
}

/// The drawn filter's points as place and gain in dB, left to right.
pub(super) fn shape_points(value: impl Fn(usize) -> f64) -> [[f64; 2]; SHAPE_POINTS] {
    let mut points = std::array::from_fn(|index| {
        let at = SHAPE + index * SHAPE_STRIDE;
        [value(at), value(at + 1)]
    });
    points.sort_by(|a: &[f64; 2], b| a[0].total_cmp(&b[0]));
    points
}

/// The drawn filter's gain in dB at `place`, 0 to 1 across its octaves.
pub(super) fn shape_db(points: &[[f64; 2]; SHAPE_POINTS], place: f64) -> f64 {
    let next = points.partition_point(|point| point[0] < place);
    match (
        next.checked_sub(1).and_then(|at| points.get(at)),
        points.get(next),
    ) {
        (Some(a), Some(b)) => {
            let mix = (place - a[0]) / (b[0] - a[0]).max(1e-9);
            a[1] + (b[1] - a[1]) * mix
        }
        (Some(end), None) | (None, Some(end)) => end[1],
        (None, None) => 0.0,
    }
}

impl Patch {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64, tempo: f64) -> Self {
        let on = |id: usize| params[id] >= 0.5;
        let adsr = |base: usize| Adsr::new([0, 1, 2, 3].map(|offset| params[base + offset]), rate);
        let points = shape_points(|id| params[id]);
        let key_octaves = |key: f64| 440.0_f64.log2() + (key - 69.0) / SEMITONES;
        Self {
            rate,
            source: (params[SOURCE] as usize).min(SOURCE_FILE),
            scan: params[SCAN_POSITION],
            speed: if on(FREEZE) { 0.0 } else { params[SCAN_SPEED] },
            scan_mode: params[SCAN_MODE] as usize,
            root: (!on(AUTO_ROOT)).then(|| key_octaves(params[ROOT_KEY])),
            transpose: (params[TRANSPOSE] + params[FINE] / 100.0) / SEMITONES,
            follow: params[PITCH_FOLLOW] as f32,
            formant_keep: params[FORMANT_KEEP] as f32,
            formant_shift: params[FORMANT_SHIFT] / SEMITONES,
            harmonics: params[PARTIALS].max(1.0).log2() as f32,
            stretch: params[STRETCH],
            noise: params[NOISE_BALANCE],
            blur_ms: params[BLUR],
            phase_random: params[PHASE_RANDOM],
            cutoff: params[CUTOFF].log2(),
            resonance: params[RESONANCE] as f32,
            poles: (params[FILTER_SLOPE] / DB_PER_OCTAVE) as f32,
            key_track: params[KEY_TRACK],
            filter_env: params[FILTER_ENV] / SEMITONES,
            shape_amount: params[SHAPE_AMOUNT],
            shape: std::array::from_fn(|step| {
                let place = step as f64 / SHAPE_STEPS as f64;
                (shape_db(&points, place) / DB_PER_OCTAVE) as f32
            }),
            comb: params[RIPPLE_MODE] as usize == RIPPLE_COMB,
            ripple_depth: params[RIPPLE_DEPTH],
            ripple_density: params[RIPPLE_DENSITY] as f32,
            ripple_rate: params[RIPPLE_RATE],
            ripple_offset: params[RIPPLE_OFFSET],
            unison: (params[UNISON] as usize).clamp(1, MAX_UNISON),
            detune: params[DETUNE],
            spread: params[SPREAD],
            amp: adsr(AMP_ENV),
            env2: adsr(ENV_2),
            lfos: std::array::from_fn(|index| {
                let field = |offset| params[LFO + index * LFO_STRIDE + offset];
                let hz = synced_rate(note_index(field(LFO_SYNC)), tempo, field(LFO_RATE));
                LfoPatch {
                    shape: field(LFO_SHAPE) as usize,
                    step: hz / rate,
                    retrigger: field(LFO_RETRIGGER) >= 0.5,
                }
            }),
            routes: std::array::from_fn(|row| Route {
                source: params[MOD + row * MOD_STRIDE] as usize,
                dest: params[MOD + row * MOD_STRIDE + 1] as usize,
                amount: params[MOD + row * MOD_STRIDE + 2],
            }),
            velocity: params[VELOCITY],
            pan: params[PAN],
        }
    }

    /// Whether the drawn filter does anything.
    pub(super) fn shaped(&self) -> bool {
        self.shape.iter().any(|gain| gain.abs() > 1e-4)
    }
}

/// The settings of one synthesis frame, after modulation.
pub(super) struct FramePatch<'a> {
    pub patch: &'a Patch,
    /// Where the source is read, 0 to 1.
    pub position: f32,
    /// Log2 hertz the source's root plays at.
    pub base: f32,
    /// Octaves.
    pub formant_shift: f32,
    /// Exponent on each partial's harmonic number.
    pub stretch: f32,
    /// Levels of the partials and of the noise.
    pub balance: [f32; 2],
    /// Share of the way the levels move to their targets this frame.
    pub follow_levels: f32,
    pub cutoff: f32,
    pub shape_amount: f32,
    pub ripple_depth: f32,
    /// Ripple phase, in cycles.
    pub ripple_phase: f32,
}

impl FramePatch<'_> {
    /// The cutoff filter's gain `octaves` above its corner.
    #[inline]
    pub(super) fn filter(&self, octaves: f32) -> f32 {
        use super::maths::exp2;
        let low = 1.0 / (1.0 + exp2(2.0 * self.patch.poles * octaves)).sqrt();
        let near = octaves / RESONANCE_WIDTH;
        low * (1.0 + self.patch.resonance * RESONANCE_GAIN * exp2(-near * near))
    }

    /// The drawn filter's log2 gain at a harmonic, as octaves above the
    /// first.
    #[inline]
    pub(super) fn shape(&self, octaves: f32) -> f32 {
        let place = (octaves * (SHAPE_STEPS as f32 / SHAPE_OCTAVES)).clamp(0.0, SHAPE_STEPS as f32);
        let step = (place as usize).min(SHAPE_STEPS - 1);
        let (a, b) = (self.patch.shape[step], self.patch.shape[step + 1]);
        self.shape_amount * (a + (b - a) * (place - step as f32))
    }

    /// The phaser or comb's gain at a harmonic, as octaves above the first.
    #[inline]
    pub(super) fn ripple(&self, octaves: f32) -> f32 {
        use super::maths::{cosine, exp2};
        let place = if self.patch.comb {
            exp2(octaves) / COMB_HARMONICS
        } else {
            octaves
        };
        let wave = cosine(place * self.patch.ripple_density + self.ripple_phase);
        1.0 - self.ripple_depth * (0.5 - 0.5 * wave)
    }

    /// The gains of the noise bands: `noise` read as the partials' formants
    /// are, through the same cutoff.
    pub(super) fn noise_bands(&self, noise: &[f32; GRID], shift: f32) -> [f32; GRID] {
        use super::map::{grid_log_hz, grid_position, read_grid};
        let gain = self.balance[1] * (0.5 * self.patch.rate as f32).sqrt();
        std::array::from_fn(|index| {
            let hz = grid_log_hz(index);
            gain * read_grid(noise, grid_position(hz - shift)) * self.filter(hz - self.cutoff)
        })
    }
}
