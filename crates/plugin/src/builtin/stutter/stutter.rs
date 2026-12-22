//! The Reelcut processor: a history buffer read back through the playing
//! pattern's time curve, then shaped by its volume curve. MIDI notes routed
//! to the slot pick the pattern, like FL's Gross Beat: the newest held key
//! in range plays its slot, and with none held the Pattern parameter's slot
//! plays. Every change of the playing pattern crossfades from the frame of
//! its note.

use std::sync::Arc;

use super::config::*;
use super::patterns::StutterPatterns;
use crate::builtin::dsp::{DelayLine, GainTap, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, ms_linear_param, percent_param,
    stepped_param, toggle_param,
};
use crate::builtin::factory::apply_params;
use crate::builtin::shift::shape::{Point, Shape};
use crate::config::CHANNELS;
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::{EventKind, TransportInfo};
use crate::registry::{
    Controller, GainReadout, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
    Readout,
};
use crate::state::{ProcessorId, ProcessorState, StateBlob};
use crate::visual::{MeterReading, MeterTap};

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
        stepped_param(
            BASE_NOTE,
            BASE_NOTE_NAME,
            BASE_NOTE_RANGE,
            BASE_NOTE_DEFAULT,
        ),
        ParamDescriptor::choice(HOLD, HOLD_NAME, &HOLDS, HOLD_FOLLOW),
        toggle_param(LATCH, LATCH_NAME, false),
        toggle_param(VELOCITY, VELOCITY_NAME, false),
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
        let (tap, meter) = (GainTap::new(), MeterTap::shared());
        let mut processor = EffectProcessor::metered(
            Stutter::new(&patterns, Arc::clone(&tap)),
            Arc::clone(&meter),
        );
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(StutterController {
                params,
                blob: patterns.to_blob(),
                tap,
                meter,
            }),
        })
    }
}

/// Serves the parameters, the saved patterns, the playhead and the meters.
struct StutterController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
    tap: Arc<GainTap>,
    meter: Arc<MeterTap>,
}

impl Controller for StutterController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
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

/// MIDI notes held now with their velocities, oldest first. Fixed size, so
/// it never allocates.
#[derive(Debug, Clone, Copy, Default)]
struct HeldNotes {
    notes: [(u8, f32); MAX_HELD],
    count: usize,
}

impl HeldNotes {
    /// Holds `key` as the newest note. A full list drops its oldest.
    fn press(&mut self, key: u8, velocity: f32) {
        self.release(key);
        if self.count == MAX_HELD {
            self.notes.copy_within(1.., 0);
            self.count -= 1;
        }
        self.notes[self.count] = (key, velocity);
        self.count += 1;
    }

    fn release(&mut self, key: u8) {
        if let Some(at) = self.notes[..self.count]
            .iter()
            .position(|(held, _)| *held == key)
        {
            self.notes.copy_within(at + 1..self.count, at);
            self.count -= 1;
        }
    }

    fn clear(&mut self) {
        self.count = 0;
    }

    /// Newest first.
    fn newest(&self) -> impl Iterator<Item = (u8, f32)> + '_ {
        self.notes[..self.count].iter().rev().copied()
    }
}

/// What plays: a pattern slot and the share of the mix it gets.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Playing {
    slot: usize,
    velocity: f32,
}

pub(super) struct Stutter {
    rate: f64,
    mix: f32,
    /// The Pattern parameter's slot, which plays with no note held.
    pattern: usize,
    base_note: u8,
    hold: usize,
    latch: bool,
    velocity_mix: bool,
    held: HeldNotes,
    /// The last note in range, kept by Latch after its release.
    latched: Option<(u8, f32)>,
    playing: Playing,
    /// The playing pattern changed between slices: the next frame starts a
    /// switch crossfade.
    switched: bool,
    /// Beat the playing pattern's cycle starts from: 0 to follow the song,
    /// or the beat of the note that restarted it.
    origin: f64,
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
    /// Gain and mix of the head being faded out, frozen by a pattern switch;
    /// `None` follows the new head, for a jump inside one pattern.
    old_gain: Option<f32>,
    old_mix: Option<f32>,
    fade_len: usize,
    fade_left: usize,
    /// Shortest switch crossfade, in frames.
    switch_fade: usize,
    /// Mix of the last frame, the Mix parameter times the note's velocity.
    mix_now: f32,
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
            base_note: BASE_NOTE_DEFAULT as u8,
            hold: HOLD_FOLLOW,
            latch: false,
            velocity_mix: false,
            held: HeldNotes::default(),
            latched: None,
            playing: Playing {
                slot: PATTERN_DEFAULT,
                velocity: 1.0,
            },
            switched: false,
            origin: 0.0,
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
            old_gain: None,
            old_mix: None,
            fade_len: 0,
            fade_left: 0,
            switch_fade: 0,
            mix_now: MIX_DEFAULT as f32,
            gain: 1.0,
            tap,
        };
        stutter.update();
        stutter
    }

    fn update(&mut self) {
        self.crossfade = ms_to_frames(self.smooth_ms, self.rate);
        self.switch_fade = ms_to_frames(SWITCH_FADE_MS, self.rate).max(1);
        // A linear ramp: a full-range volume step takes the smoothing time.
        self.slew = if self.crossfade > 0 {
            (self.crossfade as f32).recip()
        } else {
            f32::INFINITY
        };
    }

    fn lanes(&self) -> &Lanes {
        &self.lanes[self.playing.slot]
    }

    /// The slot `key` plays, if it is one of the sixteen above the base.
    fn slot_of(&self, key: u8) -> Option<usize> {
        usize::from(key)
            .checked_sub(usize::from(self.base_note))
            .filter(|slot| *slot < PATTERN_COUNT)
    }

    /// What should play now: the newest held key in range, then a latched
    /// key, then the Pattern parameter's slot at full mix.
    fn choose(&self) -> Playing {
        let velocity = |velocity: f32| {
            if self.velocity_mix {
                velocity.clamp(0.0, 1.0)
            } else {
                1.0
            }
        };
        self.held
            .newest()
            .chain(self.latched.filter(|_| self.latch))
            .find_map(|(key, vel)| {
                self.slot_of(key).map(|slot| Playing {
                    slot,
                    velocity: velocity(vel),
                })
            })
            .unwrap_or(Playing {
                slot: self.pattern,
                velocity: 1.0,
            })
    }

    /// Picks what plays and crossfades to it from the next frame if it
    /// changed. Back on the Pattern parameter's slot the cycle follows the
    /// song again.
    fn retarget(&mut self) {
        let playing = self.choose();
        if playing != self.playing {
            self.playing = playing;
            self.switched = true;
        }
        if self.held.count == 0 && !(self.latch && self.latched.is_some()) {
            self.origin = 0.0;
        }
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
        self.old_gain = None;
        self.old_mix = None;
        self.fade_len = 0;
        self.fade_left = 0;
        self.held.clear();
        self.latched = None;
        self.origin = 0.0;
        self.playing = self.choose();
        self.switched = false;
        self.mix_now = self.mix * self.playing.velocity;
        self.gain = self.lanes().volume.value(0.0, 0.0);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let slot = |value: f64, len: usize| (value.max(0.0).round() as usize).min(len - 1);
        match id {
            MIX => self.mix = value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32,
            PATTERN => {
                self.pattern = slot(value, PATTERN_COUNT);
                self.retarget();
            }
            LENGTH => self.length = slot(value, LENGTHS.len()),
            TRIGGER => self.trigger = slot(value, TRIGGERS.len()),
            SMOOTH => {
                self.smooth_ms = value.clamp(SMOOTH_RANGE.0, SMOOTH_RANGE.1);
                self.update();
            }
            BASE_NOTE => {
                let (low, high) = BASE_NOTE_RANGE;
                self.base_note = value.round().clamp(low, high) as u8;
                self.retarget();
            }
            HOLD => self.hold = slot(value, HOLDS.len()),
            LATCH => {
                self.latch = value >= 0.5;
                self.retarget();
            }
            VELOCITY => {
                self.velocity_mix = value >= 0.5;
                self.retarget();
            }
            _ => {}
        }
    }

    fn accepts_notes(&self) -> bool {
        true
    }

    fn note(&mut self, kind: &EventKind) {
        match kind {
            EventKind::NoteOn(note) => {
                self.held.press(note.key, note.velocity);
                if self.slot_of(note.key).is_some() {
                    self.latched = Some((note.key, note.velocity));
                    if self.hold == HOLD_RESTART {
                        // The cycle starts on this frame, and a crossfade
                        // covers the jump even when the slot stays.
                        self.origin = self.beat;
                        self.switched = true;
                    }
                }
            }
            EventKind::NoteOff(note) => self.held.release(note.key),
            EventKind::AllNotesOff => {
                self.held.clear();
                self.latched = None;
            }
            EventKind::PitchBend { .. }
            | EventKind::NoteExpression(_)
            | EventKind::Param { .. } => return,
        }
        self.retarget();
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
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let (left, right) = (finite(*left), finite(*right));
            self.lines[0].push(left);
            self.lines[1].push(right);

            let x = phase(self.beat - self.origin, cycle_beats);
            let (y, target) = {
                let lanes = self.lanes();
                (lanes.time.value(x, 0.0), lanes.volume.value(x, 0.0))
            };
            // Reading ahead of the input cannot happen: it plays live.
            let delay = (f64::from(x - y) * cycle_frames).clamp(0.0, largest);
            if self.switched {
                // A new pattern: fade the old head out with its own gain
                // and mix, and start the new one at its curve's gain.
                self.switched = false;
                self.old_delay = self.delay;
                self.old_gain = Some(self.gain);
                self.old_mix = Some(self.mix_now);
                self.fade_len = self.crossfade.max(self.switch_fade);
                self.fade_left = self.fade_len;
                self.gain = target;
            } else if self.crossfade > 0 && (delay - self.delay).abs() > JUMP_FRAMES {
                self.old_delay = self.delay;
                self.old_gain = None;
                self.old_mix = None;
                self.fade_len = self.crossfade;
                self.fade_left = self.crossfade;
            }
            self.delay = delay;
            self.gain += (target - self.gain).clamp(-self.slew, self.slew);
            self.mix_now = self.mix * self.playing.velocity;

            let mix = self.mix_now;
            let gain = self.gain;
            let mut out = [left, right].map(|dry| dry * (1.0 - mix));
            for (channel, out) in out.iter_mut().enumerate() {
                *out += self.read(channel, delay) * gain * mix;
            }
            if self.fade_left > 0 {
                // The old head keeps playing forward while it fades. Its
                // share falls from the first frame, so a switch is heard on
                // the frame of its note.
                self.old_delay = self.old_delay.min(largest);
                self.fade_left -= 1;
                let old = self.fade_left as f32 / self.fade_len.max(1) as f32;
                let (old_gain, old_mix) =
                    (self.old_gain.unwrap_or(gain), self.old_mix.unwrap_or(mix));
                for (channel, (out, dry)) in out.iter_mut().zip([left, right]).enumerate() {
                    let faded = dry * (1.0 - old_mix)
                        + self.read(channel, self.old_delay) * old_gain * old_mix;
                    *out = *out * (1.0 - old) + faded * old;
                }
            }
            [out_left[frame], out_right[frame]] = out;
            self.beat += beats_per_frame;
        }
        self.tap
            .set_cycle(Some(phase(self.beat - self.origin, cycle_beats)));
    }
}
