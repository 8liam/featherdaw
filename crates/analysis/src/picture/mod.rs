//! Draws audio as a picture: a waveform over a spectrogram, one panel per
//! file, for clients that can look but not listen.

mod config;
mod font;
#[allow(clippy::module_inception)]
mod picture;
#[cfg(test)]
mod tests;

pub use picture::{BarGrid, Panel, Picture, draw, encode_png};
