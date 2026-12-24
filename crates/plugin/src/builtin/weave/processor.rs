//! The audio-thread half: takes changes from the controller and runs the
//! graph.

use std::sync::Arc;
use std::time::Instant;

use rtrb::{Consumer, Producer};

use super::align::Ramp;
use super::config::{MIX, OUTPUT, OUTPUT_RANGE_DB};
use super::graph::{Body, Context, Graph, Scratch, Source};
use crate::builtin::dsp::db_to_lin;
use crate::chain::config::MACRO_COUNT;
use crate::chain::{CableEnds, NodeId};
use crate::param::ParamId;
use crate::processor::{Event, EventKind, EventList, ProcessBlock, ProcessSetup, Processor};
use crate::visual::{MeterBlock, MeterTap};

/// A change on its way from the controller.
pub(super) enum Message {
    /// A new wiring. Nodes without a processor take it from the old graph.
    Graph(Box<Graph>),
    /// One parameter of a node.
    Param {
        node: NodeId,
        id: ParamId,
        value: f64,
    },
    /// A cable's linear gain.
    Gain { ends: CableEnds, gain: f32 },
    /// A plugin's wet share and switch.
    Wet {
        node: NodeId,
        mix: f32,
        enabled: bool,
    },
}

/// Plays a chain.
pub(super) struct WeaveProcessor {
    pub(super) graph: Box<Graph>,
    pub(super) inbox: Consumer<Message>,
    pub(super) garbage: Producer<Box<Graph>>,
    pub(super) meter: Arc<MeterTap>,
    instrument: bool,
    prepared: bool,
    sample_rate: u32,
    pub(super) macros: [f64; MACRO_COUNT],
    output: Ramp,
    mix: Ramp,
    notes: EventList,
    sent_notes: EventList,
    /// Whether the chain has note cables into its output.
    sends_notes: bool,
    scratch: Scratch,
    sum: [Vec<f32>; 2],
    deadline: Option<Instant>,
    missed: bool,
    latency_changed: bool,
    realtime_safe: bool,
}

/// A cable or output gain in decibels as a factor; the bottom is silent.
pub(super) fn gain(db: f64) -> f32 {
    if db <= OUTPUT_RANGE_DB.0 {
        0.0
    } else {
        db_to_lin(db as f32)
    }
}

impl WeaveProcessor {
    pub(super) fn new(
        graph: Box<Graph>,
        inbox: Consumer<Message>,
        garbage: Producer<Box<Graph>>,
        meter: Arc<MeterTap>,
        instrument: bool,
    ) -> Self {
        let realtime_safe = graph.processors().all(Processor::realtime_safe);
        Self {
            sends_notes: !graph.out_notes.is_empty(),
            graph,
            inbox,
            garbage,
            meter,
            instrument,
            prepared: false,
            sample_rate: 0,
            macros: [0.0; MACRO_COUNT],
            output: Ramp::new(1.0),
            mix: Ramp::new(1.0),
            notes: EventList::new(),
            sent_notes: EventList::new(),
            scratch: Scratch::default(),
            sum: Default::default(),
            deadline: None,
            missed: false,
            latency_changed: false,
            realtime_safe,
        }
    }

    /// Allocates for `setup`. The nodes are prepared already.
    pub(super) fn allocate(&mut self, setup: &ProcessSetup) {
        self.graph.allocate(setup);
        let buffers = self
            .scratch
            .input
            .iter_mut()
            .chain(&mut self.scratch.key)
            .chain(&mut self.sum);
        for buffer in buffers {
            buffer.clear();
            buffer.resize(setup.max_block_frames, 0.0);
        }
        for ramp in [&mut self.output, &mut self.mix] {
            ramp.set_rate(setup.sample_rate);
            ramp.snap();
        }
        self.meter.set_sample_rate(f64::from(setup.sample_rate));
        self.graph.refresh();
        self.sample_rate = setup.sample_rate;
        self.prepared = true;
    }

    /// Takes the controller's changes, in order.
    fn receive(&mut self) {
        while let Ok(next) = self.inbox.peek() {
            // The old graph goes back to the UI thread to be dropped there.
            if matches!(next, Message::Graph(_)) && self.garbage.slots() == 0 {
                return;
            }
            let Ok(message) = self.inbox.pop() else {
                return;
            };
            match message {
                Message::Graph(mut graph) => {
                    graph.take_over(&mut self.graph);
                    if graph.release {
                        graph.release_notes();
                        let _ = self.sent_notes.push(Event {
                            offset: 0,
                            kind: EventKind::AllNotesOff,
                        });
                    }
                    graph.apply_macros(&self.macros, None);
                    graph.refresh();
                    graph.align();
                    self.latency_changed |= graph.latency != self.graph.latency;
                    // Notes the old wiring sent out still need their end.
                    self.sends_notes |= !graph.out_notes.is_empty();
                    let old = std::mem::replace(&mut self.graph, graph);
                    let _ = self.garbage.push(old);
                }
                Message::Param { node, id, value } => {
                    if let Some(stage) = self.graph.stage_mut(node) {
                        stage.set_param(id, value);
                    }
                }
                Message::Gain { ends, gain } => self.graph.set_gain(ends, gain),
                Message::Wet { node, mix, enabled } => {
                    if let Some(stage) = self.graph.stage_mut(node)
                        && let Body::Unit(unit) = &mut stage.body
                    {
                        unit.enabled = enabled;
                        unit.wet.set(if enabled { mix } else { 0.0 });
                    }
                }
            }
        }
    }

    /// Notes the graph wires to its output, for the channel's note target.
    fn collect_sent_notes(&mut self) {
        for source in &self.graph.out_notes {
            let events = match *source {
                Source::Stage(at) => self.graph.stages[at].events.as_slice(),
                Source::Input | Source::Key => self.notes.as_slice(),
            };
            for event in events {
                let _ = self.sent_notes.push(*event);
            }
        }
    }
}

impl Processor for WeaveProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) {
        for processor in self.graph.processors_mut() {
            processor.prepare(setup);
        }
        for stage in &mut self.graph.stages {
            stage.stale = true;
        }
        self.allocate(setup);
    }

    fn reset(&mut self) {
        self.graph.reset();
        self.output.snap();
        self.mix.snap();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.frames;
        if !self.prepared {
            for (input, output) in block.inputs.into_iter().zip(&mut block.outputs) {
                output.copy_from_slice(input);
            }
            return;
        }
        self.sends_notes = !self.graph.out_notes.is_empty();
        self.sent_notes.clear();
        self.receive();
        self.notes.clear();
        for event in block.events {
            match event.kind {
                EventKind::Param { id, value } => {
                    if let Some(position) = self.macros.get_mut(id.0 as usize) {
                        if !value.is_nan() {
                            *position = value.clamp(0.0, 1.0);
                            self.graph.turn(id.0 as usize, *position, event.offset);
                        }
                    } else {
                        self.set_param(id, value);
                    }
                }
                _ => {
                    self.notes.push(*event);
                }
            }
        }
        let context = Context {
            frames,
            input: block.inputs,
            key: block.sidechain,
            notes: self.notes.as_slice(),
            transport: block.transport,
            sample_rate: self.sample_rate,
            deadline: self.deadline,
        };
        self.missed = self.graph.run(&context, &mut self.scratch);
        self.graph.mix_down(&context, &mut self.sum);
        self.collect_sent_notes();
        let [sum_left, sum_right] = &self.sum;
        let [out_left, out_right] = &mut block.outputs;
        for frame in 0..frames {
            let level = self.output.tick();
            let (mut left, mut right) = (sum_left[frame] * level, sum_right[frame] * level);
            if !self.instrument {
                let mix = self.mix.tick();
                let dry = [block.inputs[0][frame], block.inputs[1][frame]];
                let [l, r] = self.graph.dry.tick(dry);
                left = l * (1.0 - mix) + left * mix;
                right = r * (1.0 - mix) + right * mix;
            }
            out_left[frame] = left;
            out_right[frame] = right;
        }
        self.latency_changed |= self.graph.refresh();
        self.meter.record(MeterBlock {
            input: block.inputs,
            output: [&*block.outputs[0], &*block.outputs[1]],
            reduction_db: 0.0,
        });
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        if value.is_nan() {
            return;
        }
        if let Some(position) = self.macros.get_mut(id.0 as usize) {
            *position = value.clamp(0.0, 1.0);
            self.graph.apply_macros(&self.macros, Some(id.0 as usize));
            return;
        }
        match id.0 {
            OUTPUT => self.output.set(gain(value.min(OUTPUT_RANGE_DB.1))),
            MIX => self.mix.set(value.clamp(0.0, 1.0) as f32),
            _ => {}
        }
    }

    fn latency(&self) -> u32 {
        self.graph.latency as u32
    }

    fn take_latency_change(&mut self) -> bool {
        std::mem::take(&mut self.latency_changed)
    }

    fn sidechain_input(&self) -> bool {
        // Wiring changes while it plays, and the host asks only once.
        !self.instrument
    }

    fn accepts_notes(&self) -> bool {
        true
    }

    fn note_output(&self) -> Option<&[Event]> {
        (self.instrument && self.sends_notes).then(|| self.sent_notes.as_slice())
    }

    fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    fn missed_deadline(&self) -> bool {
        self.missed
    }

    fn set_offline(&mut self) {
        for processor in self.graph.processors_mut() {
            processor.set_offline();
        }
    }

    fn realtime_safe(&self) -> bool {
        self.realtime_safe
    }
}
