//! The convolver processor and its factory.
//!
//! Signal path per channel: pre-delay, partitioned convolution with the
//! chosen impulse, then dry (delayed to line up) plus wet. `prepare` readies
//! the kernels of every impulse at the host rate, so the impulse choice only
//! switches an index on the audio thread. Convolvers at one rate and stretch
//! share the kernels of the generated spaces.

use std::sync::{Arc, Mutex, PoisonError};

use super::config::*;
use super::impulse::{FileImpulse, ImpulseSettings, generate};
use super::partitioned::{Convolution, Fft, Kernel};
use crate::PluginError;
use crate::builtin::dsp::{DelayLine, SmoothedParam, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, ms_linear_param, percent_param,
};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState, StateBlob};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry of the convolver.
pub(in crate::builtin) fn factory() -> ConvolverFactory {
    ConvolverFactory(ProcessorInfo {
        id: ProcessorId::new(CONVOLVER_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::choice(IMPULSE, IMPULSE_NAME, &IMPULSE_LABELS, IMPULSE_DEFAULT),
        ms_linear_param(PREDELAY, PREDELAY_NAME, PREDELAY_RANGE, PREDELAY_DEFAULT),
        percent_param(DRY, DRY_NAME, DRY_RANGE, DRY_DEFAULT),
        percent_param(WET, WET_NAME, WET_RANGE, WET_DEFAULT),
    ]
}

/// Decodes the impulse file named in the blob, on the calling (UI) thread.
pub(in crate::builtin) struct ConvolverFactory(ProcessorInfo);

impl ProcessorFactory for ConvolverFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let settings = ImpulseSettings::from_blob(&state.blob)?;
        let file = settings
            .file
            .as_deref()
            .map(FileImpulse::load)
            .transpose()?;
        let params = params();
        let meter = MeterTap::shared();
        let mut processor =
            EffectProcessor::metered(Convolver::new(settings.stretch, file), Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(ImpulseController {
                params,
                blob: settings.to_blob(),
                meter,
            }),
        })
    }
}

struct ImpulseController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
    meter: Arc<MeterTap>,
}

impl Controller for ImpulseController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }
}

/// One kernel per channel.
type StereoKernel = [Kernel; CHANNELS];

/// The kernels of `SPACES` at one rate and stretch.
pub(super) struct Spaces {
    rate: f64,
    stretch: f64,
    kernels: Vec<StereoKernel>,
}

impl Spaces {
    fn build(rate: f64, stretch: f64, fft: &mut Fft) -> Self {
        Self {
            rate,
            stretch,
            kernels: SPACES
                .iter()
                .map(|space| stereo_kernel(&generate(space, rate, stretch), fft))
                .collect(),
        }
    }

    /// The spaces at `rate` and `stretch`, built if no convolver has them.
    /// They take several megabytes, so each call lets go of every other set
    /// that is out of use. Locks and allocates.
    pub(super) fn shared(rate: f64, stretch: f64, fft: &mut Fft) -> Arc<Self> {
        static BUILT: Mutex<Vec<Arc<Spaces>>> = Mutex::new(Vec::new());
        let mut built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = |spaces: &Arc<Self>| spaces.rate == rate && spaces.stretch == stretch;
        built.retain(|spaces| wanted(spaces) || Arc::strong_count(spaces) > 1);
        if let Some(spaces) = built.iter().find(|spaces| wanted(spaces)) {
            return Arc::clone(spaces);
        }
        let spaces = Arc::new(Self::build(rate, stretch, fft));
        built.push(Arc::clone(&spaces));
        spaces
    }
}

fn stereo_kernel(impulse: &[Vec<f32>; CHANNELS], fft: &mut Fft) -> StereoKernel {
    impulse.each_ref().map(|channel| Kernel::new(channel, fft))
}

struct Channel {
    convolution: Convolution,
    predelay: DelayLine,
    dry: DelayLine,
}

pub(super) struct Convolver {
    stretch: f64,
    file: Option<FileImpulse>,
    /// Rate the kernels were built for; 0 before the first `prepare`.
    rate: f64,
    choice: usize,
    predelay_ms: f64,
    predelay: usize,
    dry: SmoothedParam,
    wet: SmoothedParam,
    /// Kernels of the generated impulse choices.
    spaces: Option<Arc<Spaces>>,
    /// Kernel of the `IMPULSE_FILE` choice, empty without a file.
    file_kernel: StereoKernel,
    fft: Option<Fft>,
    channels: Vec<Channel>,
}

impl Convolver {
    pub(super) fn new(stretch: f64, file: Option<FileImpulse>) -> Self {
        Self {
            stretch,
            file,
            rate: 0.0,
            choice: IMPULSE_DEFAULT,
            predelay_ms: PREDELAY_DEFAULT,
            predelay: 0,
            dry: SmoothedParam::new(DRY_DEFAULT as f32),
            wet: SmoothedParam::new(WET_DEFAULT as f32),
            spaces: None,
            file_kernel: Default::default(),
            fft: None,
            channels: Vec::new(),
        }
    }

    fn build(&mut self, rate: f64) {
        let mut fft = Fft::new();
        let spaces = Spaces::shared(rate, self.stretch, &mut fft);
        self.file_kernel = self
            .file
            .as_ref()
            .map(|file| stereo_kernel(&file.fit(rate, self.stretch), &mut fft))
            .unwrap_or_default();
        let longest = spaces
            .kernels
            .iter()
            .chain([&self.file_kernel])
            .flatten()
            .map(Kernel::partitions)
            .max()
            .unwrap_or(1);
        let predelay_frames = ms_to_frames(PREDELAY_RANGE.1, rate) + 2;
        self.channels = (0..CHANNELS)
            .map(|_| {
                let mut channel = Channel {
                    convolution: Convolution::new(longest),
                    predelay: DelayLine::default(),
                    dry: DelayLine::default(),
                };
                channel.predelay.allocate(predelay_frames);
                channel.dry.allocate(PARTITION + 2);
                channel
            })
            .collect();
        self.spaces = Some(spaces);
        self.fft = Some(fft);
        self.rate = rate;
    }

    fn update_predelay(&mut self) {
        let rate = if self.rate > 0.0 {
            self.rate
        } else {
            DEFAULT_SAMPLE_RATE
        };
        self.predelay = ms_to_frames(self.predelay_ms, rate);
    }
}

fn unit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

impl Effect for Convolver {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        if (sample_rate - self.rate).abs() > f64::EPSILON {
            self.build(sample_rate);
        }
        self.dry.set_rate(sample_rate);
        self.dry.snap();
        self.wet.set_rate(sample_rate);
        self.wet.snap();
        self.update_predelay();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.convolution.reset();
            channel.predelay.clear();
            channel.dry.clear();
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            IMPULSE => {
                let last = IMPULSE_FILE as f64;
                self.choice = unit(value, (0.0, last), IMPULSE_DEFAULT as f64).round() as usize;
            }
            PREDELAY => {
                self.predelay_ms = unit(value, PREDELAY_RANGE, PREDELAY_DEFAULT);
                self.update_predelay();
            }
            DRY => self.dry.set(unit(value, DRY_RANGE, DRY_DEFAULT) as f32),
            WET => self.wet.set(unit(value, WET_RANGE, WET_DEFAULT) as f32),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let frames = inputs[0].len();
        let (Some(fft), Some(spaces)) = (self.fft.as_mut(), self.spaces.as_deref()) else {
            for (input, output) in inputs.into_iter().zip(outputs) {
                output.copy_from_slice(input);
            }
            return;
        };
        // The choice after the generated spaces is the file.
        let kernel = spaces.kernels.get(self.choice).unwrap_or(&self.file_kernel);
        let predelay = self.predelay + 1;
        for (index, ((input, output), state)) in inputs
            .into_iter()
            .zip(outputs)
            .zip(self.channels.iter_mut())
            .enumerate()
        {
            for (frame, (sample, out)) in input.iter().zip(output.iter_mut()).enumerate() {
                state.predelay.push(*sample);
                let delayed = state.predelay.read(predelay);
                state.dry.push(*sample);
                let dry = state.dry.read(PARTITION + 1);
                let wet = state.convolution.tick(delayed, &kernel[index], fft);
                *out = dry * self.dry.peek(frame) + wet * self.wet.peek(frame);
            }
        }
        self.dry.advance(frames);
        self.wet.advance(frames);
    }

    fn latency(&self) -> u32 {
        PARTITION as u32
    }
}
