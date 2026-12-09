use std::sync::Arc;

use studio_core::{Channel, EffectSlot, EngineCommand, ProcessorKey, Project};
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
