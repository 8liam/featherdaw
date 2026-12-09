use std::sync::Arc;

use studio_plugin::{
    PluginError, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use super::*;

struct Fake(ProcessorInfo);

impl ProcessorFactory for Fake {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, _: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        Err(PluginError::UnknownProcessor(self.0.id.clone()))
    }
}

fn fake(id: &str, name: &str, vendor: &str) -> Arc<dyn ProcessorFactory> {
    Arc::new(Fake(ProcessorInfo {
        id: ProcessorId::new(id),
        name: name.into(),
        vendor: vendor.into(),
        kind: ProcessorKind::Effect,
    }))
}

#[test]
fn plugins_group_by_format_then_vendor() {
    let mut registry = Registry::with_builtins();
    for factory in [
        fake("vst3:b", "Zeta", "Acme"),
        fake("vst3:a", "alpha", "Acme"),
        fake("clap:c", "Gain", ""),
        fake("au:aufx:dely:appl", "AUDelay", "Apple"),
    ] {
        assert!(registry.register(factory).is_ok());
    }
    let groups = group(&registry, ProcessorKind::Effect);
    assert!(!groups.builtins.is_empty());
    let formats: Vec<_> = groups.formats.keys().copied().collect();
    assert_eq!(
        formats,
        [PluginFormat::Clap, PluginFormat::Vst3, PluginFormat::Au]
    );
    let acme: Vec<_> = groups.formats[&PluginFormat::Vst3]["Acme"]
        .iter()
        .map(|(_, name)| name.as_str())
        .collect();
    assert_eq!(acme, ["alpha", "Zeta"]);
    assert!(groups.formats[&PluginFormat::Clap].contains_key(UNKNOWN_VENDOR));
}
