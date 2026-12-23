//! The note editor.

pub mod actions;
pub(crate) mod chord;
mod component;
pub(crate) mod config;
pub(crate) mod curve_lane;
pub(crate) mod group;
pub(crate) mod interaction;
pub(crate) mod keyboard;
pub(crate) mod lane_target;
pub(crate) mod menus;
pub(crate) mod note_properties;
pub(crate) mod paint;
pub(crate) mod playhead;
pub(crate) mod scale;
pub(crate) mod side_controls;
mod types;
pub(crate) mod velocity_lane;
pub(crate) mod view;

pub use actions::key_bindings;
pub use types::*;
