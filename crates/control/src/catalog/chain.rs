//! Reading a chain and checking edits of one against the registry.

use studio_core::{ProcessorKey, Project};
use studio_plugin::chain::{Chain, ChainNode, NodeId, NodeKind, Port};
use studio_plugin::{
    ParamDescriptor, ParamId, ProcessorConfig, ProcessorId, ProcessorKind, Registry,
};

use super::catalog::{check_param, instantiate};
use crate::apply::{chain, chain_step};
use crate::command::ChainOp;
use crate::error::{ControlError, Invalid};
use crate::model::ProcessorOwner;
use crate::view::{
    ChainCableView, ChainLinkView, ChainMacroView, ChainNodeKind, ChainNodeView, ChainParamView,
    ChainView,
};

/// The chain of an owner with the names and values of what is set in it.
pub(super) fn view(
    registry: &Registry,
    project: &Project,
    owner: ProcessorOwner,
) -> Result<ChainView, ControlError> {
    let chain = chain(project, owner)?;
    let host = project.processor(ProcessorKey::from(owner));
    let macros = chain
        .macro_names
        .iter()
        .enumerate()
        .map(|(knob, name)| ChainMacroView {
            number: knob as u8 + 1,
            name: name.clone(),
            value: host
                .and_then(|host| host.state.param(ParamId(knob as u32)))
                .unwrap_or(0.0),
            links: chain
                .links
                .iter()
                .filter(|link| usize::from(link.knob) == knob)
                .map(|link| ChainLinkView {
                    node: link.node.0,
                    param: link.param.0,
                    min: link.min,
                    max: link.max,
                    curve: link.curve.into(),
                })
                .collect(),
        })
        .collect();
    let cables = chain
        .cables
        .iter()
        .map(|cable| ChainCableView {
            from: cable.ends.from.0,
            from_port: cable.ends.from_port.into(),
            to: cable.ends.to.0,
            to_port: cable.ends.to_port.into(),
            gain_db: cable.gain_db,
        })
        .collect();
    Ok(ChainView {
        nodes: chain
            .nodes
            .iter()
            .map(|node| node_view(registry, &chain, node))
            .collect(),
        cables,
        macros,
    })
}

fn node_view(registry: &Registry, chain: &Chain, node: &ChainNode) -> ChainNodeView {
    let kind = match &node.kind {
        NodeKind::Input => ChainNodeKind::Input,
        NodeKind::Output => ChainNodeKind::Output,
        NodeKind::Keys {
            low,
            high,
            transpose,
        } => ChainNodeKind::Keys {
            low: *low,
            high: *high,
            transpose: *transpose,
        },
        NodeKind::Plugin {
            config,
            enabled,
            mix,
        } => {
            let list = params(registry, config);
            let held = |id| chain.link(node.id, id).is_some();
            ChainNodeKind::Plugin {
                processor: config.processor.0.clone(),
                missing: list.is_none(),
                enabled: *enabled,
                mix: *mix,
                params: list
                    .iter()
                    .flatten()
                    .filter_map(|param| {
                        let saved = config.state.param(param.id);
                        (saved.is_some() || held(param.id)).then(|| ChainParamView {
                            id: param.id.0,
                            name: param.name.to_string(),
                            value: saved.unwrap_or(param.default),
                        })
                    })
                    .collect(),
            }
        }
    };
    ChainNodeView {
        id: node.id.0,
        at: node.at,
        kind,
    }
}

/// The parameters of a node, `None` when its plugin cannot be created.
fn params(registry: &Registry, config: &ProcessorConfig) -> Option<Vec<ParamDescriptor>> {
    let instance = instantiate(registry, config).ok()?;
    Some(instance.controller.params().to_vec())
}

/// Checks what `apply` cannot see: that every plugin added exists, that
/// parameters exist and take their value, and that audio does not run into
/// an instrument. Each op is checked against the chain the earlier ones
/// leave.
pub(super) fn check(
    registry: &Registry,
    project: &Project,
    owner: ProcessorOwner,
    ops: &[ChainOp],
) -> Result<(), ControlError> {
    let mut chain = chain(project, owner)?;
    for (index, op) in ops.iter().enumerate() {
        let added = chain_step(&mut chain, op, index)?;
        if let Some(config) = added.and_then(|node| chain.processor(node)) {
            known(registry, &config.processor)?;
        }
        match op {
            ChainOp::Param {
                node,
                param,
                value: Some(value),
            } => {
                let config = plugin(&chain, *node);
                config.map_or(Ok(()), |config| {
                    check_param(registry, config, *param, *value)
                })?;
            }
            // Any value of a linked parameter is in its range.
            ChainOp::Map { node, param, .. } => {
                if let Some(config) = plugin(&chain, *node) {
                    let list = params(registry, config);
                    let own = list
                        .iter()
                        .flatten()
                        .find(|descriptor| descriptor.id == ParamId(*param));
                    let value = own.map_or(f64::NAN, |descriptor| descriptor.default);
                    check_param(registry, config, *param, value)?;
                }
            }
            ChainOp::Connect { to, .. } => {
                let deaf = plugin(&chain, *to).filter(|config| {
                    let factory = registry.get(&config.processor);
                    factory.is_some_and(|f| f.info().kind == ProcessorKind::Instrument)
                });
                let audio = chain
                    .cables
                    .iter()
                    .any(|cable| cable.ends.to.0 == *to && cable.ends.to_port == Port::Audio);
                if let Some(config) = deaf.filter(|_| audio) {
                    return Err(Invalid::AudioIntoInstrument {
                        node: *to,
                        processor: config.processor.0.clone(),
                    }
                    .into());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn plugin(chain: &Chain, node: u32) -> Option<&ProcessorConfig> {
    chain.processor(NodeId(node))
}

fn known(registry: &Registry, processor: &ProcessorId) -> Result<(), ControlError> {
    registry
        .get(processor)
        .map(|_| ())
        .ok_or_else(|| ControlError::UnknownProcessor(processor.0.clone()))
}
