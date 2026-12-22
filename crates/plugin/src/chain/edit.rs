//! Checked changes to a chain. Each leaves the chain as it was on an error.

use super::config::*;
use super::types::{
    Cable, CableEnds, Chain, ChainError, ChainNode, MacroLink, NodeId, NodeKind, Port,
};
use crate::builtin::is_chain_host;
use crate::config::MIDI_KEY_MAX;
use crate::param::ParamId;
use crate::state::ProcessorConfig;

fn share(what: &'static str, value: f64) -> Result<(), ChainError> {
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(ChainError::BadShare { what, value })
    }
}

fn clamp_at(at: [f32; 2]) -> [f32; 2] {
    let axis = |value: f32, max: f32| {
        if value.is_finite() {
            value.clamp(0.0, max)
        } else {
            0.0
        }
    };
    [
        axis(at[0], NODE_POSITION_MAX[0]),
        axis(at[1], NODE_POSITION_MAX[1]),
    ]
}

fn check_kind(kind: &NodeKind) -> Result<(), ChainError> {
    match kind {
        NodeKind::Input | NodeKind::Output => Err(ChainError::FixedNode),
        NodeKind::Plugin { config, .. } if is_chain_host(&config.processor) => {
            Err(ChainError::Nested)
        }
        NodeKind::Plugin { mix, .. } => share("mix", f64::from(*mix)),
        &NodeKind::Keys {
            low,
            high,
            transpose,
        } => {
            if low <= high
                && high <= MIDI_KEY_MAX
                && (-KEYS_TRANSPOSE_MAX..=KEYS_TRANSPOSE_MAX).contains(&transpose)
            {
                Ok(())
            } else {
                Err(ChainError::BadKeys {
                    low,
                    high,
                    transpose,
                })
            }
        }
    }
}

impl CableEnds {
    /// An audio cable.
    pub fn audio(from: NodeId, to: NodeId) -> Self {
        Self::new(from, Port::Audio, to, Port::Audio)
    }

    /// A note cable.
    pub fn notes(from: NodeId, to: NodeId) -> Self {
        Self::new(from, Port::Notes, to, Port::Notes)
    }

    /// A cable between two ports.
    pub fn new(from: NodeId, from_port: Port, to: NodeId, to_port: Port) -> Self {
        Self {
            from,
            from_port,
            to,
            to_port,
        }
    }
}

impl Chain {
    /// The input and the output, with nothing between them.
    pub fn empty() -> Self {
        let fixed = |id, at, kind| ChainNode { id, at, kind };
        Self {
            nodes: vec![
                fixed(NodeId::INPUT, INPUT_AT, NodeKind::Input),
                fixed(NodeId::OUTPUT, OUTPUT_AT, NodeKind::Output),
            ],
            cables: Vec::new(),
            links: Vec::new(),
            macro_names: Default::default(),
        }
    }

    /// The audio input wired straight to the output.
    pub fn through() -> Self {
        let mut chain = Self::empty();
        chain.cables.push(Cable {
            ends: CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT),
            gain_db: 0.0,
        });
        chain
    }

    /// The notes played on one instrument.
    pub fn instrument(config: ProcessorConfig) -> Self {
        let mut chain = Self::empty();
        // An empty chain has room, and the wiring cannot loop.
        if let Ok(node) = chain.add_plugin(config, MIDDLE_AT) {
            let _ = chain.connect(CableEnds::notes(NodeId::INPUT, node), 0.0);
            let _ = chain.connect(CableEnds::audio(node, NodeId::OUTPUT), 0.0);
        }
        chain
    }

    /// The same chain with everything a file may get wrong left out: missing
    /// fixed nodes come back, repeated nodes, chains in chains, loose or
    /// looping cables and dead links go, and values are held to their range.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut clean = Self::empty();
        for id in [NodeId::INPUT, NodeId::OUTPUT] {
            if let (Some(from), Some(to)) = (self.node(id), clean.node_mut(id)) {
                to.at = clamp_at(from.at);
            }
        }
        for node in &self.nodes {
            let mut kind = node.kind.clone();
            if let NodeKind::Plugin { mix, config, .. } = &mut kind {
                *mix = if mix.is_finite() {
                    mix.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                config.state.normalize();
            }
            let _ = clean.insert(node.id, kind, node.at);
        }
        for cable in &self.cables {
            let gain = if cable.gain_db.is_finite() {
                cable.gain_db.clamp(CABLE_GAIN_MIN_DB, CABLE_GAIN_MAX_DB)
            } else {
                0.0
            };
            let _ = clean.connect(cable.ends, gain);
        }
        for link in &self.links {
            let _ = clean.link_macro(*link);
        }
        for (index, name) in self.macro_names.iter().enumerate() {
            let _ = clean.name_macro(index, name);
        }
        clean
    }

    /// The lowest id no node has.
    pub fn free_id(&self) -> NodeId {
        let mut id = NodeId(NodeId::OUTPUT.0 + 1);
        while self.node(id).is_some() {
            id.0 += 1;
        }
        id
    }

    /// Adds a node under a given id, without cables.
    pub fn insert(&mut self, id: NodeId, kind: NodeKind, at: [f32; 2]) -> Result<(), ChainError> {
        check_kind(&kind)?;
        if self.node(id).is_some() {
            return Err(ChainError::DuplicateNode(id));
        }
        if id.is_fixed() {
            return Err(ChainError::FixedNode);
        }
        if self.nodes.len() >= MAX_CHAIN_NODES {
            return Err(ChainError::Full {
                what: "nodes",
                limit: MAX_CHAIN_NODES,
            });
        }
        self.nodes.push(ChainNode {
            id,
            at: clamp_at(at),
            kind,
        });
        Ok(())
    }

    /// Adds a plugin at full wet, without cables.
    pub fn add_plugin(
        &mut self,
        config: ProcessorConfig,
        at: [f32; 2],
    ) -> Result<NodeId, ChainError> {
        let id = self.free_id();
        let kind = NodeKind::Plugin {
            config,
            enabled: true,
            mix: 1.0,
        };
        self.insert(id, kind, at)?;
        Ok(id)
    }

    /// Removes a node with its cables and macro links.
    pub fn remove(&mut self, id: NodeId) -> Result<(), ChainError> {
        if id.is_fixed() {
            return Err(ChainError::FixedNode);
        }
        self.node(id).ok_or(ChainError::UnknownNode(id))?;
        self.nodes.retain(|node| node.id != id);
        self.cables
            .retain(|cable| cable.ends.from != id && cable.ends.to != id);
        self.links.retain(|link| link.node != id);
        Ok(())
    }

    /// Moves a node in the graph editor.
    pub fn place(&mut self, id: NodeId, at: [f32; 2]) -> Result<(), ChainError> {
        self.node_mut(id).ok_or(ChainError::UnknownNode(id))?.at = clamp_at(at);
        Ok(())
    }

    /// Changes a plugin's wet share and on/off switch. `None` keeps a value.
    pub fn set_plugin(
        &mut self,
        id: NodeId,
        new_mix: Option<f32>,
        on: Option<bool>,
    ) -> Result<(), ChainError> {
        let node = self.node_mut(id).ok_or(ChainError::UnknownNode(id))?;
        let NodeKind::Plugin { mix, enabled, .. } = &mut node.kind else {
            return Err(ChainError::NotAPlugin(id));
        };
        if let Some(value) = new_mix {
            share("mix", f64::from(value))?;
            *mix = value;
        }
        if let Some(on) = on {
            *enabled = on;
        }
        Ok(())
    }

    /// Changes the range and transposition of a keys node.
    pub fn set_keys(
        &mut self,
        id: NodeId,
        low: u8,
        high: u8,
        transpose: i8,
    ) -> Result<(), ChainError> {
        let node = self.node_mut(id).ok_or(ChainError::UnknownNode(id))?;
        if !matches!(node.kind, NodeKind::Keys { .. }) {
            return Err(ChainError::NotKeys(id));
        }
        let kind = NodeKind::Keys {
            low,
            high,
            transpose,
        };
        check_kind(&kind)?;
        node.kind = kind;
        Ok(())
    }

    /// Runs a cable, or sets the gain of the one already there. A cable that
    /// would close a loop is refused.
    pub fn connect(&mut self, ends: CableEnds, gain_db: f32) -> Result<(), ChainError> {
        if !(CABLE_GAIN_MIN_DB..=CABLE_GAIN_MAX_DB).contains(&gain_db) {
            return Err(ChainError::BadGain(gain_db));
        }
        let CableEnds {
            from,
            from_port,
            to,
            to_port,
        } = ends;
        let source = self.node(from).ok_or(ChainError::UnknownNode(from))?;
        let target = self.node(to).ok_or(ChainError::UnknownNode(to))?;
        if !source.kind.has_output(from_port)
            || !target.kind.has_input(to_port)
            || (from_port == Port::Notes) != (to_port == Port::Notes)
        {
            return Err(ChainError::BadPorts {
                from,
                from_port,
                to,
                to_port,
            });
        }
        if let Some(cable) = self.cables.iter_mut().find(|cable| cable.ends == ends) {
            cable.gain_db = gain_db;
            return Ok(());
        }
        if self.reaches(to, from) {
            return Err(ChainError::Cycle { from, to });
        }
        if self.cables.len() >= MAX_CHAIN_CABLES {
            return Err(ChainError::Full {
                what: "cables",
                limit: MAX_CHAIN_CABLES,
            });
        }
        self.cables.push(Cable { ends, gain_db });
        Ok(())
    }

    /// Removes a cable.
    pub fn disconnect(&mut self, ends: CableEnds) -> Result<(), ChainError> {
        let at = self
            .cables
            .iter()
            .position(|cable| cable.ends == ends)
            .ok_or(ChainError::UnknownCable {
                from: ends.from,
                to: ends.to,
            })?;
        self.cables.remove(at);
        Ok(())
    }

    /// Links a parameter to a macro, replacing the link it had.
    pub fn link_macro(&mut self, mut link: MacroLink) -> Result<(), ChainError> {
        if usize::from(link.knob) >= MACRO_COUNT {
            return Err(ChainError::BadMacro(usize::from(link.knob) + 1));
        }
        share("range start", link.min)?;
        share("range end", link.max)?;
        // Few enough digits to read back from a file as the same number.
        for end in [&mut link.min, &mut link.max] {
            *end = (*end * LINK_RANGE_STEPS).round() / LINK_RANGE_STEPS;
        }
        let node = self
            .node(link.node)
            .ok_or(ChainError::UnknownNode(link.node))?;
        if node.kind.processor().is_none() {
            return Err(ChainError::NotAPlugin(link.node));
        }
        if let Some(old) = self
            .links
            .iter_mut()
            .find(|old| old.node == link.node && old.param == link.param)
        {
            *old = link;
            return Ok(());
        }
        if self.links.len() >= MAX_CHAIN_LINKS {
            return Err(ChainError::Full {
                what: "macro links",
                limit: MAX_CHAIN_LINKS,
            });
        }
        self.links.push(link);
        Ok(())
    }

    /// Frees a parameter from the macro that moves it.
    pub fn unlink_macro(
        &mut self,
        knob: usize,
        node: NodeId,
        param: ParamId,
    ) -> Result<(), ChainError> {
        let at = self
            .links
            .iter()
            .position(|link| {
                usize::from(link.knob) == knob && link.node == node && link.param == param
            })
            .ok_or(ChainError::UnknownLink {
                knob: knob + 1,
                node,
                param: param.0,
            })?;
        self.links.remove(at);
        Ok(())
    }

    /// Names macro `index`, from 0. An empty name shows its number again.
    pub fn name_macro(&mut self, index: usize, name: &str) -> Result<(), ChainError> {
        let slot = self
            .macro_names
            .get_mut(index)
            .ok_or(ChainError::BadMacro(index + 1))?;
        *slot = name.trim().chars().take(MAX_MACRO_NAME_CHARS).collect();
        Ok(())
    }
}
