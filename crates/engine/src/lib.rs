//! Real-time audio: renderer, sampler voices, mixer, cpal driver and WAV export.

pub mod config;
mod driver;
mod error;
mod export;
mod handle;
mod metronome;
mod mixer;
pub mod monitor;
mod preview;
mod processors;
mod renderer;
mod types;
mod voice;

pub use driver::AudioEngine;
pub use error::EngineError;
pub use export::{
    Dither, LoudnessMeter, apply_dither, apply_level, export_wav, export_wav_with_progress,
    level_gain_db, measure_loudness, render_offline, write_wav,
};
pub use handle::EngineHandle;
pub use renderer::Renderer;
pub use types::*;
