//! Diffing the project's processors against the engine's.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use studio_core::{
    EngineCommand, MAX_PROCESSORS, ProcessorBox, ProcessorKey, Project, RenderSong, SamplePool,
};
use studio_plugin::{
    Controller, ParamId, PluginError, ProcessSetup, ProcessorConfig, ProcessorState, Registry,
};

use super::types::{Live, ProcessorHost, ProcessorSlots};
use crate::compile::compile_song;

impl ProcessorHost {
    /// A host with no instances. `setup` is the engine's rate and block size.
    pub fn new(registry: Arc<Registry>, setup: ProcessSetup) -> Self {
        Self {
            registry,
            setup,
            live: HashMap::new(),
            free: (0..MAX_PROCESSORS as u32).collect(),
            slots: ProcessorSlots::default(),
        }
    }

    /// The processor kinds this host can create.
    pub fn registry(&self) -> &Arc<Registry> {
        &self.registry
    }

    /// The engine slot of every instance, for `compile_song`.
    pub fn slots(&self) -> &ProcessorSlots {
        &self.slots
    }

    /// The UI-thread controller of an instance, for the editor.
    pub fn controller(&self, key: ProcessorKey) -> Option<&dyn Controller> {
        self.live.get(&key)?.controller.as_deref()
    }

    /// Why an instance could not be created, such as a missing plugin.
    pub fn error(&self, key: ProcessorKey) -> Option<&PluginError> {
        self.live.get(&key)?.error.as_ref()
    }

    /// Changes the rate or block size. Every instance is recreated on the next `sync`.
    pub fn set_setup(&mut self, setup: ProcessSetup) {
        if self.setup != setup {
            self.setup = setup;
            self.reinstall_all();
        }
    }

    /// Recreates every instance on the next `sync`, keeping the slots. Call
    /// after the engine restarts or after an install command was dropped.
    pub fn reinstall_all(&mut self) {
        for live in self.live.values_mut() {
            live.controller = None;
            live.error = None;
            // A kind no factory has: `sync` sees a change and recreates.
            live.config.processor.0.clear();
        }
    }

    /// Commands that bring the engine in line with `project`, to send in order
    /// before the song compiled with `slots`. Instances are created here.
    pub fn sync(&mut self, project: &Project) -> Vec<EngineCommand> {
        let mut commands = Vec::new();
        let wanted: HashSet<ProcessorKey> = project.processors().map(|(key, _)| key).collect();
        let gone: Vec<ProcessorKey> = self
            .live
            .keys()
            .filter(|key| !wanted.contains(key))
            .copied()
            .collect();
        for key in gone {
            if let Some(live) = self.live.remove(&key) {
                self.slots.slots.remove(&key);
                self.slots.params.remove(&key);
                self.free.push_back(live.slot);
                commands.push(EngineCommand::RemoveProcessor { slot: live.slot });
            }
        }
        for (key, config) in project.processors() {
            self.sync_one(key, config, &mut commands);
        }
        commands
    }

    fn sync_one(
        &mut self,
        key: ProcessorKey,
        config: &ProcessorConfig,
        commands: &mut Vec<EngineCommand>,
    ) {
        if let Some(live) = self.live.get_mut(&key) {
            if live.config.processor == config.processor
                && live.config.state.blob == config.state.blob
            {
                send_params(live, &config.state, commands);
                return;
            }
        } else {
            let Some(slot) = self.free.pop_front() else {
                tracing::warn!(?key, "no engine slot left for a processor");
                return;
            };
            self.slots.slots.insert(key, slot);
            self.live.insert(
                key,
                Live {
                    slot,
                    config: config.clone(),
                    controller: None,
                    error: None,
                },
            );
        }
        let Some(live) = self.live.get_mut(&key) else {
            return;
        };
        live.config = config.clone();
        match self.registry.instantiate(config, &self.setup) {
            Ok(instance) => {
                self.slots
                    .params
                    .insert(key, Arc::from(instance.controller.params()));
                live.controller = Some(instance.controller);
                live.error = None;
                commands.push(EngineCommand::InstallProcessor {
                    slot: live.slot,
                    processor: ProcessorBox(instance.processor),
                });
            }
            Err(error) => {
                self.slots.params.remove(&key);
                tracing::warn!(%error, "processor left silent");
                live.controller = None;
                live.error = Some(error);
                commands.push(EngineCommand::RemoveProcessor { slot: live.slot });
            }
        }
    }

    /// Copies each instance's own data into the project, for saving. Built-ins
    /// have none. No undo step is recorded, and the instances are kept.
    pub fn capture_blobs(&mut self, project: &mut Project) {
        let keys: Vec<ProcessorKey> = project.processors().map(|(key, _)| key).collect();
        for key in keys {
            let Some(live) = self.live.get_mut(&key) else {
                continue;
            };
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            let blob = controller.save_blob();
            if blob != live.config.state.blob
                && let Some(config) = project.processor_mut(key)
            {
                config.state.blob = blob.clone();
                live.config.state.blob = blob;
            }
        }
    }
}

/// A song plus freshly created processors for an offline render: send the
/// commands, then the song, to a new renderer running at `setup`.
pub fn compile_offline(
    project: &Project,
    pool: &SamplePool,
    registry: Arc<Registry>,
    setup: ProcessSetup,
) -> (RenderSong, Vec<EngineCommand>) {
    let mut host = ProcessorHost::new(registry, setup);
    let commands = host.sync(project);
    (compile_song(project, pool, host.slots()), commands)
}

/// Sends every parameter whose value differs from what the engine has.
fn send_params(live: &mut Live, state: &ProcessorState, commands: &mut Vec<EngineCommand>) {
    if live.config.state.params == state.params {
        return;
    }
    let ids: BTreeSet<ParamId> = live
        .config
        .state
        .params
        .iter()
        .chain(&state.params)
        .map(|param| param.id)
        .collect();
    let default_of = |id: ParamId| {
        live.controller
            .as_ref()
            .and_then(|controller| controller.params().iter().find(|param| param.id == id))
            .map(|param| param.default)
    };
    for id in ids {
        let wanted = state.param(id).or_else(|| default_of(id));
        let current = live.config.state.param(id).or_else(|| default_of(id));
        if let Some(value) = wanted
            && wanted != current
        {
            commands.push(EngineCommand::SetProcessorParam {
                slot: live.slot,
                param: id,
                value,
            });
        }
    }
    live.config.state.params.clone_from(&state.params);
}
