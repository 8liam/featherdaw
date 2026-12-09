//! A registry of the built-ins plus every scanned plugin.

use std::sync::Arc;

use studio_host_common::{PluginDescriptor, PluginFormat};
use studio_plugin::{ProcessorFactory, Registry};

use crate::catalog::PluginCatalog;

fn factory(descriptor: &PluginDescriptor) -> Option<Arc<dyn ProcessorFactory>> {
    match descriptor.format {
        PluginFormat::Clap => Some(studio_host_clap::ClapFactory::shared(descriptor.clone())),
        PluginFormat::Vst3 => Some(studio_host_vst3::Vst3Factory::shared(descriptor.clone())),
        PluginFormat::Au => studio_host_au::factory(descriptor.clone()),
    }
}

/// The built-in processors plus a factory per plugin in `catalog`. A plugin
/// whose id is already taken is skipped.
pub fn registry_with_plugins(catalog: &PluginCatalog) -> Registry {
    let mut registry = Registry::with_builtins();
    for descriptor in catalog.plugins() {
        let Some(factory) = factory(descriptor) else {
            continue;
        };
        if let Err(error) = registry.register(factory) {
            tracing::debug!(%error, "plugin skipped");
        }
    }
    registry
}
