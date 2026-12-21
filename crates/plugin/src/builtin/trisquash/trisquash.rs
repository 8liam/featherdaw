//! The Tri-Squash processor: an input gain, a 3-band Linkwitz-Riley split,
//! then per band an RMS detector feeding a downward stage above one threshold
//! and an upward stage below another. Depth scales every band's gain change
//! in dB, so Depth 0 leaves the bands untouched. The dry signal for Mix is the
//! sum of the unprocessed bands, so blending never comb filters at the
//! crossovers.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, lin_to_db, time_coef};
use crate::builtin::dynamics_kit::{BandSplitter, MAX_BANDS, MAX_CROSSOVERS};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, metered_effect_factory,
    number_param, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(TRISQUASH_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(TriSquash::new(), meter))
    })
}

/// Id of parameter `param` of band `band`.
pub(super) const fn band_id(band: usize, param: u32) -> u32 {
    BAND_BASE + band as u32 * BAND_STRIDE + param
}

fn params() -> Vec<ParamDescriptor> {
    let mut params = vec![
        db_param(INPUT, INPUT_NAME, GAIN_RANGE, IO_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, GAIN_RANGE, IO_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        percent_param(TIME, TIME_NAME, TIME_RANGE, TIME_DEFAULT),
        hz_param(
            CROSSOVER_LOW,
            CROSSOVER_LOW_NAME,
            CROSSOVER_LOW_RANGE,
            CROSSOVER_LOW_DEFAULT,
        ),
        hz_param(
            CROSSOVER_HIGH,
            CROSSOVER_HIGH_NAME,
            CROSSOVER_HIGH_RANGE,
            CROSSOVER_HIGH_DEFAULT,
        ),
    ];
    for (band, names) in BAND_NAMES.iter().enumerate() {
        let id = |param| band_id(band, param);
        let name = |param: u32| names[param as usize];
        params.extend([
            db_param(
                id(BAND_DOWN_THRESHOLD),
                name(BAND_DOWN_THRESHOLD),
                THRESHOLD_RANGE,
                DOWN_THRESHOLD_DEFAULT,
            ),
            number_param(
                id(BAND_DOWN_RATIO),
                name(BAND_DOWN_RATIO),
                RATIO_RANGE,
                DOWN_RATIO_DEFAULT,
            ),
            db_param(
                id(BAND_UP_THRESHOLD),
                name(BAND_UP_THRESHOLD),
                THRESHOLD_RANGE,
                UP_THRESHOLD_DEFAULT,
            ),
            number_param(
                id(BAND_UP_RATIO),
                name(BAND_UP_RATIO),
                RATIO_RANGE,
                UP_RATIO_DEFAULT,
            ),
            db_param(
                id(BAND_GAIN),
                name(BAND_GAIN),
                GAIN_RANGE,
                BAND_GAIN_DEFAULT,
            ),
        ]);
    }
    params
}

/// One band's gain computer, in plain units.
#[derive(Clone, Copy)]
pub(super) struct Band {
    down_threshold: f32,
    down_ratio: f32,
    up_threshold: f32,
    up_ratio: f32,
}

impl Band {
    pub(super) const DEFAULT: Self = Self {
        down_threshold: DOWN_THRESHOLD_DEFAULT as f32,
        down_ratio: DOWN_RATIO_DEFAULT as f32,
        up_threshold: UP_THRESHOLD_DEFAULT as f32,
        up_ratio: UP_RATIO_DEFAULT as f32,
    };

    /// Gain change in dB for a detector level in dBFS: a cut above the down
    /// threshold, a lift below the up threshold, nothing between.
    #[inline]
    pub(super) fn gain_db(&self, level: f32) -> f32 {
        if level > self.down_threshold {
            return (self.down_threshold - level) * (1.0 - 1.0 / self.down_ratio);
        }
        // An up threshold above the down threshold would contradict it.
        let up_threshold = self.up_threshold.min(self.down_threshold);
        if level >= up_threshold {
            return 0.0;
        }
        let lift = ((up_threshold - level) * (1.0 - 1.0 / self.up_ratio)).min(MAX_UP_DB);
        let fade = ((level - (UP_FLOOR_DB - UP_FADE_DB)) / UP_FADE_DB).clamp(0.0, 1.0);
        lift * fade
    }

    /// Sets parameter `param`; returns false for an unknown one.
    pub(super) fn set(&mut self, param: u32, value: f64) -> bool {
        let threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1) as f32;
        let ratio = value.clamp(RATIO_RANGE.0, RATIO_RANGE.1) as f32;
        match param {
            BAND_DOWN_THRESHOLD => self.down_threshold = threshold,
            BAND_DOWN_RATIO => self.down_ratio = ratio,
            BAND_UP_THRESHOLD => self.up_threshold = threshold,
            BAND_UP_RATIO => self.up_ratio = ratio,
            _ => return false,
        }
        true
    }
}

pub(super) struct TriSquash {
    rate: f64,
    input: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    depth: SmoothedParam,
    time: f64,
    crossovers: [f64; MAX_CROSSOVERS],
    bands: [Band; BANDS],
    /// Band makeup in dB, scaled by Depth like the dynamics.
    band_gain: [SmoothedParam; BANDS],
    splitter: BandSplitter,
    /// One-pole coefficient of the mean-square detector.
    rms_coef: f32,
    attack: [f32; BANDS],
    release: [f32; BANDS],
    /// Mean square of each band, stereo linked.
    power: [f32; BANDS],
    /// Smoothed gain change of each band, in dB.
    gain_db: [f32; BANDS],
    /// Most downward gain change since the meter last read it, in dB.
    deepest_db: f32,
}

impl TriSquash {
    pub(super) fn new() -> Self {
        let mut squash = Self {
            rate: DEFAULT_SAMPLE_RATE,
            input: SmoothedParam::new(db_to_lin(IO_DEFAULT as f32)),
            output: SmoothedParam::new(db_to_lin(IO_DEFAULT as f32)),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            depth: SmoothedParam::new(DEPTH_DEFAULT as f32),
            time: TIME_DEFAULT,
            crossovers: [
                CROSSOVER_LOW_DEFAULT,
                CROSSOVER_HIGH_DEFAULT,
                CROSSOVER_HIGH_RANGE.1,
                CROSSOVER_HIGH_RANGE.1,
            ],
            bands: [Band::DEFAULT; BANDS],
            band_gain: [SmoothedParam::new(BAND_GAIN_DEFAULT as f32); BANDS],
            splitter: BandSplitter::new(),
            rms_coef: 0.0,
            attack: [0.0; BANDS],
            release: [0.0; BANDS],
            power: [0.0; BANDS],
            gain_db: [0.0; BANDS],
            deepest_db: 0.0,
        };
        squash.update_crossovers();
        squash.update_times();
        squash
    }

    fn smoothed(&mut self) -> impl Iterator<Item = &mut SmoothedParam> {
        [
            &mut self.input,
            &mut self.output,
            &mut self.mix,
            &mut self.depth,
        ]
        .into_iter()
        .chain(self.band_gain.iter_mut())
    }

    fn update_crossovers(&mut self) {
        self.splitter.configure(BANDS, &self.crossovers, self.rate);
    }

    fn update_times(&mut self) {
        let scale = TIME_SCALE_MIN * TIME_SCALE_SPAN.powf(self.time);
        for band in 0..BANDS {
            self.attack[band] = time_coef(ATTACK_MS[band] * scale, self.rate);
            self.release[band] = time_coef(RELEASE_MS[band] * scale, self.rate);
        }
        self.rms_coef = time_coef(RMS_WINDOW_MS, self.rate);
    }

    /// Splits and squashes one stereo frame. Returns the unprocessed band sum
    /// (the dry signal) and the processed one.
    #[inline]
    fn frame(
        &mut self,
        input: [f32; CHANNELS],
        depth: f32,
        gains: [f32; BANDS],
    ) -> ([f32; CHANNELS], [f32; CHANNELS]) {
        let mut split = [[0.0_f32; MAX_BANDS]; CHANNELS];
        for (channel, sample) in input.into_iter().enumerate() {
            self.splitter.split(channel, sample, &mut split[channel]);
        }
        let mut dry = [0.0_f32; CHANNELS];
        let mut wet = [0.0_f32; CHANNELS];
        for band in 0..BANDS {
            let [left, right] = [split[0][band], split[1][band]];
            let square = 0.5 * (left * left + right * right);
            let power = &mut self.power[band];
            *power = square + (*power - square) * self.rms_coef;
            let level = lin_to_db(power.sqrt());
            let target = self.bands[band].gain_db(level);
            let smoothed = &mut self.gain_db[band];
            let coef = if target < *smoothed {
                self.attack[band]
            } else {
                self.release[band]
            };
            *smoothed = target + (*smoothed - target) * coef;
            self.deepest_db = self.deepest_db.max(-depth * *smoothed);
            let gain = db_to_lin(depth * (*smoothed + gains[band]));
            for channel in 0..CHANNELS {
                let sample = split[channel][band];
                dry[channel] += sample;
                wet[channel] += sample * gain;
            }
        }
        (dry, wet)
    }
}

impl Effect for TriSquash {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        self.update_crossovers();
        self.update_times();
        self.reset();
    }

    fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.deepest_db)
    }

    fn reset(&mut self) {
        self.splitter.reset();
        self.power = [0.0; BANDS];
        self.gain_db = [0.0; BANDS];
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let gain_db = value.clamp(GAIN_RANGE.0, GAIN_RANGE.1);
        match id {
            INPUT => self.input.set(db_to_lin(gain_db as f32)),
            OUTPUT => self.output.set(db_to_lin(gain_db as f32)),
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
            DEPTH => self
                .depth
                .set(value.clamp(DEPTH_RANGE.0, DEPTH_RANGE.1) as f32),
            TIME => {
                self.time = value.clamp(TIME_RANGE.0, TIME_RANGE.1);
                self.update_times();
            }
            CROSSOVER_LOW => {
                self.crossovers[0] = value.clamp(CROSSOVER_LOW_RANGE.0, CROSSOVER_LOW_RANGE.1);
                self.update_crossovers();
            }
            CROSSOVER_HIGH => {
                self.crossovers[1] = value.clamp(CROSSOVER_HIGH_RANGE.0, CROSSOVER_HIGH_RANGE.1);
                self.update_crossovers();
            }
            id if id >= BAND_BASE => {
                let offset = id - BAND_BASE;
                let band = (offset / BAND_STRIDE) as usize;
                let param = offset % BAND_STRIDE;
                if band >= BANDS {
                    return;
                }
                if param == BAND_GAIN {
                    self.band_gain[band].set(gain_db as f32);
                } else {
                    self.bands[band].set(param, value);
                }
            }
            _ => {}
        }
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
            let gains: [f32; BANDS] = std::array::from_fn(|band| self.band_gain[band].peek(frame));
            let (dry, wet) =
                self.frame([left * input, right * input], self.depth.peek(frame), gains);
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            out_left[frame] = (dry[0] + mix * (wet[0] - dry[0])) * output;
            out_right[frame] = (dry[1] + mix * (wet[1] - dry[1])) * output;
        }
        let frames = in_left.len();
        for param in self.smoothed() {
            param.advance(frames);
        }
    }
}
