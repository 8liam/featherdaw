//! The multiband dynamics processor: an input gain, a 3 to 5 band
//! Linkwitz-Riley split with a compressor or limiter per band and a shared
//! lookahead, then a brickwall limiter at the ceiling.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, ms_to_frames, time_coef};
use crate::builtin::dynamics_kit::{
    BandEngine, BandSettings, MAX_BANDS, MAX_CROSSOVERS, PeakLimiter,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, is_on,
    metered_effect_factory, ms_linear_param, ms_param, number_param, stepped_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(MULTIBAND_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Multiband::new(), meter))
    })
}

/// Id of parameter `param` of band `band`.
pub(super) const fn band_id(band: usize, param: u32) -> u32 {
    BAND_BASE + band as u32 * BAND_STRIDE + param
}

fn params() -> Vec<ParamDescriptor> {
    let mut params = vec![
        db_param(INPUT, INPUT_NAME, INPUT_RANGE, INPUT_DEFAULT),
        stepped_param(BANDS, BANDS_NAME, BANDS_RANGE, BANDS_DEFAULT),
    ];
    for (split, name) in CROSSOVER_NAMES.iter().enumerate() {
        params.push(hz_param(
            CROSSOVER_BASE + split as u32,
            name,
            CROSSOVER_RANGE,
            CROSSOVER_DEFAULTS[split],
        ));
    }
    params.extend([
        ms_linear_param(
            LOOKAHEAD,
            LOOKAHEAD_NAME,
            LOOKAHEAD_RANGE,
            LOOKAHEAD_DEFAULT,
        ),
        db_param(CEILING, CEILING_NAME, CEILING_RANGE, CEILING_DEFAULT),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
    ]);
    for (band, names) in BAND_NAMES.iter().enumerate() {
        let id = |param| band_id(band, param);
        params.extend([
            db_param(
                id(BAND_THRESHOLD),
                names[BAND_THRESHOLD as usize],
                THRESHOLD_RANGE,
                THRESHOLD_DEFAULT,
            ),
            number_param(
                id(BAND_RATIO),
                names[BAND_RATIO as usize],
                RATIO_RANGE,
                RATIO_DEFAULT,
            ),
            ms_param(
                id(BAND_ATTACK),
                names[BAND_ATTACK as usize],
                ATTACK_RANGE,
                ATTACK_DEFAULT,
            ),
            ms_param(
                id(BAND_RELEASE),
                names[BAND_RELEASE as usize],
                BAND_RELEASE_RANGE,
                BAND_RELEASE_DEFAULT,
            ),
            db_param(
                id(BAND_GAIN),
                names[BAND_GAIN as usize],
                GAIN_RANGE,
                GAIN_DEFAULT,
            ),
            toggle_param(id(BAND_LIMIT), names[BAND_LIMIT as usize], LIMIT_DEFAULT),
        ]);
    }
    params
}

/// One band's parameters in plain units.
#[derive(Clone, Copy)]
struct BandParams {
    threshold: f64,
    ratio: f64,
    attack_ms: f64,
    release_ms: f64,
    gain_db: f64,
    limit: bool,
}

impl BandParams {
    const DEFAULT: Self = Self {
        threshold: THRESHOLD_DEFAULT,
        ratio: RATIO_DEFAULT,
        attack_ms: ATTACK_DEFAULT,
        release_ms: BAND_RELEASE_DEFAULT,
        gain_db: GAIN_DEFAULT,
        limit: LIMIT_DEFAULT,
    };

    fn settings(&self, rate: f64) -> BandSettings {
        BandSettings {
            threshold_db: self.threshold as f32,
            ratio: self.ratio as f32,
            attack: time_coef(self.attack_ms, rate),
            release: time_coef(self.release_ms, rate),
            gain: db_to_lin(self.gain_db as f32),
            limit: self.limit,
        }
    }

    /// Sets parameter `param`; returns false for an unknown one.
    fn set(&mut self, param: u32, value: f64) -> bool {
        match param {
            BAND_THRESHOLD => self.threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1),
            BAND_RATIO => self.ratio = value.clamp(RATIO_RANGE.0, RATIO_RANGE.1),
            BAND_ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            BAND_RELEASE => {
                self.release_ms = value.clamp(BAND_RELEASE_RANGE.0, BAND_RELEASE_RANGE.1);
            }
            BAND_GAIN => self.gain_db = value.clamp(GAIN_RANGE.0, GAIN_RANGE.1),
            BAND_LIMIT => self.limit = is_on(value),
            _ => return false,
        }
        true
    }
}

pub(super) struct Multiband {
    rate: f64,
    input: SmoothedParam,
    bands: usize,
    crossovers: [f64; MAX_CROSSOVERS],
    lookahead_ms: f64,
    ceiling_db: f64,
    release_ms: f64,
    band_params: [BandParams; MAX_BANDS],
    engine: BandEngine,
    limiter: PeakLimiter,
}

impl Multiband {
    pub(super) fn new() -> Self {
        let mut multiband = Self {
            rate: DEFAULT_SAMPLE_RATE,
            input: SmoothedParam::new(db_to_lin(INPUT_DEFAULT as f32)),
            bands: BANDS_DEFAULT as usize,
            crossovers: CROSSOVER_DEFAULTS,
            lookahead_ms: LOOKAHEAD_DEFAULT,
            ceiling_db: CEILING_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            band_params: [BandParams::DEFAULT; MAX_BANDS],
            engine: BandEngine::new(),
            limiter: PeakLimiter::default(),
        };
        multiband.update();
        multiband
    }

    fn update(&mut self) {
        self.engine
            .configure(self.bands, &self.crossovers, self.rate);
        for (band, params) in self.band_params.iter().enumerate() {
            self.engine.set_band(band, params.settings(self.rate));
        }
        self.engine
            .set_lookahead(ms_to_frames(self.lookahead_ms, self.rate));
        self.limiter.set_ceiling(db_to_lin(self.ceiling_db as f32));
        self.limiter
            .set_release(time_coef(self.release_ms, self.rate));
        self.limiter
            .set_lookahead(ms_to_frames(LIMITER_LOOKAHEAD_MS, self.rate));
    }
}

impl Effect for Multiband {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.input.set_rate(sample_rate);
        self.input.snap();
        self.engine
            .allocate(ms_to_frames(LOOKAHEAD_RANGE.1, sample_rate), sample_rate);
        self.limiter
            .allocate(ms_to_frames(LIMITER_LOOKAHEAD_MS, sample_rate));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.limiter.reset();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        match id {
            INPUT => self
                .input
                .set(db_to_lin(value.clamp(INPUT_RANGE.0, INPUT_RANGE.1) as f32)),
            BANDS => self.bands = value.clamp(BANDS_RANGE.0, BANDS_RANGE.1).round() as usize,
            LOOKAHEAD => self.lookahead_ms = value.clamp(LOOKAHEAD_RANGE.0, LOOKAHEAD_RANGE.1),
            CEILING => self.ceiling_db = value.clamp(CEILING_RANGE.0, CEILING_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            id if (CROSSOVER_BASE..CROSSOVER_BASE + MAX_CROSSOVERS as u32).contains(&id) => {
                self.crossovers[(id - CROSSOVER_BASE) as usize] =
                    value.clamp(CROSSOVER_RANGE.0, CROSSOVER_RANGE.1);
            }
            id if id >= BAND_BASE => {
                let offset = id - BAND_BASE;
                let band = (offset / BAND_STRIDE) as usize;
                let known = self
                    .band_params
                    .get_mut(band)
                    .is_some_and(|params| params.set(offset % BAND_STRIDE, value));
                if !known {
                    return;
                }
            }
            _ => return,
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let input = self.input.peek(frame);
            let banded = self.engine.process([left * input, right * input]);
            let [l, r] = self.limiter.process(banded);
            out_left[frame] = l;
            out_right[frame] = r;
        }
        self.input.advance(in_left.len());
    }

    fn latency(&self) -> u32 {
        (self.engine.latency() + self.limiter.latency()) as u32
    }

    fn take_reduction_db(&mut self) -> f32 {
        self.engine.take_reduction_db() + self.limiter.take_reduction_db()
    }
}
