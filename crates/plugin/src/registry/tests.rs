use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::builtin::{DELAY_ID, SYNTH_ID};
use crate::config::PARAM_LISTS_KEPT;
use crate::error::PluginError;
use crate::param::{ParamDescriptor, ParamId};
use crate::processor::ProcessSetup;
use crate::state::{ProcessorConfig, ProcessorId, ProcessorState, StateBlob};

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

/// Lists one parameter per byte of the blob, counts its instances, and fails
/// while the blob is empty.
struct Counted {
    info: ProcessorInfo,
    made: Arc<AtomicUsize>,
}

impl ProcessorFactory for Counted {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        if state.blob.is_empty() {
            return Err(PluginError::CreateFailed {
                id: self.info.id.clone(),
                reason: "no file".into(),
            });
        }
        let params = (0..state.blob.0.len() as u32)
            .map(|id| ParamDescriptor::choice(id, "On", &["Off", "On"], 0))
            .collect();
        let gain = ProcessorConfig::new(ProcessorId::new(DELAY_ID));
        Ok(ProcessorInstance {
            processor: Registry::with_builtins()
                .instantiate(&gain, &SETUP)?
                .processor,
            controller: Box::new(ParamController::new(params)),
        })
    }
}

fn counted(id: &str) -> (Registry, ProcessorConfig, Arc<AtomicUsize>) {
    let made = Arc::new(AtomicUsize::new(0));
    let mut registry = Registry::new();
    registry
        .register(Arc::new(Counted {
            info: ProcessorInfo {
                id: ProcessorId::new(id),
                name: "Counted".into(),
                vendor: String::new(),
                kind: ProcessorKind::Effect,
            },
            made: Arc::clone(&made),
        }))
        .expect("a new id");
    let mut config = ProcessorConfig::new(ProcessorId::new(id));
    config.state.blob = StateBlob(vec![0; 2]);
    (registry, config, made)
}

#[test]
fn a_known_state_lists_its_params_without_a_new_instance() {
    let (registry, mut config, made) = counted("openstudio.counted");
    for value in [0.0, 1.0, 0.0] {
        config.state.set_param(ParamId(0), Some(value));
        assert_eq!(registry.params(&config, &SETUP).expect("params").len(), 2);
    }
    assert_eq!(made.load(Ordering::Relaxed), 1);

    config.state.blob = StateBlob(vec![0; 3]);
    assert_eq!(registry.params(&config, &SETUP).expect("params").len(), 3);
    assert_eq!(made.load(Ordering::Relaxed), 2);

    // A copy may hold other plugins, so it reads for itself.
    registry.clone().params(&config, &SETUP).expect("params");
    assert_eq!(made.load(Ordering::Relaxed), 3);
}

#[test]
fn a_hosted_plugin_lists_its_params_again_after_a_change() {
    let (registry, mut config, made) = counted("clap:counted");
    for value in [0.0, 1.0] {
        config.state.set_param(ParamId(0), Some(value));
        for _ in 0..3 {
            registry.params(&config, &SETUP).expect("params");
        }
    }
    assert_eq!(made.load(Ordering::Relaxed), 2);
}

#[test]
fn a_failed_param_list_is_read_again() {
    let (registry, mut config, made) = counted("openstudio.counted");
    config.state.blob = StateBlob::default();
    for _ in 0..2 {
        assert!(registry.params(&config, &SETUP).is_err());
    }
    assert_eq!(made.load(Ordering::Relaxed), 2);
}

#[test]
fn remembered_param_lists_stay_within_their_limits() {
    let (registry, mut config, made) = counted("openstudio.counted");
    for _ in 0..2 {
        for index in 0..=PARAM_LISTS_KEPT {
            config.state.blob = StateBlob((index as u16).to_le_bytes().to_vec());
            registry.params(&config, &SETUP).expect("params");
        }
    }
    assert_eq!(made.load(Ordering::Relaxed), 2 * (PARAM_LISTS_KEPT + 1));
}

/// The remembered list leaves parameter values out of its key, so no
/// built-in's list may follow them.
#[test]
fn builtins_list_the_same_params_for_all_values() {
    let registry = Registry::with_builtins();
    for info in registry.list() {
        let mut config = ProcessorConfig::new(info.id.clone());
        let listed = registry.params(&config, &SETUP).expect("built-in");
        for param in listed.iter() {
            config.state.set_param(param.id, Some(param.max));
        }
        let made = registry.instantiate(&config, &SETUP).expect("built-in");
        assert_eq!(made.controller.params(), &*listed, "{}", info.id.as_str());
    }
}
