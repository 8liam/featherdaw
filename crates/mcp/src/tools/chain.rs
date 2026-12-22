//! The tool that reads and edits a Weave chain.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_control::{CatalogQuery, ChainOp, Command, ProcessorOwner, RequestPayload};

use super::registry::{Effect, ToolRegistry};
use super::variant::run;

/// Arguments of `edit_chain`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditChainArgs {
    /// The channel or slot that holds the chain.
    pub owner: ProcessorOwner,
    /// Changes in order. If one fails none is made.
    #[serde(default)]
    pub ops: Vec<ChainOp>,
}

/// Registers the chain tool.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<EditChainArgs, _>(
        "edit_chain",
        "Read or edit the node graph of an openstudio.weave effect or openstudio.weave_synth \
         instrument: plugins as nodes, cables that split, merge and carry gain, and macros 1-8 \
         mapped to node parameters (ids from get_processor_params with processor). A new effect \
         chain has a dry cable 0 to 1. Leave ops out to read. Set or automate macro N as \
         parameter N - 1 of the owner. One undo step.",
        Effect::Edit,
        |studio, args| {
            let payload = if args.ops.is_empty() {
                RequestPayload::Catalog(CatalogQuery::Chain { owner: args.owner })
            } else {
                RequestPayload::Command(Command::EditChain {
                    owner: args.owner,
                    ops: args.ops,
                })
            };
            run(studio, payload)
        },
    );
}
