//! The vocal rider. A 40 ms mean-square detector reads the stereo level.
//! While it sits over Gate, the gain heads for the move that puts the level
//! on Target, limited to Range either way; under Gate (breaths, gaps) the
//! gain holds where it is. The gain glides in decibels at a time Speed
//! sets, so it rides phrases instead of pumping on syllables. No
//! lookahead, so no latency.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, metered_effect_factory, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(RIDER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Rider::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(TARGET, TARGET_NAME, TARGET_RANGE, TARGET_DEFAULT),
        db_param(RANGE, RANGE_NAME, RANGE_RANGE, RANGE_DEFAULT),
        percent_param(SPEED, SPEED_NAME, SPEED_RANGE, SPEED_DEFAULT),
        db_param(GATE, GATE_NAME, GATE_RANGE, GATE_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// The gain move, in dB, that brings `level_db` to the target within the
/// range, or `None` under the gate (hold the gain).
pub(super) fn ride_db(level_db: f64, target: f64, range: f64, gate: f64) -> Option<f64> {
    (level_db > gate).then(|| (target - level_db).clamp(-range, range))
}

pub(super) struct Rider {
    rate: f64,
    target_db: f32,
    range_db: f32,
    speed: f64,
    gate_db: f32,
    output: SmoothedParam,
    window: f32,
    glide: f32,
    /// Mean-square level.
    power: f32,
    /// Gain now, in dB.
    gain_db: f32,
    /// Most cut since the editor last read it, in dB.
    cut_db: f32,
}

impl Rider {
    pub(super) fn new() -> Self {
        let mut rider = Self {
            rate: DEFAULT_SAMPLE_RATE,
            target_db: TARGET_DEFAULT as f32,
            range_db: RANGE_DEFAULT as f32,
            speed: SPEED_DEFAULT,
            gate_db: GATE_DEFAULT as f32,
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            window: 0.0,
            glide: 0.0,
            power: 0.0,
            gain_db: 0.0,
            cut_db: 0.0,
        };
        rider.update();
        rider
    }

    fn update(&mut self) {
        self.window = time_coef(WINDOW_MS, self.rate);
        let ms = SLOWEST_MS * (FASTEST_MS / SLOWEST_MS).powf(self.speed);
        self.glide = time_coef(ms, self.rate);
    }
}

impl Effect for Rider {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.update();
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.reset();
    }

    fn reset(&mut self) {
        self.power = 0.0;
        self.gain_db = 0.0;
        self.cut_db = 0.0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            TARGET => self.target_db = clamp(TARGET_RANGE) as f32,
            RANGE => {
                self.range_db = clamp(RANGE_RANGE) as f32;
                self.gain_db = self.gain_db.clamp(-self.range_db, self.range_db);
            }
            SPEED => {
                self.speed = clamp(SPEED_RANGE);
                self.update();
            }
            GATE => self.gate_db = clamp(GATE_RANGE) as f32,
            OUTPUT => self.output.set(db_to_lin(clamp(OUTPUT_RANGE) as f32)),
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
        let mut cut = self.cut_db;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let square = 0.5 * (left * left + right * right);
            self.power = square + (self.power - square) * self.window;
            let level_db = DB_PER_POWER_DECADE * self.power.max(POWER_FLOOR).log10();
            if let Some(ride) = ride_db(
                f64::from(level_db),
                f64::from(self.target_db),
                f64::from(self.range_db),
                f64::from(self.gate_db),
            ) {
                let ride = ride as f32;
                self.gain_db = ride + (self.gain_db - ride) * self.glide;
            }
            cut = cut.max(-self.gain_db);
            let gain = db_to_lin(self.gain_db) * self.output.peek(frame);
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
        self.output.advance(in_left.len());
        self.cut_db = cut.max(0.0);
    }

    fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.cut_db)
    }
}
