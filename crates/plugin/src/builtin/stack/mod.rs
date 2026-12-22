//! Stack: a polyphonic virtual-analog synth for leads, plucks and pads. Four
//! oscillators with a hyper-saw mode, ring, sync and FM pairs, two filters,
//! four envelopes, two LFOs, an eight-slot modulation matrix, a tempo-synced
//! arpeggiator, unison, glide and an effect rack built from the built-ins.

mod layout;
pub(super) use layout::layout;
mod arp;
mod config;
mod env;
mod filter;
mod fx;
mod params;
mod voice;

#[cfg(test)]
mod tests;

use super::dsp::DcBlocker;
use super::factory::BuiltinFactory;
use super::instrument::{
    DEFAULT_RATE, Voices, bend_semitones, defaults, descriptors, info, matches_note, output, set,
};
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor, TransportInfo};

pub use config::STACK_ID;
use config::*;
use params::*;
use voice::{Patch, Unison, Voice};

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(STACK_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Stack::new()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VoiceMode {
    Poly,
    Mono,
    Legato,
}

impl VoiceMode {
    fn from_choice(choice: f64) -> Self {
        match choice as usize {
            1 => Self::Mono,
            2 => Self::Legato,
            _ => Self::Poly,
        }
    }
}

/// Keys held in mono modes, most recent last, so releasing one falls back.
struct HeldNotes {
    notes: [Option<NoteEvent>; ARP_MAX_HELD],
    len: usize,
}

impl Default for HeldNotes {
    fn default() -> Self {
        Self {
            notes: [None; ARP_MAX_HELD],
            len: 0,
        }
    }
}

impl HeldNotes {
    fn push(&mut self, note: NoteEvent) {
        self.remove(note);
        if self.len == self.notes.len() {
            self.notes.copy_within(1.., 0);
            self.len -= 1;
        }
        self.notes[self.len] = Some(note);
        self.len += 1;
    }

    fn remove(&mut self, note: NoteEvent) {
        let mut write = 0;
        for index in 0..self.len {
            let held = self.notes[index];
            if held.is_some_and(|held| !matches_note(held, note)) {
                self.notes[write] = held;
                write += 1;
            }
        }
        self.len = write;
    }

    fn last(&self) -> Option<NoteEvent> {
        self.len.checked_sub(1).and_then(|index| self.notes[index])
    }
}

/// Voice allocation, mono note memory and the musical clock.
struct Engine {
    rate: f64,
    voices: Voices<Voice>,
    held: HeldNotes,
    last_key: Option<f64>,
    /// Pitch bend in semitones.
    bend: f64,
    /// Song position in beats at the next frame to render.
    beats: f64,
    beats_per_frame: f64,
    playing: bool,
    /// Free-running LFO phases in cycles.
    lfo_phase: [f64; LFOS],
    notes_started: u32,
}

impl Engine {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            voices: Voices::default(),
            held: HeldNotes::default(),
            last_key: None,
            bend: 0.0,
            beats: 0.0,
            beats_per_frame: FALLBACK_TEMPO / SECONDS_PER_MINUTE / DEFAULT_RATE,
            playing: false,
            lfo_phase: [0.0; LFOS],
            notes_started: 0,
        }
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
        self.held.len = 0;
        self.last_key = None;
        self.bend = 0.0;
        self.lfo_phase = [0.0; LFOS];
    }

    fn unison(params: &[f64; COUNT]) -> usize {
        (params[UNISON] as usize).clamp(1, MAX_UNISON)
    }

    /// Detune, pan and level of unison copy `index` of `count`. The unison
    /// mix trades the centre copies against the outer ones; at its default
    /// every copy plays at full level.
    fn unison_offset(params: &[f64; COUNT], index: usize, count: usize) -> Unison {
        if count < 2 {
            return Unison {
                detune: 0.0,
                pan: 0.0,
                gain: 1.0,
            };
        }
        let position = 2.0 * index as f64 / (count - 1) as f64 - 1.0;
        let middle = (count - 1) as f64 / 2.0;
        let centre = (index as f64 - middle).abs() < 1.0;
        let mix = params[UNISON_MIX];
        Unison {
            detune: position * params[UNISON_DETUNE] / CENTS,
            pan: position * params[UNISON_WIDTH],
            gain: if centre {
                (2.0 * (1.0 - mix)).min(1.0)
            } else {
                (2.0 * mix).min(1.0)
            },
        }
    }

    fn seed(&mut self, note: NoteEvent) -> u32 {
        self.notes_started = self.notes_started.wrapping_add(1);
        u32::from(note.key) ^ self.notes_started.wrapping_mul(NOTE_SEED_HASH)
    }

    fn note_on(&mut self, note: NoteEvent, params: &[f64; COUNT]) {
        let key = note.pitch();
        let glides = params[GLIDE] > 0.0;
        let count = Self::unison(params);
        let random_phase = params[RANDOM_PHASE] >= 0.5;
        let mode = VoiceMode::from_choice(params[VOICE_MODE]);
        if mode == VoiceMode::Poly {
            let from = if glides {
                self.last_key.unwrap_or(key)
            } else {
                key
            };
            for index in 0..count {
                let unison = Self::unison_offset(params, index, count);
                let seed = self.seed(note);
                self.voices.start(note, POLYPHONY).data.start(
                    note,
                    from,
                    unison,
                    seed,
                    random_phase,
                );
            }
        } else {
            self.held.push(note);
            let seed = self.seed(note);
            for index in 0..count {
                let unison = Self::unison_offset(params, index, count);
                let slot = &mut self.voices.slots[index];
                let connected = slot.data.active() && slot.note.is_some() && !slot.amp.released();
                if connected {
                    slot.data.retarget(note, glides, mode == VoiceMode::Mono);
                } else {
                    let from = if glides {
                        self.last_key.unwrap_or(key)
                    } else {
                        key
                    };
                    slot.data.start(
                        note,
                        from,
                        unison,
                        seed.wrapping_add(index as u32),
                        random_phase,
                    );
                }
                if mode == VoiceMode::Mono || !connected {
                    slot.amp.trigger();
                }
                slot.note = Some(note);
            }
        }
        self.last_key = Some(key);
    }

    fn note_off(&mut self, note: NoteEvent, params: &[f64; COUNT]) {
        if VoiceMode::from_choice(params[VOICE_MODE]) == VoiceMode::Poly {
            self.voices.release(Some(note));
            return;
        }
        self.held.remove(note);
        let sounding = self.voices.slots[0]
            .note
            .is_some_and(|start| matches_note(start, note));
        if sounding {
            if let Some(next) = self.held.last() {
                self.held.remove(next);
                self.note_on(next, params);
            } else {
                self.voices.release(Some(note));
            }
        }
    }

    fn all_notes_off(&mut self) {
        self.held.len = 0;
        self.last_key = None;
        self.voices.release(None);
    }

    /// Renders every voice into `left` and `right` (added, not overwritten).
    fn render(
        &mut self,
        patch: &mut Patch,
        params: &[f64; COUNT],
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let frames = left.len();
        for lfo in 0..LFOS {
            let base = LFO + lfo * LFO_LEN;
            let beats = LFO_SYNC_BEATS
                .get(params[base + LFO_SYNC_CHOICE] as usize)
                .copied()
                .unwrap_or(0.0);
            let free = params[base + LFO_RATE] / self.rate;
            patch.lfo.wave[lfo] = params[base + LFO_WAVE] as usize;
            if beats > 0.0 {
                patch.lfo.phase[lfo] = self.beats / beats + params[base + LFO_PHASE];
                patch.lfo.step[lfo] = self.beats_per_frame / beats;
            } else {
                patch.lfo.phase[lfo] = self.lfo_phase[lfo] + params[base + LFO_PHASE];
                patch.lfo.step[lfo] = free;
            }
            self.lfo_phase[lfo] += free * frames as f64;
        }
        self.beats += self.beats_per_frame * frames as f64;
        patch.bend = self.bend;
        for slot in &mut self.voices.slots {
            if slot.note.is_none() || !slot.amp.active() {
                continue;
            }
            if slot.amp.released() {
                slot.data.release();
            }
            if !slot.data.render(patch, left, right) {
                *slot = Default::default();
            }
        }
    }
}

/// Takes the DC out of one saturated sample. Once input and output are both
/// under -120 dBFS the blocker's tail ends in exact zeros instead of
/// decaying forever, so the effects after it never see a denormal tail.
fn block_dc(dc: &mut DcBlocker, sample: f32) -> f32 {
    let blocked = dc.process(sample);
    if sample.abs() < DC_TAIL_FLOOR && blocked.abs() < DC_TAIL_FLOOR {
        dc.reset();
        return 0.0;
    }
    blocked.clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT)
}

struct Stack {
    params: [f64; COUNT],
    engine: Engine,
    arp: arp::Arp,
    rack: fx::Rack,
    transport: TransportInfo,
    /// Takes out the DC that the voice filters and the output saturation add
    /// to uneven waves, such as a saw through a resonant low pass. It runs
    /// last, after the effect rack, so nothing after it can add more.
    dc: [DcBlocker; CHANNELS],
}

impl Stack {
    fn new() -> Self {
        let mut stack = Self {
            params: defaults(&SPECS),
            engine: Engine::new(),
            arp: arp::Arp::default(),
            rack: fx::Rack::new(),
            transport: TransportInfo::default(),
            dc: [DcBlocker::new(); CHANNELS],
        };
        for dc in &mut stack.dc {
            dc.set_rate(DEFAULT_RATE);
        }
        for (index, value) in defaults(&SPECS).into_iter().enumerate() {
            stack.rack.set_param(index, value);
        }
        stack
    }

    fn arp_on(&self) -> bool {
        self.params[ARP_ON] >= 0.5
    }

    fn arp_settings(&self) -> arp::Settings {
        arp::Settings {
            mode: arp::Mode::from_choice(self.params[ARP_MODE]),
            step: ARP_RATE_BEATS
                .get(self.params[ARP_RATE] as usize)
                .copied()
                .unwrap_or(ARP_RATE_BEATS[0]),
            octaves: self.params[ARP_OCTAVES] as usize,
            gate: self.params[ARP_GATE],
            swing: self.params[ARP_SWING],
        }
    }

    fn release_arp(&mut self) {
        let ended = self.arp.clear();
        for note in &ended.notes[..ended.len] {
            self.engine.note_off(*note, &self.params);
        }
    }
}

impl Segmented for Stack {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) if self.arp_on() => self.arp.press(note, self.engine.playing),
            EventKind::NoteOn(note) => self.engine.note_on(note, &self.params),
            EventKind::NoteOff(note) if self.arp_on() => self.arp.lift(note.key),
            EventKind::NoteOff(note) => self.engine.note_off(note, &self.params),
            EventKind::AllNotesOff => {
                self.release_arp();
                self.engine.all_notes_off();
            }
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.engine.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let mut patch = Patch::new(&self.params, self.engine.rate);
        let frames = left.len();
        let arp_on = self.arp_on();
        let settings = self.arp_settings();
        let mut done = 0;
        while done < frames {
            let poll = if arp_on {
                self.arp.poll(&settings, self.engine.beats_per_frame)
            } else {
                arp::Poll::Idle
            };
            let count = match poll {
                arp::Poll::Release => {
                    let ended = self.arp.release();
                    for note in &ended.notes[..ended.len] {
                        self.engine.note_off(*note, &self.params);
                    }
                    continue;
                }
                arp::Poll::Fire => {
                    let (ended, started) = self.arp.fire(&settings);
                    for note in &ended.notes[..ended.len] {
                        self.engine.note_off(*note, &self.params);
                    }
                    for note in &started.notes[..started.len] {
                        self.engine.note_on(*note, &self.params);
                    }
                    continue;
                }
                arp::Poll::Wait(wait) => wait.min(frames - done),
                arp::Poll::Idle => frames - done,
            };
            let end = done + count;
            self.engine.render(
                &mut patch,
                &self.params,
                &mut left[done..end],
                &mut right[done..end],
            );
            if arp_on {
                self.arp.advance(self.engine.beats_per_frame * count as f64);
            }
            done = end;
        }
        let [dc_left, dc_right] = &mut self.dc;
        for (channel, dc) in [(left, dc_left), (right, dc_right)] {
            for sample in channel.iter_mut() {
                *sample = block_dc(dc, output(f64::from(*sample)));
            }
        }
    }
}

impl Processor for Stack {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.engine.rate = f64::from(setup.sample_rate.max(1));
        for dc in &mut self.dc {
            dc.set_rate(self.engine.rate);
        }
        self.rack.prepare(setup);
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.arp.clear();
        self.rack.reset();
        for dc in &mut self.dc {
            dc.reset();
        }
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let tempo = if block.transport.tempo > 0.0 {
            block.transport.tempo
        } else {
            FALLBACK_TEMPO
        };
        self.engine.beats_per_frame = tempo / SECONDS_PER_MINUTE / self.engine.rate;
        let was_playing = self.transport.playing;
        self.transport = block.transport;
        // Keys held when the transport stops were the song's, or live keys
        // the host releases on stop. Should a note off go missing, the arp
        // must not keep looping on its own while stopped.
        if was_playing && !block.transport.playing {
            self.release_arp();
        }
        self.engine.playing = block.transport.playing && block.transport.tempo > 0.0;
        if self.engine.playing {
            self.engine.beats = block.transport.position_beats;
            self.arp.sync(block.transport.position_beats);
        }
        segments::run(self, block);
        self.rack.process(&mut block.outputs, block.transport);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let index = id.0 as usize;
        let before = (
            self.params[ARP_ON],
            self.params[VOICE_MODE],
            self.params[UNISON],
        );
        set(&SPECS, &mut self.params, id, value);
        if index < COUNT {
            self.rack.set_param(index, self.params[index]);
        }
        let after = (
            self.params[ARP_ON],
            self.params[VOICE_MODE],
            self.params[UNISON],
        );
        if before != after {
            self.release_arp();
            self.engine.all_notes_off();
        }
    }
}
