//! Reading a chain.

use super::config::{MAX_CHAIN_NODES, MIDDLE_AT, PLACE_ROWS, PLACE_STEP};
use super::types::{Chain, ChainNode, MacroCurve, MacroLink, NodeId, NodeKind, Port};
use crate::param::{ParamDescriptor, ParamId};
use crate::state::ProcessorConfig;

impl NodeKind {
    /// Whether signals leave the node by `port`.
    pub fn has_output(&self, port: Port) -> bool {
        match self {
            Self::Input => true,
            Self::Output => false,
            Self::Plugin { .. } => port == Port::Audio,
            Self::Keys { .. } => port == Port::Notes,
        }
    }

    /// Whether signals can enter the node by `port`. Whether a plugin reads
    /// that input is for the caller, who can ask the registry.
    pub fn has_input(&self, port: Port) -> bool {
        match self {
            Self::Input => false,
            Self::Output => port != Port::Sidechain,
            Self::Plugin { .. } => true,
            Self::Keys { .. } => port == Port::Notes,
        }
    }

    /// The processor of a plugin node.
    pub fn processor(&self) -> Option<&ProcessorConfig> {
        match self {
            Self::Plugin { config, .. } => Some(config),
            Self::Input | Self::Output | Self::Keys { .. } => None,
        }
    }

    /// The processor of a plugin node, to change.
    pub fn processor_mut(&mut self) -> Option<&mut ProcessorConfig> {
        match self {
            Self::Plugin { config, .. } => Some(config),
            Self::Input | Self::Output | Self::Keys { .. } => None,
        }
    }
}

impl Chain {
    /// The node with this id.
    pub fn node(&self, id: NodeId) -> Option<&ChainNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The node with this id, to change.
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut ChainNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    /// The processor of a plugin node.
    pub fn processor(&self, id: NodeId) -> Option<&ProcessorConfig> {
        self.node(id)?.kind.processor()
    }

    /// The processor of a plugin node, to change.
    pub fn processor_mut(&mut self, id: NodeId) -> Option<&mut ProcessorConfig> {
        self.node_mut(id)?.kind.processor_mut()
    }

    /// Every plugin node with its processor.
    pub fn processors(&self) -> impl Iterator<Item = (NodeId, &ProcessorConfig)> {
        self.nodes
            .iter()
            .filter_map(|node| Some((node.id, node.kind.processor()?)))
    }

    /// Every plugin node with its processor, to change.
    pub fn processors_mut(&mut self) -> impl Iterator<Item = (NodeId, &mut ProcessorConfig)> {
        self.nodes
            .iter_mut()
            .filter_map(|node| Some((node.id, node.kind.processor_mut()?)))
    }

    /// The link that moves a parameter. A parameter has one at most.
    pub fn link(&self, node: NodeId, param: ParamId) -> Option<&MacroLink> {
        self.links
            .iter()
            .find(|link| link.node == node && link.param == param)
    }

    /// A free spot between the input and the output for the next node. It
    /// keeps clear of cables where it can: a node over a cable looks wired to
    /// it.
    pub fn open_place(&self) -> [f32; 2] {
        let [left, top] = MIDDLE_AT;
        let free: Vec<[f32; 2]> = (0..MAX_CHAIN_NODES)
            .map(|step| {
                let (column, row) = (step / PLACE_ROWS, step % PLACE_ROWS);
                [
                    left + column as f32 * PLACE_STEP[0],
                    top + row as f32 * PLACE_STEP[1],
                ]
            })
            .filter(|at| {
                self.nodes.iter().all(|node| {
                    (node.at[0] - at[0]).abs() >= PLACE_STEP[0]
                        || (node.at[1] - at[1]).abs() >= PLACE_STEP[1]
                })
            })
            .collect();
        free.iter()
            .find(|at| !self.crosses_cable(**at))
            .or(free.first())
            .copied()
            .unwrap_or(MIDDLE_AT)
    }

    /// Whether a cable passes within a row of a node placed at `at`, taking
    /// cables as straight lines.
    fn crosses_cable(&self, at: [f32; 2]) -> bool {
        self.cables.iter().any(|cable| {
            let ends = self.node(cable.ends.from).zip(self.node(cable.ends.to));
            ends.is_some_and(|(from, to)| {
                let along = (at[0] - from.at[0]) / (to.at[0] - from.at[0]);
                let height = from.at[1] + along * (to.at[1] - from.at[1]);
                along > 0.0 && along < 1.0 && (height - at[1]).abs() < PLACE_STEP[1]
            })
        })
    }

    /// Whether signals from `from` reach `to`, or they are the same node.
    pub fn reaches(&self, from: NodeId, to: NodeId) -> bool {
        let mut seen = vec![from];
        let mut next = 0;
        while let Some(&at) = seen.get(next) {
            if at == to {
                return true;
            }
            for cable in &self.cables {
                if cable.ends.from == at && !seen.contains(&cable.ends.to) {
                    seen.push(cable.ends.to);
                }
            }
            next += 1;
        }
        false
    }

    /// The nodes in an order where each comes after everything that feeds
    /// it. Nodes without that relation keep their place in the list, so the
    /// order is the same every time. Nodes on a cycle are left out.
    pub fn order(&self) -> Vec<NodeId> {
        let mut done: Vec<NodeId> = Vec::with_capacity(self.nodes.len());
        while let Some(node) = self.nodes.iter().find(|node| {
            !done.contains(&node.id)
                && self
                    .cables
                    .iter()
                    .filter(|cable| cable.ends.to == node.id)
                    .all(|cable| done.contains(&cable.ends.from))
        }) {
            done.push(node.id);
        }
        done
    }
}

impl MacroCurve {
    /// The share of the range, 0 to 1, with the macro at `position`.
    pub fn shape(self, position: f64) -> f64 {
        let x = position.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::SlowStart => x * x,
            Self::FastStart => 1.0 - (1.0 - x) * (1.0 - x),
            Self::Smooth => x * x * (3.0 - 2.0 * x),
        }
    }
}

impl MacroLink {
    /// The plain value `param` takes with the macro at `position`.
    pub fn value(&self, param: &ParamDescriptor, position: f64) -> f64 {
        let share = self.curve.shape(position);
        param.from_normalized(self.min + (self.max - self.min) * share)
    }
}
