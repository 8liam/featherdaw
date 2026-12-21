//! The gate processor.

use super::config::*;
use crate::builtin::dsp::{DelayLine, db_to_lin, lin_to_db, ms_to_frames, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, metered_effect_factory,
    ms_linear_param, ms_param,
};
use crate::builtin::effect::{detector_level, is_external};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(GATE_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Gate::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(
            THRESHOLD,
            THRESHOLD_NAME,
            THRESHOLD_RANGE,
            THRESHOLD_DEFAULT,
        ),
        ms_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_linear_param(HOLD, HOLD_NAME, HOLD_RANGE, HOLD_DEFAULT),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        db_param(RANGE, RANGE_NAME, RANGE_RANGE, RANGE_DEFAULT),
        db_param(
            HYSTERESIS,
            HYSTERESIS_NAME,
            HYSTERESIS_RANGE,
            HYSTERESIS_DEFAULT,
        ),
        ms_linear_param(
            LOOKAHEAD,
            LOOKAHEAD_NAME,
            LOOKAHEAD_RANGE,
            LOOKAHEAD_DEFAULT,
        ),
        ParamDescriptor::choice(SIDECHAIN, SIDECHAIN_NAME, SIDECHAIN_LABELS, 0),
    ]
}

pub(super) struct Gate {
    rate: f64,
    threshold: f32,
    hysteresis: f32,
    attack_ms: f64,
    release_ms: f64,
    hold_ms: f64,
    lookahead_ms: f64,
    attack: f32,
    release: f32,
    detector_release: f32,
    hold_frames: usize,
    lookahead: usize,
    floor: f32,
    /// Whether the detector listens to the sidechain input.
    external: bool,
    detector: f32,
    open: bool,
    hold_left: usize,
    gain: f32,
    lines: [DelayLine; CHANNELS],
    /// Lowest gain since the meter last read it, linear.
    lowest_gain: f32,
}

impl Gate {
    pub(super) fn new() -> Self {
        let mut gate = Self {
            rate: DEFAULT_SAMPLE_RATE,
            threshold: THRESHOLD_DEFAULT as f32,
            hysteresis: HYSTERESIS_DEFAULT as f32,
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            hold_ms: HOLD_DEFAULT,
            lookahead_ms: LOOKAHEAD_DEFAULT,
            attack: 0.0,
            release: 0.0,
            detector_release: 0.0,
            hold_frames: 0,
            lookahead: 0,
            floor: db_to_lin(RANGE_DEFAULT as f32),
            external: false,
            detector: 0.0,
            open: false,
            hold_left: 0,
            gain: 1.0,
            lines: [DelayLine::default(), DelayLine::default()],
            lowest_gain: 1.0,
        };
        gate.update();
        gate
    }

    fn update(&mut self) {
        self.attack = time_coef(self.attack_ms, self.rate);
        self.release = time_coef(self.release_ms, self.rate);
        self.detector_release = time_coef(DETECTOR_RELEASE_MS, self.rate);
        self.hold_frames = ms_to_frames(self.hold_ms, self.rate);
        let wanted = ms_to_frames(self.lookahead_ms, self.rate);
        self.lookahead = wanted.min(self.lines[0].capacity().saturating_sub(1));
    }
}

impl Effect for Gate {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        let frames = ms_to_frames(LOOKAHEAD_RANGE.1, sample_rate) + 2;
        self.lines.iter_mut().for_each(|line| line.allocate(frames));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.detector = 0.0;
        self.open = false;
        self.hold_left = 0;
        self.gain = 1.0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            THRESHOLD => {
                self.threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1) as f32;
            }
            ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            HOLD => self.hold_ms = value.clamp(HOLD_RANGE.0, HOLD_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            RANGE => self.floor = db_to_lin(value.clamp(RANGE_RANGE.0, RANGE_RANGE.1) as f32),
            HYSTERESIS => {
                self.hysteresis = value.clamp(HYSTERESIS_RANGE.0, HYSTERESIS_RANGE.1) as f32;
            }
            LOOKAHEAD => self.lookahead_ms = value.clamp(LOOKAHEAD_RANGE.0, LOOKAHEAD_RANGE.1),
            SIDECHAIN => self.external = is_external(value, SIDECHAIN_EXTERNAL),
            _ => return,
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
            let level = detector_level(self.external, sidechain, frame, *left, *right);
            self.detector = if level > self.detector {
                level
            } else {
                level + (self.detector - level) * self.detector_release
            };
            let level_db = lin_to_db(self.detector);
            if level_db >= self.threshold {
                self.open = true;
                self.hold_left = self.hold_frames;
            } else if self.open && level_db < self.threshold - self.hysteresis {
                if self.hold_left > 0 {
                    self.hold_left -= 1;
                } else {
                    self.open = false;
                }
            }
            let (target, coef) = if self.open {
                (1.0, self.attack)
            } else {
                (self.floor, self.release)
            };
            self.gain = target + (self.gain - target) * coef;
            self.lowest_gain = self.lowest_gain.min(self.gain);
            let (mut wet_left, mut wet_right) = (*left, *right);
            if self.lookahead > 0 {
                self.lines[0].push(*left);
                self.lines[1].push(*right);
                wet_left = self.lines[0].read(self.lookahead + 1);
                wet_right = self.lines[1].read(self.lookahead + 1);
            }
            out_left[frame] = wet_left * self.gain;
            out_right[frame] = wet_right * self.gain;
        }
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    fn take_reduction_db(&mut self) -> f32 {
        -lin_to_db(std::mem::replace(&mut self.lowest_gain, 1.0)).min(0.0)
    }

    fn latency(&self) -> u32 {
        self.lookahead as u32
    }
}
