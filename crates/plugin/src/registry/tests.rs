use std::sync::Arc;

use super::*;
use crate::builtin::{DELAY_ID, SYNTH_ID};
use crate::error::PluginError;
use crate::processor::ProcessSetup;
use crate::state::{ProcessorConfig, ProcessorId};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

#[test]
fn builtins_are_listed_by_kind() {
    let registry = Registry::with_builtins();
    let instruments: Vec<_> = registry.list_kind(ProcessorKind::Instrument).collect();
    let effects: Vec<_> = registry.list_kind(ProcessorKind::Effect).collect();
    assert!(instruments.iter().any(|info| info.id.as_str() == SYNTH_ID));
    assert!(effects.iter().any(|info| info.id.as_str() == DELAY_ID));
}

#[test]
fn ids_are_unique() {
    let mut registry = Registry::with_builtins();
    let again = crate::builtin::factories()
        .into_iter()
        .next()
        .expect("a built-in");
    let id = again.info().id.clone();
    assert_eq!(
        registry.register(Arc::clone(&again)),
        Err(PluginError::DuplicateProcessor(id))
    );
}

#[test]
fn unknown_ids_fail_to_instantiate() {
    let registry = Registry::with_builtins();
    let config = ProcessorConfig::new(ProcessorId::new("clap:missing"));
    assert!(matches!(
        registry.instantiate(&config, &SETUP),
        Err(PluginError::UnknownProcessor(_))
    ));
}

#[test]
fn instances_restore_saved_params() {
    let registry = Registry::with_builtins();
    let mut config = ProcessorConfig::new(ProcessorId::new(SYNTH_ID));
    let first = registry
        .instantiate(&config, &SETUP)
        .expect("synth")
        .controller
        .params()[0]
        .clone();
    config.state.set_param(first.id, Some(first.max));
    let instance = registry.instantiate(&config, &SETUP).expect("synth");
    assert_eq!(
        instance.controller.format_value(first.id, first.max),
        first.format(first.max)
    );
}
