//! The UI-thread half: owns the node controllers and sends changes of the
//! saved chain to the running graph without stopping it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use rtrb::{Consumer, Producer};

use super::build::{self, NodeInstance};
use super::config::*;
use super::graph::Graph;
use super::processor::{Message, WeaveProcessor, gain};
use crate::chain::config::MACRO_COUNT;
use crate::chain::{Cable, CableEnds, Chain, NodeId, NodeKind, Port};
use crate::error::PluginError;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};
use crate::processor::{ProcessSetup, Processor};
use crate::registry::{Controller, ProcessorInstance, Registry};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// The controller of a chain processor, with a controller per plugin node.
pub struct ChainController {
    id: ProcessorId,
    params: Vec<ParamDescriptor>,
    /// The chain the audio thread plays, as the project last had it.
    chain: Chain,
    nodes: HashMap<NodeId, NodeInstance>,
    /// Nodes to create again on the next `update`.
    reload: HashSet<NodeId>,
    outbox: Producer<Message>,
    garbage: Consumer<Box<Graph>>,
    setup: ProcessSetup,
    realtime_safe: bool,
    meter: Arc<MeterTap>,
}

/// Whether a processor plays a chain.
pub fn is_chain_host(id: &ProcessorId) -> bool {
    matches!(id.as_str(), WEAVE_ID | WEAVE_SYNTH_ID)
}

/// The chain a chain processor plays with this state: the saved one, or what
/// a new one starts with. `None` for every other processor.
pub fn chain_of(id: &ProcessorId, state: &ProcessorState) -> Option<Chain> {
    if !is_chain_host(id) {
        return None;
    }
    Some(match &state.chain {
        Some(chain) => chain.sanitized(),
        None if id.as_str() == WEAVE_SYNTH_ID => Chain::instrument(
            crate::state::ProcessorConfig::new(ProcessorId::new(crate::builtin::SYNTH_ID)),
        ),
        None => Chain::through(),
    })
}

/// The name of macro `index` in parameter lists: its number, then the name
/// the user gave it.
fn macro_name(chain: &Chain, index: usize) -> String {
    let number = index + 1;
    match chain.macro_names.get(index).map(String::as_str) {
        None | Some("") => format!("Macro {number}"),
        Some(name) => format!("M{number} {name}"),
    }
}

/// The parameters the outside sees: the macros, then the output.
pub(super) fn params(id: &ProcessorId, chain: &Chain) -> Vec<ParamDescriptor> {
    let macros = (0..MACRO_COUNT).map(|index| {
        let mut param = crate::builtin::effect::percent_param(index as u32, "", (0.0, 1.0), 0.0);
        param.name = macro_name(chain, index).into();
        param
    });
    let output = ParamDescriptor::continuous(
        OUTPUT,
        OUTPUT_NAME,
        OUTPUT_RANGE_DB,
        0.0,
        ParamUnit::Decibels,
        ParamCurve::Linear,
    );
    let mix = (id.as_str() == WEAVE_ID)
        .then(|| crate::builtin::effect::percent_param(MIX, MIX_NAME, (0.0, 1.0), 1.0));
    macros.chain([output]).chain(mix).collect()
}

/// Lowest key, highest key and transposition of a key filter.
type KeyRange = (u8, u8, i8);
/// Every node, with its range if it is a key filter, and every cable.
type Wiring = (Vec<(NodeId, Option<KeyRange>)>, Vec<CableEnds>);
/// Every key filter with its range, and every note cable.
type NoteWiring = (Vec<(NodeId, KeyRange)>, Vec<CableEnds>);

/// The parts of a chain that need a new graph when they change.
fn wiring(chain: &Chain) -> Wiring {
    let nodes = chain
        .nodes
        .iter()
        .map(|node| match node.kind {
            NodeKind::Keys {
                low,
                high,
                transpose,
            } => (node.id, Some((low, high, transpose))),
            _ => (node.id, None),
        })
        .collect();
    (nodes, chain.cables.iter().map(|cable| cable.ends).collect())
}

/// What decides which notes go where.
fn note_wiring(chain: &Chain) -> NoteWiring {
    let keys = chain
        .nodes
        .iter()
        .filter_map(|node| match node.kind {
            NodeKind::Keys {
                low,
                high,
                transpose,
            } => Some((node.id, (low, high, transpose))),
            _ => None,
        })
        .collect();
    let cables = chain.cables.iter().map(|cable| cable.ends);
    (
        keys,
        cables.filter(|ends| ends.to_port == Port::Notes).collect(),
    )
}

/// Creates a chain processor with every node.
pub(super) fn create(
    id: &ProcessorId,
    registry: &Registry,
    state: &ProcessorState,
    setup: &ProcessSetup,
) -> Result<ProcessorInstance, PluginError> {
    let chain = chain_of(id, state).ok_or_else(|| PluginError::UnknownProcessor(id.clone()))?;
    let mut nodes = HashMap::new();
    let mut processors = HashMap::new();
    for (node, config) in chain.processors() {
        let (instance, processor) = build::instantiate(registry, config, setup);
        nodes.insert(node, instance);
        processors.extend(processor.map(|processor| (node, processor)));
    }
    let graph = build::graph(&chain, registry, processors, |node| {
        node_params(&nodes, node)
    });
    let (outbox, inbox) = rtrb::RingBuffer::new(MESSAGE_CAPACITY);
    let (full, garbage) = rtrb::RingBuffer::new(GARBAGE_CAPACITY);
    let meter = MeterTap::shared();
    let mut processor = WeaveProcessor::new(
        Box::new(graph),
        inbox,
        full,
        Arc::clone(&meter),
        id.as_str() == WEAVE_SYNTH_ID,
    );
    let params = params(id, &chain);
    crate::builtin::factory::apply_params(&mut processor, &params, state);
    processor.graph.start_held(setup);
    let realtime_safe = processor.realtime_safe();
    Ok(ProcessorInstance {
        controller: Box::new(ChainController {
            id: id.clone(),
            params,
            chain,
            nodes,
            reload: HashSet::new(),
            outbox,
            garbage,
            setup: *setup,
            realtime_safe,
            meter,
        }),
        processor: Box::new({
            processor.allocate(setup);
            processor
        }),
    })
}

fn node_params(nodes: &HashMap<NodeId, NodeInstance>, node: NodeId) -> Vec<ParamDescriptor> {
    nodes
        .get(&node)
        .and_then(|node| node.controller.as_ref())
        .map(|controller| controller.params().to_vec())
        .unwrap_or_default()
}

impl ChainController {
    /// The chain being played.
    pub fn chain(&self) -> &Chain {
        &self.chain
    }

    /// The plugin nodes with an instance or an error.
    pub fn node_ids(&self) -> Vec<NodeId> {
        let mut ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The controller of a plugin node.
    pub fn node(&self, id: NodeId) -> Option<&dyn Controller> {
        self.nodes.get(&id)?.controller.as_deref()
    }

    /// The controller of a plugin node, for its editor.
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut (dyn Controller + 'static)> {
        self.nodes.get_mut(&id)?.controller.as_deref_mut()
    }

    /// Why a node could not be created, such as a missing plugin.
    pub fn node_error(&self, id: NodeId) -> Option<&PluginError> {
        self.nodes.get(&id)?.error.as_ref()
    }

    /// Creates a node again on the next `update`, such as a crashed plugin.
    /// Returns whether there is such a node.
    pub fn reload(&mut self, id: NodeId) -> bool {
        let known = self.nodes.contains_key(&id);
        if known {
            self.reload.insert(id);
        }
        known
    }

    /// Tries the nodes that failed again on the next `update`.
    pub fn retry_failed(&mut self) {
        let failed = self.nodes.iter().filter(|(_, node)| node.error.is_some());
        self.reload.extend(failed.map(|(id, _)| *id));
    }

    /// Whether a node runs, or failed to start, in a helper process.
    pub fn node_sandboxed(&self, id: NodeId) -> bool {
        self.nodes.get(&id).is_some_and(|node| node.sandboxed)
    }

    /// Whether `update` has something to do even for an unchanged chain: a
    /// node to create again, or one that belongs in another process now.
    pub fn needs_update(&self, registry: &Registry) -> bool {
        !self.reload.is_empty()
            || self
                .chain
                .processors()
                .any(|(id, config)| self.node_sandboxed(id) != registry.sandboxes(config))
    }

    /// Copies each node's own data into `chain`, for saving. With `keep` the
    /// chain is the project's, and later updates compare with it.
    pub fn capture(&mut self, chain: &mut Chain, keep: bool) {
        for (id, config) in chain.processors_mut() {
            let Some(controller) = self
                .nodes
                .get_mut(&id)
                .and_then(|node| node.controller.as_mut())
            else {
                continue;
            };
            let same = |own: &&mut crate::state::ProcessorConfig| own.processor == config.processor;
            let Some(own) = self.chain.processor_mut(id).filter(same) else {
                continue;
            };
            if let Some(blob) = controller.save_blob()
                && blob != config.state.blob
            {
                config.state.blob = blob;
                if keep {
                    own.state.blob.clone_from(&config.state.blob);
                }
            }
        }
    }

    /// Moves a parameter of a node while a control is dragged. A parameter a
    /// macro holds stays where the macro puts it.
    pub fn set_node_param(&mut self, node: NodeId, id: ParamId, value: f64) {
        if self.chain.link(node, id).is_none() {
            let _ = self.outbox.push(Message::Param { node, id, value });
        }
    }

    /// Moves a cable's gain while a control is dragged.
    pub fn set_cable_gain(&mut self, ends: CableEnds, gain_db: f32) {
        let gain = gain(f64::from(gain_db));
        let _ = self.outbox.push(Message::Gain { ends, gain });
    }

    /// Whether a node keeps its instance in `next`.
    fn keeps(&self, registry: &Registry, next: &Chain, id: NodeId) -> bool {
        !self.reload.contains(&id)
            && self.nodes.contains_key(&id)
            && self
                .chain
                .processor(id)
                .zip(next.processor(id))
                .is_some_and(|(old, new)| {
                    old.processor == new.processor
                        && old.state.blob == new.state.blob
                        && self.node_sandboxed(id) == registry.sandboxes(new)
                })
    }

    /// Brings the running graph in line with `state`. Nodes that stay keep
    /// their instance, so their sound and a plugin's unsaved state carry on.
    /// Returns false when it cannot, and the whole chain has to be created
    /// again: nothing runs the graph, too much is waiting, or the first
    /// plugin that may allocate comes in.
    pub fn update(&mut self, registry: &Registry, state: &ProcessorState) -> bool {
        while self.garbage.pop().is_ok() {}
        let Some(next) = chain_of(&self.id, state) else {
            return false;
        };
        if self.outbox.is_abandoned() {
            return false;
        }
        let mut processors = HashMap::new();
        let mut instances = HashMap::new();
        for (id, config) in next.processors() {
            if self.keeps(registry, &next, id) {
                continue;
            }
            let mut config = config.clone();
            self.latest_blob(id, &mut config);
            let (instance, processor) = build::instantiate(registry, &config, &self.setup);
            if self.realtime_safe
                && processor
                    .as_ref()
                    .is_some_and(|processor| !processor.realtime_safe())
            {
                return false;
            }
            instances.insert(id, instance);
            processors.extend(processor.map(|processor| (id, processor)));
        }
        let rewire = !instances.is_empty()
            || wiring(&self.chain) != wiring(&next)
            || self.chain.links != next.links;
        let mut messages = Vec::new();
        self.value_changes(&next, &instances, rewire, &mut messages);
        if self.outbox.slots() <= messages.len() {
            return false;
        }
        for message in &messages {
            if let Message::Param { node, id, value } = message
                && let Some(controller) = self.node_mut(*node)
            {
                controller.host_param_changed(*id, *value);
            }
        }
        self.nodes.retain(|id, _| next.processor(*id).is_some());
        self.nodes.extend(instances);
        if rewire {
            let mut graph = build::graph(&next, registry, processors, |node| {
                node_params(&self.nodes, node)
            });
            graph.release = note_wiring(&self.chain) != note_wiring(&next);
            graph.allocate(&self.setup);
            let _ = self.outbox.push(Message::Graph(Box::new(graph)));
        }
        for message in messages {
            let _ = self.outbox.push(message);
        }
        self.reload.clear();
        self.params = params(&self.id, &next);
        self.chain = next;
        true
    }

    /// Puts the last state of a node that is created again into `config`,
    /// unless the project replaced it.
    fn latest_blob(&mut self, id: NodeId, config: &mut crate::state::ProcessorConfig) {
        let unchanged = self.chain.processor(id).is_some_and(|old| {
            old.processor == config.processor && old.state.blob == config.state.blob
        });
        if unchanged && let Some(blob) = self.node_mut(id).and_then(|node| node.save_blob()) {
            config.state.blob = blob;
        }
    }

    /// The parameter, mix and gain changes of nodes and cables that stay.
    fn value_changes(
        &self,
        next: &Chain,
        fresh: &HashMap<NodeId, NodeInstance>,
        rewire: bool,
        messages: &mut Vec<Message>,
    ) {
        for node in &next.nodes {
            let NodeKind::Plugin {
                config,
                enabled,
                mix,
            } = &node.kind
            else {
                continue;
            };
            let Some(old) = self.chain.node(node.id) else {
                continue;
            };
            let NodeKind::Plugin {
                config: old_config,
                enabled: old_enabled,
                mix: old_mix,
            } = &old.kind
            else {
                continue;
            };
            if fresh.contains_key(&node.id) {
                continue;
            }
            // A new graph carries the wet share itself.
            if !rewire && (enabled, mix) != (old_enabled, old_mix) {
                messages.push(Message::Wet {
                    node: node.id,
                    mix: *mix,
                    enabled: *enabled,
                });
            }
            let descriptors = self.node(node.id).map(Controller::params);
            let default = |id: ParamId| {
                descriptors?
                    .iter()
                    .find(|param| param.id == id)
                    .map(|param| param.default)
            };
            let ids: BTreeSet<ParamId> = config
                .state
                .params
                .iter()
                .chain(&old_config.state.params)
                .map(|param| param.id)
                .chain(
                    self.chain
                        .links
                        .iter()
                        .filter(|link| link.node == node.id)
                        .map(|link| link.param),
                )
                .collect();
            for id in ids {
                if next.link(node.id, id).is_some() {
                    continue;
                }
                let value = |state: &ProcessorState| state.param(id).or_else(|| default(id));
                let freed = self.chain.link(node.id, id).is_some();
                if let Some(wanted) = value(&config.state)
                    && (freed || value(&old_config.state) != Some(wanted))
                {
                    messages.push(Message::Param {
                        node: node.id,
                        id,
                        value: wanted,
                    });
                }
            }
        }
        if rewire {
            return;
        }
        let old_gain = |ends: CableEnds| {
            self.chain
                .cables
                .iter()
                .find(|cable: &&Cable| cable.ends == ends)
                .map(|cable| cable.gain_db)
        };
        for cable in &next.cables {
            if old_gain(cable.ends) != Some(cable.gain_db) {
                messages.push(Message::Gain {
                    ends: cable.ends,
                    gain: gain(f64::from(cable.gain_db)),
                });
            }
        }
    }
}

impl Controller for ChainController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }

    fn idle(&mut self) {
        while self.garbage.pop().is_ok() {}
        for node in self.nodes.values_mut() {
            if let Some(controller) = &mut node.controller {
                controller.idle();
            }
        }
    }

    fn chain(&self) -> Option<&ChainController> {
        Some(self)
    }

    fn chain_mut(&mut self) -> Option<&mut ChainController> {
        Some(self)
    }
}
