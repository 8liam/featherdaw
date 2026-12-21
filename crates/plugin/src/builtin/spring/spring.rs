//! The spring processor. Each spring is a delay loop: the wave travels
//! the spring and back (the delay), spreads out on the way (a cascade of
//! first-order all-passes) and loses a little at each end (the loop gain).
//! The all-passes have negative coefficients, which delay low frequencies
//! more than high ones, so every echo is a falling chirp, and each round
//! trip smears it further. Drip sets the coefficient: at zero the cascade
//! is a plain delay and the spring a flat echo.
//!
//! The loop gain follows from the loop's mean length: the delay plus one
//! frame per stage, the mean group delay of a first-order all-pass. The
//! input is scaled so the wet level does not move with the decay.

use super::config::*;
use crate::builtin::display::config::LN_1000;
use crate::builtin::dsp::{
    Biquad, Coeffs, DelayLine, MS_PER_SECOND, SmoothedParam, flush_denormal, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, metered_effect_factory, ms_param, percent_param,
    stepped_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(SPRING_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Spring::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        stepped_param(SPRINGS, SPRINGS_NAME, SPRINGS_RANGE, SPRINGS_DEFAULT),
        percent_param(TENSION, TENSION_NAME, TENSION_RANGE, TENSION_DEFAULT),
        ms_param(DECAY, DECAY_NAME, DECAY_RANGE, DECAY_DEFAULT),
        percent_param(DRIP, DRIP_NAME, DRIP_RANGE, DRIP_DEFAULT),
        percent_param(TONE, TONE_NAME, TONE_RANGE, TONE_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// Transit time of the first spring at `tension`, in ms.
pub(super) fn transit_ms(tension: f64) -> f64 {
    TRANSIT_SLACK_MS + (TRANSIT_TIGHT_MS - TRANSIT_SLACK_MS) * tension
}

/// Cutoff of the wet low-pass at `tone`.
pub(super) fn tone_hz(tone: f64) -> f64 {
    TONE_LOW_HZ * (TONE_HIGH_HZ / TONE_LOW_HZ).powf(tone)
}

/// Coils in the tank: every spring of both sides.
const COILS: usize = MAX_SPRINGS * CHANNELS;

/// Every spring of both sides, run in lockstep: the all-pass stages of
/// one coil depend on each other, but the coils do not, so stepping all
/// of them through each stage together keeps the processor busy.
#[derive(Default)]
struct Tank {
    delays: [DelayLine; COILS],
    lengths: [usize; COILS],
    /// All-pass state per stage, one lane per coil.
    stages: Vec<[f32; COILS]>,
    feedback: [f32; COILS],
    gain: [f32; COILS],
}

impl Tank {
    fn clear(&mut self) {
        self.delays.iter_mut().for_each(DelayLine::clear);
        self.stages.fill([0.0; COILS]);
    }

    /// Clears coil `coil` alone.
    fn clear_coil(&mut self, coil: usize) {
        self.delays[coil].clear();
        for stage in &mut self.stages {
            stage[coil] = 0.0;
        }
    }

    /// One frame: each coil's input in, each coil's output out.
    #[inline]
    fn process(&mut self, inputs: [f32; COILS], coef: f32, stages: usize) -> [f32; COILS] {
        let mut wave: [f32; COILS] =
            std::array::from_fn(|coil| self.delays[coil].read(self.lengths[coil]));
        for state in &mut self.stages[..stages] {
            for (value, held) in wave.iter_mut().zip(state.iter_mut()) {
                let out = coef * *value + *held;
                *held = wave_flush(*value - coef * out);
                *value = out;
            }
        }
        for (coil, delay) in self.delays.iter_mut().enumerate() {
            delay.push(flush_denormal(
                inputs[coil] * self.gain[coil] + wave[coil] * self.feedback[coil],
            ));
        }
        wave
    }
}

/// `flush_denormal` without the branch, so the stage loop vectorises:
/// adding and taking away a constant rounds away anything tiny.
#[inline]
fn wave_flush(value: f32) -> f32 {
    value + ROUND_OFF - ROUND_OFF
}

pub(super) struct Spring {
    rate: f64,
    springs: usize,
    tension: f64,
    decay_ms: f64,
    coef: f32,
    tone: f64,
    stages: usize,
    mix: SmoothedParam,
    tank: Tank,
    filters: [Biquad; CHANNELS],
}

#[cfg(test)]
impl Spring {
    /// Whether every value the tank and tone filters hold is exactly zero:
    /// what silence after a tail must leave, so it costs no denormal math.
    pub(super) fn is_settled(&self) -> bool {
        let delays = self
            .tank
            .delays
            .iter()
            .flat_map(|delay| delay.samples())
            .all(|sample| *sample == 0.0);
        let stages = self.tank.stages.iter().flatten().all(|held| *held == 0.0);
        let filters = self
            .filters
            .iter()
            .flat_map(Biquad::state)
            .all(|value| value == 0.0);
        delays && stages && filters
    }
}

/// The coil of spring `spring` on side `side`.
fn coil(side: usize, spring: usize) -> usize {
    side * MAX_SPRINGS + spring
}

impl Spring {
    pub(super) fn new() -> Self {
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            springs: SPRINGS_DEFAULT as usize,
            tension: TENSION_DEFAULT,
            decay_ms: DECAY_DEFAULT,
            coef: (-DRIP_MAX_COEF * DRIP_DEFAULT) as f32,
            tone: TONE_DEFAULT,
            stages: STAGES,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            tank: Tank::default(),
            filters: [Biquad::new(), Biquad::new()],
        }
    }

    fn update(&mut self) {
        let transit = transit_ms(self.tension);
        let seconds = self.decay_ms / MS_PER_SECOND;
        let tank = &mut self.tank;
        for (side, lengths) in SPRING_LENGTHS.iter().enumerate() {
            for (spring, scale) in lengths.iter().enumerate() {
                let index = coil(side, spring);
                let room = tank.delays[index].capacity().saturating_sub(1).max(1);
                let length = ms_to_frames(transit * scale, self.rate).clamp(1, room);
                tank.lengths[index] = length;
                let mean = (length + self.stages) as f64 / self.rate;
                let feedback = (-LN_1000 * mean / seconds.max(f64::EPSILON)).exp();
                tank.feedback[index] = feedback as f32;
                tank.gain[index] = (1.0 - feedback * feedback).max(0.0).sqrt() as f32;
            }
        }
        let tone = Coeffs::low_pass(tone_hz(self.tone), TONE_Q, self.rate);
        for filter in &mut self.filters {
            filter.set(tone);
        }
    }
}

impl Effect for Spring {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.stages =
            ((STAGES as f64 * sample_rate / STAGE_RATE).round() as usize).clamp(1, MAX_STAGES);
        let longest = TRANSIT_SLACK_MS.max(TRANSIT_TIGHT_MS)
            * SPRING_LENGTHS
                .iter()
                .flatten()
                .fold(1.0_f64, |longest, scale| longest.max(*scale));
        for delay in &mut self.tank.delays {
            delay.allocate(ms_to_frames(longest, sample_rate) + 2);
        }
        self.tank.stages = vec![[0.0; COILS]; self.stages];
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.tank.clear();
        self.filters.iter_mut().for_each(Biquad::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SPRINGS => {
                let springs = value.clamp(SPRINGS_RANGE.0, SPRINGS_RANGE.1).round() as usize;
                if springs != self.springs {
                    // A spring coming in starts silent.
                    for side in 0..CHANNELS {
                        for spring in self.springs.min(springs)..MAX_SPRINGS {
                            self.tank.clear_coil(coil(side, spring));
                        }
                    }
                    self.springs = springs;
                }
            }
            TENSION => self.tension = value.clamp(TENSION_RANGE.0, TENSION_RANGE.1),
            DECAY => self.decay_ms = value.clamp(DECAY_RANGE.0, DECAY_RANGE.1),
            DRIP => {
                self.coef = (-DRIP_MAX_COEF * value.clamp(DRIP_RANGE.0, DRIP_RANGE.1)) as f32;
            }
            TONE => self.tone = value.clamp(TONE_RANGE.0, TONE_RANGE.1),
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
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
        let springs = self.springs.clamp(1, MAX_SPRINGS);
        let norm = 1.0 / (springs as f32).sqrt();
        let stages = self.stages.min(self.tank.stages.len());
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let mono = (left + right) * 0.5;
            // Springs past the count get silence and fall quiet.
            let fed = std::array::from_fn(|index| {
                if index % MAX_SPRINGS < springs {
                    mono
                } else {
                    0.0
                }
            });
            let waves = self.tank.process(fed, self.coef, stages);
            let mut wet = [0.0_f32; CHANNELS];
            for (side, (filter, wet)) in self.filters.iter_mut().zip(&mut wet).enumerate() {
                let sum: f32 = waves[coil(side, 0)..coil(side, springs)].iter().sum();
                *wet = flush_denormal(filter.process(sum * norm));
            }
            let mix = self.mix.peek(frame);
            out_left[frame] = left * (1.0 - mix) + wet[0] * mix;
            out_right[frame] = right * (1.0 - mix) + wet[1] * mix;
        }
        for filter in &mut self.filters {
            filter.flush(f64::from(FILTER_FLOOR));
        }
        self.mix.advance(in_left.len());
    }
}
