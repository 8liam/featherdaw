//! Editing the chain of a Weave or Weave Synth.

use studio_core::{Edit, EditError, ProcessorKey, Project};
use studio_plugin::builtin::chain_of;
use studio_plugin::chain::{CableEnds, Chain, ChainError, MacroLink, NodeId, NodeKind, Port};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

use super::presets::factory_config;
use super::types::Built;
use crate::command::ChainOp;
use crate::error::{ControlError, Invalid};
use crate::model::{PortSpec, ProcessorOwner};
use crate::view::Response;

/// The chain an owner's processor plays.
pub(crate) fn chain(project: &Project, owner: ProcessorOwner) -> Result<Chain, ControlError> {
    let key = ProcessorKey::from(owner);
    let config = project.processor(key).ok_or(EditError::NoProcessor(key))?;
    chain_of(&config.processor, &config.state)
        .ok_or_else(|| Invalid::NotAChain(config.processor.0.clone()).into())
}

/// Applies `ops` in order as one change. Any that fails names its place in
/// the list, and none of them happens.
pub(super) fn edit(
    project: &Project,
    owner: ProcessorOwner,
    ops: &[ChainOp],
) -> Result<Built, ControlError> {
    if ops.is_empty() {
        return Err(Invalid::NoChainOps.into());
    }
    let key = ProcessorKey::from(owner);
    let mut chain = chain(project, owner)?;
    let mut added = Vec::new();
    for (index, op) in ops.iter().enumerate() {
        added.extend(step(&mut chain, op, index)?.map(|node| node.0));
    }
    let mut config = project
        .processor(key)
        .ok_or(EditError::NoProcessor(key))?
        .clone();
    config.state.chain = Some(Box::new(chain));
    let edits = vec![Edit::SetProcessor {
        target: key,
        config,
    }];
    Ok(Built::new(edits, Response::ChainEdited { added }))
}

/// Applies the op at `index` of a list. Returns the node it added, if any.
pub(crate) fn step(
    chain: &mut Chain,
    op: &ChainOp,
    index: usize,
) -> Result<Option<NodeId>, ControlError> {
    let refused = |error: ChainError| ControlError::from(Invalid::Chain { op: index, error });
    let done = |result: Result<(), ChainError>| result.map(|()| None).map_err(refused);
    match op {
        ChainOp::Add {
            processor,
            preset,
            node,
        } => {
            let config = new_node(processor.as_deref(), preset.as_deref())?;
            let id = node.map_or_else(|| chain.free_id(), NodeId);
            let at = chain.open_place();
            let kind = NodeKind::Plugin {
                config,
                enabled: true,
                mix: 1.0,
            };
            chain.insert(id, kind, at).map_err(refused)?;
            Ok(Some(id))
        }
        ChainOp::Keys {
            node,
            low,
            high,
            transpose,
        } => {
            if let Some(id) = node.map(NodeId).filter(|id| chain.node(*id).is_some()) {
                return done(chain.set_keys(id, *low, *high, *transpose));
            }
            let id = node.map_or_else(|| chain.free_id(), NodeId);
            let kind = NodeKind::Keys {
                low: *low,
                high: *high,
                transpose: *transpose,
            };
            let at = chain.open_place();
            chain.insert(id, kind, at).map_err(refused)?;
            Ok(Some(id))
        }
        ChainOp::Remove { node } => done(chain.remove(NodeId(*node))),
        ChainOp::Connect {
            from,
            to,
            from_port,
            to_port,
            gain_db,
        } => {
            let ends = ends(chain, (*from, *from_port), (*to, *to_port));
            done(chain.connect(ends, *gain_db))
        }
        ChainOp::Disconnect {
            from,
            to,
            from_port,
            to_port,
        } => {
            let ends = ends(chain, (*from, *from_port), (*to, *to_port));
            done(chain.disconnect(ends))
        }
        ChainOp::Set {
            node,
            mix,
            enabled,
            at,
        } => {
            let id = NodeId(*node);
            if mix.is_some() || enabled.is_some() {
                chain.set_plugin(id, *mix, *enabled).map_err(refused)?;
            }
            done(at.map_or(Ok(()), |at| chain.place(id, at)))
        }
        ChainOp::Param { node, param, value } => {
            if value.is_some_and(|value| !value.is_finite()) {
                return Err(Invalid::NonFinite.into());
            }
            let config = plugin_mut(chain, NodeId(*node)).map_err(refused)?;
            config.state.set_param(ParamId(*param), *value);
            Ok(None)
        }
        ChainOp::Map {
            number,
            node,
            param,
            min,
            max,
            curve,
        } => {
            let knob = knob(*number).map_err(refused)?;
            done(chain.link_macro(MacroLink {
                knob: knob as u8,
                node: NodeId(*node),
                param: ParamId(*param),
                min: *min,
                max: *max,
                curve: (*curve).into(),
            }))
        }
        ChainOp::Unmap {
            number,
            node,
            param,
        } => {
            let knob = knob(*number).map_err(refused)?;
            done(chain.unlink_macro(knob, NodeId(*node), ParamId(*param)))
        }
        ChainOp::Name { number, name } => {
            let knob = knob(*number).map_err(refused)?;
            done(chain.name_macro(knob, name))
        }
    }
}

/// Macros count from 1 outside and from 0 inside.
fn knob(number: u8) -> Result<usize, ChainError> {
    usize::from(number)
        .checked_sub(1)
        .ok_or(ChainError::BadMacro(0))
}

fn plugin_mut(chain: &mut Chain, id: NodeId) -> Result<&mut ProcessorConfig, ChainError> {
    let node = chain.node_mut(id).ok_or(ChainError::UnknownNode(id))?;
    node.kind.processor_mut().ok_or(ChainError::NotAPlugin(id))
}

fn new_node(
    processor: Option<&str>,
    preset: Option<&str>,
) -> Result<ProcessorConfig, ControlError> {
    let processor = processor.map(ProcessorId::new);
    match (processor, preset) {
        (None, None) => Err(Invalid::NoNodeProcessor.into()),
        (Some(processor), None) => Ok(ProcessorConfig::new(processor)),
        (processor, Some(preset)) => factory_config(preset, processor.as_ref()),
    }
}

/// The cable an op means. A side without a port carries notes when the other
/// one does or either node is a note filter, else audio.
fn ends(
    chain: &Chain,
    (from, from_port): (u32, Option<PortSpec>),
    (to, to_port): (u32, Option<PortSpec>),
) -> CableEnds {
    let (from, to) = (NodeId(from), NodeId(to));
    let filter = |id: NodeId| {
        chain
            .node(id)
            .is_some_and(|node| matches!(node.kind, NodeKind::Keys { .. }))
    };
    let notes = [from_port, to_port].contains(&Some(PortSpec::Notes)) || filter(from) || filter(to);
    let default = if notes { Port::Notes } else { Port::Audio };
    CableEnds::new(
        from,
        from_port.map_or(default, Port::from),
        to,
        to_port.map_or(default, Port::from),
    )
}
