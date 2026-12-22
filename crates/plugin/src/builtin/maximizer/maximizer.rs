//! The one-knob maximizer. Amount turns up the drive into a three band
//! compressor, its makeup gain and its per-band tilt, all set by the chosen
//! style, and a brickwall limiter holds the ceiling. At zero amount only the limiter acts.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, ms_to_frames, time_coef};
use crate::builtin::dynamics_kit::{BandEngine, BandSettings, MAX_CROSSOVERS, PeakLimiter};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, metered_effect_factory, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(MAXIMIZER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Maximizer::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    let labels: Vec<&'static str> = STYLES.iter().map(|style| style.label).collect();
    vec![
        percent_param(AMOUNT, AMOUNT_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        ParamDescriptor::choice(STYLE, STYLE_NAME, &labels, STYLE_DEFAULT),
        db_param(CEILING, CEILING_NAME, CEILING_RANGE, CEILING_DEFAULT),
    ]
}

pub(super) struct Maximizer {
    rate: f64,
    amount: f32,
    style: usize,
    ceiling: f32,
    drive: SmoothedParam,
    engine: BandEngine,
    limiter: PeakLimiter,
}

impl Maximizer {
    pub(super) fn new() -> Self {
        let mut maximizer = Self {
            rate: DEFAULT_SAMPLE_RATE,
            amount: AMOUNT_DEFAULT as f32,
            style: STYLE_DEFAULT,
            ceiling: db_to_lin(CEILING_DEFAULT as f32),
            drive: SmoothedParam::new(1.0),
            engine: BandEngine::new(),
            limiter: PeakLimiter::default(),
        };
        maximizer.update();
        maximizer.drive.snap();
        maximizer
    }

    fn update(&mut self) {
        let style = &STYLES[self.style];
        let amount = self.amount;
        let mut crossovers = [0.0; MAX_CROSSOVERS];
        crossovers[..BANDS - 1].copy_from_slice(&style.crossovers);
        self.engine.configure(BANDS, &crossovers, self.rate);
        for band in 0..BANDS {
            let threshold_db = style.threshold_db[band] * amount;
            let ratio = 1.0 + (style.ratio[band] - 1.0) * amount;
            let makeup_db = -threshold_db * (1.0 - 1.0 / ratio) * MAKEUP_SHARE;
            self.engine.set_band(
                band,
                BandSettings {
                    threshold_db,
                    ratio,
                    attack: time_coef(style.attack_ms[band], self.rate),
                    release: time_coef(style.release_ms[band], self.rate),
                    gain: db_to_lin(style.tilt_db[band] * amount + makeup_db),
                    ..BandSettings::NEUTRAL
                },
            );
        }
        self.drive.set(db_to_lin(style.drive_db * amount));
        self.engine
            .set_lookahead(ms_to_frames(BAND_LOOKAHEAD_MS, self.rate));
        self.limiter
            .set_lookahead(ms_to_frames(LIMITER_LOOKAHEAD_MS, self.rate));
        self.limiter
            .set_release(time_coef(LIMITER_RELEASE_MS, self.rate));
        self.limiter.set_ceiling(self.ceiling);
    }
}

impl Effect for Maximizer {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.drive.set_rate(sample_rate);
        self.engine
            .allocate(ms_to_frames(BAND_LOOKAHEAD_MS, sample_rate), sample_rate);
        self.limiter
            .allocate(ms_to_frames(LIMITER_LOOKAHEAD_MS, sample_rate));
        self.update();
        self.drive.snap();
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
            AMOUNT => self.amount = value.clamp(AMOUNT_RANGE.0, AMOUNT_RANGE.1) as f32,
            STYLE => {
                self.style = value.round().clamp(0.0, (STYLES.len() - 1) as f64) as usize;
            }
            CEILING => {
                self.ceiling = db_to_lin(value.clamp(CEILING_RANGE.0, CEILING_RANGE.1) as f32);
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
            let drive = self.drive.peek(frame);
            let banded = self.engine.process([left * drive, right * drive]);
            let [l, r] = self.limiter.process(banded);
            out_left[frame] = l;
            out_right[frame] = r;
        }
        self.drive.advance(in_left.len());
    }

    fn latency(&self) -> u32 {
        (self.engine.latency() + self.limiter.latency()) as u32
    }

    fn take_reduction_db(&mut self) -> f32 {
        self.engine.take_reduction_db() + self.limiter.take_reduction_db()
    }
}
