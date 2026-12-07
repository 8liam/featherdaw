//! The main window root.

mod component;
mod config;
mod files;
mod layout;
mod panels;
mod patterns;
mod transport;
mod types;
mod typing;

#[cfg(test)]
mod tests;

pub(crate) use types::{Launch, Workspace};
