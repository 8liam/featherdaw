//! Renders through the app's own processors for consolidate, resample
//! and pattern bounce, shared by the app's menus and the control server.

#[allow(clippy::module_inception)]
mod bounce;
#[cfg(test)]
mod tests;

#[cfg(unix)]
pub(crate) use bounce::bounce_pattern;
pub(crate) use bounce::{consolidate, consolidate_dir, resample};
