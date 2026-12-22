//! The de-esser. A 4th-order high-pass at Frequency feeds a stereo-linked
//! peak follower. Every decibel the follower sits over Threshold comes off,
//! up to Range. Split mode takes it off the band above a Linkwitz-Riley
//! low-pass at Frequency (the input less that low band), so the two parts
//! add back to the input and the body of the voice is left alone. Wide
//! turns the whole signal down. Listen plays the detector band. No
//! lookahead, so no latency.

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, Follower, db_to_lin, lin_to_db};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, is_on,
    metered_effect_factory, ms_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(DEESSER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(DeEsser::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        hz_param(
            FREQUENCY,
            FREQUENCY_NAME,
            FREQUENCY_RANGE,
            FREQUENCY_DEFAULT,
        ),
        db_param(
            THRESHOLD,
            THRESHOLD_NAME,
            THRESHOLD_RANGE,
            THRESHOLD_DEFAULT,
        ),
        db_param(RANGE, RANGE_NAME, RANGE_RANGE, RANGE_DEFAULT),
        ParamDescriptor::choice(MODE, MODE_NAME, MODE_LABELS, MODE_SPLIT),
        toggle_param(LISTEN, LISTEN_NAME, false),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
    ]
}

/// Two biquad stages in series for one channel: the detector high-pass or
/// the split low-pass.
#[derive(Clone, Copy)]
struct Fourth {
    stages: [Biquad; 2],
}

impl Fourth {
    const fn new() -> Self {
        Self {
            stages: [Biquad::new(), Biquad::new()],
        }
    }

    fn set(&mut self, coeffs: Coeffs) {
        self.stages.iter_mut().for_each(|stage| stage.set(coeffs));
    }

    fn reset(&mut self) {
        self.stages.iter_mut().for_each(Biquad::reset);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let [first, second] = &mut self.stages;
        second.process(first.process(input))
    }
}

pub(super) struct DeEsser {
    rate: f64,
    frequency: f64,
    threshold_db: f32,
    range_db: f32,
    wide: bool,
    listen: bool,
    release_ms: f64,
    filters: [Fourth; CHANNELS],
    splitters: [Fourth; CHANNELS],
    follower: Follower,
    /// Most reduction since the editor last read it, in dB.
    reduction_db: f32,
}

impl DeEsser {
    pub(super) fn new() -> Self {
        let mut deesser = Self {
            rate: DEFAULT_SAMPLE_RATE,
            frequency: FREQUENCY_DEFAULT,
            threshold_db: THRESHOLD_DEFAULT as f32,
            range_db: RANGE_DEFAULT as f32,
            wide: false,
            listen: false,
            release_ms: RELEASE_DEFAULT,
            filters: [Fourth::new(); CHANNELS],
            splitters: [Fourth::new(); CHANNELS],
            follower: Follower::default(),
            reduction_db: 0.0,
        };
        deesser.update_filters();
        deesser.update_follower();
        deesser
    }

    fn update_filters(&mut self) {
        let coeffs = Coeffs::high_pass(self.frequency, DETECTOR_Q, self.rate);
        self.filters
            .iter_mut()
            .for_each(|filter| filter.set(coeffs));
        let low = Coeffs::butterworth_low_pass(self.frequency, self.rate);
        self.splitters
            .iter_mut()
            .for_each(|splitter| splitter.set(low));
    }

    fn update_follower(&mut self) {
        self.follower.set(ATTACK_MS, self.release_ms, self.rate);
    }

    /// Reduction in dB for a detector level.
    #[inline]
    fn reduction(&mut self, detected: f32) -> f32 {
        let level = self.follower.follow(detected);
        let over = lin_to_db(level) - self.threshold_db;
        (over * OVER_SHARE).clamp(0.0, self.range_db)
    }
}

impl Effect for DeEsser {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.update_filters();
        self.update_follower();
        self.reset();
    }

    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Fourth::reset);
        self.splitters.iter_mut().for_each(Fourth::reset);
        self.follower.reset();
        self.reduction_db = 0.0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            FREQUENCY => {
                self.frequency = clamp(FREQUENCY_RANGE);
                self.update_filters();
            }
            THRESHOLD => self.threshold_db = clamp(THRESHOLD_RANGE) as f32,
            RANGE => self.range_db = clamp(RANGE_RANGE) as f32,
            MODE => self.wide = value.round() as usize == MODE_WIDE,
            LISTEN => self.listen = is_on(value),
            RELEASE => {
                self.release_ms = clamp(RELEASE_RANGE);
                self.update_follower();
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
        let mut most = self.reduction_db;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let high_left = self.filters[0].process(*left);
            let high_right = self.filters[1].process(*right);
            let reduction = self.reduction(high_left.abs().max(high_right.abs()));
            most = most.max(reduction);
            let gain = db_to_lin(-reduction);
            let low_left = self.splitters[0].process(*left);
            let low_right = self.splitters[1].process(*right);
            let (l, r) = if self.listen {
                (high_left, high_right)
            } else if self.wide {
                (left * gain, right * gain)
            } else {
                let cut = gain - 1.0;
                (
                    left + (left - low_left) * cut,
                    right + (right - low_right) * cut,
                )
            };
            out_left[frame] = l;
            out_right[frame] = r;
        }
        self.reduction_db = most;
    }

    fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.reduction_db)
    }
}
