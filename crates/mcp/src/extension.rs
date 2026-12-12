//! Extension point for tool groups built in other crates, such as the mix
//! assistant and set builder (`crates/mixassist`) and the reference song
//! tools (`crates/reference`).
//!
//! Dependency direction: `studio-mcp` depends on the extension crate, never
//! the reverse, so there is no package cycle. The extension crate exposes pure
//! functions over `studio-control` types (for example a function that turns
//! measurements into `Vec<Command>`). An adapter module in this crate wraps
//! them in a [`ToolProvider`] and is listed in [`registered`].
//!
//! A provider registers tools with [`ToolRegistry::add`] (typed arguments with
//! a JSON Schema) and runs requests through [`Studio::request`], so its tools
//! work the same in live and headless mode and follow the path rules.
//!
//! [`Studio::request`]: crate::backend::Studio::request

use crate::tools::ToolRegistry;

/// A group of tools added on top of the built-in ones.
pub trait ToolProvider {
    /// Short name for logs, such as "mixassist".
    fn name(&self) -> &'static str;
    /// Adds the group's tools. Tool names must not clash with built-in ones.
    fn register(&self, registry: &mut ToolRegistry);
}

/// Every extension provider.
pub fn registered() -> Vec<Box<dyn ToolProvider>> {
    vec![
        Box::new(crate::tools::mixassist::MixAssistTools),
        Box::new(crate::tools::reference::ReferenceTools),
    ]
}
