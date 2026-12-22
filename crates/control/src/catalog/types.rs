//! The `CatalogQuery` enum.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::{ProcessorKindSpec, ProcessorOwner};

/// One read of the processor registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
pub enum CatalogQuery {
    /// Processor kinds that can be added.
    Processors {
        /// Only instruments or only effects; omitted lists both.
        #[serde(default)]
        kind: Option<ProcessorKindSpec>,
    },
    /// Parameters of a processor kind at their defaults.
    ProcessorParams {
        /// Processor id from list_processors, such as "openstudio.delay".
        processor: String,
    },
    /// The chain of a Weave effect or Weave Synth channel.
    Chain {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
    },
    /// Parameters of an instrument channel or effect slot with current values.
    OwnerParams {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
    },
}
