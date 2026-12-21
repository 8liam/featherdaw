//! The Reelcut processor: a history buffer read back through the selected
//! pattern's time curve, then shaped by its volume curve.

use std::sync::Arc;

use super::config::*;
use super::patterns::StutterPatterns;
use crate::builtin::dsp::{DelayLine, GainTap, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, ms_linear_param, percent_param,
};
use crate::builtin::factory::apply_params;
use crate::builtin::shift::shape::{Point, Shape};
use crate::config::CHANNELS;
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, GainReadout, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
    Readout,
};
use crate::state::{ProcessorId, ProcessorState, StateBlob};

/// Registry entry of Reelcut.
pub(in crate::builtin) fn factory() -> StutterFactory {
    StutterFactory(ProcessorInfo {
        id: ProcessorId::new(STUTTER_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

pub(super) fn params() -> Vec<ParamDescriptor> {
    let lengths: Vec<&'static str> = LENGTHS.iter().map(|(label, _)| *label).collect();
    vec![
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        ParamDescriptor::choice(PATTERN, PATTERN_NAME, &PATTERN_LABELS, PATTERN_DEFAULT),
        ParamDescriptor::choice(LENGTH, LENGTH_NAME, &lengths, LENGTH_DEFAULT),
        ParamDescriptor::choice(TRIGGER, TRIGGER_NAME, &TRIGGERS, TRIGGER_BAR),
        ms_linear_param(SMOOTH, SMOOTH_NAME, SMOOTH_RANGE, SMOOTH_DEFAULT),
    ]
}

/// Builds Reelcut from its saved patterns.
pub(in crate::builtin) struct StutterFactory(ProcessorInfo);

impl ProcessorFactory for StutterFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let patterns = StutterPatterns::from_blob(&state.blob)?;
        let params = params();
        let tap = GainTap::new();
        let mut processor = EffectProcessor::new(Stutter::new(&patterns, Arc::clone(&tap)));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(StutterController {
                params,
                blob: patterns.to_blob(),
                tap,
            }),
        })
    }
}

/// Serves the parameters, the saved patterns and the playhead.
struct StutterController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
    tap: Arc<GainTap>,
}

impl Controller for StutterController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Gain(GainReadout {
            cycle: self.tap.cycle(),
            meters: [None; crate::config::MAX_GAIN_METERS],
        }))
    }
}

/// One pattern's curves, ready for the audio thread.
#[derive(Debug, Clone, Copy, Default)]
struct Lanes {
    volume: Shape,
    time: Shape,
}

fn shape(points: &[[f32; 2]]) -> Shape {
    let mut shape = Shape::default();
    points
        .iter()
        .for_each(|[x, y]| shape.push(Point::new(*x, *y)));
    shape
}

pub(super) struct Stutter {
    rate: f64,
    mix: f32,
    pattern: usize,
    length: usize,
    trigger: usize,
    smooth_ms: f64,
    /// Most the volume moves in one frame.
    slew: f32,
    /// Crossfade length of a time jump, in frames.
    crossfade: usize,
    lanes: Box<[Lanes; PATTERN_COUNT]>,
    lines: [DelayLine; CHANNELS],
    /// Cycle position in beats of the frame being rendered.
    beat: f64,
    last_position: f64,
    was_playing: bool,
    /// Read delay of the last frame, in frames.
    delay: f64,
    /// Delay of the read head being faded out.
    old_delay: f64,
    fade_left: usize,
    gain: f32,
    tap: Arc<GainTap>,
}

impl Stutter {
    pub(super) fn new(patterns: &StutterPatterns, tap: Arc<GainTap>) -> Self {
        let mut lanes = Box::new([Lanes::default(); PATTERN_COUNT]);
        for (lane, pattern) in lanes.iter_mut().zip(patterns.patterns()) {
            *lane = Lanes {
                volume: shape(&pattern.volume),
                time: shape(&pattern.time),
            };
        }
        let mut stutter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            mix: MIX_DEFAULT as f32,
            pattern: PATTERN_DEFAULT,
            length: LENGTH_DEFAULT,
            trigger: TRIGGER_BAR,
            smooth_ms: SMOOTH_DEFAULT,
            slew: 0.0,
            crossfade: 0,
            lanes,
            lines: [DelayLine::default(), DelayLine::default()],
            beat: 0.0,
            last_position: 0.0,
            was_playing: false,
            delay: 0.0,
            old_delay: 0.0,
            fade_left: 0,
            gain: 1.0,
            tap,
        };
        stutter.update();
        stutter
    }

    fn update(&mut self) {
        self.crossfade = ms_to_frames(self.smooth_ms, self.rate);
        // A linear ramp: a full-range volume step takes the smoothing time.
        self.slew = if self.crossfade > 0 {
            (self.crossfade as f32).recip()
        } else {
            f32::INFINITY
        };
    }

    fn lanes(&self) -> &Lanes {
        &self.lanes[self.pattern]
    }

    /// Bar mode follows the host clock at block starts and free-runs while
    /// stopped; free mode restarts when playback starts.
    fn sync(&mut self, transport: &TransportInfo) {
        let position = transport.position_beats;
        if !position.is_finite() {
            return;
        }
        let started = transport.playing && !self.was_playing;
        if self.trigger == TRIGGER_FREE {
            if started {
                self.beat = 0.0;
            }
        } else if transport.playing && (position != self.last_position || started) {
            self.beat = position;
        }
        self.last_position = position;
        self.was_playing = transport.playing;
    }

    /// The sample `delay` frames before the newest one on `channel`.
    fn read(&self, channel: usize, delay: f64) -> f32 {
        self.lines[channel].read_frac((delay + 1.0) as f32)
    }
}

/// The whole-cycle phase of `beat`, 0 to 1.
fn phase(beat: f64, cycle_beats: f64) -> f32 {
    (beat / cycle_beats).rem_euclid(1.0) as f32
}

/// `value`, or `fallback` when it is not a usable positive number.
fn positive_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Zero for samples that are not finite, so one bad sample cannot poison
/// the history buffer.
fn finite(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

impl Effect for Stutter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        // Read positions interpolate one frame past the delay, plus a guard.
        let frames = (WINDOW_SECONDS * sample_rate).ceil() as usize + 2;
        self.lines.iter_mut().for_each(|line| line.allocate(frames));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.beat = 0.0;
        self.last_position = 0.0;
        self.was_playing = false;
        self.delay = 0.0;
        self.old_delay = 0.0;
        self.fade_left = 0;
        self.gain = self.lanes().volume.value(0.0, 0.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let slot = |value: f64, len: usize| (value.max(0.0).round() as usize).min(len - 1);
        match id {
            MIX => self.mix = value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32,
            PATTERN => self.pattern = slot(value, PATTERN_COUNT),
            LENGTH => self.length = slot(value, LENGTHS.len()),
            TRIGGER => self.trigger = slot(value, TRIGGERS.len()),
            SMOOTH => {
                self.smooth_ms = value.clamp(SMOOTH_RANGE.0, SMOOTH_RANGE.1);
                self.update();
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
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        if self.lines[0].capacity() < 2 {
            out_left.copy_from_slice(in_left);
            out_right.copy_from_slice(in_right);
            return;
        }
        self.sync(transport);
        let tempo = positive_or(transport.tempo, FALLBACK_TEMPO);
        let beats_per_bar = f64::from(if transport.beats_per_bar > 0 {
            transport.beats_per_bar
        } else {
            FALLBACK_BEATS_PER_BAR
        });
        let frames_per_beat = self.rate * SECONDS_PER_MINUTE / tempo;
        let beats_per_frame = frames_per_beat.recip();
        let cycle_beats = LENGTHS[self.length].1 * beats_per_bar;
        let cycle_frames = cycle_beats * frames_per_beat;
        // The time curve reads at most one bar back, and never past the
        // history the buffer holds.
        let window = self.lines[0].capacity().saturating_sub(2) as f64;
        let largest = (beats_per_bar * frames_per_beat).min(window);
        let dry = 1.0 - self.mix;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let (left, right) = (finite(*left), finite(*right));
            self.lines[0].push(left);
            self.lines[1].push(right);

            let x = phase(self.beat, cycle_beats);
            let (y, target) = {
                let lanes = self.lanes();
                (lanes.time.value(x, 0.0), lanes.volume.value(x, 0.0))
            };
            // Reading ahead of the input cannot happen: it plays live.
            let delay = (f64::from(x - y) * cycle_frames).clamp(0.0, largest);
            if self.crossfade > 0 && (delay - self.delay).abs() > JUMP_FRAMES {
                self.old_delay = self.delay;
                self.fade_left = self.crossfade;
            }
            self.delay = delay;
            let (mut wet_left, mut wet_right) = (self.read(0, delay), self.read(1, delay));
            if self.fade_left > 0 {
                // The old head keeps playing forward while it fades.
                self.old_delay = self.old_delay.min(largest);
                let old = self.fade_left as f32 / self.crossfade.max(1) as f32;
                let new = 1.0 - old;
                wet_left = wet_left * new + self.read(0, self.old_delay) * old;
                wet_right = wet_right * new + self.read(1, self.old_delay) * old;
                self.fade_left -= 1;
            }

            self.gain += (target - self.gain).clamp(-self.slew, self.slew);

            let wet = self.gain * self.mix;
            out_left[frame] = left * dry + wet_left * wet;
            out_right[frame] = right * dry + wet_right * wet;
            self.beat += beats_per_frame;
        }
        self.tap.set_cycle(Some(phase(self.beat, cycle_beats)));
    }
}
