//! Scanning at startup and on request, and the idle pump.

use std::sync::Arc;

use gpui::{App, AppContext as _, Context, Entity};
use studio_hosting::{PluginCatalog, Sandbox, ScanMode, registry_with_plugins, scan};
use studio_project::{ProjectError, update_settings};
use studio_state::AppState;

use super::config::{BACKGROUND_IDLE_INTERVAL, EDITOR_IDLE_INTERVAL};
use super::launch;
use super::types::{PluginLibrary, PluginLibraryGlobal};

impl PluginLibrary {
    /// Builds the registry from the scan cache, so saved projects find their
    /// plugins at once, then scans for new or changed plugins in the
    /// background. Call after the engine exists and before a project loads.
    /// `sandbox` is the saved default for running plugins in a helper process.
    pub(crate) fn init(sandbox: bool, cx: &mut App) {
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |bridge, cx| bridge.set_sandbox_default(sandbox, cx));
        let catalog = scan(&ScanMode::CacheOnly);
        let library = cx.new(|cx| {
            let mut library = Self {
                catalog: PluginCatalog::default(),
                scanning: false,
                pending: Default::default(),
                changes: Vec::new(),
                editors_open: false,
                focused: None,
                hook: launch::from_env(),
                _scan: None,
                _idle: None,
            };
            library.install(catalog, cx);
            library._idle = Some(Self::idle_task(cx));
            library.rescan(false, cx);
            library
        });
        cx.set_global(PluginLibraryGlobal(library));
    }

    /// The library entity. `init` must have run.
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<PluginLibraryGlobal>().0.clone()
    }

    /// Scans in the background. `force` ignores the cache.
    pub(crate) fn rescan(&mut self, force: bool, cx: &mut Context<Self>) {
        let mode = match std::env::current_exe() {
            Ok(exe) => ScanMode::Child { exe, force },
            Err(error) => {
                tracing::warn!(%error, "no app binary to scan with; scanning in process");
                ScanMode::InProcess { force }
            }
        };
        self.scanning = true;
        cx.notify();
        let task = cx.background_executor().spawn(async move { scan(&mode) });
        self._scan = Some(cx.spawn(async move |this, cx| {
            let catalog = task.await;
            let _ = this.update(cx, |library, cx| {
                library.scanning = false;
                library.install(catalog, cx);
            });
        }));
    }

    fn install(&mut self, catalog: PluginCatalog, cx: &mut Context<Self>) {
        let engine = AppState::global(cx).engine.clone();
        let sandbox = std::env::current_exe()
            .map_err(|error| tracing::warn!(%error, "no app binary; plugins cannot be sandboxed"))
            .ok()
            .map(|helper| Sandbox {
                helper,
                by_default: engine.read(cx).processors().registry().sandbox_default(),
            });
        let registry = Arc::new(registry_with_plugins(&catalog, sandbox.as_ref()));
        tracing::info!(plugins = catalog.plugins().count(), "plugins loaded");
        self.catalog = catalog;
        engine.update(cx, |bridge, cx| bridge.set_registry(registry, cx));
        cx.notify();
    }

    fn idle_task(cx: &mut Context<Self>) -> gpui::Task<()> {
        cx.spawn(async move |this, cx| {
            let mut interval = BACKGROUND_IDLE_INTERVAL;
            loop {
                cx.background_executor().timer(interval).await;
                let Ok(open) = this.update(cx, |library, cx| {
                    if library.hook.is_some() {
                        library.run_hook(cx);
                    }
                    library.pump(cx)
                }) else {
                    return;
                };
                interval = if open {
                    EDITOR_IDLE_INTERVAL
                } else {
                    BACKGROUND_IDLE_INTERVAL
                };
            }
        })
    }
}

/// Keeps whether plugins without a sandbox setting of their own run in a
/// helper process, and moves the running ones.
pub(crate) fn set_sandbox_default(on: bool, cx: &mut App) -> Result<(), ProjectError> {
    // Saved first: a failed request must change nothing.
    update_settings(|settings| settings.sandbox_plugins = on)?;
    let engine = AppState::global(cx).engine.clone();
    engine.update(cx, |bridge, cx| bridge.set_sandbox_default(on, cx));
    Ok(())
}
