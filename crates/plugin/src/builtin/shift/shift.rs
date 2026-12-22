//! The Shift processor: a tempo-synced record buffer read back through a time
//! envelope, then shaped by a volume envelope.

use super::config::*;
use super::gate::{self, Gate};
use super::presets::{TIME_PRESETS, VOLUME_PRESETS, time_shape, volume_shape};
use super::shape::{Point, Shape};
use crate::builtin::dsp::{ms_to_frames, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, metered_effect_factory, ms_linear_param,
    number_param, percent_param, stepped_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry of Shift.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(SHIFT_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Shift::new(), meter))
    })
}

/// Which of the two envelopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Envelope {
    Time,
    Volume,
}

impl Envelope {
    const fn point_base(self) -> u32 {
        match self {
            Self::Time => TIME_POINT_BASE,
            Self::Volume => VOLUME_POINT_BASE,
        }
    }

    pub(super) const fn prefix(self) -> &'static str {
        match self {
            Self::Time => TIME_POINT_PREFIX,
            Self::Volume => VOLUME_POINT_PREFIX,
        }
    }

    /// Default custom point `index`: the diagonal for time, full volume.
    fn default_point(self, index: usize) -> Point {
        let x = index as f32 / (CUSTOM_POINTS - 1) as f32;
        match self {
            Self::Time => Point::new(x, x),
            Self::Volume => Point::new(x, 1.0),
        }
    }
}

/// The id of a custom point's field.
pub(super) const fn point_id(envelope: Envelope, index: usize, field: u32) -> u32 {
    envelope.point_base() + index as u32 * IDS_PER_POINT + field
}

/// Preset labels of an envelope, Custom first.
pub(super) fn preset_labels(envelope: Envelope) -> Vec<&'static str> {
    let names: Vec<&'static str> = match envelope {
        Envelope::Time => TIME_PRESETS.iter().map(|(name, _)| *name).collect(),
        Envelope::Volume => VOLUME_PRESETS.iter().map(|(name, _)| *name).collect(),
    };
    std::iter::once(CUSTOM_LABEL).chain(names).collect()
}

fn params() -> Vec<ParamDescriptor> {
    let lengths: Vec<&'static str> = LENGTHS.iter().map(|(label, ..)| *label).collect();
    let mut params = vec![
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        // Slot 1 of each list is the neutral shape: play through, full volume.
        ParamDescriptor::choice(
            TIME_PRESET,
            TIME_PRESET_NAME,
            &preset_labels(Envelope::Time),
            CUSTOM_SLOT + 1,
        ),
        ParamDescriptor::choice(
            VOLUME_PRESET,
            VOLUME_PRESET_NAME,
            &preset_labels(Envelope::Volume),
            CUSTOM_SLOT + 1,
        ),
        ParamDescriptor::choice(TIME_LENGTH, TIME_LENGTH_NAME, &lengths, LENGTH_DEFAULT),
        ParamDescriptor::choice(VOLUME_LENGTH, VOLUME_LENGTH_NAME, &lengths, LENGTH_DEFAULT),
        ms_linear_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_linear_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        ms_linear_param(
            CROSSFADE,
            CROSSFADE_NAME,
            CROSSFADE_RANGE,
            CROSSFADE_DEFAULT,
        ),
        number_param(
            TIME_TENSION,
            TIME_TENSION_NAME,
            TENSION_RANGE,
            TENSION_DEFAULT,
        ),
        number_param(
            VOLUME_TENSION,
            VOLUME_TENSION_NAME,
            TENSION_RANGE,
            TENSION_DEFAULT,
        ),
        stepped_param(TIME_POINTS, TIME_POINTS_NAME, POINTS_RANGE, POINTS_DEFAULT),
        stepped_param(
            VOLUME_POINTS,
            VOLUME_POINTS_NAME,
            POINTS_RANGE,
            POINTS_DEFAULT,
        ),
    ];
    for envelope in [Envelope::Time, Envelope::Volume] {
        for index in 0..CUSTOM_POINTS {
            let point = envelope.default_point(index);
            let fields = [
                (POINT_X, POINT_X_SUFFIX, UNIT_RANGE, point.x),
                (POINT_Y, POINT_Y_SUFFIX, UNIT_RANGE, point.y),
                (
                    POINT_TENSION,
                    POINT_TENSION_SUFFIX,
                    TENSION_RANGE,
                    point.tension,
                ),
            ];
            for (field, suffix, range, default) in fields {
                let mut param = ParamDescriptor::continuous(
                    point_id(envelope, index, field),
                    "",
                    range,
                    f64::from(default),
                    ParamUnit::None,
                    ParamCurve::Linear,
                );
                param.name = format!("{} {} {suffix}", envelope.prefix(), index + 1).into();
                params.push(param);
            }
        }
    }
    params.extend(gate::params());
    params
}

/// One envelope's shapes and settings.
struct Lane {
    /// Slot 0 is the custom shape, the rest are the presets.
    shapes: Vec<Shape>,
    slot: usize,
    custom: [Point; CUSTOM_POINTS],
    custom_len: usize,
    length: usize,
    tension: f32,
}

impl Lane {
    fn new(envelope: Envelope) -> Self {
        let mut shapes = vec![Shape::default(); preset_labels(envelope).len()];
        for (shape, index) in shapes.iter_mut().skip(1).zip(0..) {
            match envelope {
                Envelope::Time => time_shape(TIME_PRESETS[index].1, shape),
                Envelope::Volume => volume_shape(VOLUME_PRESETS[index].1, shape),
            }
        }
        let mut lane = Self {
            shapes,
            slot: CUSTOM_SLOT + 1,
            custom: std::array::from_fn(|index| envelope.default_point(index)),
            custom_len: CUSTOM_POINTS,
            length: LENGTH_DEFAULT,
            tension: TENSION_DEFAULT as f32,
        };
        lane.rebuild_custom();
        lane
    }

    fn rebuild_custom(&mut self) {
        let shape = &mut self.shapes[CUSTOM_SLOT];
        shape.clear();
        self.custom[..self.custom_len]
            .iter()
            .for_each(|point| shape.push(*point));
    }

    fn shape(&self) -> &Shape {
        &self.shapes[self.slot]
    }

    /// Sets a custom point field; returns false for an id outside this lane.
    fn set_point(&mut self, envelope: Envelope, id: u32, value: f64) -> bool {
        let base = envelope.point_base();
        let span = CUSTOM_POINTS as u32 * IDS_PER_POINT;
        if !(base..base + span).contains(&id) {
            return false;
        }
        let offset = id - base;
        let point = &mut self.custom[(offset / IDS_PER_POINT) as usize];
        let value = value as f32;
        match offset % IDS_PER_POINT {
            POINT_X => point.x = value.clamp(0.0, 1.0),
            POINT_Y => point.y = value.clamp(0.0, 1.0),
            _ => point.tension = value.clamp(-1.0, 1.0),
        }
        self.rebuild_custom();
        true
    }

    /// Beats in one cycle.
    fn cycle_beats(&self, beats_per_bar: f64) -> f64 {
        let (_, count, bars) = LENGTHS[self.length];
        if bars { count * beats_per_bar } else { count }
    }
}

pub(super) struct Shift {
    rate: f64,
    mix: f32,
    attack_ms: f64,
    release_ms: f64,
    crossfade_ms: f64,
    attack: f32,
    release: f32,
    crossfade: usize,
    time: Lane,
    volume: Lane,
    gate: Gate,
    buffers: [Vec<f32>; CHANNELS],
    write: usize,
    /// Song position in beats of the frame being rendered.
    beat: f64,
    last_position: f64,
    was_playing: bool,
    /// Read delay of the last frame, in frames.
    delay: f64,
    /// Delay of the read head being faded out.
    old_delay: f64,
    fade_left: usize,
    gain: f32,
}

impl Shift {
    pub(super) fn new() -> Self {
        let mut shift = Self {
            rate: DEFAULT_SAMPLE_RATE,
            mix: MIX_DEFAULT as f32,
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            crossfade_ms: CROSSFADE_DEFAULT,
            attack: 0.0,
            release: 0.0,
            crossfade: 0,
            time: Lane::new(Envelope::Time),
            volume: Lane::new(Envelope::Volume),
            gate: Gate::default(),
            buffers: [Vec::new(), Vec::new()],
            write: 0,
            beat: 0.0,
            last_position: 0.0,
            was_playing: false,
            delay: 0.0,
            old_delay: 0.0,
            fade_left: 0,
            gain: 1.0,
        };
        shift.update();
        shift
    }

    fn update(&mut self) {
        self.attack = time_coef(self.attack_ms, self.rate);
        self.release = time_coef(self.release_ms, self.rate);
        self.crossfade = ms_to_frames(self.crossfade_ms, self.rate);
    }

    /// Follows the host clock at block starts and free-runs otherwise.
    fn sync(&mut self, transport: &TransportInfo) {
        let moved = transport.position_beats != self.last_position;
        if transport.playing && (moved || !self.was_playing) {
            self.beat = transport.position_beats;
        }
        self.last_position = transport.position_beats;
        self.was_playing = transport.playing;
    }

    /// The sample `delay` frames before the newest one on `channel`.
    fn read(&self, channel: usize, delay: f64) -> f32 {
        let buffer = &self.buffers[channel];
        let len = buffer.len();
        let whole = delay.floor();
        let frac = (delay - whole) as f32;
        let at = (self.write + len - whole as usize % len) % len;
        let before = (at + len - 1) % len;
        buffer[at] + (buffer[before] - buffer[at]) * frac
    }

    /// Volume envelope times the step gate, while it is on, at `beat`.
    fn volume_target(&self, beat: f64, volume_beats: f64) -> f32 {
        let target = self
            .volume
            .shape()
            .value(phase(beat, volume_beats), self.volume.tension);
        if self.gate.on {
            target * self.gate.gain(beat)
        } else {
            target
        }
    }

    fn largest_delay(&self) -> f64 {
        self.buffers[0].len().saturating_sub(BUFFER_GUARD) as f64
    }
}

/// The whole-cycle phase of `beat`, 0 to 1.
fn phase(beat: f64, cycle_beats: f64) -> f32 {
    (beat / cycle_beats).rem_euclid(1.0) as f32
}

impl Effect for Shift {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        let frames = (BUFFER_SECONDS * sample_rate).ceil() as usize + BUFFER_GUARD;
        self.buffers
            .iter_mut()
            .for_each(|buffer| *buffer = vec![0.0; frames]);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.buffers.iter_mut().for_each(|buffer| buffer.fill(0.0));
        self.write = 0;
        self.beat = 0.0;
        self.last_position = 0.0;
        self.was_playing = false;
        self.delay = 0.0;
        self.old_delay = 0.0;
        self.fade_left = 0;
        self.gain = self.volume_target(0.0, 1.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let slot = |value: f64, len: usize| (value.max(0.0).round() as usize).min(len - 1);
        let points = |value: f64| (value.round() as usize).clamp(2, CUSTOM_POINTS);
        let tension = |value: f64| value.clamp(TENSION_RANGE.0, TENSION_RANGE.1) as f32;
        match id {
            MIX => self.mix = value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32,
            TIME_PRESET => self.time.slot = slot(value, self.time.shapes.len()),
            VOLUME_PRESET => self.volume.slot = slot(value, self.volume.shapes.len()),
            TIME_LENGTH => self.time.length = slot(value, LENGTHS.len()),
            VOLUME_LENGTH => self.volume.length = slot(value, LENGTHS.len()),
            ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            CROSSFADE => self.crossfade_ms = value.clamp(CROSSFADE_RANGE.0, CROSSFADE_RANGE.1),
            TIME_TENSION => self.time.tension = tension(value),
            VOLUME_TENSION => self.volume.tension = tension(value),
            TIME_POINTS => {
                self.time.custom_len = points(value);
                self.time.rebuild_custom();
            }
            VOLUME_POINTS => {
                self.volume.custom_len = points(value);
                self.volume.rebuild_custom();
            }
            _ if self.gate.set(id, value) => return,
            _ => {
                let _ = self.time.set_point(Envelope::Time, id, value)
                    || self.volume.set_point(Envelope::Volume, id, value);
                return;
            }
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        if self.buffers[0].is_empty() {
            out_left.copy_from_slice(in_left);
            out_right.copy_from_slice(in_right);
            return;
        }
        self.sync(transport);
        let tempo = if transport.tempo > 0.0 {
            transport.tempo
        } else {
            FALLBACK_TEMPO
        };
        let beats_per_bar = f64::from(if transport.beats_per_bar > 0 {
            transport.beats_per_bar
        } else {
            FALLBACK_BEATS_PER_BAR
        });
        let frames_per_beat = self.rate * SECONDS_PER_MINUTE / tempo;
        let beats_per_frame = frames_per_beat.recip();
        let time_beats = self.time.cycle_beats(beats_per_bar);
        let volume_beats = self.volume.cycle_beats(beats_per_bar);
        let cycle = (time_beats * frames_per_beat).min(self.largest_delay());
        let len = self.buffers[0].len();
        let dry = 1.0 - self.mix;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            self.buffers[0][self.write] = *left;
            self.buffers[1][self.write] = *right;

            let x = phase(self.beat, time_beats);
            let y = self.time.shape().value(x, self.time.tension);
            let mut delay = f64::from(x - y) * cycle;
            if delay < 0.0 {
                // Ahead of the record head: play the previous cycle.
                delay += cycle;
            }
            let delay = delay.clamp(0.0, cycle);
            if self.crossfade > 0 && (delay - self.delay).abs() > JUMP_FRAMES {
                self.old_delay = self.delay;
                self.fade_left = self.crossfade;
            }
            self.delay = delay;
            let (mut wet_left, mut wet_right) = (self.read(0, delay), self.read(1, delay));
            if self.fade_left > 0 {
                let old = self.fade_left as f32 / self.crossfade.max(1) as f32;
                let new = 1.0 - old;
                wet_left = wet_left * new + self.read(0, self.old_delay) * old;
                wet_right = wet_right * new + self.read(1, self.old_delay) * old;
                self.fade_left -= 1;
            }

            let target = self.volume_target(self.beat, volume_beats);
            let coef = if target > self.gain {
                self.attack
            } else {
                self.release
            };
            self.gain = target + (self.gain - target) * coef;

            let wet = self.gain * self.mix;
            out_left[frame] = left * dry + wet_left * wet;
            out_right[frame] = right * dry + wet_right * wet;
            self.beat += beats_per_frame;
            self.write = (self.write + 1) % len;
        }
    }
}
