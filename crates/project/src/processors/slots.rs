//! Slot lookups.

use studio_core::ProcessorKey;
use studio_plugin::{ParamDescriptor, ParamId};

use super::types::ProcessorSlots;

impl ProcessorSlots {
    /// The engine slot of a processor's owner.
    pub fn get(&self, key: ProcessorKey) -> Option<u32> {
        self.slots.get(&key).copied()
    }

    /// The descriptor of one parameter of a live instance.
    pub fn param(&self, key: ProcessorKey, id: ParamId) -> Option<&ParamDescriptor> {
        self.params.get(&key)?.iter().find(|param| param.id == id)
    }

    /// Number of processors with a slot.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether no processor has a slot.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}
