//! Parameter lookups on saved state.

use crate::param::ParamId;

use super::types::{ParamValue, ProcessorConfig, ProcessorId, ProcessorState, StateBlob};

impl StateBlob {
    /// Whether there is no data.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl ProcessorState {
    /// The saved value of a parameter.
    pub fn param(&self, id: ParamId) -> Option<f64> {
        self.params
            .binary_search_by_key(&id, |param| param.id)
            .ok()
            .map(|index| self.params[index].value)
    }

    /// Sets a parameter, or removes it with `None`. Returns the previous value.
    pub fn set_param(&mut self, id: ParamId, value: Option<f64>) -> Option<f64> {
        match (
            self.params.binary_search_by_key(&id, |param| param.id),
            value,
        ) {
            (Ok(index), Some(value)) => {
                Some(std::mem::replace(&mut self.params[index].value, value))
            }
            (Ok(index), None) => Some(self.params.remove(index).value),
            (Err(index), Some(value)) => {
                self.params.insert(index, ParamValue { id, value });
                None
            }
            (Err(_), None) => None,
        }
    }

    /// Sorts by id and keeps the last of any duplicates, for loaded files.
    pub fn normalize(&mut self) {
        self.params.reverse();
        self.params.sort_by_key(|param| param.id);
        self.params.dedup_by_key(|param| param.id);
    }
}

impl ProcessorConfig {
    /// A processor with no saved state, so every parameter starts at its default.
    pub fn new(processor: ProcessorId) -> Self {
        Self {
            processor,
            state: ProcessorState::default(),
            sandbox: None,
        }
    }
}
