//! Audio Unit hosting (the version 2 API) on macOS. Other platforms get an
//! empty list and no factories.
//!
//! Listing Audio Units only reads the system's component registry, so it runs
//! no plugin code and needs no scanner process.

#[cfg(target_os = "macos")]
mod macos;

use std::sync::Arc;

use studio_host_common::PluginDescriptor;
use studio_plugin::ProcessorFactory;

/// Every instrument and effect Audio Unit the system knows.
pub fn list_plugins() -> Vec<PluginDescriptor> {
    #[cfg(target_os = "macos")]
    {
        macos::list_plugins()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// A factory for an Audio Unit from `list_plugins`, or `None` off macOS.
pub fn factory(descriptor: PluginDescriptor) -> Option<Arc<dyn ProcessorFactory>> {
    #[cfg(target_os = "macos")]
    {
        Some(macos::AuFactory::shared(descriptor))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = descriptor;
        None
    }
}
