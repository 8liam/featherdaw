//! The multiband dynamics processor: an input gain, a 3 to 5 band
//! Linkwitz-Riley split with an upward and downward compressor or a limiter
//! per band and a shared lookahead, a dry blend and output gain, then a
//! brickwall limiter at the ceiling.

use std::sync::Arc;

use super::config::*;
use crate::builtin::dsp::{
    GainTap, SmoothedParam, SpectrumTap, db_to_lin, ms_to_frames, time_coef,
};
use crate::builtin::dynamics_kit::{
    BandEngine, BandSettings, BandSums, MAX_BANDS, MAX_CROSSOVERS, PeakLimiter,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, db_param, hz_param, is_external, is_on, ms_linear_param, ms_param,
    number_param, percent_param, stepped_param, toggle_param,
};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Id of parameter `param` of band `band`.
pub(super) const fn band_id(band: usize, param: u32) -> u32 {
    let base = if param < BAND_STRIDE {
        BAND_BASE
    } else {
        EXTRA_BASE - BAND_STRIDE
    };
    base + band as u32 * BAND_STRIDE + param
}

/// The band and band parameter behind `id`, if it is in one of their blocks.
/// Either may still be out of range.
fn band_param(id: u32) -> Option<(usize, u32)> {
    let (offset, first) = match id.checked_sub(EXTRA_BASE) {
        Some(offset) => (offset, BAND_STRIDE),
        None => (id.checked_sub(BAND_BASE)?, 0),
    };
    Some((
        (offset / BAND_STRIDE) as usize,
        first + offset % BAND_STRIDE,
    ))
}

pub(super) fn params() -> Vec<ParamDescriptor> {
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
    params.extend([
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        ParamDescriptor::choice(SIDECHAIN, SIDECHAIN_NAME, SIDECHAIN_LABELS, 0),
    ]);
    for (band, [knee, upward, up_threshold, solo, bypass]) in EXTRA_NAMES.into_iter().enumerate() {
        let id = |param| band_id(band, param);
        params.extend([
            db_param(id(BAND_KNEE), knee, KNEE_RANGE, KNEE_DEFAULT),
            percent_param(id(BAND_UPWARD), upward, UPWARD_RANGE, UPWARD_DEFAULT),
            db_param(
                id(BAND_UP_THRESHOLD),
                up_threshold,
                THRESHOLD_RANGE,
                UP_THRESHOLD_DEFAULT,
            ),
            toggle_param(id(BAND_SOLO), solo, SOLO_DEFAULT),
            toggle_param(id(BAND_BYPASS), bypass, BYPASS_DEFAULT),
        ]);
    }
    params
}

/// One band's parameters in plain units.
#[derive(Clone, Copy)]
pub(super) struct BandParams {
    threshold: f64,
    ratio: f64,
    attack_ms: f64,
    release_ms: f64,
    gain_db: f64,
    limit: bool,
    knee_db: f64,
    upward: f64,
    up_threshold: f64,
    solo: bool,
    bypass: bool,
}

impl BandParams {
    pub(super) const DEFAULT: Self = Self {
        threshold: THRESHOLD_DEFAULT,
        ratio: RATIO_DEFAULT,
        attack_ms: ATTACK_DEFAULT,
        release_ms: BAND_RELEASE_DEFAULT,
        gain_db: GAIN_DEFAULT,
        limit: LIMIT_DEFAULT,
        knee_db: KNEE_DEFAULT,
        upward: UPWARD_DEFAULT,
        up_threshold: UP_THRESHOLD_DEFAULT,
        solo: SOLO_DEFAULT,
        bypass: BYPASS_DEFAULT,
    };

    /// The band's settings at `rate`, heard on its own.
    pub(super) fn settings(&self, rate: f64) -> BandSettings {
        BandSettings {
            threshold_db: self.threshold as f32,
            ratio: self.ratio as f32,
            attack: time_coef(self.attack_ms, rate),
            release: time_coef(self.release_ms, rate),
            gain: db_to_lin(self.gain_db as f32),
            limit: self.limit,
            knee_db: self.knee_db as f32,
            upward: self.upward as f32,
            up_threshold_db: self.up_threshold as f32,
            audible: true,
            bypass: self.bypass,
        }
    }

    /// Sets parameter `param`; returns false for an unknown one.
    pub(super) fn set(&mut self, param: u32, value: f64) -> bool {
        match param {
            BAND_THRESHOLD => self.threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1),
            BAND_RATIO => self.ratio = value.clamp(RATIO_RANGE.0, RATIO_RANGE.1),
            BAND_ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            BAND_RELEASE => {
                self.release_ms = value.clamp(BAND_RELEASE_RANGE.0, BAND_RELEASE_RANGE.1);
            }
            BAND_GAIN => self.gain_db = value.clamp(GAIN_RANGE.0, GAIN_RANGE.1),
            BAND_LIMIT => self.limit = is_on(value),
            BAND_KNEE => self.knee_db = value.clamp(KNEE_RANGE.0, KNEE_RANGE.1),
            BAND_UPWARD => self.upward = value.clamp(UPWARD_RANGE.0, UPWARD_RANGE.1),
            BAND_UP_THRESHOLD => {
                self.up_threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1);
            }
            BAND_SOLO => self.solo = is_on(value),
            BAND_BYPASS => self.bypass = is_on(value),
            _ => return false,
        }
        true
    }
}

pub(super) struct Multiband {
    rate: f64,
    input: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    depth: SmoothedParam,
    /// Whether the detectors listen to the sidechain input.
    external: bool,
    bands: usize,
    crossovers: [f64; MAX_CROSSOVERS],
    lookahead_ms: f64,
    ceiling_db: f64,
    release_ms: f64,
    band_params: [BandParams; MAX_BANDS],
    engine: BandEngine,
    limiter: PeakLimiter,
    /// Each band's gain change, for the editor. NaN for bands not in use.
    gains: Arc<GainTap>,
    /// The output, for the editor's spectrum.
    spectrum: Arc<SpectrumTap>,
}

impl Multiband {
    pub(super) fn new(gains: Arc<GainTap>, spectrum: Arc<SpectrumTap>) -> Self {
        let mut multiband = Self {
            rate: DEFAULT_SAMPLE_RATE,
            input: SmoothedParam::new(db_to_lin(INPUT_DEFAULT as f32)),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            depth: SmoothedParam::new(DEPTH_DEFAULT as f32),
            external: false,
            bands: BANDS_DEFAULT as usize,
            crossovers: CROSSOVER_DEFAULTS,
            lookahead_ms: LOOKAHEAD_DEFAULT,
            ceiling_db: CEILING_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            band_params: [BandParams::DEFAULT; MAX_BANDS],
            engine: BandEngine::new(),
            limiter: PeakLimiter::default(),
            gains,
            spectrum,
        };
        multiband.update();
        multiband
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 4] {
        [
            &mut self.input,
            &mut self.output,
            &mut self.mix,
            &mut self.depth,
        ]
    }

    fn update(&mut self) {
        self.engine
            .configure(self.bands, &self.crossovers, self.rate);
        let soloing = self
            .band_params
            .iter()
            .take(self.bands)
            .any(|params| params.solo);
        for (band, params) in self.band_params.iter().enumerate() {
            let settings = BandSettings {
                audible: params.solo || !soloing,
                ..params.settings(self.rate)
            };
            self.engine.set_band(band, settings);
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
        self.spectrum.set_rate(sample_rate);
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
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
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
            DEPTH => self
                .depth
                .set(value.clamp(DEPTH_RANGE.0, DEPTH_RANGE.1) as f32),
            SIDECHAIN => self.external = is_external(value, SIDECHAIN_EXTERNAL),
            BANDS => self.bands = value.clamp(BANDS_RANGE.0, BANDS_RANGE.1).round() as usize,
            LOOKAHEAD => self.lookahead_ms = value.clamp(LOOKAHEAD_RANGE.0, LOOKAHEAD_RANGE.1),
            CEILING => self.ceiling_db = value.clamp(CEILING_RANGE.0, CEILING_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            id if (CROSSOVER_BASE..CROSSOVER_BASE + MAX_CROSSOVERS as u32).contains(&id) => {
                self.crossovers[(id - CROSSOVER_BASE) as usize] =
                    value.clamp(CROSSOVER_RANGE.0, CROSSOVER_RANGE.1);
            }
            id => {
                let known = band_param(id).is_some_and(|(band, param)| {
                    self.band_params
                        .get_mut(band)
                        .is_some_and(|params| params.set(param, value))
                });
                if !known {
                    return;
                }
            }
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        self.render_keyed(inputs, outputs, None, transport);
    }

    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        sidechain: Option<[&[f32]; CHANNELS]>,
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let input = self.input.peek(frame);
            // External with no sidechain is silence, as in the compressor.
            let key = self.external.then(|| {
                sidechain.map_or([0.0; CHANNELS], |key| {
                    key.map(|side| side.get(frame).copied().unwrap_or(0.0))
                })
            });
            let BandSums { dry, wet } = self.engine.process_keyed(
                [left * input, right * input],
                key,
                self.depth.peek(frame),
            );
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            let blended = std::array::from_fn(|channel| {
                (wet[channel] * mix + dry[channel] * (1.0 - mix)) * output
            });
            let [l, r] = self.limiter.process(blended);
            out_left[frame] = l;
            out_right[frame] = r;
        }
        let frames = in_left.len();
        for param in self.smoothed() {
            param.advance(frames);
        }
        let changes = self.engine.changes_db();
        for band in 0..MAX_BANDS {
            let change = changes.get(band).copied().unwrap_or(f32::NAN);
            self.gains.set_meter(band, change);
        }
        self.spectrum.push([out_left, out_right]);
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    fn latency(&self) -> u32 {
        (self.engine.latency() + self.limiter.latency()) as u32
    }

    fn take_reduction_db(&mut self) -> f32 {
        self.engine.take_reduction_db() + self.limiter.take_reduction_db()
    }
}
