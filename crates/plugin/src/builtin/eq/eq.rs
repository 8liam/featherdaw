//! The equaliser processor.

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, SmoothedParam, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, hz_param, is_on,
    number_param, toggle_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the equaliser.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(EQ_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Eq::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    let mut list = Vec::new();
    for (index, (spec, names)) in BANDS.iter().zip(BAND_NAMES).enumerate() {
        let base = index as u32 * BAND_STRIDE;
        list.push(hz_param(base + FREQ, names[0], FREQ_RANGE, spec.freq));
        if spec.kind.has_gain() {
            list.push(db_param(base + GAIN, names[1], GAIN_RANGE, 0.0));
        }
        list.push(number_param(base + Q, names[2], Q_RANGE, spec.q));
        list.push(toggle_param(base + ON, names[3], spec.on));
    }
    list.push(db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, 0.0));
    list
}

#[derive(Clone)]
struct Band {
    kind: BandKind,
    freq: f64,
    gain: f64,
    q: f64,
    on: bool,
    filters: [Biquad; CHANNELS],
}

impl Band {
    fn new(spec: &BandSpec) -> Self {
        Self {
            kind: spec.kind,
            freq: spec.freq,
            gain: 0.0,
            q: spec.q,
            on: spec.on,
            filters: [Biquad::new(); CHANNELS],
        }
    }

    fn update(&mut self, rate: f64) {
        let coeffs = match self.kind {
            BandKind::HighPass => Coeffs::high_pass(self.freq, self.q, rate),
            BandKind::LowShelf => Coeffs::low_shelf(self.freq, self.q, self.gain, rate),
            BandKind::Peak => Coeffs::peaking(self.freq, self.q, self.gain, rate),
            BandKind::HighShelf => Coeffs::high_shelf(self.freq, self.q, self.gain, rate),
            BandKind::LowPass => Coeffs::low_pass(self.freq, self.q, rate),
        };
        self.filters
            .iter_mut()
            .for_each(|filter| filter.set(coeffs));
    }
}

pub(super) struct Eq {
    rate: f64,
    bands: [Band; 7],
    output: SmoothedParam,
}

impl Eq {
    pub(super) fn new() -> Self {
        let mut eq = Self {
            rate: DEFAULT_SAMPLE_RATE,
            bands: std::array::from_fn(|index| Band::new(&BANDS[index])),
            output: SmoothedParam::new(1.0),
        };
        eq.update_all();
        eq
    }

    fn update_all(&mut self) {
        let rate = self.rate;
        self.bands.iter_mut().for_each(|band| band.update(rate));
    }
}

impl Effect for Eq {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.rate = sample_rate;
        self.update_all();
        self.reset();
    }

    fn reset(&mut self) {
        for band in &mut self.bands {
            band.filters.iter_mut().for_each(Biquad::reset);
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if id == OUTPUT {
            self.output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32));
            return;
        }
        let (index, offset) = ((id / BAND_STRIDE) as usize, id % BAND_STRIDE);
        let rate = self.rate;
        let Some(band) = self.bands.get_mut(index) else {
            return;
        };
        match offset {
            FREQ => band.freq = value.clamp(FREQ_RANGE.0, FREQ_RANGE.1),
            GAIN if band.kind.has_gain() => band.gain = value.clamp(GAIN_RANGE.0, GAIN_RANGE.1),
            Q => band.q = value.clamp(Q_RANGE.0, Q_RANGE.1),
            ON => band.on = is_on(value),
            _ => return,
        }
        band.update(rate);
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        for (channel, (input, output)) in inputs.into_iter().zip(outputs).enumerate() {
            for (frame, (dry, out)) in input.iter().zip(output.iter_mut()).enumerate() {
                let mut sample = *dry;
                for band in self.bands.iter_mut().filter(|band| band.on) {
                    sample = band.filters[channel].process(sample);
                }
                *out = sample * self.output.peek(frame);
            }
        }
        self.output.advance(inputs[0].len());
    }
}
