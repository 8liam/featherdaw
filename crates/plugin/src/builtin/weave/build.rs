//! Turning a saved chain into a graph and its node instances. UI thread.

use std::collections::HashMap;

use super::align::{Align, Ramp};
use super::graph::{Body, Feed, Graph, Keys, Link, Source, Stage, Unit};
use super::processor::gain;
use crate::chain::{Cable, Chain, ChainNode, NodeId, NodeKind, Port};
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::{ProcessSetup, Processor};
use crate::registry::{Controller, ProcessorKind, Registry};
use crate::state::ProcessorConfig;

/// The UI-thread side of one plugin node.
pub(super) struct NodeInstance {
    pub(super) controller: Option<Box<dyn Controller>>,
    pub(super) error: Option<PluginError>,
    /// Whether it was created in a helper process.
    pub(super) sandboxed: bool,
}

/// Creates the processor of one node.
pub(super) fn instantiate(
    registry: &Registry,
    config: &ProcessorConfig,
    setup: &ProcessSetup,
) -> (NodeInstance, Option<Box<dyn Processor>>) {
    let sandboxed = registry.sandboxes(config);
    match registry.instantiate(config, setup) {
        Ok(instance) => (
            NodeInstance {
                controller: Some(instance.controller),
                error: None,
                sandboxed,
            },
            Some(instance.processor),
        ),
        Err(error) => (
            NodeInstance {
                controller: None,
                error: Some(error),
                sandboxed,
            },
            None,
        ),
    }
}

/// Where a cable starts, once its node has a place in the schedule.
fn source(places: &HashMap<NodeId, usize>, from: NodeId, port: Port) -> Option<Source> {
    match (from, port) {
        (NodeId::INPUT, Port::Sidechain) => Some(Source::Key),
        (NodeId::INPUT, _) => Some(Source::Input),
        (node, _) => places.get(&node).copied().map(Source::Stage),
    }
}

fn feed(cable: &Cable, from: Source) -> Feed {
    Feed {
        ends: cable.ends,
        from,
        gain: Ramp::new(gain(f64::from(cable.gain_db))),
        align: Align::new(),
    }
}

fn body(
    node: &ChainNode,
    registry: &Registry,
    processors: &mut HashMap<NodeId, Box<dyn Processor>>,
) -> Option<Body> {
    match &node.kind {
        NodeKind::Input | NodeKind::Output => None,
        NodeKind::Keys {
            low,
            high,
            transpose,
        } => Some(Body::Keys(Keys {
            low: *low,
            high: *high,
            transpose: *transpose,
        })),
        NodeKind::Plugin {
            config,
            enabled,
            mix,
        } => Some(Body::Unit(Unit {
            processor: processors.remove(&node.id),
            instrument: registry
                .get(&config.processor)
                .is_some_and(|factory| factory.info().kind == ProcessorKind::Instrument),
            wet: Ramp::new(if *enabled { *mix } else { 0.0 }),
            dry: Align::new(),
            resting: false,
            enabled: *enabled,
        })),
    }
}

/// The schedule of `chain`. Nodes missing from `processors` take theirs from
/// the running graph, or pass audio when there is none. `params` finds the
/// parameters the macros move.
pub(super) fn graph(
    chain: &Chain,
    registry: &Registry,
    mut processors: HashMap<NodeId, Box<dyn Processor>>,
    params: impl Fn(NodeId) -> Vec<ParamDescriptor>,
) -> Graph {
    let mut graph = Graph::empty();
    let mut places = HashMap::new();
    for id in chain.order() {
        let Some(node) = chain.node(id) else { continue };
        let Some(body) = body(node, registry, &mut processors) else {
            continue;
        };
        let mut stage = Stage::new(id, body, chain.reaches(id, NodeId::OUTPUT));
        for cable in chain.cables.iter().filter(|cable| cable.ends.to == id) {
            let Some(from) = source(&places, cable.ends.from, cable.ends.from_port) else {
                continue;
            };
            match cable.ends.to_port {
                Port::Audio => stage.audio.push(feed(cable, from)),
                Port::Sidechain => stage.key.push(feed(cable, from)),
                Port::Notes => stage.notes.push(from),
            }
        }
        places.insert(id, graph.stages.len());
        graph.stages.push(stage);
    }
    for cable in chain
        .cables
        .iter()
        .filter(|cable| cable.ends.to == NodeId::OUTPUT)
    {
        let Some(from) = source(&places, cable.ends.from, cable.ends.from_port) else {
            continue;
        };
        if cable.ends.to_port == Port::Notes {
            graph.out_notes.push(from);
        } else {
            graph.out.push(feed(cable, from));
        }
    }
    let mut lists: HashMap<NodeId, Vec<ParamDescriptor>> = HashMap::new();
    for link in &chain.links {
        let list = lists.entry(link.node).or_insert_with(|| params(link.node));
        let param = list.iter().find(|param| param.id == link.param);
        if let (Some(&stage), Some(param)) = (places.get(&link.node), param) {
            graph.links.push(Link {
                link: *link,
                stage,
                param: param.clone(),
            });
        }
    }
    graph
}
