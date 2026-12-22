//! A registry of the built-ins plus every scanned plugin.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use studio_host_common::{PluginDescriptor, PluginFormat};
use studio_plugin::{
    PluginError, ProcessSetup, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
    Registry,
};

use crate::catalog::PluginCatalog;

/// How plugins run in a helper process.
#[derive(Debug, Clone)]
pub struct Sandbox {
    /// Binary whose `main` calls `run_sandbox_helper`: the app itself.
    pub helper: PathBuf,
    /// Whether plugins without a setting of their own use the sandbox.
    pub by_default: bool,
}

impl Sandbox {
    /// Whether this platform can sandbox plugins. Not on Windows yet.
    pub const SUPPORTED: bool = cfg!(unix);
}

fn factory(descriptor: &PluginDescriptor) -> Option<Arc<dyn ProcessorFactory>> {
    match descriptor.format {
        PluginFormat::Clap => Some(studio_host_clap::ClapFactory::shared(descriptor.clone())),
        PluginFormat::Vst3 => Some(studio_host_vst3::Vst3Factory::shared(descriptor.clone())),
        PluginFormat::Au => studio_host_au::factory(descriptor.clone()),
    }
}

/// When the arguments (without the program name) are `--sandbox-plugin`,
/// hosts one plugin for the app that started this process and returns the exit
/// code. Returns `None` for a normal start, and always on Windows.
pub fn run_sandbox_helper(args: &[OsString]) -> Option<ExitCode> {
    #[cfg(unix)]
    return crate::sandbox::run_sandbox_helper_with(args, factory);
    #[cfg(not(unix))]
    {
        let _ = args;
        None
    }
}

/// A plugin that can also run in a helper process.
struct SandboxFactory {
    inner: Arc<dyn ProcessorFactory>,
    #[cfg_attr(not(unix), allow(dead_code, reason = "no sandbox there"))]
    descriptor: PluginDescriptor,
    #[cfg_attr(not(unix), allow(dead_code, reason = "no sandbox there"))]
    helper: PathBuf,
}

impl ProcessorFactory for SandboxFactory {
    fn info(&self) -> &ProcessorInfo {
        self.inner.info()
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        self.inner.create(state)
    }

    fn create_prepared(
        &self,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        self.inner.create_prepared(state, setup)
    }

    fn can_sandbox(&self) -> bool {
        Sandbox::SUPPORTED
    }

    #[cfg(unix)]
    fn create_sandboxed(
        &self,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        crate::sandbox::launch(&self.helper, &self.descriptor, state, setup)
    }
}

/// The built-in processors plus a factory per plugin in `catalog`. A plugin
/// whose id is already taken is skipped. Without `sandbox` every plugin runs
/// in this process.
pub fn registry_with_plugins(catalog: &PluginCatalog, sandbox: Option<&Sandbox>) -> Registry {
    let mut registry = Registry::with_builtins();
    registry.set_sandbox_default(sandbox.is_some_and(|sandbox| sandbox.by_default));
    for descriptor in catalog.plugins() {
        let Some(mut factory) = factory(descriptor) else {
            continue;
        };
        if let Some(sandbox) = sandbox {
            factory = Arc::new(SandboxFactory {
                inner: factory,
                descriptor: descriptor.clone(),
                helper: sandbox.helper.clone(),
            });
        }
        if let Err(error) = registry.register(factory) {
            tracing::debug!(%error, "plugin skipped");
        }
    }
    registry
}
