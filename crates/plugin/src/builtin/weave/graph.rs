//! The graph the audio thread runs: nodes in an order where each comes after
//! what feeds it, with a delay on every cable that lines parallel paths up.

use std::time::Instant;

use super::align::{Align, Ramp};
use super::config::{MAX_ALIGN_FRAMES, QUEUE_CAPACITY};
use crate::chain::{CableEnds, MacroLink, NodeId};
use crate::config::{CHANNELS, MIDI_KEY_MAX};
use crate::param::{ParamDescriptor, ParamId};
use crate::processor::{
    Event, EventKind, EventList, NoteEvent, NoteExpressionEvent, NoteGlide, ProcessBlock,
    ProcessSetup, Processor, TransportInfo,
};

/// Where a cable gets its signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    /// The chain's audio input or its notes.
    Input,
    /// The chain's sidechain input.
    Key,
    /// An earlier stage.
    Stage(usize),
}

/// An audio cable at the input it feeds.
pub(super) struct Feed {
    pub(super) ends: CableEnds,
    pub(super) from: Source,
    pub(super) gain: Ramp,
    pub(super) align: Align,
}

/// A plugin node.
pub(super) struct Unit {
    /// `None` until the audio thread moves it over from the running graph.
    pub(super) processor: Option<Box<dyn Processor>>,
    pub(super) instrument: bool,
    /// Wet share, 0 while disabled.
    pub(super) wet: Ramp,
    /// Lines the dry signal up with the plugin's output.
    pub(super) dry: Align,
    /// Whether the plugin is skipped, since nothing of it is heard.
    pub(super) resting: bool,
    pub(super) enabled: bool,
}

/// A note filter.
#[derive(Debug, Clone, Copy)]
pub(super) struct Keys {
    pub(super) low: u8,
    pub(super) high: u8,
    pub(super) transpose: i8,
}

pub(super) enum Body {
    Unit(Unit),
    Keys(Keys),
}

/// One node, ready to run.
pub(super) struct Stage {
    pub(super) id: NodeId,
    pub(super) body: Body,
    pub(super) audio: Vec<Feed>,
    pub(super) key: Vec<Feed>,
    pub(super) notes: Vec<Source>,
    /// Whether the node reaches the output. Others keep their settings and
    /// do not run.
    pub(super) heard: bool,
    /// Events waiting for the latent paths into this node; offsets count
    /// from the start of the block.
    pub(super) queue: Vec<Event>,
    /// A release was lost to a full queue, so every note ends instead.
    pub(super) flush: bool,
    /// The events of this block.
    pub(super) events: EventList,
    pub(super) output: [Vec<f32>; CHANNELS],
    /// Frames its input runs behind the chain's input.
    pub(super) arrival: usize,
    pub(super) latency: usize,
    /// A parameter changed, so the latency may have too.
    pub(super) stale: bool,
}

/// A macro's hold on one parameter.
pub(super) struct Link {
    pub(super) link: MacroLink,
    pub(super) stage: usize,
    pub(super) param: ParamDescriptor,
}

/// The whole schedule. Built on the UI thread.
pub(super) struct Graph {
    pub(super) stages: Vec<Stage>,
    /// Audio cables into the output.
    pub(super) out: Vec<Feed>,
    /// Note cables into the output.
    pub(super) out_notes: Vec<Source>,
    pub(super) links: Vec<Link>,
    /// The note wiring changed, so held notes end when this graph takes over.
    pub(super) release: bool,
    /// Lines the chain's dry signal up with its output.
    pub(super) dry: Align,
    pub(super) latency: usize,
}

/// What every node of a block shares.
pub(super) struct Context<'a> {
    pub(super) frames: usize,
    pub(super) input: [&'a [f32]; CHANNELS],
    pub(super) key: Option<[&'a [f32]; CHANNELS]>,
    pub(super) notes: &'a [Event],
    pub(super) transport: TransportInfo,
    pub(super) sample_rate: u32,
    pub(super) deadline: Option<Instant>,
}

/// Input buffers the nodes take turns with.
#[derive(Default)]
pub(super) struct Scratch {
    pub(super) input: [Vec<f32>; CHANNELS],
    pub(super) key: [Vec<f32>; CHANNELS],
}

/// Whether an event belongs to the notes rather than to a parameter.
pub(super) fn is_note(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Param { .. })
}

fn ends_notes(kind: &EventKind) -> bool {
    matches!(kind, EventKind::NoteOff(_) | EventKind::AllNotesOff)
}

impl Keys {
    fn key(self, key: u8) -> Option<u8> {
        let moved = i16::from(key) + i16::from(self.transpose);
        u8::try_from(moved).ok().filter(|key| *key <= MIDI_KEY_MAX)
    }

    /// The event after the filter, or `None` when it does not pass.
    pub(super) fn pass(self, kind: EventKind) -> Option<EventKind> {
        let note = |note: NoteEvent| {
            if !(self.low..=self.high).contains(&note.key) {
                return None;
            }
            let key = self.key(note.key)?;
            let glide = match note.glide {
                NoteGlide::Portamento { from, frames } => NoteGlide::Portamento {
                    from: self.key(from).unwrap_or(key),
                    frames,
                },
                glide => glide,
            };
            Some(NoteEvent { key, glide, ..note })
        };
        match kind {
            EventKind::NoteOn(on) => note(on).map(EventKind::NoteOn),
            EventKind::NoteOff(off) => note(off).map(EventKind::NoteOff),
            EventKind::NoteExpression(change) => {
                if !(self.low..=self.high).contains(&change.key) {
                    return None;
                }
                let key = self.key(change.key)?;
                Some(EventKind::NoteExpression(NoteExpressionEvent {
                    key,
                    ..change
                }))
            }
            EventKind::Param { .. } => None,
            EventKind::AllNotesOff | EventKind::PitchBend { .. } => Some(kind),
        }
    }
}

/// Adds up the cables into one input.
fn gather(
    feeds: &mut [Feed],
    context: &Context<'_>,
    earlier: &[Stage],
    into: &mut [Vec<f32>; CHANNELS],
) {
    let frames = context.frames;
    let [left, right] = into;
    left[..frames].fill(0.0);
    right[..frames].fill(0.0);
    for feed in feeds {
        let from = match feed.from {
            Source::Input => context.input,
            Source::Key => match context.key {
                Some(key) => key,
                None => continue,
            },
            Source::Stage(index) => {
                let [left, right] = &earlier[index].output;
                [&left[..frames], &right[..frames]]
            }
        };
        let targets = left[..frames].iter_mut().zip(&mut right[..frames]);
        for ((left, right), (l, r)) in targets.zip(from[0].iter().zip(from[1])) {
            let gain = feed.gain.tick();
            let [l, r] = feed.align.tick([*l, *r]);
            *left += l * gain;
            *right += r * gain;
        }
    }
}

impl Stage {
    pub(super) fn new(id: NodeId, body: Body, heard: bool) -> Self {
        Self {
            id,
            body,
            audio: Vec::new(),
            key: Vec::new(),
            notes: Vec::new(),
            heard,
            queue: Vec::with_capacity(QUEUE_CAPACITY),
            flush: false,
            events: EventList::new(),
            output: Default::default(),
            arrival: 0,
            latency: 0,
            stale: true,
        }
    }

    /// Holds an event back until its frame.
    pub(super) fn push(&mut self, event: Event) {
        if self.queue.len() < self.queue.capacity() {
            self.queue.push(event);
        } else {
            self.lose(event.kind);
        }
    }

    /// What is left of an event there was no room for.
    fn lose(&mut self, kind: EventKind) {
        match kind {
            EventKind::Param { id, value } => self.set_param(id, value),
            kind if ends_notes(&kind) => self.flush = true,
            _ => {}
        }
    }

    pub(super) fn set_param(&mut self, id: ParamId, value: f64) {
        if let Body::Unit(Unit {
            processor: Some(processor),
            ..
        }) = &mut self.body
        {
            processor.set_param(id, value);
            self.stale = true;
        }
    }

    /// Moves the events due in this block from the queue to the event list.
    fn collect_events(&mut self, frames: usize) {
        self.events.clear();
        if std::mem::take(&mut self.flush) {
            self.events.push(Event {
                offset: 0,
                kind: EventKind::AllNotesOff,
            });
        }
        let filter = match &self.body {
            Body::Keys(keys) => Some(*keys),
            Body::Unit(_) => None,
        };
        for index in 0..self.queue.len() {
            let event = self.queue[index];
            if event.offset as usize >= frames {
                continue;
            }
            let kind = match filter {
                Some(keys) => keys.pass(event.kind),
                None => Some(event.kind),
            };
            if let Some(kind) = kind
                && !self.events.push(Event { kind, ..event })
            {
                self.lose(kind);
            }
        }
        self.queue.retain_mut(|event| {
            let due = (event.offset as usize) < frames;
            event.offset = event.offset.saturating_sub(frames as u32);
            !due
        });
    }

    /// Renders one block. Returns whether the plugin ran out of time.
    fn run(&mut self, earlier: &[Stage], context: &Context<'_>, scratch: &mut Scratch) -> bool {
        for index in 0..self.notes.len() {
            let (events, sent) = match self.notes[index] {
                Source::Stage(from) => {
                    let from = &earlier[from];
                    (from.events.as_slice(), from.arrival + from.latency)
                }
                Source::Input | Source::Key => (context.notes, 0),
            };
            let late = (self.arrival - sent.min(self.arrival)) as u32;
            for event in events {
                self.push(Event {
                    offset: event.offset.saturating_add(late),
                    ..*event
                });
            }
        }
        self.collect_events(context.frames);
        let Body::Unit(unit) = &mut self.body else {
            return false;
        };
        let frames = context.frames;
        gather(&mut self.audio, context, earlier, &mut scratch.input);
        gather(&mut self.key, context, earlier, &mut scratch.key);
        let mut missed = false;
        let silent = !unit.enabled && unit.wet.is_silent();
        if let Some(processor) = &mut unit.processor {
            if silent {
                if !unit.resting {
                    processor.reset();
                }
                for event in self.events.as_slice() {
                    if let EventKind::Param { id, value } = event.kind {
                        processor.set_param(id, value);
                    }
                }
            } else {
                let [in_left, in_right] = &scratch.input;
                let [key_left, key_right] = &scratch.key;
                let [out_left, out_right] = &mut self.output;
                if let Some(deadline) = context.deadline {
                    processor.set_deadline(deadline);
                }
                let sidechain = (!self.key.is_empty() && processor.sidechain_input())
                    .then(|| [&key_left[..frames], &key_right[..frames]]);
                processor.process(&mut ProcessBlock {
                    frames,
                    inputs: [&in_left[..frames], &in_right[..frames]],
                    outputs: [&mut out_left[..frames], &mut out_right[..frames]],
                    sidechain,
                    events: self.events.as_slice(),
                    // The song position of the audio the node is given.
                    transport: context.transport.behind(self.arrival, context.sample_rate),
                });
                missed = processor.missed_deadline();
            }
            unit.resting = silent;
        }
        let working = unit.processor.is_some() && !silent;
        let [out_left, out_right] = &mut self.output;
        let [in_left, in_right] = &scratch.input;
        let outputs = out_left[..frames].iter_mut().zip(&mut out_right[..frames]);
        for ((left, right), (l, r)) in outputs.zip(in_left.iter().zip(in_right)) {
            let wet = unit.wet.tick();
            // Instruments take no audio, so they have no dry signal.
            let [l, r] = if unit.instrument {
                [0.0; CHANNELS]
            } else {
                unit.dry.tick([*l, *r])
            };
            if !working {
                (*left, *right) = (l, r);
                continue;
            }
            *left = l * (1.0 - wet) + *left * wet;
            *right = r * (1.0 - wet) + *right * wet;
            // One plugin's bad sample must not stay in another's memory.
            if !left.is_finite() || !right.is_finite() {
                (*left, *right) = (0.0, 0.0);
            }
        }
        self.stale |= self
            .events
            .as_slice()
            .iter()
            .any(|event| !is_note(&event.kind));
        missed
    }
}

impl Graph {
    pub(super) fn empty() -> Self {
        Self {
            stages: Vec::new(),
            out: Vec::new(),
            out_notes: Vec::new(),
            links: Vec::new(),
            release: false,
            dry: Align::new(),
            latency: 0,
        }
    }

    fn feeds_mut(&mut self) -> impl Iterator<Item = &mut Feed> {
        self.stages
            .iter_mut()
            .flat_map(|stage| stage.audio.iter_mut().chain(&mut stage.key))
            .chain(&mut self.out)
    }

    pub(super) fn processors(&self) -> impl Iterator<Item = &dyn Processor> {
        self.stages.iter().filter_map(|stage| match &stage.body {
            Body::Unit(unit) => unit.processor.as_deref(),
            Body::Keys(_) => None,
        })
    }

    pub(super) fn processors_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut (dyn Processor + 'static)> {
        self.stages
            .iter_mut()
            .filter_map(|stage| match &mut stage.body {
                Body::Unit(unit) => unit.processor.as_deref_mut(),
                Body::Keys(_) => None,
            })
    }

    /// Allocates the buffers of every node. Not for the audio thread.
    pub(super) fn allocate(&mut self, setup: &ProcessSetup) {
        for stage in &mut self.stages {
            for output in &mut stage.output {
                output.clear();
                output.resize(setup.max_block_frames, 0.0);
            }
            if let Body::Unit(unit) = &mut stage.body {
                unit.wet.set_rate(setup.sample_rate);
                unit.wet.snap();
            }
        }
        for feed in self.feeds_mut() {
            feed.gain.set_rate(setup.sample_rate);
            feed.gain.snap();
        }
    }

    /// Takes over from the running graph: nodes in both keep their
    /// processor, held-back events and delays, so the sound carries on.
    pub(super) fn take_over(&mut self, old: &mut Self) {
        for stage in &mut self.stages {
            let Some(before) = old.stages.iter_mut().find(|before| before.id == stage.id) else {
                continue;
            };
            let (Body::Unit(unit), Body::Unit(was)) = (&mut stage.body, &mut before.body) else {
                continue;
            };
            if unit.processor.is_some() {
                continue;
            }
            unit.processor = was.processor.take();
            unit.wet.follow(&was.wet);
            unit.resting = was.resting;
            std::mem::swap(&mut unit.dry, &mut was.dry);
            std::mem::swap(&mut stage.queue, &mut before.queue);
            stage.flush = before.flush;
        }
        for feed in self.feeds_mut() {
            let same = |was: &&mut Feed| was.ends == feed.ends;
            if let Some(was) = old.feeds_mut().find(same) {
                feed.gain.follow(&was.gain);
                std::mem::swap(&mut feed.align, &mut was.align);
            } else {
                feed.gain.mute();
            }
        }
        std::mem::swap(&mut self.dry, &mut old.dry);
    }

    /// Reads the latency of nodes whose parameters changed. Returns whether
    /// the chain's own latency moved.
    pub(super) fn refresh(&mut self) -> bool {
        let mut changed = false;
        for stage in &mut self.stages {
            if !std::mem::take(&mut stage.stale) {
                continue;
            }
            if let Body::Unit(unit) = &stage.body {
                let latency = unit
                    .processor
                    .as_ref()
                    .map_or(0, |processor| processor.latency() as usize)
                    .min(MAX_ALIGN_FRAMES);
                changed |= latency != stage.latency;
                stage.latency = latency;
            }
        }
        changed && self.align()
    }

    /// Works out when the signal reaches every node and delays each cable by
    /// what its path is ahead of the slowest one into the same node. Returns
    /// whether the chain's latency changed.
    pub(super) fn align(&mut self) -> bool {
        for index in 0..self.stages.len() {
            let (earlier, rest) = self.stages.split_at_mut(index);
            let Some(stage) = rest.first_mut() else { break };
            let sent = |from: Source| match from {
                Source::Input | Source::Key => 0,
                Source::Stage(at) => earlier
                    .get(at)
                    .map_or(0, |from: &Stage| from.arrival + from.latency),
            };
            stage.arrival = stage
                .audio
                .iter()
                .chain(&stage.key)
                .map(|feed| feed.from)
                .chain(stage.notes.iter().copied())
                .map(sent)
                .max()
                .unwrap_or(0)
                .min(MAX_ALIGN_FRAMES);
            for feed in stage.audio.iter_mut().chain(&mut stage.key) {
                feed.align
                    .set(stage.arrival.saturating_sub(sent(feed.from)));
            }
            if let Body::Unit(unit) = &mut stage.body {
                unit.dry.set(stage.latency);
            }
        }
        let stages = &self.stages;
        let sent = |from: Source| match from {
            Source::Input | Source::Key => 0,
            Source::Stage(at) => stages[at].arrival + stages[at].latency,
        };
        let latency = self
            .out
            .iter()
            .map(|feed| sent(feed.from))
            .max()
            .unwrap_or(0)
            .min(MAX_ALIGN_FRAMES);
        for feed in &mut self.out {
            feed.align.set(latency.saturating_sub(sent(feed.from)));
        }
        self.dry.set(latency);
        let changed = latency != self.latency;
        self.latency = latency;
        changed
    }

    /// Runs every node. Returns whether one ran out of time.
    pub(super) fn run(&mut self, context: &Context<'_>, scratch: &mut Scratch) -> bool {
        let mut missed = false;
        for index in 0..self.stages.len() {
            let (earlier, rest) = self.stages.split_at_mut(index);
            let Some(stage) = rest.first_mut() else { break };
            if stage.heard {
                missed |= stage.run(earlier, context, scratch);
            } else {
                stage.settle();
            }
        }
        missed
    }

    /// Adds up what reaches the output.
    pub(super) fn mix_down(&mut self, context: &Context<'_>, into: &mut [Vec<f32>; CHANNELS]) {
        gather(&mut self.out, context, &self.stages, into);
    }

    /// Moves every parameter macro `knob` holds, on frame `offset`.
    pub(super) fn turn(&mut self, knob: usize, position: f64, offset: u32) {
        for held in &self.links {
            if usize::from(held.link.knob) != knob {
                continue;
            }
            if let Some(stage) = self.stages.get_mut(held.stage) {
                stage.push(Event {
                    offset: offset.saturating_add(stage.arrival as u32),
                    kind: EventKind::Param {
                        id: held.param.id,
                        value: held.link.value(&held.param, position),
                    },
                });
            }
        }
    }

    /// Puts the parameters linked to one macro, or to any, where the macros
    /// stand, now.
    pub(super) fn apply_macros(&mut self, macros: &[f64], only: Option<usize>) {
        for held in &self.links {
            if only.is_some_and(|knob| knob != usize::from(held.link.knob)) {
                continue;
            }
            if let (Some(stage), Some(position)) = (
                self.stages.get_mut(held.stage),
                macros.get(usize::from(held.link.knob)),
            ) {
                stage.set_param(held.param.id, held.link.value(&held.param, *position));
            }
        }
    }

    /// Prepares the nodes a macro moves again, so they start at the values
    /// it set instead of gliding there. Not for the audio thread.
    pub(super) fn start_held(&mut self, setup: &ProcessSetup) {
        for (index, stage) in self.stages.iter_mut().enumerate() {
            if self.links.iter().any(|held| held.stage == index)
                && let Body::Unit(Unit {
                    processor: Some(processor),
                    ..
                }) = &mut stage.body
            {
                processor.prepare(setup);
            }
        }
    }

    pub(super) fn stage_mut(&mut self, id: NodeId) -> Option<&mut Stage> {
        self.stages.iter_mut().find(|stage| stage.id == id)
    }

    pub(super) fn set_gain(&mut self, ends: CableEnds, gain: f32) {
        if let Some(feed) = self.feeds_mut().find(|feed| feed.ends == ends) {
            feed.gain.set(gain);
        }
    }

    /// Ends every note, also the ones still held back.
    pub(super) fn release_notes(&mut self) {
        for stage in &mut self.stages {
            stage.queue.retain(|event| !is_note(&event.kind));
            stage.flush = true;
        }
    }

    /// Clears the sound of every node and delay.
    pub(super) fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.settle();
            if let Body::Unit(unit) = &mut stage.body {
                if let Some(processor) = &mut unit.processor {
                    processor.reset();
                }
                unit.dry.clear();
                unit.wet.snap();
            }
        }
        for feed in self.feeds_mut() {
            feed.align.clear();
            feed.gain.snap();
        }
        self.dry.clear();
    }
}

impl Stage {
    /// Keeps the parameters of a node that does not run up to date.
    fn settle(&mut self) {
        for index in 0..self.queue.len() {
            if let EventKind::Param { id, value } = self.queue[index].kind {
                self.set_param(id, value);
            }
        }
        self.queue.clear();
        self.flush = false;
    }
}
