//! Renders through the app's own processors for consolidate, shared by the
//! playlist menu and the control server.

#[allow(clippy::module_inception)]
mod bounce;
#[cfg(test)]
mod tests;

pub(crate) use bounce::{consolidate, consolidate_dir};
