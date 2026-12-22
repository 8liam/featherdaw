//! The Tideline processor, its parameters and its registry entry.

use std::sync::Arc;

use super::band::{Band, Key, Planes, default_q};
use super::config::*;
use super::linear::LinearPhase;
use super::meters::Meters;
use super::view::band_id;
use crate::PluginError;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, flush_denormal};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, db_param, hz_param, ms_param,
    number_param, toggle_param,
};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::layout::CurvePoints;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, EqualizerReadout, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState};

/// Registry entry of Tideline.
pub(in crate::builtin) fn factory() -> TidelineFactory {
    TidelineFactory(ProcessorInfo {
        id: ProcessorId::new(TIDELINE_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

/// Creates the processor and its controller around shared meters.
pub(in crate::builtin) struct TidelineFactory(ProcessorInfo);

impl ProcessorFactory for TidelineFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let meters = Meters::new();
        let mut processor = EffectProcessor::new(Tideline::new(Arc::clone(&meters)));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(TidelineController { params, meters }),
        })
    }
}

/// Serves the parameters and the live meters.
struct TidelineController {
    params: Vec<ParamDescriptor>,
    meters: Arc<Meters>,
}

impl Controller for TidelineController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn spectrum(&self) -> Option<CurvePoints> {
        Some(self.meters.after.spectrum())
    }

    fn equalizer(&self) -> Option<EqualizerReadout> {
        Some(self.meters.read())
    }
}

fn params() -> Vec<ParamDescriptor> {
    let mut list = vec![
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, 0.0),
        ParamDescriptor::choice(PHASE, PHASE_NAME, &PHASE_LABELS, 0),
    ];
    for (band, (names, (shape, freq))) in BAND_NAMES.iter().zip(BAND_DEFAULTS).enumerate() {
        let id = |param| band_id(band, param);
        let name = |param: u32| names[param as usize];
        let choice = |param, labels: &[&'static str], default| {
            ParamDescriptor::choice(id(param), name(param), labels, default)
        };
        list.extend([
            toggle_param(id(ON), name(ON), true),
            choice(SHAPE, &SHAPE_LABELS, shape.index()),
            hz_param(id(FREQ), name(FREQ), FREQ_RANGE, freq),
            db_param(id(GAIN), name(GAIN), GAIN_RANGE, 0.0),
            number_param(id(Q), name(Q), Q_RANGE, default_q(shape)),
            choice(SLOPE, &SLOPE_LABELS, SLOPE_DEFAULT),
            choice(CHANNEL, &CHANNEL_LABELS, 0),
            choice(DYNAMICS, &DYNAMICS_LABELS, 0),
            db_param(
                id(THRESHOLD),
                name(THRESHOLD),
                THRESHOLD_RANGE,
                THRESHOLD_DEFAULT,
            ),
            number_param(id(RATIO), name(RATIO), RATIO_RANGE, RATIO_DEFAULT),
            ms_param(id(ATTACK), name(ATTACK), ATTACK_RANGE, ATTACK_DEFAULT),
            ms_param(id(RELEASE), name(RELEASE), RELEASE_RANGE, RELEASE_DEFAULT),
            db_param(id(RANGE), name(RANGE), RANGE_RANGE, RANGE_DEFAULT),
            choice(KEY, &KEY_LABELS, 0),
        ]);
    }
    list
}

/// Frames `start..end` of both channels.
fn part(channels: Key<'_>, start: usize, end: usize) -> Key<'_> {
    channels.map(|channel| &channel[start..end])
}

pub(super) struct Tideline {
    bands: [Band; BANDS],
    output: SmoothedParam,
    linear_phase: bool,
    /// The linear-phase path and the rate it was made for. Ready in either
    /// mode, since the switch may be automated.
    linear: Option<(f64, LinearPhase)>,
    meters: Arc<Meters>,
}

impl Tideline {
    pub(super) fn new(meters: Arc<Meters>) -> Self {
        Self {
            bands: std::array::from_fn(|index| Band::new(index, DEFAULT_SAMPLE_RATE)),
            output: SmoothedParam::new(1.0),
            linear_phase: false,
            linear: None,
            meters,
        }
    }

    /// Processes one control block of the input into `outputs`.
    fn block(
        &mut self,
        input: Key<'_>,
        sidechain: Option<Key<'_>>,
        outputs: [&mut [f32]; CHANNELS],
    ) {
        let frames = input[0].len();
        let [in_left, in_right] = input;
        let mut planes: Planes = Default::default();
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let (left, right) = (f64::from(*left), f64::from(*right));
            planes[0][frame] = (left + right) / 2.0;
            planes[1][frame] = (left - right) / 2.0;
        }
        let [out_left, out_right] = outputs;
        let linear = self
            .linear
            .as_mut()
            .filter(|_| self.linear_phase)
            .map(|(_, linear)| linear);
        if let Some(linear) = linear {
            for band in &mut self.bands {
                band.advance(input, sidechain, frames);
            }
            for frame in 0..frames {
                let wet = linear.push([planes[0][frame], planes[1][frame]]);
                planes[0][frame] = wet[0];
                planes[1][frame] = wet[1];
            }
            if linear.full() {
                let gains = std::array::from_fn(|index| self.bands[index].dynamic());
                linear.render(gains, |index, dynamic| {
                    self.bands[index].shape_for_kernel(dynamic)
                });
            }
        } else {
            let mut changed = false;
            for band in &mut self.bands {
                if band.advance(input, sidechain, frames) {
                    band.filter(&mut planes, frames);
                    changed = true;
                }
            }
            if !changed {
                out_left.copy_from_slice(in_left);
                out_right.copy_from_slice(in_right);
                return;
            }
        }
        for frame in 0..frames {
            let (mid, side) = (planes[0][frame], planes[1][frame]);
            out_left[frame] = flush_denormal((mid + side) as f32);
            out_right[frame] = flush_denormal((mid - side) as f32);
        }
    }
}

impl Effect for Tideline {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.meters.set_rate(sample_rate);
        for band in &mut self.bands {
            band.set_rate(sample_rate);
        }
        if self
            .linear
            .as_ref()
            .is_none_or(|(rate, _)| *rate != sample_rate)
        {
            self.linear = Some((sample_rate, LinearPhase::new(sample_rate)));
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.bands.iter_mut().for_each(Band::reset);
        if let Some((_, linear)) = &mut self.linear {
            linear.reset();
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        match id {
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            PHASE => {
                let linear_phase = choice_index(value, PHASE_LABELS.len()) == PHASE_LINEAR;
                if linear_phase != self.linear_phase {
                    self.linear_phase = linear_phase;
                    if let Some((_, linear)) = &mut self.linear {
                        linear.reset();
                    }
                }
            }
            id if id >= BAND_BASE => {
                let offset = id - BAND_BASE;
                if let Some(band) = self.bands.get_mut((offset / BAND_STRIDE) as usize) {
                    band.set(offset % BAND_STRIDE, value);
                }
            }
            _ => {}
        }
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
        let total = inputs[0].len();
        let [out_left, out_right] = outputs;
        let mut start = 0;
        while start < total {
            // A linear-phase hop must end on a block boundary.
            let room = match &self.linear {
                Some((_, linear)) if self.linear_phase => linear.room(),
                _ => CONTROL_FRAMES,
            };
            let end = (start + CONTROL_FRAMES.min(room)).min(total);
            self.block(
                part(inputs, start, end),
                sidechain.map(|key| part(key, start, end)),
                [&mut out_left[start..end], &mut out_right[start..end]],
            );
            start = end;
        }
        self.meters.before.push(inputs);
        for (frame, (left, right)) in out_left.iter_mut().zip(out_right.iter_mut()).enumerate() {
            let gain = self.output.peek(frame);
            *left *= gain;
            *right *= gain;
        }
        self.output.advance(total);
        self.meters.after.push([out_left, out_right]);
        for (index, band) in self.bands.iter().enumerate() {
            self.meters.set_gain(index, band.dynamic());
        }
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    fn latency(&self) -> u32 {
        match &self.linear {
            Some((_, linear)) if self.linear_phase => linear.latency() as u32,
            _ => 0,
        }
    }
}
