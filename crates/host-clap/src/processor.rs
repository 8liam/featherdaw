//! The audio-thread half of a CLAP instance.

use std::sync::Arc;

use clack_host::events::event_types::{
    MidiEvent, NoteOffEvent, NoteOnEvent, ParamValueEvent, TransportEvent, TransportFlags,
};
use clack_host::events::spaces::CoreEventSpace;
use clack_host::events::{EventFlags, Match};
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, SecondsTime};
use studio_host_common::ParamSender;
use studio_plugin::config::CHANNELS;
use studio_plugin::{
    Event, EventKind, NoteEvent, ParamChange, ParamChangeKind, ParamId, ProcessBlock, ProcessSetup,
    Processor, TransportInfo,
};

use crate::config::{
    EVENT_CAPACITY, MIDI_ALL_NOTES_OFF, MIDI_CONTROL_CHANGE, MIDI_DATA_MAX, MIDI_NOTE_OFF,
    MIDI_NOTE_ON, NOTE_PORT, TIME_SIGNATURE_DENOMINATOR,
};
use crate::host::ClapHost;
use crate::shared::Teardown;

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

/// Fixed facts about the activated plugin.
pub(crate) struct Layout {
    /// Channels of every input port, in port order.
    pub(crate) inputs: Vec<u32>,
    /// Channels of every output port, in port order.
    pub(crate) outputs: Vec<u32>,
    pub(crate) notes: NoteDialect,
    pub(crate) latency: u32,
    pub(crate) setup: ProcessSetup,
}

/// Renders blocks through the plugin.
pub(crate) struct ClapProcessor {
    audio: Option<PluginAudioProcessor<ClapHost>>,
    teardown: Arc<Teardown>,
    layout: Layout,
    input_buffers: Vec<Vec<f32>>,
    output_buffers: Vec<Vec<f32>>,
    input_ports: AudioPorts,
    output_ports: AudioPorts,
    events_in: EventBuffer,
    events_out: EventBuffer,
    pending: Vec<(ParamId, f64)>,
    sender: ParamSender,
    steady_time: u64,
}

impl ClapProcessor {
    pub(crate) fn new(
        audio: StoppedPluginAudioProcessor<ClapHost>,
        teardown: Arc<Teardown>,
        layout: Layout,
        initial: Vec<(ParamId, f64)>,
        sender: ParamSender,
    ) -> Self {
        let frames = layout.setup.max_block_frames;
        let buffers = |ports: &[u32]| -> Vec<Vec<f32>> {
            ports
                .iter()
                .map(|&channels| vec![0.0; frames * channels as usize])
                .collect()
        };
        let channels = |ports: &[u32]| ports.iter().sum::<u32>() as usize;
        let mut pending = Vec::with_capacity(EVENT_CAPACITY);
        pending.extend(initial);
        Self {
            audio: Some(PluginAudioProcessor::Stopped(audio)),
            teardown,
            input_buffers: buffers(&layout.inputs),
            output_buffers: buffers(&layout.outputs),
            input_ports: AudioPorts::with_capacity(channels(&layout.inputs), layout.inputs.len()),
            output_ports: AudioPorts::with_capacity(
                channels(&layout.outputs),
                layout.outputs.len(),
            ),
            events_in: EventBuffer::with_capacity(EVENT_CAPACITY),
            events_out: EventBuffer::with_capacity(EVENT_CAPACITY),
            pending,
            sender,
            steady_time: 0,
            layout,
        }
    }

    fn queue_events(&mut self, events: &[Event]) {
        self.events_in.clear();
        for (id, value) in self.pending.drain(..) {
            self.events_in.push(&param_event(0, id, value));
        }
        for event in events {
            match event.kind {
                EventKind::Param { id, value } => {
                    self.events_in.push(&param_event(event.offset, id, value));
                }
                EventKind::NoteOn(note) => self.push_note(event.offset, note, true),
                EventKind::NoteOff(note) => self.push_note(event.offset, note, false),
                EventKind::AllNotesOff => self.push_all_notes_off(event.offset),
            }
        }
    }

    fn push_note(&mut self, offset: u32, note: NoteEvent, on: bool) {
        match self.layout.notes {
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
                if on {
                    self.events_in
                        .push(&NoteOnEvent::new(offset, pckn, velocity));
                } else {
                    self.events_in
                        .push(&NoteOffEvent::new(offset, pckn, velocity));
                }
            }
            NoteDialect::Midi => {
                let status = if on { MIDI_NOTE_ON } else { MIDI_NOTE_OFF };
                let velocity = (note.velocity.clamp(0.0, 1.0) * MIDI_DATA_MAX).round() as u8;
                let data = [status | (note.channel & 0x0F), note.key & 0x7F, velocity];
                self.events_in
                    .push(&MidiEvent::new(offset, NOTE_PORT, data));
            }
        }
    }

    fn push_all_notes_off(&mut self, offset: u32) {
        match self.layout.notes {
            NoteDialect::None => {}
            NoteDialect::Clap => {
                let pckn = Pckn::new(NOTE_PORT, Match::All, Match::All, Match::All);
                self.events_in.push(&NoteOffEvent::new(offset, pckn, 0.0));
            }
            NoteDialect::Midi => {
                let data = [MIDI_CONTROL_CHANGE, MIDI_ALL_NOTES_OFF, 0];
                self.events_in
                    .push(&MidiEvent::new(offset, NOTE_PORT, data));
            }
        }
    }

    fn report_output_events(&mut self) {
        for event in self.events_out.iter() {
            let change = match event.as_core_event() {
                Some(CoreEventSpace::ParamValue(event)) => event.param_id().map(|id| ParamChange {
                    id: ParamId(id.get()),
                    value: event.value(),
                    kind: ParamChangeKind::Value,
                }),
                Some(CoreEventSpace::ParamGestureBegin(event)) => {
                    event.param_id().map(|id| ParamChange {
                        id: ParamId(id.get()),
                        value: f64::NAN,
                        kind: ParamChangeKind::Begin,
                    })
                }
                Some(CoreEventSpace::ParamGestureEnd(event)) => {
                    event.param_id().map(|id| ParamChange {
                        id: ParamId(id.get()),
                        value: f64::NAN,
                        kind: ParamChangeKind::End,
                    })
                }
                _ => None,
            };
            if let Some(change) = change {
                self.sender.push(change);
            }
        }
        self.events_out.clear();
    }
}

fn param_event(offset: u32, id: ParamId, value: f64) -> ParamValueEvent {
    ParamValueEvent::new(offset, ClapId::new(id.0), Pckn::match_all(), value)
}

fn transport_event(transport: &TransportInfo) -> TransportEvent {
    let mut flags = TransportFlags::HAS_TEMPO
        | TransportFlags::HAS_BEATS_TIMELINE
        | TransportFlags::HAS_TIME_SIGNATURE;
    if transport.playing {
        flags |= TransportFlags::IS_PLAYING;
    }
    let beats_per_bar = f64::from(transport.beats_per_bar.max(1));
    let bar = (transport.position_beats / beats_per_bar).floor();
    TransportEvent {
        header: EventHeader::new_core(0, EventFlags::empty()),
        flags,
        song_pos_beats: BeatTime::from_float(transport.position_beats),
        song_pos_seconds: SecondsTime::from_int(0),
        tempo: transport.tempo,
        tempo_inc: 0.0,
        loop_start_beats: BeatTime::from_int(0),
        loop_end_beats: BeatTime::from_int(0),
        loop_start_seconds: SecondsTime::from_int(0),
        loop_end_seconds: SecondsTime::from_int(0),
        bar_start: BeatTime::from_float(bar * beats_per_bar),
        bar_number: bar as i32,
        time_signature_numerator: u16::from(transport.beats_per_bar.max(1)),
        time_signature_denominator: TIME_SIGNATURE_DENOMINATOR,
    }
}

impl Processor for ClapProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) {
        if *setup != self.layout.setup {
            tracing::warn!(
                ?setup,
                activated = ?self.layout.setup,
                "a CLAP plugin was activated for another setup"
            );
        }
    }

    fn reset(&mut self) {
        if let Some(PluginAudioProcessor::Started(audio)) = self.audio.as_mut() {
            audio.reset();
        }
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.frames.min(self.layout.setup.max_block_frames);
        self.queue_events(block.events);
        let transport = transport_event(&block.transport);

        for (port, buffer) in self.input_buffers.iter_mut().enumerate() {
            let channels = self.layout.inputs[port] as usize;
            for channel in 0..channels {
                let target = &mut buffer[channel * frames..(channel + 1) * frames];
                if port == 0 {
                    target.copy_from_slice(&block.inputs[channel % CHANNELS][..frames]);
                } else {
                    target.fill(0.0);
                }
            }
        }

        let Some(audio) = self.audio.as_mut() else {
            silence(block, frames);
            return;
        };
        let Ok(started) = audio.ensure_processing_started() else {
            silence(block, frames);
            return;
        };
        let layout = &self.layout;
        let inputs = self.input_ports.with_input_buffers(
            self.input_buffers
                .iter_mut()
                .zip(&layout.inputs)
                .map(|(buffer, &channels)| AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_input_only(
                        buffer[..frames * channels as usize]
                            .chunks_exact_mut(frames.max(1))
                            .map(InputChannel::variable),
                    ),
                }),
        );
        let mut outputs = self.output_ports.with_output_buffers(
            self.output_buffers
                .iter_mut()
                .zip(&layout.outputs)
                .map(|(buffer, &channels)| AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_output_only(
                        buffer[..frames * channels as usize].chunks_exact_mut(frames.max(1)),
                    ),
                }),
        );
        let result = started.process(
            &inputs,
            &mut outputs,
            &self.events_in.as_input(),
            &mut self.events_out.as_output(),
            Some(self.steady_time),
            Some(&transport),
        );
        self.steady_time += frames as u64;

        match (result, self.output_buffers.first(), layout.outputs.first()) {
            (Ok(_), Some(buffer), Some(&channels)) if channels > 0 => {
                for (channel, output) in block.outputs.iter_mut().enumerate() {
                    let from = channel.min(channels as usize - 1);
                    output[..frames].copy_from_slice(&buffer[from * frames..(from + 1) * frames]);
                }
            }
            _ => silence(block, frames),
        }
        self.report_output_events();
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if self.pending.len() < self.pending.capacity() {
            self.pending.push((id, value));
        }
    }

    fn latency(&self) -> u32 {
        self.layout.latency
    }

    fn realtime_safe(&self) -> bool {
        false
    }
}

fn silence(block: &mut ProcessBlock<'_>, frames: usize) {
    for output in &mut block.outputs {
        output[..frames].fill(0.0);
    }
}

impl Drop for ClapProcessor {
    fn drop(&mut self) {
        if let Some(audio) = self.audio.take() {
            self.teardown.processor_dropped(audio);
        }
    }
}
