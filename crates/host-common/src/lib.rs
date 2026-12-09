//! Pieces every plugin host crate shares: what a scan reports, the queue that
//! carries parameter changes from a plugin back to the UI, and the native
//! window plugin editors are placed in.

pub mod config;
mod descriptor;
mod editor;
mod queue;
mod scan;

pub use descriptor::*;
pub use editor::*;
pub use queue::*;
pub use scan::*;
