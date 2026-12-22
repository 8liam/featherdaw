//! The audio-thread half of a VST3 instance.

use std::sync::Arc;

use studio_plugin::{
    EventKind, ExpressionKind, NoteEvent, NoteExpressionEvent, ParamId, ProcessBlock, ProcessSetup,
    Processor,
};
use vst3::ComWrapper;
use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, Event, Event__type0, IAudioProcessorTrait, IEventList,
    IParameterChanges, NoteExpressionValueEvent, NoteOffEvent, NoteOnEvent, PolyPressureEvent,
    ProcessContext, ProcessData,
};

use super::host::{EventList, ParameterChanges, raw};
use super::plugin::Plugin;
use crate::config::{
    CONTEXT_CONT_TIME, CONTEXT_PLAYING, CONTEXT_VALID, EVENT_CAPACITY, EXPRESSION_BRIGHTNESS,
    EXPRESSION_TUNING, EXPRESSION_TUNING_SPAN, MIDI_CHANNELS, MIDI_KEYS, NO_NOTE_ID,
    NOTE_EXPRESSION_VALUE, NOTE_OFF, NOTE_ON, PARAM_QUEUES, POLY_PRESSURE, PROCESS_REALTIME,
    QUEUE_POINTS, SAMPLE_32, TIME_SIGNATURE_DENOMINATOR,
};
use crate::params::{BendParams, bend_normalized, to_normalized};

/// Planar scratch buffers for every audio bus.
pub(crate) struct Buses {
    inputs: Vec<Vec<Vec<f32>>>,
    outputs: Vec<Vec<Vec<f32>>>,
    input_ptrs: Vec<Vec<*mut f32>>,
    output_ptrs: Vec<Vec<*mut f32>>,
    input_buffers: Vec<AudioBusBuffers>,
    output_buffers: Vec<AudioBusBuffers>,
}

// SAFETY: the raw pointers point into the vectors this value owns.
unsafe impl Send for Buses {}

fn channels(counts: &[usize], frames: usize) -> Vec<Vec<Vec<f32>>> {
    counts
        .iter()
        .map(|&count| (0..count).map(|_| vec![0.0; frames]).collect())
        .collect()
}

fn bus_buffers(
    buffers: &mut [Vec<Vec<f32>>],
    ptrs: &mut Vec<Vec<*mut f32>>,
) -> Vec<AudioBusBuffers> {
    *ptrs = buffers
        .iter_mut()
        .map(|bus| bus.iter_mut().map(|channel| channel.as_mut_ptr()).collect())
        .collect();
    ptrs.iter_mut()
        .map(|bus| AudioBusBuffers {
            numChannels: i32::try_from(bus.len()).unwrap_or(0),
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 {
                channelBuffers32: bus.as_mut_ptr(),
            },
        })
        .collect()
}

impl Buses {
    pub(crate) fn new(inputs: &[usize], outputs: &[usize], frames: usize) -> Self {
        let mut buses = Self {
            inputs: channels(inputs, frames),
            outputs: channels(outputs, frames),
            input_ptrs: Vec::new(),
            output_ptrs: Vec::new(),
            input_buffers: Vec::new(),
            output_buffers: Vec::new(),
        };
        buses.input_buffers = bus_buffers(&mut buses.inputs, &mut buses.input_ptrs);
        buses.output_buffers = bus_buffers(&mut buses.outputs, &mut buses.output_ptrs);
        buses
    }

    fn fill_inputs(&mut self, block: &ProcessBlock<'_>, frames: usize) {
        if let Some(main) = self.inputs.first_mut() {
            for (index, channel) in main.iter_mut().enumerate() {
                let source = block.inputs[index.min(block.inputs.len() - 1)];
                channel[..frames].copy_from_slice(&source[..frames]);
            }
        }
    }

    fn copy_outputs(&self, block: &mut ProcessBlock<'_>, frames: usize) {
        let main = self.outputs.first();
        for (index, output) in block.outputs.iter_mut().enumerate() {
            match main.and_then(|bus| bus.get(index).or_else(|| bus.first())) {
                Some(channel) => output[..frames].copy_from_slice(&channel[..frames]),
                None => output[..frames].fill(0.0),
            }
        }
    }
}

/// Parameter queues for a plugin with `params` parameters: one each, so a
/// restore that sets every parameter in the first block loses none.
fn queue_count(params: usize) -> usize {
    params.max(PARAM_QUEUES)
}

/// Which keys are held, to release them on `AllNotesOff`.
struct HeldNotes([[bool; MIDI_KEYS]; MIDI_CHANNELS]);

/// Renders blocks through a VST3 audio processor.
pub(crate) struct Vst3Processor {
    plugin: Arc<Plugin>,
    buses: Buses,
    events: Option<ComWrapper<EventList>>,
    changes: ComWrapper<ParameterChanges>,
    /// Sorted by id.
    steps: Vec<(u32, i32)>,
    edits: rtrb::Consumer<(u32, f64)>,
    /// Normalized values sent with the next block.
    pending: Vec<(u32, f64)>,
    bends: BendParams,
    held: Box<HeldNotes>,
    latency: u32,
    setup: ProcessSetup,
    processing: bool,
    sample_time: i64,
}

impl Vst3Processor {
    #[allow(clippy::too_many_arguments, reason = "one call site, in `instantiate`")]
    pub(crate) fn new(
        plugin: Arc<Plugin>,
        buses: Buses,
        events: bool,
        steps: Vec<(u32, i32)>,
        edits: rtrb::Consumer<(u32, f64)>,
        mut pending: Vec<(u32, f64)>,
        bends: BendParams,
        latency: u32,
        setup: ProcessSetup,
    ) -> Self {
        let queues = queue_count(steps.len());
        pending.reserve(queues);
        Self {
            plugin,
            buses,
            events: events.then(|| EventList::new(EVENT_CAPACITY)),
            changes: ParameterChanges::new(queues, QUEUE_POINTS),
            steps,
            edits,
            pending,
            bends,
            held: Box::new(HeldNotes([[false; MIDI_KEYS]; MIDI_CHANNELS])),
            latency,
            setup,
            processing: false,
            sample_time: 0,
        }
    }

    fn normalized(&self, id: ParamId, plain: f64) -> Option<f64> {
        self.steps
            .binary_search_by_key(&id.0, |&(id, _)| id)
            .ok()
            .map(|at| to_normalized(self.steps[at].1, plain))
    }

    fn push_event(&mut self, offset: u32, kind: u16, body: Event__type0) {
        let Some(events) = &self.events else {
            return;
        };
        let events = events.events();
        if events.len() == events.capacity() {
            return;
        }
        events.push(Event {
            busIndex: 0,
            sampleOffset: i32::try_from(offset).unwrap_or(0),
            ppqPosition: 0.0,
            flags: 0,
            r#type: kind,
            __field0: body,
        });
    }

    fn note(&mut self, note: NoteEvent, on: bool, offset: u32) {
        let channel = usize::from(note.channel) % MIDI_CHANNELS;
        let key = usize::from(note.key) % MIDI_KEYS;
        self.held.0[channel][key] = on;
        let note_id = note
            .note_id
            .and_then(|id| i32::try_from(id).ok())
            .unwrap_or(NO_NOTE_ID);
        let (kind, body) = if on {
            (
                NOTE_ON,
                Event__type0 {
                    noteOn: note_on_event(&note, note_id),
                },
            )
        } else {
            (
                NOTE_OFF,
                Event__type0 {
                    noteOff: NoteOffEvent {
                        channel: i16::from(note.channel),
                        pitch: i16::from(note.key),
                        velocity: note.velocity,
                        noteId: note_id,
                        tuning: 0.0,
                    },
                },
            )
        };
        self.push_event(offset, kind, body);
    }

    fn release_all(&mut self, offset: u32) {
        for channel in 0..MIDI_CHANNELS {
            for key in 0..MIDI_KEYS {
                if self.held.0[channel][key] {
                    self.note(
                        NoteEvent {
                            key: key as u8,
                            velocity: 0.0,
                            channel: channel as u8,
                            note_id: None,
                            glide: Default::default(),
                            fine_pitch: 0.0,
                        },
                        false,
                        offset,
                    );
                }
            }
        }
    }
}

/// The VST3 note on for a note: its key, with its fine pitch as the event's
/// tuning in cents. 0 cents leaves the tuning at 0.0, as before fine pitch.
fn note_on_event(note: &NoteEvent, note_id: i32) -> NoteOnEvent {
    NoteOnEvent {
        channel: i16::from(note.channel),
        pitch: i16::from(note.key),
        tuning: note.fine_pitch,
        velocity: note.velocity,
        length: 0,
        noteId: note_id,
    }
}

/// The VST3 event for a note expression: a tuning or brightness value, or
/// poly pressure. VST3 finds the note by id, so one without an id only gets
/// its pressure.
fn expression_event(event: &NoteExpressionEvent) -> Option<(u16, Event__type0)> {
    let id = event.note_id.and_then(|id| i32::try_from(id).ok());
    let value = f64::from(event.value);
    let (type_id, value) = match event.kind {
        ExpressionKind::Pressure => {
            let pressure = PolyPressureEvent {
                channel: i16::from(event.channel),
                pitch: i16::from(event.key),
                pressure: event.value,
                noteId: id.unwrap_or(NO_NOTE_ID),
            };
            let body = Event__type0 {
                polyPressure: pressure,
            };
            return Some((POLY_PRESSURE, body));
        }
        ExpressionKind::Bend => (EXPRESSION_TUNING, 0.5 + value / EXPRESSION_TUNING_SPAN),
        ExpressionKind::Timbre => (EXPRESSION_BRIGHTNESS, value),
    };
    let body = Event__type0 {
        noteExpressionValue: NoteExpressionValueEvent {
            typeId: type_id,
            noteId: id?,
            value: value.clamp(0.0, 1.0),
        },
    };
    Some((NOTE_EXPRESSION_VALUE, body))
}

impl Processor for Vst3Processor {
    fn prepare(&mut self, setup: &ProcessSetup) {
        if *setup != self.setup {
            tracing::warn!(?setup, "a VST3 plugin was activated for another setup");
        }
    }

    fn reset(&mut self) {
        self.release_all(0);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.frames.min(self.setup.max_block_frames);
        if !self.processing {
            // SAFETY: the plugin is active; called on the audio thread.
            unsafe { self.plugin.processor.setProcessing(1) };
            self.processing = true;
        }
        self.changes.clear();
        while let Ok((id, value)) = self.edits.pop() {
            self.changes.add(id, 0, value);
        }
        for &(id, value) in &self.pending {
            self.changes.add(id, 0, value);
        }
        self.pending.clear();
        for event in block.events {
            match event.kind {
                EventKind::Param { id, value } => {
                    if let Some(normalized) = self.normalized(id, value) {
                        let offset = i32::try_from(event.offset).unwrap_or(0);
                        self.changes.add(id.0, offset, normalized);
                    }
                }
                EventKind::NoteOn(note) => self.note(note, true, event.offset),
                EventKind::NoteOff(note) => self.note(note, false, event.offset),
                EventKind::AllNotesOff => self.release_all(event.offset),
                EventKind::NoteExpression(expression) => {
                    if let Some((kind, body)) = expression_event(&expression) {
                        self.push_event(event.offset, kind, body);
                    }
                }
                // VST3 has no pitch bend event: it moves the parameter the
                // plugin maps to MIDI pitch bend, if any.
                EventKind::PitchBend { channel, value } => {
                    let channel = usize::from(channel) % MIDI_CHANNELS;
                    if let Some(id) = self.bends[channel] {
                        let offset = i32::try_from(event.offset).unwrap_or(0);
                        self.changes.add(id, offset, bend_normalized(value));
                    }
                }
            }
        }
        self.buses.fill_inputs(block, frames);

        let transport = block.transport;
        let mut context = ProcessContext {
            state: CONTEXT_VALID
                | CONTEXT_CONT_TIME
                | if transport.playing {
                    CONTEXT_PLAYING
                } else {
                    0
                },
            sampleRate: f64::from(self.setup.sample_rate),
            projectTimeSamples: transport.position_samples(self.setup.sample_rate),
            continousTimeSamples: self.sample_time,
            projectTimeMusic: transport.position_beats,
            barPositionMusic: if transport.beats_per_bar > 0 {
                let bar = f64::from(transport.beats_per_bar);
                (transport.position_beats / bar).floor() * bar
            } else {
                0.0
            },
            tempo: transport.tempo,
            timeSigNumerator: i32::from(transport.beats_per_bar.max(1)),
            timeSigDenominator: TIME_SIGNATURE_DENOMINATOR,
            // SAFETY: the rest of the struct is plain data, valid as zero.
            ..unsafe { std::mem::zeroed() }
        };
        let mut data = ProcessData {
            processMode: PROCESS_REALTIME,
            symbolicSampleSize: SAMPLE_32,
            numSamples: i32::try_from(frames).unwrap_or(0),
            numInputs: i32::try_from(self.buses.input_buffers.len()).unwrap_or(0),
            numOutputs: i32::try_from(self.buses.output_buffers.len()).unwrap_or(0),
            inputs: self.buses.input_buffers.as_mut_ptr(),
            outputs: self.buses.output_buffers.as_mut_ptr(),
            inputParameterChanges: raw::<_, IParameterChanges>(&self.changes),
            outputParameterChanges: std::ptr::null_mut(),
            inputEvents: self
                .events
                .as_ref()
                .map_or(std::ptr::null_mut(), raw::<_, IEventList>),
            outputEvents: std::ptr::null_mut(),
            processContext: &mut context,
        };
        // SAFETY: every pointer in `data` lives through the call, and the
        // bus buffers hold at least `frames` frames.
        let result = unsafe { self.plugin.processor.process(&mut data) };
        if let Some(events) = &self.events {
            events.events().clear();
        }
        if result == vst3::Steinberg::kResultOk {
            self.buses.copy_outputs(block, frames);
        } else {
            for output in &mut block.outputs {
                output[..frames].fill(0.0);
            }
        }
        self.sample_time += i64::try_from(frames).unwrap_or(0);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if let Some(normalized) = self.normalized(id, value)
            && self.pending.len() < self.pending.capacity()
        {
            self.pending.push((id.0, normalized));
        }
    }

    fn latency(&self) -> u32 {
        self.latency
    }

    fn realtime_safe(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use vst3::Steinberg::Vst::IParameterChangesTrait;

    use super::*;

    #[test]
    fn every_parameter_of_a_large_plugin_fits_in_one_block() {
        let params = PARAM_QUEUES * 3;
        let changes = ParameterChanges::new(queue_count(params), QUEUE_POINTS);
        for id in 0..params {
            changes.add(u32::try_from(id).unwrap(), 0, 0.5);
        }
        // SAFETY: a plain query on a host object.
        let count = unsafe { changes.getParameterCount() };
        assert_eq!(usize::try_from(count).unwrap(), params);
        assert_eq!(queue_count(1), PARAM_QUEUES);
    }

    fn note(fine_pitch: f32) -> NoteEvent {
        NoteEvent {
            key: 60,
            velocity: 0.5,
            channel: 2,
            note_id: Some(9),
            glide: Default::default(),
            fine_pitch,
        }
    }

    #[test]
    fn fine_pitch_is_sent_as_the_note_on_tuning_in_cents() {
        for (fine_pitch, tuning) in [(0.0, 0.0), (50.0, 50.0)] {
            let event = note_on_event(&note(fine_pitch), 9);
            assert_eq!(event.tuning.to_bits(), f32::to_bits(tuning));
            assert_eq!(event.pitch, 60);
            assert_eq!(event.channel, 2);
            assert_eq!(event.velocity, 0.5);
            assert_eq!(event.length, 0);
            assert_eq!(event.noteId, 9);
        }
    }

    #[test]
    fn note_expression_becomes_tuning_pressure_and_brightness() {
        let event = |kind, value| NoteExpressionEvent {
            key: 60,
            channel: 2,
            note_id: Some(9),
            kind,
            value,
        };
        let (kind, body) = expression_event(&event(ExpressionKind::Bend, 12.0)).unwrap();
        assert_eq!(kind, NOTE_EXPRESSION_VALUE);
        // SAFETY: the event kind says which field was written.
        let tuning = unsafe { body.noteExpressionValue };
        assert_eq!((tuning.typeId, tuning.noteId), (EXPRESSION_TUNING, 9));
        assert!((tuning.value - 0.55).abs() < 1e-9);
        let (kind, body) = expression_event(&event(ExpressionKind::Pressure, 0.5)).unwrap();
        assert_eq!(kind, POLY_PRESSURE);
        // SAFETY: as above.
        let pressure = unsafe { body.polyPressure };
        assert_eq!((pressure.pitch, pressure.pressure), (60, 0.5));
        let (_, body) = expression_event(&event(ExpressionKind::Timbre, 0.75)).unwrap();
        // SAFETY: as above.
        let timbre = unsafe { body.noteExpressionValue };
        assert_eq!((timbre.typeId, timbre.value), (EXPRESSION_BRIGHTNESS, 0.75));
        let unnamed = NoteExpressionEvent {
            note_id: None,
            ..event(ExpressionKind::Bend, 1.0)
        };
        assert!(expression_event(&unnamed).is_none());
    }
}
