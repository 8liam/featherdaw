use std::sync::Arc;

use studio_core::{Channel, EffectSlot, EngineCommand, ProcessorKey, Project};
use studio_plugin::chain::{CableEnds, NodeId};
use studio_plugin::{
    ParamId, ProcessSetup, ProcessorConfig, ProcessorId, Registry, StateBlob, builtin,
};

use super::*;

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

fn host() -> ProcessorHost {
    ProcessorHost::new(Arc::new(Registry::with_builtins()), SETUP)
}

/// A project with one synth channel and one delay on insert 1.
fn project() -> (Project, ProcessorKey, ProcessorKey) {
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        id,
        "Synth",
        ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID)),
    ));
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[1].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID)),
    ));
    (
        project,
        ProcessorKey::Channel(id),
        ProcessorKey::Effect(slot),
    )
}

fn summary(commands: &[EngineCommand]) -> Vec<String> {
    commands
        .iter()
        .map(|command| match command {
            EngineCommand::InstallProcessor { slot, .. } => format!("install {slot}"),
            EngineCommand::RemoveProcessor { slot } => format!("remove {slot}"),
            EngineCommand::SetProcessorParam { slot, param, value } => {
                format!("param {slot} {} {value}", param.0)
            }
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn new_processors_are_installed_once() {
    let (project, synth, delay) = project();
    let mut host = host();
    assert_eq!(summary(&host.sync(&project)), ["install 0", "install 1"]);
    assert_eq!(host.slots().get(synth), Some(0));
    assert_eq!(host.slots().get(delay), Some(1));
    assert!(host.controller(synth).is_some());
    assert!(host.sync(&project).is_empty());
}

#[test]
fn param_changes_and_undo_become_live_param_commands() {
    let (mut project, synth, _) = project();
    let mut host = host();
    host.sync(&project);
    let cutoff = ParamId(5);
    let default = host
        .controller(synth)
        .and_then(|c| {
            c.params()
                .iter()
                .find(|p| p.id == cutoff)
                .map(|p| p.default)
        })
        .unwrap();
    project
        .processor_mut(synth)
        .unwrap()
        .state
        .set_param(cutoff, Some(800.0));
    assert_eq!(summary(&host.sync(&project)), ["param 0 5 800"]);
    // Undo back to "not set" sends the default.
    project
        .processor_mut(synth)
        .unwrap()
        .state
        .set_param(cutoff, None);
    assert_eq!(
        summary(&host.sync(&project)),
        [format!("param 0 5 {default}")]
    );
}

#[test]
fn reorders_keep_instances_and_removals_free_slots() {
    let (mut project, synth, delay) = project();
    let mut host = host();
    host.sync(&project);
    let synth_channel = project.channels.pop().unwrap();
    project.channels.insert(0, synth_channel);
    assert!(host.sync(&project).is_empty());
    project.mixer.tracks[1].effects.clear();
    assert_eq!(summary(&host.sync(&project)), ["remove 1"]);
    assert_eq!(host.slots().get(delay), None);
    assert_eq!(host.slots().get(synth), Some(0));
}

#[test]
fn an_undelivered_removal_is_sent_again_and_its_slot_stays_taken() {
    let (mut project, _, delay) = project();
    let mut host = host();
    host.sync(&project);
    host.confirm_delivered();
    project.mixer.tracks[1].effects.clear();
    assert_eq!(summary(&host.sync(&project)), ["remove 1"]);
    // The queue was full: the bridge reinstalls without confirming.
    host.reinstall_all();
    assert_eq!(summary(&host.sync(&project)), ["remove 1", "install 0"]);
    // A new processor must not take the slot the engine may still fill.
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[2].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID)),
    ));
    let commands = summary(&host.sync(&project));
    assert_eq!(commands[0], "remove 1");
    assert_ne!(host.slots().get(ProcessorKey::Effect(slot)), Some(1));
    assert_eq!(host.slots().get(delay), None);
    host.confirm_delivered();
    assert!(host.sync(&project).is_empty());
}

#[test]
fn a_new_kind_or_blob_replaces_the_instance() {
    let (mut project, synth, _) = project();
    let mut host = host();
    host.sync(&project);
    project.processor_mut(synth).unwrap().processor = ProcessorId::new(builtin::DELAY_ID);
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);
    project.processor_mut(synth).unwrap().state.blob = StateBlob(vec![7]);
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);
}

#[test]
fn unknown_processors_stay_silent_and_keep_their_slot() {
    let (mut project, synth, _) = project();
    project.processor_mut(synth).unwrap().processor = ProcessorId::new("clap:gone");
    let mut host = host();
    assert_eq!(summary(&host.sync(&project)), ["remove 0", "install 1"]);
    assert!(host.error(synth).is_some());
    assert!(host.controller(synth).is_none());
    assert_eq!(host.slots().get(synth), Some(0));
    assert!(host.sync(&project).is_empty());
}

#[test]
fn reinstall_recreates_everything_in_place() {
    let (project, _, _) = project();
    let mut host = host();
    host.sync(&project);
    host.set_setup(ProcessSetup {
        sample_rate: 44_100,
        ..SETUP
    });
    assert_eq!(summary(&host.sync(&project)), ["install 0", "install 1"]);
}

/// A hosted-plugin stand-in whose state saves once, then fails.
mod flaky {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use studio_plugin::{
        Controller, ParamDescriptor, PluginError, ProcessBlock, ProcessSetup, Processor,
        ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorKind,
        ProcessorState, StateBlob,
    };

    pub(super) const ID: &str = "test.flaky";
    pub(super) const SAVED: &[u8] = b"good state";

    pub(super) struct Factory {
        info: ProcessorInfo,
        saves: Arc<AtomicUsize>,
    }

    impl Factory {
        pub(super) fn new() -> Self {
            Self {
                info: ProcessorInfo {
                    id: ProcessorId::new(ID),
                    name: "Flaky".into(),
                    vendor: String::new(),
                    kind: ProcessorKind::Effect,
                },
                saves: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl ProcessorFactory for Factory {
        fn info(&self) -> &ProcessorInfo {
            &self.info
        }

        fn create(&self, _: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
            Ok(ProcessorInstance {
                processor: Box::new(Silent),
                controller: Box::new(FlakyController(Arc::clone(&self.saves))),
            })
        }
    }

    struct Silent;

    impl Processor for Silent {
        fn prepare(&mut self, _: &ProcessSetup) {}
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut ProcessBlock<'_>) {}
        fn set_param(&mut self, _: studio_plugin::ParamId, _: f64) {}
    }

    struct FlakyController(Arc<AtomicUsize>);

    impl Controller for FlakyController {
        fn params(&self) -> &[ParamDescriptor] {
            &[]
        }

        fn save_blob(&mut self) -> Option<StateBlob> {
            (self.0.fetch_add(1, Ordering::Relaxed) == 0).then(|| StateBlob(SAVED.to_vec()))
        }
    }
}

#[test]
fn a_failed_state_save_keeps_the_last_saved_blob() {
    let mut registry = Registry::with_builtins();
    assert!(registry.register(Arc::new(flaky::Factory::new())).is_ok());
    let mut host = ProcessorHost::new(Arc::new(registry), SETUP);
    let mut project = Project::new_default();
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[1].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(flaky::ID)),
    ));
    let key = ProcessorKey::Effect(slot);
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);
    let blob = |project: &mut Project| project.processor_mut(key).map(|c| c.state.blob.clone());
    host.capture_blobs(&mut project);
    assert_eq!(blob(&mut project), Some(StateBlob(flaky::SAVED.to_vec())));
    host.capture_blobs(&mut project);
    assert_eq!(blob(&mut project), Some(StateBlob(flaky::SAVED.to_vec())));
    assert!(host.sync(&project).is_empty());
}

/// A hosted-plugin stand-in that records the blob each instance starts from
/// and saves a state the project has not seen.
mod stateful {
    use std::sync::{Arc, Mutex};

    use studio_plugin::{
        Controller, ParamDescriptor, PluginError, ProcessBlock, ProcessSetup, Processor,
        ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorKind,
        ProcessorState, StateBlob,
    };

    pub(super) const ID: &str = "test.stateful";
    pub(super) const EDITED: &[u8] = b"edited in the plugin window";

    pub(super) struct Factory {
        info: ProcessorInfo,
        pub(super) started_from: Arc<Mutex<Vec<StateBlob>>>,
    }

    impl Factory {
        pub(super) fn new() -> Self {
            Self {
                info: ProcessorInfo {
                    id: ProcessorId::new(ID),
                    name: "Stateful".into(),
                    vendor: String::new(),
                    kind: ProcessorKind::Effect,
                },
                started_from: Arc::default(),
            }
        }
    }

    impl ProcessorFactory for Factory {
        fn info(&self) -> &ProcessorInfo {
            &self.info
        }

        fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
            if let Ok(mut started) = self.started_from.lock() {
                started.push(state.blob.clone());
            }
            Ok(ProcessorInstance {
                processor: Box::new(Silent),
                controller: Box::new(Edited),
            })
        }
    }

    struct Silent;

    impl Processor for Silent {
        fn prepare(&mut self, _: &ProcessSetup) {}
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut ProcessBlock<'_>) {}
        fn set_param(&mut self, _: studio_plugin::ParamId, _: f64) {}
    }

    struct Edited;

    impl Controller for Edited {
        fn params(&self) -> &[ParamDescriptor] {
            &[]
        }

        fn save_blob(&mut self) -> Option<StateBlob> {
            Some(StateBlob(EDITED.to_vec()))
        }
    }
}

#[test]
fn a_setup_change_keeps_unsaved_plugin_state() {
    let factory = Arc::new(stateful::Factory::new());
    let started = Arc::clone(&factory.started_from);
    let mut registry = Registry::with_builtins();
    assert!(registry.register(factory).is_ok());
    let mut host = ProcessorHost::new(Arc::new(registry), SETUP);
    let mut project = Project::new_default();
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[1].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(stateful::ID)),
    ));
    host.sync(&project);
    host.set_setup(ProcessSetup {
        sample_rate: 44_100,
        ..SETUP
    });
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);
    // A later project change of kind or blob wins over the carried state.
    host.reinstall_all();
    project
        .processor_mut(ProcessorKey::Effect(slot))
        .unwrap()
        .state
        .blob = StateBlob(vec![1]);
    host.sync(&project);
    let started = started.lock().map(|s| s.clone()).unwrap_or_default();
    assert_eq!(
        started,
        [
            StateBlob::default(),
            StateBlob(stateful::EDITED.to_vec()),
            StateBlob(vec![1]),
        ]
    );
}

#[test]
fn a_deferring_host_keeps_the_old_sound_until_the_file_is_analyzed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tone.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..9_600 {
        wav.write_sample(((frame as f32 * 0.05).sin() * 9_000.0) as i16)
            .unwrap();
    }
    wav.finalize().unwrap();
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    let config = ProcessorConfig::new(ProcessorId::new(builtin::FILAMENT_ID));
    project
        .channels
        .push(Channel::instrument(id, "Filament", config));
    let key = ProcessorKey::Channel(id);
    let mut host = host();
    host.defer_analysis();
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);

    builtin::set_resynthesis(&mut project.processor_mut(key).unwrap().state, &path);
    assert!(host.sync(&project).is_empty());
    assert!(host.controller(key).is_some(), "the old one still plays");
    assert_eq!(host.take_pending(), std::slice::from_ref(&path));
    builtin::analyze_resynthesis(&path, &|_| {}).unwrap();
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);
    assert!(host.take_pending().is_empty());
}

#[test]
fn a_changed_curve_reaches_the_running_instance() {
    use builtin::slackline::{Lane, SlacklineBank};
    let mut project = Project::new_default();
    let slot = project.allocate_effect_slot_id();
    let key = ProcessorKey::Effect(slot);
    project.mixer.tracks[1].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(builtin::SLACKLINE_ID)),
    ));
    let mut host = host();
    assert_eq!(summary(&host.sync(&project)), ["install 0"]);

    let mut bank = SlacklineBank::factory();
    assert!(bank.set(Lane::Time, 4, vec![[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]));
    let config = project.processor_mut(key).unwrap();
    config.state.blob = bank.to_blob();
    config.state.set_param(ParamId(0), Some(4.0));
    assert_eq!(summary(&host.sync(&project)), ["param 0 0 4"]);
    assert!(host.sync(&project).is_empty());
    // Saving finds nothing new to capture.
    let before = project.clone();
    host.capture_blobs(&mut project);
    assert_eq!(project, before);

    // A blob it cannot read goes the old way and leaves the slot silent.
    project.processor_mut(key).unwrap().state.blob = StateBlob(b"no".to_vec());
    assert_eq!(summary(&host.sync(&project)), ["remove 0"]);
    assert!(host.error(key).is_some());
}

/// `project()` with a chain on the insert: the stateful stand-in between the
/// input and the output.
fn chain_project() -> (Project, ProcessorKey, NodeId) {
    let (mut project, _, slot) = project();
    let config = project.processor_mut(slot).unwrap();
    *config = ProcessorConfig::new(ProcessorId::new(builtin::WEAVE_ID));
    let chain = config.state.chain.as_mut().unwrap();
    let node = chain
        .add_plugin(
            ProcessorConfig::new(ProcessorId::new(stateful::ID)),
            [0.0; 2],
        )
        .unwrap();
    for (from, to) in [(NodeId::INPUT, node), (node, NodeId::OUTPUT)] {
        chain.connect(CableEnds::audio(from, to), 0.0).unwrap();
    }
    (project, slot, node)
}

type Starts = Arc<std::sync::Mutex<Vec<StateBlob>>>;

fn stateful_host() -> (ProcessorHost, Starts) {
    let factory = Arc::new(stateful::Factory::new());
    let started = Arc::clone(&factory.started_from);
    let mut registry = Registry::with_builtins();
    assert!(registry.register(factory).is_ok());
    (ProcessorHost::new(Arc::new(registry), SETUP), started)
}

#[test]
fn chain_edits_reach_the_running_instance() {
    let (mut project, slot, node) = chain_project();
    let (mut host, started) = stateful_host();
    // Held, so the instances count as running.
    let running = host.sync(&project);
    assert_eq!(summary(&running), ["install 0", "install 1"]);
    let key = slot.with_node(node);
    assert_eq!(key.host(), slot);
    assert!(host.controller(key).is_some());
    let chain = project
        .processor_mut(slot)
        .unwrap()
        .state
        .chain
        .as_mut()
        .unwrap();
    let eq = chain
        .add_plugin(
            ProcessorConfig::new(ProcessorId::new(builtin::EQ_ID)),
            [0.0; 2],
        )
        .unwrap();
    chain
        .connect(CableEnds::audio(NodeId::INPUT, eq), 0.0)
        .unwrap();
    chain.name_macro(0, "Push").unwrap();
    assert!(summary(&host.sync(&project)).is_empty());
    assert!(host.controller(slot.with_node(eq)).is_some());
    let named = host.slots().param(slot, ParamId(0)).unwrap();
    assert_eq!(named.name, "M1 Push");
    // Undo takes the node away again, and the first one was created once.
    let chain = project.processor_mut(slot).unwrap().state.chain.as_mut();
    chain.unwrap().remove(eq).unwrap();
    assert!(summary(&host.sync(&project)).is_empty());
    assert!(host.controller(slot.with_node(eq)).is_none());
    assert_eq!(started.lock().unwrap().len(), 1);
}

#[test]
fn a_chain_nobody_runs_is_installed_again() {
    let (mut project, slot, node) = chain_project();
    let (mut host, started) = stateful_host();
    drop(host.sync(&project));
    let chain = project.processor_mut(slot).unwrap().state.chain.as_mut();
    chain.unwrap().set_plugin(node, Some(0.5), None).unwrap();
    assert_eq!(summary(&host.sync(&project)), ["install 1"]);
    // The node starts from the state it had, which the project never saw.
    let started = started.lock().unwrap().clone();
    assert_eq!(
        started,
        [StateBlob::default(), StateBlob(stateful::EDITED.to_vec())]
    );
}

#[test]
fn saving_captures_the_state_of_nodes() {
    let (mut project, slot, node) = chain_project();
    let (mut host, _) = stateful_host();
    let _running = host.sync(&project);
    let live = host.live_config(&project, slot).unwrap();
    let blob = StateBlob(stateful::EDITED.to_vec());
    let saved = live.state.chain.unwrap();
    assert_eq!(saved.processor(node).unwrap().state.blob, blob);
    let key = slot.with_node(node);
    assert!(project.processor(key).unwrap().state.blob.is_empty());
    host.capture_blobs(&mut project);
    assert_eq!(project.processor(key).unwrap().state.blob, blob);
    // The instance has that state already.
    assert!(host.sync(&project).is_empty());
}

#[test]
fn a_reloaded_node_leaves_the_chain_running() {
    let (project, slot, node) = chain_project();
    let (mut host, started) = stateful_host();
    let _running = host.sync(&project);
    assert!(host.reload(slot.with_node(node)));
    assert!(!host.reload(slot.with_node(NodeId(30))));
    assert!(host.sync(&project).is_empty());
    assert_eq!(started.lock().unwrap().len(), 2);
    assert!(host.crashes().next().is_none());
}

#[test]
fn a_missing_plugin_in_a_chain_has_an_error_of_its_own() {
    let (project, slot, node) = chain_project();
    let mut host = host();
    let _running = host.sync(&project);
    assert!(host.error(slot).is_none());
    assert!(host.error(slot.with_node(node)).is_some());
    let mut registry = Registry::with_builtins();
    assert!(
        registry
            .register(Arc::new(stateful::Factory::new()))
            .is_ok()
    );
    host.set_registry(Arc::new(registry));
    assert!(host.sync(&project).is_empty());
    assert!(host.error(slot.with_node(node)).is_none());
}
