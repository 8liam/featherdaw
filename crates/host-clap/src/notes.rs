//! Turns studio note events into CLAP input events, in the CLAP note dialect
//! or as raw MIDI. Lives apart from the processor so it can be tested without
//! a plugin.

use clack_host::events::event_types::{
    MidiEvent, NoteExpressionEvent, NoteExpressionType, NoteOffEvent, NoteOnEvent,
};
use clack_host::events::{Match, UnknownEvent};
use clack_host::prelude::*;
use studio_plugin::config::{CENTS_PER_SEMITONE, MIDI_PITCH_BEND, PITCH_BEND_RANGE_SEMITONES};
use studio_plugin::{
    ExpressionKind, NoteEvent, NoteExpressionEvent as ExpressionEvent, pitch_bend_to_midi,
};

use crate::config::{
    MIDI_ALL_NOTES_OFF, MIDI_CHANNELS, MIDI_CONTROL_CHANGE, MIDI_DATA_MAX, MIDI_KEYS,
    MIDI_NOTE_OFF, MIDI_NOTE_ON, NOTE_PORT,
};

/// How notes reach the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoteDialect {
    /// The plugin has no note input.
    None,
    /// CLAP note events.
    Clap,
    /// Raw MIDI 1.0 bytes.
    Midi,
}

/// The input events of one block, with a fixed limit so the buffer never
/// grows on the audio thread.
pub(crate) struct InputEvents {
    buffer: EventBuffer,
    limit: usize,
}

impl InputEvents {
    pub(crate) fn with_limit(limit: usize) -> Self {
        Self {
            buffer: EventBuffer::with_capacity(limit),
            limit,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Adds an event, dropping it when the block is full. Every event the
    /// host sends is smaller than the size `with_capacity` reserves for, so
    /// the buffer never allocates.
    pub(crate) fn push<E: AsRef<UnknownEvent>>(&mut self, event: &E) {
        if (self.buffer.len() as usize) < self.limit {
            self.buffer.push(event);
        }
    }

    pub(crate) fn buffer(&self) -> &EventBuffer {
        &self.buffer
    }
}

/// Note state carried between blocks: the current pitch bend, and the fine
/// pitch and own bend of every held note, which CLAP needs to keep notes
/// detuned when the bend moves.
pub(crate) struct NoteSender {
    dialect: NoteDialect,
    /// Current pitch bend in semitones, applied to new notes in the CLAP dialect.
    bend: f64,
    /// Fine pitch in semitones of each held note, by channel and key.
    fine: [[f64; MIDI_KEYS]; MIDI_CHANNELS],
    /// Bend of each held note alone in semitones, by channel and key.
    note_bend: [[f64; MIDI_KEYS]; MIDI_CHANNELS],
}

/// Where the state of a note is kept.
fn place(channel: u8, key: u8) -> (usize, usize) {
    (
        usize::from(channel) % MIDI_CHANNELS,
        usize::from(key) % MIDI_KEYS,
    )
}

impl NoteSender {
    pub(crate) fn new(dialect: NoteDialect) -> Self {
        Self {
            dialect,
            bend: 0.0,
            fine: [[0.0; MIDI_KEYS]; MIDI_CHANNELS],
            note_bend: [[0.0; MIDI_KEYS]; MIDI_CHANNELS],
        }
    }

    /// A note on or off. In the CLAP dialect a note on with a bend or a fine
    /// pitch is followed by a tuning expression in semitones; a note with
    /// neither sends the note event alone. MIDI gets the plain key.
    pub(crate) fn note(
        &mut self,
        events: &mut InputEvents,
        offset: u32,
        note: NoteEvent,
        on: bool,
    ) {
        match self.dialect {
            NoteDialect::None => {}
            NoteDialect::Clap => {
                let note_id = note.note_id.map_or(Match::All, Match::Specific);
                let pckn = Pckn::new(
                    NOTE_PORT,
                    u16::from(note.channel),
                    u16::from(note.key),
                    note_id,
                );
                let velocity = f64::from(note.velocity);
                let fine = if on {
                    f64::from(note.fine_pitch) / CENTS_PER_SEMITONE
                } else {
                    0.0
                };
                let (channel, key) = place(note.channel, note.key);
                self.fine[channel][key] = fine;
                self.note_bend[channel][key] = 0.0;
                if on {
                    events.push(&NoteOnEvent::new(offset, pckn, velocity));
                    let tuning = self.bend + fine;
                    if tuning != 0.0 {
                        let kind = NoteExpressionType::Tuning;
                        events.push(&NoteExpressionEvent::new(offset, pckn, kind, tuning));
                    }
                } else {
                    events.push(&NoteOffEvent::new(offset, pckn, velocity));
                }
            }
            NoteDialect::Midi => {
                let status = if on { MIDI_NOTE_ON } else { MIDI_NOTE_OFF };
                let velocity = (note.velocity.clamp(0.0, 1.0) * MIDI_DATA_MAX).round() as u8;
                let data = [status | (note.channel & 0x0F), note.key & 0x7F, velocity];
                events.push(&MidiEvent::new(offset, NOTE_PORT, data));
            }
        }
    }

    /// MIDI pitch bend, or in the CLAP dialect a tuning expression on every
    /// sounding note of the channel and on notes started later. Held notes
    /// with a fine pitch then get their own tuning, bend plus fine pitch, so
    /// the bend does not undo their detune.
    pub(crate) fn pitch_bend(
        &mut self,
        events: &mut InputEvents,
        offset: u32,
        channel: u8,
        value: f32,
    ) {
        self.bend = f64::from(value) * PITCH_BEND_RANGE_SEMITONES;
        match self.dialect {
            NoteDialect::None => {}
            NoteDialect::Clap => {
                let pckn = Pckn::new(NOTE_PORT, u16::from(channel), Match::All, Match::All);
                let tuning = NoteExpressionType::Tuning;
                events.push(&NoteExpressionEvent::new(offset, pckn, tuning, self.bend));
                let index = usize::from(channel) % MIDI_CHANNELS;
                let held = self.fine[index].iter().zip(&self.note_bend[index]);
                for (key, fine) in held.map(|(fine, bend)| fine + bend).enumerate() {
                    if fine != 0.0 {
                        let pckn = Pckn::new(NOTE_PORT, u16::from(channel), key as u16, Match::All);
                        let value = self.bend + fine;
                        events.push(&NoteExpressionEvent::new(offset, pckn, tuning, value));
                    }
                }
            }
            NoteDialect::Midi => {
                let [lsb, msb] = pitch_bend_to_midi(value);
                let data = [MIDI_PITCH_BEND | (channel & 0x0F), lsb, msb];
                events.push(&MidiEvent::new(offset, NOTE_PORT, data));
            }
        }
    }

    /// Expression of one note: its tuning on top of the bend and its fine
    /// pitch, its pressure or its brightness. Raw MIDI cannot single out a
    /// note of a channel, so it gets nothing.
    pub(crate) fn expression(
        &mut self,
        events: &mut InputEvents,
        offset: u32,
        event: ExpressionEvent,
    ) {
        if self.dialect != NoteDialect::Clap {
            return;
        }
        let note_id = event.note_id.map_or(Match::All, Match::Specific);
        let pckn = Pckn::new(
            NOTE_PORT,
            u16::from(event.channel),
            u16::from(event.key),
            note_id,
        );
        let value = f64::from(event.value);
        let (kind, value) = match event.kind {
            ExpressionKind::Bend => {
                let (channel, key) = place(event.channel, event.key);
                self.note_bend[channel][key] = value;
                let tuning = self.bend + self.fine[channel][key] + value;
                (NoteExpressionType::Tuning, tuning)
            }
            ExpressionKind::Pressure => (NoteExpressionType::Pressure, value),
            ExpressionKind::Timbre => (NoteExpressionType::Brightness, value),
        };
        events.push(&NoteExpressionEvent::new(offset, pckn, kind, value));
    }

    pub(crate) fn all_notes_off(&mut self, events: &mut InputEvents, offset: u32) {
        self.fine = [[0.0; MIDI_KEYS]; MIDI_CHANNELS];
        self.note_bend = [[0.0; MIDI_KEYS]; MIDI_CHANNELS];
        match self.dialect {
            NoteDialect::None => {}
            NoteDialect::Clap => {
                let pckn = Pckn::new(NOTE_PORT, Match::All, Match::All, Match::All);
                events.push(&NoteOffEvent::new(offset, pckn, 0.0));
            }
            NoteDialect::Midi => {
                let data = [MIDI_CONTROL_CHANGE, MIDI_ALL_NOTES_OFF, 0];
                events.push(&MidiEvent::new(offset, NOTE_PORT, data));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFSET: u32 = 7;
    const KEY: u8 = 60;
    const CHANNEL: u8 = 2;
    const NOTE_ID: u32 = 9;

    fn note(fine_pitch: f32) -> NoteEvent {
        NoteEvent {
            key: KEY,
            velocity: 0.5,
            channel: CHANNEL,
            note_id: Some(NOTE_ID),
            glide: Default::default(),
            fine_pitch,
        }
    }

    fn pckn() -> Pckn {
        Pckn::new(
            NOTE_PORT,
            u16::from(CHANNEL),
            u16::from(KEY),
            Match::Specific(NOTE_ID),
        )
    }

    fn note_on(dialect: NoteDialect, fine_pitch: f32) -> InputEvents {
        let mut events = InputEvents::with_limit(16);
        NoteSender::new(dialect).note(&mut events, OFFSET, note(fine_pitch), true);
        events
    }

    fn expression(events: &InputEvents, index: u32) -> Option<NoteExpressionEvent> {
        events
            .buffer()
            .get(index)
            .and_then(|event| event.as_event::<NoteExpressionEvent>())
            .copied()
    }

    #[test]
    fn a_note_without_fine_pitch_sends_the_note_on_alone() {
        let events = note_on(NoteDialect::Clap, 0.0);
        assert_eq!(events.buffer().len(), 1);
        let on = events
            .buffer()
            .get(0)
            .and_then(|e| e.as_event::<NoteOnEvent>());
        assert!(on == Some(&NoteOnEvent::new(OFFSET, pckn(), 0.5)));
    }

    #[test]
    fn fine_pitch_follows_the_note_on_as_a_tuning_in_semitones() {
        let events = note_on(NoteDialect::Clap, 50.0);
        assert_eq!(events.buffer().len(), 2);
        let on = events
            .buffer()
            .get(0)
            .and_then(|e| e.as_event::<NoteOnEvent>());
        assert!(on == Some(&NoteOnEvent::new(OFFSET, pckn(), 0.5)));
        let tuning = NoteExpressionEvent::new(OFFSET, pckn(), NoteExpressionType::Tuning, 0.5);
        assert!(expression(&events, 1) == Some(tuning));
    }

    #[test]
    fn midi_gets_the_plain_key_whatever_the_fine_pitch() {
        for fine_pitch in [0.0, 50.0] {
            let events = note_on(NoteDialect::Midi, fine_pitch);
            assert_eq!(events.buffer().len(), 1);
            let midi = events
                .buffer()
                .get(0)
                .and_then(|e| e.as_event::<MidiEvent>());
            let expected = MidiEvent::new(OFFSET, NOTE_PORT, [MIDI_NOTE_ON | CHANNEL, KEY, 64]);
            assert!(midi == Some(&expected));
        }
    }

    #[test]
    fn a_bend_keeps_held_notes_detuned() {
        let mut events = InputEvents::with_limit(16);
        let mut sender = NoteSender::new(NoteDialect::Clap);
        sender.note(&mut events, 0, note(50.0), true);
        events.clear();
        sender.pitch_bend(&mut events, OFFSET, CHANNEL, 0.5);
        let bend = 0.5 * PITCH_BEND_RANGE_SEMITONES;
        assert_eq!(events.buffer().len(), 2);
        let tuning = NoteExpressionType::Tuning;
        let channel = Pckn::new(NOTE_PORT, u16::from(CHANNEL), Match::All, Match::All);
        let all = NoteExpressionEvent::new(OFFSET, channel, tuning, bend);
        assert!(expression(&events, 0) == Some(all));
        let held = Pckn::new(NOTE_PORT, u16::from(CHANNEL), u16::from(KEY), Match::All);
        let detuned = NoteExpressionEvent::new(OFFSET, held, tuning, bend + 0.5);
        assert!(expression(&events, 1) == Some(detuned));

        sender.note(&mut events, 0, note(0.0), false);
        events.clear();
        sender.pitch_bend(&mut events, OFFSET, CHANNEL, 0.0);
        assert_eq!(events.buffer().len(), 1, "a released note gets no tuning");
    }

    #[test]
    fn each_note_gets_its_own_bend_on_top_of_the_channel_bend() {
        let mut events = InputEvents::with_limit(8);
        let mut sender = NoteSender::new(NoteDialect::Clap);
        sender.note(&mut events, OFFSET, note(50.0), true);
        events.clear();
        let event = |kind, value| ExpressionEvent {
            key: KEY,
            channel: CHANNEL,
            note_id: Some(NOTE_ID),
            kind,
            value,
        };
        sender.expression(&mut events, OFFSET, event(ExpressionKind::Bend, 3.0));
        sender.expression(&mut events, OFFSET, event(ExpressionKind::Pressure, 0.25));
        sender.expression(&mut events, OFFSET, event(ExpressionKind::Timbre, 0.75));
        for (index, (kind, value)) in [
            (NoteExpressionType::Tuning, 3.5),
            (NoteExpressionType::Pressure, 0.25),
            (NoteExpressionType::Brightness, 0.75),
        ]
        .into_iter()
        .enumerate()
        {
            let expected = NoteExpressionEvent::new(OFFSET, pckn(), kind, value);
            assert_eq!(expression(&events, index as u32), Some(expected));
        }
        // A wheel move keeps the note's own bend.
        events.clear();
        sender.pitch_bend(&mut events, OFFSET, CHANNEL, 0.5);
        let held = expression(&events, 1).unwrap();
        assert_eq!(held.value(), 0.5 * PITCH_BEND_RANGE_SEMITONES + 3.5);
    }

    #[test]
    fn raw_midi_plugins_get_no_note_expression() {
        let mut events = InputEvents::with_limit(8);
        let mut sender = NoteSender::new(NoteDialect::Midi);
        let event = ExpressionEvent {
            key: KEY,
            channel: CHANNEL,
            note_id: Some(NOTE_ID),
            kind: ExpressionKind::Bend,
            value: 1.0,
        };
        sender.expression(&mut events, OFFSET, event);
        assert_eq!(events.buffer().len(), 0);
    }
}
