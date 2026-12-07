//! Modal dialogs: shortcuts, rename and unsaved changes.

mod component;
mod config;
mod types;

pub(crate) use component::{help, rename, unsaved};
pub(crate) use types::UnsavedChoice;
