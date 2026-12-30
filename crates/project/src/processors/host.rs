//! Diffing the project's processors against the engine's.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use studio_core::{
    EngineCommand, MAX_PROCESSORS, ProcessorBox, ProcessorKey, Project, RenderSong, SamplePool,
};
use studio_plugin::builtin::{ChainController, resynthesis_file, resynthesis_pending};
use studio_plugin::{
    Controller, ParamChange, ParamId, PluginError, ProcessSetup, ProcessorConfig, ProcessorState,
    Registry, SandboxStatus,
};

use super::types::{Carried, Live, ProcessorHost, ProcessorSlots};
use crate::compile::{compile_song, pending_stretches, run_stretches};

impl ProcessorHost {
    /// A host with no instances. `setup` is the engine's rate and block size.
    pub fn new(registry: Arc<Registry>, setup: ProcessSetup) -> Self {
        Self {
            registry,
            setup,
            live: HashMap::new(),
            free: (0..MAX_PROCESSORS as u32).collect(),
            removing: Vec::new(),
            slots: ProcessorSlots::default(),
            deferring: false,
            pending: Vec::new(),
        }
    }

    /// Makes `sync` leave out instances whose file has not been analyzed.
    /// What played before goes on playing. `take_pending` names the files:
    /// analyze them off the UI thread, then `sync` again.
    pub fn defer_analysis(&mut self) {
        self.deferring = true;
    }

    /// The files the last `sync` left instances waiting for.
    pub fn take_pending(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.pending)
    }

    /// The processor kinds this host can create.
    pub fn registry(&self) -> &Arc<Registry> {
        &self.registry
    }

    /// The engine slot of every instance, for `compile_song`.
    pub fn slots(&self) -> &ProcessorSlots {
        &self.slots
    }

    /// The UI-thread controller of an instance, for the editor. A key of a
    /// chain's node gives that plugin's.
    pub fn controller(&self, key: ProcessorKey) -> Option<&dyn Controller> {
        let controller = self.live.get(&key.host())?.controller.as_deref()?;
        match key.node() {
            Some(node) => controller.chain()?.node(node),
            None => Some(controller),
        }
    }

    /// The controller of an instance, for opening its editor and pumping it.
    pub fn controller_mut(&mut self, key: ProcessorKey) -> Option<&mut (dyn Controller + 'static)> {
        let controller = self.live.get_mut(&key.host())?.controller.as_deref_mut()?;
        match key.node() {
            Some(node) => controller.chain_mut()?.node_mut(node),
            None => Some(controller),
        }
    }

    /// The chain a channel or slot plays, for a key of either or of a node.
    pub fn chain(&self, key: ProcessorKey) -> Option<&ChainController> {
        self.controller(key.host())?.chain()
    }

    /// `chain`, to move its gains and parameters.
    pub fn chain_mut(&mut self, key: ProcessorKey) -> Option<&mut ChainController> {
        self.controller_mut(key.host())?.chain_mut()
    }

    /// Calls `idle` on every controller and collects the parameter changes
    /// the plugins made themselves, keyed by owner.
    pub fn idle(&mut self, out: &mut Vec<(ProcessorKey, ParamChange)>) {
        let mut changes = Vec::new();
        for (key, live) in &mut self.live {
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            controller.idle();
            controller.drain_param_changes(&mut changes);
            out.extend(changes.drain(..).map(|change| (*key, change)));
            let Some(chain) = controller.chain_mut() else {
                continue;
            };
            for node in chain.node_ids() {
                if let Some(controller) = chain.node_mut(node) {
                    controller.drain_param_changes(&mut changes);
                    let key = key.with_node(node);
                    out.extend(changes.drain(..).map(|change| (key, change)));
                }
            }
        }
    }

    /// Whether any plugin editor window is open.
    pub fn any_editor_open(&self) -> bool {
        let open = |controller: &dyn Controller| {
            controller.editor_open()
                || controller.chain().is_some_and(|chain| {
                    let mut nodes = chain.node_ids().into_iter();
                    nodes.any(|node| chain.node(node).is_some_and(|c| c.editor_open()))
                })
        };
        self.live
            .values()
            .any(|live| live.controller.as_deref().is_some_and(open))
    }

    /// The processor whose own editor window has the keyboard.
    pub fn focused_editor(&self) -> Option<ProcessorKey> {
        let focused = |controller: &dyn Controller| {
            controller.editor_focused()
                || controller.chain().is_some_and(|chain| {
                    let mut nodes = chain.node_ids().into_iter();
                    nodes.any(|node| chain.node(node).is_some_and(|c| c.editor_focused()))
                })
        };
        self.live
            .iter()
            .find(|(_, live)| live.controller.as_deref().is_some_and(focused))
            .map(|(key, _)| *key)
    }

    /// Swaps in a registry with more kinds, such as hosted plugins after a
    /// scan. Instances that failed to be created are tried again on the next
    /// `sync`; working instances are kept.
    pub fn set_registry(&mut self, registry: Arc<Registry>) {
        self.registry = registry;
        for live in self.live.values_mut() {
            if live.error.take().is_some() {
                live.config.processor.0.clear();
            }
            if let Some(chain) = live.controller.as_mut().and_then(|c| c.chain_mut()) {
                chain.retry_failed();
            }
        }
    }

    /// Recreates one instance on the next `sync`, from the state it had. For
    /// a crashed sandboxed plugin that is the last state its helper sent.
    /// Returns whether there is such an instance.
    pub fn reload(&mut self, key: ProcessorKey) -> bool {
        if let Some(node) = key.node() {
            return self.chain_mut(key).is_some_and(|chain| chain.reload(node));
        }
        let Some(live) = self.live.get_mut(&key) else {
            return false;
        };
        live.reinstall();
        true
    }

    /// Why the helper process of a sandboxed plugin is gone, or why the
    /// plugin did not start in one. `reload` tries again.
    pub fn crashed(&self, key: ProcessorKey) -> Option<String> {
        let sandboxed = match key.node() {
            Some(node) => self.chain(key)?.node_sandboxed(node),
            None => self.live.get(&key)?.sandboxed,
        };
        match (self.controller(key), self.error(key)) {
            (Some(controller), _) => match controller.sandbox() {
                SandboxStatus::Crashed { reason } => Some(reason),
                SandboxStatus::Off | SandboxStatus::Running => None,
            },
            (None, Some(error)) if sandboxed => Some(error.to_string()),
            (None, _) => None,
        }
    }

    /// Every crashed instance with the reason, in no particular order.
    pub fn crashes(&self) -> impl Iterator<Item = (ProcessorKey, String)> {
        self.live
            .keys()
            .flat_map(|&key| {
                let nodes = self.chain(key).map(ChainController::node_ids);
                let nodes = nodes.unwrap_or_default().into_iter();
                std::iter::once(key).chain(nodes.map(move |node| key.with_node(node)))
            })
            .filter_map(|key| Some((key, self.crashed(key)?)))
    }

    /// Why an instance could not be created, such as a missing plugin.
    pub fn error(&self, key: ProcessorKey) -> Option<&PluginError> {
        match key.node() {
            Some(node) => self.chain(key)?.node_error(node),
            None => self.live.get(&key)?.error.as_ref(),
        }
    }

    /// Changes the rate or block size. Every instance is recreated on the
    /// next `sync`, starting from the state the old one had.
    pub fn set_setup(&mut self, setup: ProcessSetup) {
        if self.setup != setup {
            self.setup = setup;
            self.reinstall_all();
        }
    }

    /// Recreates every instance on the next `sync`, keeping the slots. Call
    /// after the engine restarts or after an install command was dropped.
    /// Removals not yet confirmed are sent again too. Hosted plugins keep
    /// the state they had, even when it was not saved into the project yet.
    pub fn reinstall_all(&mut self) {
        for live in self.live.values_mut() {
            live.reinstall();
        }
    }

    /// Tells the host every command from the last `sync` reached the engine.
    /// Slots of removed processors become free for reuse.
    pub fn confirm_delivered(&mut self) {
        self.free.extend(self.removing.drain(..));
    }

    /// Commands that bring the engine in line with `project`, to send in order
    /// before the song compiled with `slots`. Instances are created here.
    /// Removals come first, including any not confirmed since an earlier
    /// `sync`; call `confirm_delivered` once all of them were sent.
    pub fn sync(&mut self, project: &Project) -> Vec<EngineCommand> {
        let mut commands = Vec::new();
        self.pending.clear();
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
                self.removing.push(live.slot);
            }
        }
        commands.extend(
            self.removing
                .iter()
                .map(|&slot| EngineCommand::RemoveProcessor { slot }),
        );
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
        let sandboxed = self.registry.sandboxes(config);
        if self.deferring
            && self.live.get(&key).is_none_or(|live| !live.plays(config))
            && let Some(file) = resynthesis_file(config).filter(|file| resynthesis_pending(file))
        {
            if !self.pending.contains(&file) {
                self.pending.push(file);
            }
            return;
        }
        if let Some(live) = self.live.get_mut(&key) {
            if live.plays(config) {
                if live.sandboxed == sandboxed && live.follow_chain(&self.registry, config) {
                    if let Some(controller) = &live.controller
                        && controller.chain().is_some()
                    {
                        // Macro names are the user's, so the list may change.
                        self.slots
                            .params
                            .insert(key, Arc::from(controller.params()));
                    }
                    send_params(live, &config.state, commands);
                    return;
                }
                // Only the process or the wiring changes, so the state
                // carries over.
                live.reinstall();
            } else if live.config.processor == config.processor
                && live.sandboxed == sandboxed
                && live
                    .controller
                    .as_mut()
                    .is_some_and(|controller| controller.load_blob(&config.state.blob))
            {
                live.config.state.blob.clone_from(&config.state.blob);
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
                    carried: None,
                    sandboxed,
                },
            );
        }
        let Some(live) = self.live.get_mut(&key) else {
            return;
        };
        live.config = config.clone();
        live.sandboxed = sandboxed;
        let resumed = live.carried.take().map(|carried| carried.resume(config));
        match self
            .registry
            .instantiate(resumed.as_ref().unwrap_or(config), &self.setup)
        {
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

    /// The configuration of `key` with the state its instance has right now,
    /// for a preset: the project's copy of a hosted plugin's can lag behind.
    pub fn live_config(&mut self, project: &Project, key: ProcessorKey) -> Option<ProcessorConfig> {
        let mut config = project.processor(key)?.clone();
        if let Some(controller) = self.controller_mut(key) {
            capture(controller, &mut config);
        }
        Some(config)
    }

    /// Copies each instance's own data into the project, for saving. Built-ins
    /// have none. No undo step is recorded, and the instances are kept. An
    /// instance that fails to save keeps the blob captured last.
    pub fn capture_blobs(&mut self, project: &mut Project) {
        let keys: Vec<ProcessorKey> = project.processors().map(|(key, _)| key).collect();
        for key in keys {
            let Some(live) = self.live.get_mut(&key) else {
                continue;
            };
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            if let Some(chain) = controller.chain_mut() {
                if let Some(config) = project.processor_mut(key)
                    && let Some(nodes) = &mut config.state.chain
                {
                    chain.capture(nodes, true);
                    live.config.state.chain.clone_from(&config.state.chain);
                }
                continue;
            }
            let Some(blob) = controller.save_blob() else {
                tracing::warn!(?key, "keeping the last saved state of a processor");
                continue;
            };
            if blob != live.config.state.blob
                && let Some(config) = project.processor_mut(key)
            {
                config.state.blob = blob.clone();
                live.config.state.blob = blob;
            }
        }
    }
}

/// Reads the state an instance has into `config`, nodes of a chain included.
/// What cannot be read stays as it is.
fn capture(controller: &mut (dyn Controller + 'static), config: &mut ProcessorConfig) {
    if let Some(blob) = controller.save_blob() {
        config.state.blob = blob;
    }
    if let (Some(controller), Some(chain)) = (controller.chain_mut(), &mut config.state.chain) {
        controller.capture(chain, false);
    }
}

impl Carried {
    /// `config` with the state of the dropped instance, where the project
    /// still has the processor and data it had then.
    fn resume(self, config: &ProcessorConfig) -> ProcessorConfig {
        let mut resumed = config.clone();
        let same = |old: &ProcessorConfig, new: &ProcessorConfig| {
            old.processor == new.processor && old.state.blob == new.state.blob
        };
        if !same(&self.project, config) {
            return resumed;
        }
        resumed.state.blob = self.saved.state.blob;
        if let (Some(chain), Some(old), Some(saved)) = (
            &mut resumed.state.chain,
            &self.project.state.chain,
            &self.saved.state.chain,
        ) {
            for (id, node) in chain.processors_mut() {
                if let (Some(old), Some(saved)) = (old.processor(id), saved.processor(id))
                    && same(old, node)
                {
                    node.state.blob.clone_from(&saved.state.blob);
                }
            }
        }
        resumed
    }
}

impl Live {
    /// Whether the instance is of `config`'s kind and has its data.
    fn plays(&self, config: &ProcessorConfig) -> bool {
        self.config.processor == config.processor && self.config.state.blob == config.state.blob
    }

    /// Brings a running chain in line with the project's. Returns false when
    /// the instance has to be created again; true for every other processor.
    fn follow_chain(&mut self, registry: &Registry, config: &ProcessorConfig) -> bool {
        let Some(controller) = self.controller.as_mut().and_then(|c| c.chain_mut()) else {
            return true;
        };
        if self.config.state.chain == config.state.chain && !controller.needs_update(registry) {
            return true;
        }
        if !controller.update(registry, &config.state) {
            return false;
        }
        self.config.state.chain.clone_from(&config.state.chain);
        true
    }

    /// Drops the instance and keeps its state, so the next `sync` recreates
    /// it where it left off.
    fn reinstall(&mut self) {
        if let Some(controller) = self.controller.as_deref_mut() {
            let mut saved = self.config.clone();
            capture(controller, &mut saved);
            self.carried = Some(Carried {
                project: self.config.clone(),
                saved,
            });
        }
        self.controller = None;
        self.error = None;
        // A kind no factory has: `sync` sees a change and recreates.
        self.config.processor.0.clear();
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
    let (song, commands, _host) = compile_offline_hosted(project, pool, registry, setup);
    (song, commands)
}

/// `compile_offline`, plus the host that owns the controllers. Keep it on the
/// UI thread until the render ends and drop it there, so hosted plugins are
/// torn down on the main thread.
pub fn compile_offline_hosted(
    project: &Project,
    pool: &SamplePool,
    registry: Arc<Registry>,
    setup: ProcessSetup,
) -> (RenderSong, Vec<EngineCommand>, ProcessorHost) {
    let mut host = ProcessorHost::new(registry, setup);
    let mut commands = host.sync(project);
    for command in &mut commands {
        if let EngineCommand::InstallProcessor { processor, .. } = command {
            processor.0.set_offline();
        }
    }
    host.confirm_delivered();
    let stretched = run_stretches(&pending_stretches(project, pool));
    let song = compile_song(project, pool, host.slots());
    drop(stretched);
    (song, commands, host)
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
    let changed: Vec<(ParamId, f64)> = ids
        .into_iter()
        .filter_map(|id| {
            let wanted = state.param(id).or_else(|| default_of(id));
            let current = live.config.state.param(id).or_else(|| default_of(id));
            wanted
                .filter(|_| wanted != current)
                .map(|value| (id, value))
        })
        .collect();
    for (id, value) in changed {
        if let Some(controller) = live.controller.as_mut() {
            controller.host_param_changed(id, value);
        }
        commands.push(EngineCommand::SetProcessorParam {
            slot: live.slot,
            param: id,
            value,
        });
    }
    live.config.state.params.clone_from(&state.params);
}
