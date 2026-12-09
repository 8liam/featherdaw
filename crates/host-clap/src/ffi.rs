//! The only unsafe code of the CLAP host.

#[cfg(target_os = "macos")]
use std::ffi::c_void;
use std::path::Path;

#[cfg(target_os = "macos")]
use clack_extensions::gui::{PluginGui, Window};
use clack_host::prelude::*;

use crate::host::ClapHost;

/// Loads a `.clap` file and calls its entry's `init`.
pub(crate) fn load_entry(path: &Path) -> Result<PluginEntry, String> {
    // SAFETY: loading a plugin runs its code. That is the point of a plugin
    // host; scans run in a separate process so a crash there is contained.
    unsafe { PluginEntry::load(path) }.map_err(|error| error.to_string())
}

/// Embeds the plugin's GUI in `nsview`.
///
/// The caller keeps the view alive until `gui.destroy` is called.
#[cfg(target_os = "macos")]
pub(crate) fn set_parent_cocoa(
    gui: &PluginGui,
    plugin: &PluginMainThreadHandle,
    nsview: *mut c_void,
) -> Result<(), String> {
    if nsview.is_null() {
        return Err("the editor window has no view".into());
    }
    // SAFETY: `nsview` is the content view of an `EditorWindow` that the
    // controller keeps open until after it calls `gui.destroy`.
    unsafe {
        let window = Window::from_cocoa_nsview(nsview);
        gui.set_parent(plugin, window)
    }
    .map_err(|error| error.to_string())
}

/// A plugin instance parked so the processor can tear it down after the
/// controller is gone.
pub(crate) struct SendInstance(pub(crate) PluginInstance<ClapHost>);

// SAFETY: a parked instance is never called while parked. It is only taken
// out once, to deactivate and destroy it, by whichever half is dropped last.
// Live playback drops both halves on the UI thread; see `shared.rs`.
unsafe impl Send for SendInstance {}
