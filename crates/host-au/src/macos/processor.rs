//! The audio-thread half of an Audio Unit instance.

use std::sync::Arc;

use studio_plugin::config::MIDI_PITCH_BEND;
use studio_plugin::{
    EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor, pitch_bend_to_midi,
};

use super::config::{
    MIDI_ALL_NOTES_OFF, MIDI_CONTROL_CHANGE, MIDI_DATA_MAX, MIDI_NOTE_OFF, MIDI_NOTE_ON,
};
use super::ffi::{RenderInput, Unit};

/// Renders blocks through an Audio Unit.
pub(crate) struct AuProcessor {
    unit: Arc<Unit>,
    /// Effects only. Boxed so its address stays fixed for the callback.
    input: Option<Box<RenderInput>>,
    notes: bool,
    latency: u32,
    setup: ProcessSetup,
    sample_time: f64,
}

impl AuProcessor {
    pub(crate) fn new(
        unit: Arc<Unit>,
        input: Option<Box<RenderInput>>,
        notes: bool,
        latency: u32,
        setup: ProcessSetup,
    ) -> Self {
        Self {
            unit,
            input,
            notes,
            latency,
            setup,
            sample_time: 0.0,
        }
    }

    /// Sends the plain key. The note's fine pitch is dropped: MIDI 1.0 can
    /// detune one note only by a pitch bend on its own channel, which needs
    /// the unit in MPE mode, and the host cannot tell whether it is.
    fn note(&self, note: NoteEvent, on: bool, offset: u32) {
        if !self.notes {
            return;
        }
        let status = if on { MIDI_NOTE_ON } else { MIDI_NOTE_OFF };
        let velocity = (note.velocity.clamp(0.0, 1.0) * MIDI_DATA_MAX).round() as u32;
        self.unit.midi(
            status | u32::from(note.channel & 0x0F),
            u32::from(note.key & 0x7F),
            velocity,
            offset,
        );
    }
}

impl Processor for AuProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) {
        if *setup != self.setup {
            tracing::warn!(?setup, "an Audio Unit was initialized for another setup");
        }
    }

    fn reset(&mut self) {
        self.unit.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.frames.min(self.setup.max_block_frames);
        self.unit.clock().update(&block.transport);
        if let Some(input) = self.input.as_mut() {
            input.fill(block.inputs, frames);
        }
        for event in block.events {
            match event.kind {
                EventKind::Param { id, value } => {
                    self.unit.set_parameter(id.0, value as f32, event.offset);
                }
                EventKind::NoteOn(note) => self.note(note, true, event.offset),
                EventKind::NoteOff(note) => self.note(note, false, event.offset),
                // MIDI cannot bend one note of a channel.
                EventKind::NoteExpression(_) => {}
                EventKind::PitchBend { channel, value } => {
                    if self.notes {
                        let [lsb, msb] = pitch_bend_to_midi(value);
                        self.unit.midi(
                            u32::from(MIDI_PITCH_BEND | (channel & 0x0F)),
                            u32::from(lsb),
                            u32::from(msb),
                            event.offset,
                        );
                    }
                }
                EventKind::AllNotesOff => {
                    if self.notes {
                        self.unit
                            .midi(MIDI_CONTROL_CHANGE, MIDI_ALL_NOTES_OFF, 0, event.offset);
                    }
                }
            }
        }
        let [left, right] = &mut block.outputs;
        let outputs = [&mut left[..frames], &mut right[..frames]];
        if self.unit.render(outputs, frames, self.sample_time).is_err() {
            for output in &mut block.outputs {
                output[..frames].fill(0.0);
            }
        }
        self.sample_time += frames as f64;
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        self.unit.set_parameter(id.0, value as f32, 0);
    }

    fn latency(&self) -> u32 {
        self.latency
    }

    fn realtime_safe(&self) -> bool {
        false
    }
}

impl Drop for AuProcessor {
    fn drop(&mut self) {
        if self.input.is_some() {
            // The controller may keep the unit open: stop it reading our input.
            self.unit.clear_render_input();
        }
    }
}
