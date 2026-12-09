//! Every unsafe call of the VST3 host.

mod controller;
mod host;
mod module;
mod plugin;
mod processor;
mod strings;

pub(crate) use module::Module;
pub(crate) use plugin::instantiate;
