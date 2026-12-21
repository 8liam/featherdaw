//! Offline rendering helpers for effect tests. The checking allocator is
//! installed once for the test binary, in `synth/tests.rs`.

use std::f32::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::config::CHANNELS;
use crate::param::ParamId;
use crate::processor::{Event, EventKind, ProcessBlock, ProcessSetup, Processor, TransportInfo};
use crate::state::ProcessorState;

use crate::registry::ProcessorFactory;

/// Sample rate of the effect tests.
pub(super) const SAMPLE_RATE: u32 = 48_000;
/// Frames per block.
pub(super) const BLOCK: usize = 128;

/// A prepared effect that renders signals offline, without allocating in
/// `process` or `set_param`.
pub(super) struct Rig {
    pub(super) processor: Box<dyn Processor>,
    setup: ProcessSetup,
    pub(super) transport: TransportInfo,
}

impl Rig {
    pub(super) fn new(factory: &dyn ProcessorFactory) -> Self {
        Self::at(factory, SAMPLE_RATE)
    }

    pub(super) fn at(factory: &dyn ProcessorFactory, rate: u32) -> Self {
        let mut instance = factory
            .create(&ProcessorState::default())
            .expect("built-in creates");
        let setup = ProcessSetup {
            sample_rate: rate,
            max_block_frames: BLOCK,
        };
        instance.processor.prepare(&setup);
        Self {
            processor: instance.processor,
            setup,
            transport: TransportInfo::default(),
        }
    }

    /// Prepares an already created processor at `rate`.
    pub(super) fn from_processor(mut processor: Box<dyn Processor>, rate: u32) -> Self {
        let setup = ProcessSetup {
            sample_rate: rate,
            max_block_frames: BLOCK,
        };
        processor.prepare(&setup);
        Self {
            processor,
            setup,
            transport: TransportInfo::default(),
        }
    }

    /// Wraps a processor that is already prepared at `SAMPLE_RATE`.
    pub(super) fn with_processor(processor: Box<dyn Processor>) -> Self {
        Self {
            processor,
            setup: ProcessSetup {
                sample_rate: SAMPLE_RATE,
                max_block_frames: BLOCK,
            },
            transport: TransportInfo::default(),
        }
    }

    /// Sets a parameter as a loaded value: it applies at once, with no ramp.
    /// Re-preparing also clears the effect's state.
    pub(super) fn set(&mut self, id: u32, value: f64) {
        self.change(id, value);
        self.processor.prepare(&self.setup);
    }

    /// Changes a parameter live, as a knob or automation would.
    pub(super) fn change(&mut self, id: u32, value: f64) {
        let processor = &mut self.processor;
        assert_no_alloc(|| processor.set_param(ParamId(id), value));
    }

    pub(super) fn latency(&self) -> u32 {
        self.processor.latency()
    }

    pub(super) fn reset(&mut self) {
        self.processor.reset();
    }

    /// Renders `left` and `right` in blocks and returns the two outputs.
    pub(super) fn run(&mut self, left: &[f32], right: &[f32]) -> [Vec<f32>; CHANNELS] {
        self.run_keyed(left, right, None)
    }

    /// Renders the same signal on both channels with `key` on both sidechain
    /// channels, and returns the left output.
    pub(super) fn mono_keyed(&mut self, input: &[f32], key: &[f32]) -> Vec<f32> {
        let [left, _] = self.run_keyed(input, input, Some(key));
        left
    }

    /// `run` with an optional mono sidechain signal as long as the input.
    fn run_keyed(
        &mut self,
        left: &[f32],
        right: &[f32],
        key: Option<&[f32]>,
    ) -> [Vec<f32>; CHANNELS] {
        assert_eq!(left.len(), right.len());
        let mut out_left = vec![0.0; left.len()];
        let mut out_right = vec![0.0; left.len()];
        let mut start = 0;
        while start < left.len() {
            let end = (start + BLOCK).min(left.len());
            let transport = self.transport;
            let processor = &mut self.processor;
            let (ol, or) = (&mut out_left[start..end], &mut out_right[start..end]);
            assert_no_alloc(|| {
                let mut block = ProcessBlock {
                    frames: end - start,
                    inputs: [&left[start..end], &right[start..end]],
                    outputs: [ol, or],
                    sidechain: key.map(|key| [&key[start..end]; CHANNELS]),
                    events: &[],
                    transport,
                };
                processor.process(&mut block);
            });
            start = end;
        }
        [out_left, out_right]
    }

    /// Renders the same signal on both channels with `events` at their
    /// frames from the start of `input` (sorted), and returns the left output.
    pub(super) fn mono_events(&mut self, input: &[f32], events: &[(usize, EventKind)]) -> Vec<f32> {
        let mut out_left = vec![0.0; input.len()];
        let mut out_right = vec![0.0; input.len()];
        let mut block_events: Vec<Event> = Vec::with_capacity(events.len());
        let mut start = 0;
        while start < input.len() {
            let end = (start + BLOCK).min(input.len());
            block_events.clear();
            block_events.extend(
                events
                    .iter()
                    .filter(|(frame, _)| (start..end).contains(frame))
                    .map(|(frame, kind)| Event {
                        offset: (frame - start) as u32,
                        kind: *kind,
                    }),
            );
            let transport = self.transport;
            let processor = &mut self.processor;
            let (ol, or) = (&mut out_left[start..end], &mut out_right[start..end]);
            let events = block_events.as_slice();
            assert_no_alloc(|| {
                let mut block = ProcessBlock {
                    frames: end - start,
                    inputs: [&input[start..end], &input[start..end]],
                    outputs: [ol, or],
                    sidechain: None,
                    events,
                    transport,
                };
                processor.process(&mut block);
            });
            start = end;
        }
        out_left
    }

    /// Renders the same signal on both channels and returns the left output.
    pub(super) fn mono(&mut self, input: &[f32]) -> Vec<f32> {
        let [left, _] = self.run(input, input);
        left
    }
}

pub(super) fn sine(freq: f32, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| amp * (TAU * freq * n as f32 / SAMPLE_RATE as f32).sin())
        .collect()
}

/// A logarithmic sweep from `from` to `to` Hz.
pub(super) fn sweep(from: f32, to: f32, amp: f32, frames: usize) -> Vec<f32> {
    let ratio = (to / from).ln();
    let length = frames as f32 / SAMPLE_RATE as f32;
    (0..frames)
        .map(|n| {
            let t = n as f32 / SAMPLE_RATE as f32;
            let phase = TAU * from * length / ratio * ((t / length * ratio).exp() - 1.0);
            amp * phase.sin()
        })
        .collect()
}

/// Deterministic white noise in -amp..amp.
pub(super) fn noise(amp: f32, frames: usize, seed: u32) -> Vec<f32> {
    let mut state = seed.max(1);
    (0..frames)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            amp * (state as f32 / u32::MAX as f32 * 2.0 - 1.0)
        })
        .collect()
}

/// A single 1.0 at frame `at`.
pub(super) fn impulse(at: usize, frames: usize) -> Vec<f32> {
    let mut signal = vec![0.0; frames];
    signal[at] = 1.0;
    signal
}

pub(super) fn rms(samples: &[f32]) -> f32 {
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    (sum / samples.len().max(1) as f32).sqrt()
}

pub(super) fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

pub(super) fn db(lin: f32) -> f32 {
    20.0 * lin.max(1.0e-9).log10()
}

pub(super) fn assert_finite(samples: &[f32]) {
    assert!(
        samples.iter().all(|sample| sample.is_finite()),
        "output has NaN or inf"
    );
}

/// Level of `output` against `input` in dB over the same range.
pub(super) fn gain_db(input: &[f32], output: &[f32]) -> f32 {
    db(rms(output)) - db(rms(input))
}

/// Power of one frequency in `samples` under a Hann window (Goertzel).
pub(super) fn tone_power(samples: &[f32], freq: f64) -> f64 {
    let length = samples.len() as f64;
    let omega = std::f64::consts::TAU * freq / f64::from(SAMPLE_RATE);
    let coeff = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for (index, sample) in samples.iter().enumerate() {
        let weight = 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / length).cos();
        let s0 = f64::from(*sample) * weight + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2) / length
}

/// The loudest frequency in `samples` within `cents` of `around`, to a
/// tenth of a cent.
pub(super) fn peak_frequency(samples: &[f32], around: f64, cents: i32) -> f64 {
    let at = |offset: f64| around * 2.0_f64.powf(offset / 1_200.0);
    let mut best = (-cents..=cents)
        .map(f64::from)
        .max_by(|a, b| tone_power(samples, at(*a)).total_cmp(&tone_power(samples, at(*b))))
        .unwrap_or(0.0);
    let mut step = 0.5;
    while step >= 0.1 {
        best = [best - step, best, best + step]
            .into_iter()
            .max_by(|a, b| tone_power(samples, at(*a)).total_cmp(&tone_power(samples, at(*b))))
            .unwrap_or(best);
        step /= 2.0;
    }
    at(best)
}

impl Rig {
    /// A prepared effect restored from saved parameter values, as a project
    /// load would create it.
    pub(super) fn with_state(factory: &dyn ProcessorFactory, params: &[(u32, f64)]) -> Self {
        let mut state = ProcessorState::default();
        for (id, value) in params {
            state.set_param(ParamId(*id), Some(*value));
        }
        let mut instance = factory.create(&state).expect("built-in creates");
        let setup = ProcessSetup {
            sample_rate: SAMPLE_RATE,
            max_block_frames: BLOCK,
        };
        instance.processor.prepare(&setup);
        Self {
            processor: instance.processor,
            setup,
            transport: TransportInfo::default(),
        }
    }
}

/// Seconds an impulse response takes to fall 60 dB: twice the time its
/// Schroeder energy decay takes to fall from -5 to -35 dB.
pub(super) fn decay_seconds(response: &[f32]) -> f64 {
    let mut remaining = vec![0.0_f64; response.len()];
    let mut sum = 0.0;
    for (energy, sample) in remaining.iter_mut().zip(response).rev() {
        sum += f64::from(*sample).powi(2);
        *energy = sum;
    }
    let total = sum.max(f64::MIN_POSITIVE);
    let reach = |db: f64| {
        remaining
            .iter()
            .position(|energy| 10.0 * (energy / total).log10() <= db)
            .unwrap_or(response.len())
    };
    2.0 * (reach(-35.0) - reach(-5.0)) as f64 / f64::from(SAMPLE_RATE)
}

/// Fails if any sample is subnormal, the range that slows a CPU down.
pub(super) fn assert_no_subnormals(samples: &[f32]) {
    assert!(
        samples
            .iter()
            .all(|sample| *sample == 0.0 || sample.abs() >= f32::MIN_POSITIVE),
        "output has subnormal samples"
    );
}

impl Rig {
    /// `mono`, timed.
    pub(super) fn timed(&mut self, input: &[f32]) -> (Vec<f32>, std::time::Duration) {
        let start = std::time::Instant::now();
        let output = self.mono(input);
        (output, start.elapsed())
    }
}

/// Runs `input` through `effect` as both channels, block by block, and
/// returns the left output. Skips the processor wrapper, so a test can read
/// the effect's state afterwards.
pub(super) fn render_effect<E: super::effect::Effect>(effect: &mut E, input: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    let (mut left, mut right) = ([0.0_f32; BLOCK], [0.0_f32; BLOCK]);
    for chunk in input.chunks(BLOCK) {
        let frames = chunk.len();
        effect.render(
            [chunk, chunk],
            [&mut left[..frames], &mut right[..frames]],
            &Default::default(),
        );
        out.extend_from_slice(&left[..frames]);
    }
    out
}
