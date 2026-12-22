//! The Slackline processor. The time envelope moves a read head through the
//! record buffer and the volume envelope shapes what it plays. Both follow
//! one clock but pick their slots on their own, from a parameter or from
//! MIDI notes routed to the slot. Every jump of the read head leaves the old
//! head fading out under the new one, and the volume always moves on from
//! where it is, so neither can click.

use std::sync::Arc;

use super::bank::Lane;
use super::config::*;
use super::curve::Curve;
use super::history::History;
use super::shared::Shared;
use crate::builtin::dsp::{CycleClock, HeldNotes, cycle_phase, finite, ms_to_frames, positive_or};
use crate::builtin::effect::{DEFAULT_SAMPLE_RATE, Effect};
use crate::config::CHANNELS;
use crate::processor::{EventKind, NoteEvent, TransportInfo};

/// Which slot an envelope plays, and from where in the song.
struct Envelope {
    lane: Lane,
    /// The slot its parameter picks, which plays with no key held.
    param_slot: usize,
    /// The key that plays slot 1.
    base_key: u8,
    /// The last key in range, kept by Latch after its release.
    latched: Option<(u8, f32)>,
    slot: usize,
    /// Share of the mix the playing key's velocity gives.
    velocity: f32,
    /// Beat the cycle starts from: 0 to follow the song, or the beat of the
    /// note that restarted it.
    origin: f64,
    /// The playing slot's curve, copied from the shared bank.
    curve: Curve,
    version: u32,
    /// The curve is not the playing slot's yet.
    stale: bool,
    /// What plays changed since the last frame.
    switched: bool,
}

impl Envelope {
    fn new(lane: Lane, base_key: f64) -> Self {
        Self {
            lane,
            param_slot: 0,
            base_key: base_key as u8,
            latched: None,
            slot: 0,
            velocity: 1.0,
            origin: 0.0,
            curve: Curve::new(&[]),
            version: 0,
            stale: true,
            switched: false,
        }
    }

    /// The slot `key` plays, if it is one of the 36 above the base.
    fn slot_of(&self, key: u8) -> Option<usize> {
        usize::from(key)
            .checked_sub(usize::from(self.base_key))
            .filter(|slot| *slot < SLOT_COUNT)
    }

    /// Picks what plays: the newest held key in range, then a latched key,
    /// then the parameter's slot at full mix, following the song again.
    fn retarget(&mut self, held: &HeldNotes, latch: bool, velocity_mix: bool) {
        let key = held
            .newest()
            .chain(self.latched.filter(|_| latch))
            .find_map(|(key, velocity)| Some((self.slot_of(key)?, velocity)));
        let (slot, velocity) = key.map_or((self.param_slot, 1.0), |(slot, velocity)| {
            let velocity = if velocity_mix {
                velocity.clamp(0.0, 1.0)
            } else {
                1.0
            };
            (slot, velocity)
        });
        if key.is_none() && self.origin != 0.0 {
            self.origin = 0.0;
            self.switched = true;
        }
        if slot != self.slot {
            self.slot = slot;
            self.stale = true;
            self.switched = true;
        }
        if velocity != self.velocity {
            self.velocity = velocity;
            self.switched = true;
        }
    }

    /// Copies the playing slot's curve if the slot or its points changed. An
    /// edit halfway through being written is picked up by a later slice.
    fn refresh(&mut self, shared: &Shared) {
        if !self.stale && shared.version(self.lane, self.slot) == self.version {
            return;
        }
        if let Some((curve, version)) = shared.read(self.lane, self.slot) {
            self.curve = curve;
            self.version = version;
            self.switched = true;
            self.stale = false;
        }
    }

    fn phase(&self, beat: f64, cycle_beats: f64) -> f64 {
        cycle_phase(beat - self.origin, cycle_beats)
    }
}

/// A read head fading out. It keeps its delay, so it plays on at normal
/// speed.
#[derive(Debug, Clone, Copy, Default)]
struct Fading {
    delay: f64,
    mix: f32,
    /// Share of the output it starts from, falling evenly to nothing.
    share: f32,
    left: usize,
    len: usize,
}

impl Fading {
    fn weight(&self) -> f32 {
        self.share * self.left as f32 / self.len.max(1) as f32
    }
}

/// The read head and the ones it left behind. Their shares always add up to
/// one, so a jump in the middle of a fade is as smooth as any other.
#[derive(Debug, Default)]
struct Heads {
    /// Frames the live head reads behind the input.
    delay: f64,
    /// Frames the delay moved in the last frame, or `None` after a jump.
    drift: Option<f64>,
    /// Share of the shifted signal against the input.
    mix: f32,
    fading: [Fading; MAX_FADING],
    count: usize,
}

impl Heads {
    /// Moves the head to `delay`, fading over `switch` frames if something
    /// switched and over `crossfade` where the curve jumps.
    fn advance(&mut self, delay: f64, switch: Option<usize>, crossfade: usize) {
        let moved = delay - self.delay;
        let jumped = self
            .drift
            .is_some_and(|drift| (moved - drift).abs() > JUMP_FRAMES);
        if let Some(frames) = switch {
            self.leave(frames.max(crossfade));
        } else if jumped && crossfade > 0 {
            self.leave(crossfade);
        }
        self.drift = (switch.is_none() && !jumped).then_some(moved);
        self.delay = delay;
    }

    /// Leaves the present head behind to fade out over `frames`.
    fn leave(&mut self, frames: usize) {
        let head = Fading {
            delay: self.delay,
            mix: self.mix,
            share: self.share(),
            left: frames,
            len: frames,
        };
        if self.count < MAX_FADING {
            self.fading[self.count] = head;
            self.count += 1;
        } else if let Some(quietest) = self
            .fading
            .iter_mut()
            .min_by(|a, b| a.weight().total_cmp(&b.weight()))
        {
            *quietest = head;
        }
    }

    /// What the fading heads leave to the live one.
    fn share(&self) -> f32 {
        let fading: f32 = self.fading[..self.count].iter().map(Fading::weight).sum();
        (1.0 - fading).max(0.0)
    }

    /// The mix of every head, `input` being the newest frame.
    fn read(&mut self, history: &History, input: [f32; CHANNELS]) -> [f32; CHANNELS] {
        let mut at = 0;
        while at < self.count {
            self.fading[at].left -= 1;
            if self.fading[at].left == 0 {
                self.count -= 1;
                self.fading[at] = self.fading[self.count];
            } else {
                at += 1;
            }
        }
        let play = |delay: f64, mix: f32| {
            let wet = history.read(delay);
            if mix >= 1.0 {
                return wet;
            }
            std::array::from_fn(|channel| input[channel] + (wet[channel] - input[channel]) * mix)
        };
        let live = play(self.delay, self.mix);
        if self.count == 0 {
            return live;
        }
        let share = self.share();
        let mut out = live.map(|sample| sample * share);
        for head in &self.fading[..self.count] {
            let weight = head.weight();
            let old = play(head.delay, head.mix);
            for (out, old) in out.iter_mut().zip(old) {
                *out += old * weight;
            }
        }
        out
    }
}

/// `from` moved towards `to` by at most `step`, landing on it exactly.
fn approach(from: f32, to: f32, step: f32) -> f32 {
    if (to - from).abs() <= step {
        to
    } else {
        from + step.copysign(to - from)
    }
}

/// Change per frame that crosses the full range in `ms`.
fn slew(ms: f64, rate: f64) -> f32 {
    match ms_to_frames(ms, rate) {
        0 => f32::INFINITY,
        frames => (frames as f32).recip(),
    }
}

pub(super) struct Slackline {
    rate: f64,
    length: usize,
    trigger: usize,
    hold: usize,
    latch: bool,
    velocity_mix: bool,
    time_mix: f32,
    volume_mix: f32,
    crossfade_ms: f64,
    attack_ms: f64,
    release_ms: f64,
    /// Crossfade of a jump and of a switch, in frames.
    crossfade: usize,
    switch_fade: usize,
    /// Most the gain rises, falls or moves after a switch in one frame.
    rise: f32,
    fall: f32,
    switch_slew: f32,
    mix_slew: f32,
    held: HeldNotes,
    clock: CycleClock,
    time: Envelope,
    volume: Envelope,
    history: History,
    heads: Heads,
    gain: f32,
    /// Frames left in which the gain moves no faster than `switch_slew`.
    switching: usize,
    shared: Arc<Shared>,
}

impl Slackline {
    pub(super) fn new(shared: Arc<Shared>) -> Self {
        let mut slackline = Self {
            rate: DEFAULT_SAMPLE_RATE,
            length: LENGTH_DEFAULT,
            trigger: TRIGGER_BAR,
            hold: HOLD_FOLLOW,
            latch: false,
            velocity_mix: false,
            time_mix: MIX_DEFAULT as f32,
            volume_mix: MIX_DEFAULT as f32,
            crossfade_ms: CROSSFADE_DEFAULT,
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            crossfade: 0,
            switch_fade: 1,
            rise: 0.0,
            fall: 0.0,
            switch_slew: 0.0,
            mix_slew: 0.0,
            held: HeldNotes::default(),
            clock: CycleClock::default(),
            time: Envelope::new(Lane::Time, TIME_KEY_DEFAULT),
            volume: Envelope::new(Lane::Volume, VOLUME_KEY_DEFAULT),
            history: History::default(),
            heads: Heads::default(),
            gain: 1.0,
            switching: 0,
            shared,
        };
        slackline.update();
        slackline.settle();
        slackline
    }

    fn update(&mut self) {
        self.crossfade = ms_to_frames(self.crossfade_ms, self.rate);
        self.switch_fade = ms_to_frames(SWITCH_FADE_MS, self.rate).max(1);
        self.switch_slew = (self.switch_fade as f32).recip();
        self.rise = slew(self.attack_ms, self.rate);
        self.fall = slew(self.release_ms, self.rate);
        self.mix_slew = slew(MIX_SLEW_MS, self.rate);
    }

    fn retarget(&mut self) {
        for envelope in [&mut self.time, &mut self.volume] {
            envelope.retarget(&self.held, self.latch, self.velocity_mix);
        }
    }

    /// Puts every moving part where the parameters say, with no fades: at
    /// the start there is nothing to fade from.
    fn settle(&mut self) {
        self.retarget();
        for envelope in [&mut self.time, &mut self.volume] {
            envelope.refresh(&self.shared);
            envelope.switched = false;
        }
        self.heads = Heads {
            mix: self.time_mix * self.time.velocity,
            ..Heads::default()
        };
        self.gain = self.target(0.0);
        self.switching = 0;
    }

    /// The gain the volume envelope asks for at `phase`.
    fn target(&self, phase: f64) -> f32 {
        let depth = self.volume_mix * self.volume.velocity;
        1.0 - (1.0 - self.volume.curve.value(phase) as f32) * depth
    }

    fn note_on(&mut self, note: &NoteEvent) {
        self.held.press(note.key, note.velocity);
        for envelope in [&mut self.time, &mut self.volume] {
            if envelope.slot_of(note.key).is_none() {
                continue;
            }
            envelope.latched = Some((note.key, note.velocity));
            if self.hold == HOLD_RESTART {
                envelope.origin = self.clock.beat;
                envelope.switched = true;
            }
        }
    }

    /// The next gain, moving at most as fast as Attack and Release allow.
    fn next_gain(&mut self, phase: f64) -> f32 {
        let target = self.target(phase);
        let mut step = if target > self.gain {
            self.rise
        } else {
            self.fall
        };
        if std::mem::take(&mut self.volume.switched) {
            self.switching = self.switch_fade;
        }
        if self.switching > 0 {
            self.switching -= 1;
            step = step.min(self.switch_slew);
        }
        self.gain = approach(self.gain, target, step);
        self.gain
    }
}

/// A choice parameter's index.
fn index(value: f64, len: usize) -> usize {
    (value.max(0.0).round() as usize).min(len - 1)
}

/// `value` as the key that plays slot 1.
fn key(value: f64) -> u8 {
    value.round().clamp(KEY_RANGE.0, KEY_RANGE.1) as u8
}

impl Effect for Slackline {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.history
            .allocate((WINDOW_SECONDS * sample_rate).ceil() as usize);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.history.clear();
        self.clock = CycleClock::default();
        self.held.clear();
        for envelope in [&mut self.time, &mut self.volume] {
            envelope.latched = None;
            envelope.origin = 0.0;
        }
        self.settle();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        let share = |value: f64| value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32;
        let on = value >= 0.5;
        match id {
            TIME_SLOT => self.time.param_slot = index(value, SLOT_COUNT),
            VOLUME_SLOT => self.volume.param_slot = index(value, SLOT_COUNT),
            LENGTH => {
                self.length = index(value, LENGTHS.len());
                self.time.switched = true;
                self.volume.switched = true;
            }
            TRIGGER => self.trigger = index(value, TRIGGERS.len()),
            TIME_MIX => self.time_mix = share(value),
            VOLUME_MIX => {
                self.volume_mix = share(value);
                self.volume.switched = true;
            }
            CROSSFADE => {
                self.crossfade_ms = value.clamp(CROSSFADE_RANGE.0, CROSSFADE_RANGE.1);
            }
            ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            TIME_KEY => self.time.base_key = key(value),
            VOLUME_KEY => self.volume.base_key = key(value),
            HOLD => self.hold = index(value, HOLDS.len()),
            LATCH => self.latch = on,
            VELOCITY => self.velocity_mix = on,
            _ => return,
        }
        self.update();
        self.retarget();
    }

    fn accepts_notes(&self) -> bool {
        true
    }

    fn note(&mut self, kind: &EventKind) {
        match kind {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.held.release(note.key),
            EventKind::AllNotesOff => {
                self.held.clear();
                self.time.latched = None;
                self.volume.latched = None;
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
        self.clock.sync(transport, self.trigger == TRIGGER_FREE);
        self.time.refresh(&self.shared);
        self.volume.refresh(&self.shared);

        let tempo = positive_or(transport.tempo, FALLBACK_TEMPO);
        let beats_per_bar = f64::from(if transport.beats_per_bar > 0 {
            transport.beats_per_bar
        } else {
            FALLBACK_BEATS_PER_BAR
        });
        let frames_per_beat = self.rate * SECONDS_PER_MINUTE / tempo;
        let cycle_beats = LENGTHS[self.length].1 * beats_per_bar;
        let cycle_frames = cycle_beats * frames_per_beat;
        let furthest = cycle_frames.min(self.history.window() as f64);

        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let input = [finite(*left), finite(*right)];
            self.history.push(input);

            let phase = self.time.phase(self.clock.beat, cycle_beats);
            let behind = (1.0 - self.time.curve.value(phase)) * cycle_frames;
            let switch = std::mem::take(&mut self.time.switched).then_some(self.switch_fade);
            self.heads
                .advance(behind.clamp(0.0, furthest), switch, self.crossfade);
            let mix = self.time_mix * self.time.velocity;
            self.heads.mix = if switch.is_some() {
                mix
            } else {
                approach(self.heads.mix, mix, self.mix_slew)
            };

            let phase = self.volume.phase(self.clock.beat, cycle_beats);
            let gain = self.next_gain(phase);
            let out = self.heads.read(&self.history, input);
            [out_left[frame], out_right[frame]] = out.map(|sample| sample * gain);
            self.clock.beat += frames_per_beat.recip();
        }
        for envelope in [&self.time, &self.volume] {
            let phase = envelope.phase(self.clock.beat, cycle_beats);
            self.shared.set_play(envelope.lane, envelope.slot, phase);
        }
    }
}
