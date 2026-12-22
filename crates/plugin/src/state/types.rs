//! Types saved in project files.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::chain::Chain;
use crate::param::ParamId;

/// Stable string id of a processor kind, saved in projects so the host can
/// recreate the processor. Built-ins use `openstudio.<name>`; hosted plugins
/// use `clap:<id>`, `vst3:<class id>` or `au:<type>:<subtype>:<manufacturer>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProcessorId(pub String);

impl ProcessorId {
    /// Wraps an id string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProcessorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Opaque processor data, such as a hosted plugin's state chunk. Saved as a
/// base64 string.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct StateBlob(pub Vec<u8>);

/// The value of one parameter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParamValue {
    /// Which parameter.
    pub id: ParamId,
    /// Plain value, inside the descriptor's range.
    pub value: f64,
}

/// Everything needed to restore a processor: parameter values plus the
/// processor's own data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessorState {
    /// Sorted by id. A parameter missing here starts at its default.
    #[serde(default)]
    pub params: Vec<ParamValue>,
    /// Data only the processor understands. Empty for most built-ins.
    #[serde(default, skip_serializing_if = "StateBlob::is_empty")]
    pub blob: StateBlob,
    /// The graph a chain processor plays (`builtin::weave`). `None` for
    /// every other processor, and for a chain that was never changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<Box<Chain>>,
}

/// A processor kind plus its saved state: what a project stores per
/// instrument channel and per effect slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessorConfig {
    /// Which processor kind.
    pub processor: ProcessorId,
    /// Its saved state.
    #[serde(default)]
    pub state: ProcessorState,
    /// Whether a hosted plugin runs in a helper process. `None` follows the
    /// app's default. Projects saved before this field read as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<bool>,
}
