//! The plugin editor: an FL-style wrapper bar over the processor's
//! parameters, laid out in tabs and sections.

mod compare;
mod component;
mod config;
mod editable_view;
#[cfg(test)]
mod fit_tests;
mod frames_view;
mod graph_view;
mod kits;
mod layout_view;
mod live;
mod live_view;
mod measure;
mod pane;
#[cfg(test)]
mod pane_tests;
mod point_view;
mod preset_browser;
#[cfg(test)]
mod preset_browser_tests;
mod preset_filter;
mod presets;
mod prism;
mod readout;
mod slackline_view;
#[cfg(test)]
mod slackline_view_tests;
mod slicer_view;
#[cfg(test)]
mod slicer_view_tests;
mod split_view;
mod tideline;
mod types;
mod visual_view;
mod weave;

pub use pane::{EditorPane, EditorPaneEvent, EditorPanel};
pub use types::*;
