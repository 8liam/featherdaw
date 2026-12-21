//! A tempo-synced time and volume shaper: a record buffer of up to two bars
//! read back through a breakpoint time envelope, then gated by a breakpoint
//! volume envelope. Both envelopes switch between presets and eight custom
//! points, all plain parameters, so they save with the project and can be set
//! over MCP with `set_processor_param`. A step gate of up to 32 steps can
//! multiply the volume envelope, its steps plain parameters too.

mod layout;
pub(super) use layout::layout;
mod config;
mod gate;
mod presets;
pub(super) mod shape;
#[allow(clippy::module_inception)]
mod shift;

#[cfg(test)]
mod tests;

pub use config::SHIFT_ID;
pub(super) use shift::factory;
