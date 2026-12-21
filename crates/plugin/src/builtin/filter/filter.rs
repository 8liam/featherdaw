//! The filter processor: up to four trapezoidal state-variable filters in
//! series, each with an input envelope and an LFO on its cutoff, then a
//! dry/wet mix.

use std::sync::Arc;

use super::config::*;
use crate::PluginError;
use crate::builtin::dsp::{
    Follower, Lfo, MAX_FREQ_RATIO, NOTE_LABELS, PI, SMOOTHING_BLOCK, SmoothedParam, SpectrumTap,
    control_block, db_to_lin, flush_denormal, note_index, saturate, synced_rate,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, db_param, effect_factory, hz_param,
    ms_param, number_param, percent_param, stepped_param,
};
use crate::builtin::factory::{BuiltinFactory, apply_params};
use crate::config::CHANNELS;
use crate::layout::CurvePoints;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry of the filter.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(FILTER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Filter::new()))
    })
}

/// Registry entry of the editor's instance, with the live spectrum of its
/// output for the analyzer and the meters.
pub(in crate::builtin) fn analyzed_factory() -> FilterFactory {
    FilterFactory(ProcessorInfo {
        id: ProcessorId::new(FILTER_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

/// Creates the processor and its controller around a spectrum tap and a
/// meter tap.
pub(in crate::builtin) struct FilterFactory(ProcessorInfo);

impl ProcessorFactory for FilterFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let (tap, meter) = (SpectrumTap::new(), MeterTap::shared());
        let filter = Filter {
            tap: Some(Arc::clone(&tap)),
            ..Filter::new()
        };
        let mut processor = EffectProcessor::metered(filter, Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(FilterController { params, tap, meter }),
        })
    }
}

/// Serves the parameters, the output spectrum and the meters.
struct FilterController {
    params: Vec<ParamDescriptor>,
    tap: Arc<SpectrumTap>,
    meter: Arc<MeterTap>,
}

impl Controller for FilterController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn spectrum(&self) -> Option<CurvePoints> {
        Some(self.tap.spectrum())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }
}

/// The id of a slot parameter. Slot 0's mode, cutoff and resonance are the
/// original single filter's.
pub(super) const fn slot_id(slot: usize, offset: u32) -> u32 {
    match (slot, offset) {
        (0, SLOT_MODE) => MODE,
        (0, SLOT_CUTOFF) => CUTOFF,
        (0, SLOT_RESONANCE) => RESONANCE,
        _ => SLOT_BASE + slot as u32 * SLOT_STRIDE + offset,
    }
}

fn params() -> Vec<ParamDescriptor> {
    let mut list = vec![
        ParamDescriptor::choice(MODE, MODE_NAME, &MODE_LABELS, LOW_PASS as usize),
        hz_param(CUTOFF, CUTOFF_NAME, CUTOFF_RANGE, CUTOFF_DEFAULT),
        percent_param(
            RESONANCE,
            RESONANCE_NAME,
            RESONANCE_RANGE,
            RESONANCE_DEFAULT,
        ),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        stepped_param(SLOTS, SLOTS_NAME, SLOTS_RANGE, SLOTS_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ];
    for (slot, names) in SLOT_NAMES.iter().enumerate() {
        let id = |offset| slot_id(slot, offset);
        if slot > 0 {
            let (mode, cutoff) = SLOT_DEFAULTS[slot];
            list.push(ParamDescriptor::choice(
                id(SLOT_MODE),
                names[0],
                &MODE_LABELS,
                mode as usize,
            ));
            list.push(hz_param(id(SLOT_CUTOFF), names[1], CUTOFF_RANGE, cutoff));
            list.push(percent_param(
                id(SLOT_RESONANCE),
                names[2],
                RESONANCE_RANGE,
                RESONANCE_DEFAULT,
            ));
        }
        list.extend([
            number_param(
                id(ENV_AMOUNT),
                names[3],
                ENV_AMOUNT_RANGE,
                ENV_AMOUNT_DEFAULT,
            ),
            ms_param(
                id(ENV_ATTACK),
                names[4],
                ENV_ATTACK_RANGE,
                ENV_ATTACK_DEFAULT,
            ),
            ms_param(
                id(ENV_RELEASE),
                names[5],
                ENV_RELEASE_RANGE,
                ENV_RELEASE_DEFAULT,
            ),
            number_param(
                id(LFO_AMOUNT),
                names[6],
                LFO_AMOUNT_RANGE,
                LFO_AMOUNT_DEFAULT,
            ),
            hz_param(id(LFO_RATE), names[7], LFO_RATE_RANGE, LFO_RATE_DEFAULT),
            ParamDescriptor::choice(id(LFO_SYNC), names[8], &NOTE_LABELS, LFO_SYNC_DEFAULT),
        ]);
    }
    list
}

/// One state-variable filter with its modulation.
struct Slot {
    mode: u32,
    /// Cutoff in hertz, ramped so sweeps do not step.
    cutoff: SmoothedParam,
    resonance: f64,
    env_amount: f32,
    env_attack: f64,
    env_release: f64,
    env: Follower,
    lfo_amount: f32,
    lfo_rate: f64,
    lfo_sync: usize,
    lfo: Lfo,
    // Coefficients.
    damping: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    // Per-channel integrator states.
    state: [[f32; 2]; CHANNELS],
}

impl Slot {
    fn new(mode: u32, cutoff: f64) -> Self {
        Self {
            mode,
            cutoff: SmoothedParam::new(cutoff as f32),
            resonance: RESONANCE_DEFAULT,
            env_amount: ENV_AMOUNT_DEFAULT as f32,
            env_attack: ENV_ATTACK_DEFAULT,
            env_release: ENV_RELEASE_DEFAULT,
            env: Follower::default(),
            lfo_amount: LFO_AMOUNT_DEFAULT as f32,
            lfo_rate: LFO_RATE_DEFAULT,
            lfo_sync: LFO_SYNC_DEFAULT,
            lfo: Lfo::default(),
            damping: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            state: [[0.0; 2]; CHANNELS],
        }
    }

    fn modulated(&self) -> bool {
        self.env_amount != 0.0 || self.lfo_amount != 0.0
    }

    /// Recomputes the filter for `cutoff` hertz and the current resonance.
    fn update_coefficients(&mut self, cutoff: f32, rate: f64) {
        let cutoff = f64::from(cutoff).min(rate * MAX_FREQ_RATIO);
        let g = (PI * cutoff / rate).tan() as f32;
        let resonance = self.resonance as f32;
        self.damping = DAMPING_MAX - resonance * (DAMPING_MAX - DAMPING_MIN);
        self.a1 = 1.0 / (1.0 + g * (g + self.damping));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    fn reset(&mut self) {
        self.state = [[0.0; 2]; CHANNELS];
        self.env.reset();
        self.lfo.reset();
    }

    /// One sample through `channel`'s integrators, with `ic` its state.
    #[inline]
    fn tick(&self, ic: &mut [f32; 2], v0: f32) -> f32 {
        let v3 = v0 - ic[1];
        let v1 = self.a1 * ic[0] + self.a2 * v3;
        let v2 = ic[1] + self.a2 * ic[0] + self.a3 * v3;
        // A silent input lets the state decay through the subnormal range.
        ic[0] = flush_denormal(2.0 * v1 - ic[0]);
        ic[1] = flush_denormal(2.0 * v2 - ic[1]);
        flush_denormal(match self.mode {
            LOW_PASS => v2,
            HIGH_PASS => v0 - self.damping * v1 - v2,
            BAND_PASS => self.damping * v1,
            _ => v0 - self.damping * v1,
        })
    }

    /// Filters `signal` in place.
    fn render_in_place(&mut self, channel: usize, signal: &mut [f32]) {
        let mut ic = self.state[channel];
        for sample in signal.iter_mut() {
            *sample = self.tick(&mut ic, *sample);
        }
        self.state[channel] = ic;
    }
}

pub(super) struct Filter {
    rate: f64,
    drive_db: f32,
    drive: f32,
    slot_count: usize,
    mix: SmoothedParam,
    slots: [Slot; SLOT_COUNT],
    /// Where the editor's analyzer reads the output, when it has one.
    tap: Option<Arc<SpectrumTap>>,
}

impl Filter {
    pub(super) fn new() -> Self {
        let mut filter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            drive_db: DRIVE_DEFAULT as f32,
            drive: 1.0,
            slot_count: SLOTS_DEFAULT as usize,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            slots: std::array::from_fn(|slot| {
                let (mode, cutoff) = SLOT_DEFAULTS[slot];
                Slot::new(mode, cutoff)
            }),
            tap: None,
        };
        filter.update();
        filter
    }

    fn update(&mut self) {
        self.drive = db_to_lin(self.drive_db);
        let rate = self.rate;
        for slot in &mut self.slots {
            slot.update_coefficients(slot.cutoff.current(), rate);
            slot.env.set(slot.env_attack, slot.env_release, rate);
        }
    }

    /// Renders the first slot from `input` into `output`, with the drive on
    /// its input, as the single filter used to.
    fn render_first(&mut self, channel: usize, input: &[f32], output: &mut [f32]) {
        let (drive, drive_db) = (self.drive, self.drive_db);
        let slot = &mut self.slots[0];
        let mut ic = slot.state[channel];
        for (dry, out) in input.iter().zip(output.iter_mut()) {
            let v0 = if drive_db <= 0.0 {
                *dry
            } else {
                saturate(*dry, drive, drive_db / DRIVE_FADE_DB)
            };
            *out = slot.tick(&mut ic, v0);
        }
        slot.state[channel] = ic;
    }

    /// Renders slot `index` over `start..end`, recomputing its cutoff as it
    /// ramps or is modulated. The first slot reads `inputs`, the others
    /// filter `outputs` in place.
    fn render_slot(
        &mut self,
        index: usize,
        inputs: [&[f32]; CHANNELS],
        outputs: &mut [&mut [f32]; CHANNELS],
        tempo: f64,
    ) {
        let frames = inputs[0].len();
        let rate = self.rate;
        let lfo_step = {
            let slot = &self.slots[index];
            (synced_rate(slot.lfo_sync, tempo, slot.lfo_rate) / rate) as f32
        };
        let mut start = 0;
        while start < frames {
            let slot = &mut self.slots[index];
            let modulated = slot.modulated();
            let ramping = slot.cutoff.is_ramping();
            let len = if modulated {
                (frames - start).min(SMOOTHING_BLOCK)
            } else {
                control_block(frames - start, ramping)
            };
            let end = start + len;
            if modulated {
                let base = slot.cutoff.peek(len - 1);
                slot.cutoff.advance(len);
                if slot.env_amount != 0.0 {
                    let source = if index == 0 {
                        inputs
                    } else {
                        [&*outputs[0], &*outputs[1]]
                    };
                    for (left, right) in source[0][start..end].iter().zip(&source[1][start..end]) {
                        slot.env.follow(left.abs().max(right.abs()));
                    }
                }
                let level = (slot.env.level() / ENV_FULL_LEVEL).min(1.0);
                let octaves = slot.env_amount * level + slot.lfo_amount * slot.lfo.sine(0.0);
                slot.lfo.advance(lfo_step * len as f32);
                let cutoff = (base * octaves.exp2())
                    .clamp(CUTOFF_RANGE.0 as f32, (rate * MAX_FREQ_RATIO) as f32);
                slot.update_coefficients(cutoff, rate);
            } else if ramping {
                slot.update_coefficients(slot.cutoff.peek(len - 1), rate);
                slot.cutoff.advance(len);
            }
            for (channel, output) in outputs.iter_mut().enumerate() {
                if index == 0 {
                    self.render_first(
                        channel,
                        &inputs[channel][start..end],
                        &mut output[start..end],
                    );
                } else {
                    self.slots[index].render_in_place(channel, &mut output[start..end]);
                }
            }
            start = end;
        }
    }
}

impl Effect for Filter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        if let Some(tap) = &self.tap {
            tap.set_rate(sample_rate);
        }
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        for slot in &mut self.slots {
            slot.cutoff.set_rate(sample_rate);
            slot.cutoff.snap();
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.slots.iter_mut().for_each(Slot::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            DRIVE => self.drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1) as f32,
            SLOTS => {
                self.slot_count = value.round().clamp(SLOTS_RANGE.0, SLOTS_RANGE.1) as usize;
                return;
            }
            MIX => {
                self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32);
                return;
            }
            _ => {
                let Some((slot, offset)) = slot_of(id) else {
                    return;
                };
                let slot = &mut self.slots[slot];
                match offset {
                    SLOT_MODE => slot.mode = value.clamp(0.0, f64::from(NOTCH)).round() as u32,
                    SLOT_CUTOFF => {
                        slot.cutoff
                            .set(value.clamp(CUTOFF_RANGE.0, CUTOFF_RANGE.1) as f32);
                        return;
                    }
                    SLOT_RESONANCE => {
                        slot.resonance = value.clamp(RESONANCE_RANGE.0, RESONANCE_RANGE.1);
                    }
                    ENV_AMOUNT => {
                        slot.env_amount =
                            value.clamp(ENV_AMOUNT_RANGE.0, ENV_AMOUNT_RANGE.1) as f32;
                    }
                    ENV_ATTACK => {
                        slot.env_attack = value.clamp(ENV_ATTACK_RANGE.0, ENV_ATTACK_RANGE.1);
                    }
                    ENV_RELEASE => {
                        slot.env_release = value.clamp(ENV_RELEASE_RANGE.0, ENV_RELEASE_RANGE.1);
                    }
                    LFO_AMOUNT => {
                        slot.lfo_amount =
                            value.clamp(LFO_AMOUNT_RANGE.0, LFO_AMOUNT_RANGE.1) as f32;
                    }
                    LFO_RATE => slot.lfo_rate = value.clamp(LFO_RATE_RANGE.0, LFO_RATE_RANGE.1),
                    LFO_SYNC => slot.lfo_sync = note_index(value),
                    _ => return,
                }
            }
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        mut outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        for index in 0..self.slot_count {
            self.render_slot(index, inputs, &mut outputs, transport.tempo);
        }
        let frames = inputs[0].len();
        if self.mix.is_ramping() || self.mix.current() < 1.0 {
            for (input, output) in inputs.iter().zip(outputs.iter_mut()) {
                for (frame, (dry, out)) in input.iter().zip(output.iter_mut()).enumerate() {
                    let mix = self.mix.peek(frame);
                    *out = dry * (1.0 - mix) + *out * mix;
                }
            }
        }
        self.mix.advance(frames);
        if let Some(tap) = &self.tap {
            tap.push([&*outputs[0], &*outputs[1]]);
        }
    }
}

/// The slot and offset of a slot parameter id.
fn slot_of(id: u32) -> Option<(usize, u32)> {
    match id {
        MODE => Some((0, SLOT_MODE)),
        CUTOFF => Some((0, SLOT_CUTOFF)),
        RESONANCE => Some((0, SLOT_RESONANCE)),
        _ if id >= SLOT_BASE => {
            let slot = ((id - SLOT_BASE) / SLOT_STRIDE) as usize;
            let offset = (id - SLOT_BASE) % SLOT_STRIDE;
            // Slot 0 has no ids of its own for the first three offsets.
            let legacy = slot == 0 && offset <= SLOT_RESONANCE;
            (slot < SLOT_COUNT && offset <= LFO_SYNC && !legacy).then_some((slot, offset))
        }
        _ => None,
    }
}
