//! Parameter lists read before. Reading one takes a whole instance, which may
//! decode audio files or load a plugin, and a batch of parameter changes asks
//! for the same list once per command.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::config::{PARAM_LIST_STATE_BYTES, PARAM_LISTS_KEPT};
use crate::param::ParamDescriptor;
use crate::processor::ProcessSetup;
use crate::state::ProcessorConfig;

struct Entry {
    config: ProcessorConfig,
    setup: ProcessSetup,
    bytes: usize,
    params: Arc<[ParamDescriptor]>,
}

/// The lists read last, newest at the end.
#[derive(Default)]
pub(super) struct ParamLists(Mutex<VecDeque<Entry>>);

/// A copy starts empty: it may register other plugins under the same ids.
impl Clone for ParamLists {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// What the list of `config` depends on. The list of a built-in is the same
/// for all its parameter values. A hosted plugin may change its list with
/// them.
fn key(config: &ProcessorConfig) -> ProcessorConfig {
    let mut key = config.clone();
    if config.is_builtin() {
        key.state.params.clear();
    }
    key
}

/// Size of the saved data in `config`, with the nodes of a chain.
fn bytes(config: &ProcessorConfig) -> usize {
    let nodes = config
        .state
        .chain
        .iter()
        .flat_map(|chain| chain.processors());
    config.state.blob.0.len() + nodes.map(|(_, node)| bytes(node)).sum::<usize>()
}

impl ParamLists {
    fn entries(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The list of `config`, from `read` unless it is known. A failure is not
    /// kept, so a file or plugin that comes back is found.
    pub(super) fn get_or_read<E>(
        &self,
        config: &ProcessorConfig,
        setup: &ProcessSetup,
        read: impl FnOnce() -> Result<Arc<[ParamDescriptor]>, E>,
    ) -> Result<Arc<[ParamDescriptor]>, E> {
        let config = key(config);
        {
            let mut entries = self.entries();
            let known = entries
                .iter()
                .position(|entry| entry.setup == *setup && entry.config == config);
            if let Some(entry) = known.and_then(|index| entries.remove(index)) {
                let params = Arc::clone(&entry.params);
                entries.push_back(entry);
                return Ok(params);
            }
        }
        // Not under the lock: a chain may read its nodes' lists.
        let params = read()?;
        let mut entries = self.entries();
        entries.push_back(Entry {
            bytes: bytes(&config),
            config,
            setup: *setup,
            params: Arc::clone(&params),
        });
        let mut total: usize = entries.iter().map(|entry| entry.bytes).sum();
        while entries.len() > PARAM_LISTS_KEPT || total > PARAM_LIST_STATE_BYTES {
            let Some(oldest) = entries.pop_front() else {
                break;
            };
            total -= oldest.bytes;
        }
        Ok(params)
    }
}
