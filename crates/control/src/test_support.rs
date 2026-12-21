#![allow(clippy::panic, clippy::unwrap_used, reason = "test helpers")]

//! Helpers shared by unit tests.

use std::path::{Path, PathBuf};

use studio_core::{ChannelId, PatternId, PlaylistTrackId, Project};

use crate::apply::apply;
use crate::command::Command;
use crate::view::Response;

pub(crate) const RATE: u32 = 48_000;

/// Writes a short mono 16-bit sine burst and returns its path.
pub(crate) fn write_wav(dir: &Path, name: &str, frames: u32) -> PathBuf {
    let path = dir.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..frames {
        let phase = frame as f32 * 440.0 * std::f32::consts::TAU / RATE as f32;
        writer
            .write_sample((phase.sin() * 16_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    path
}

/// Writes a one second mono loop with a short decaying click at every
/// quarter second and returns its path.
pub(crate) fn write_click_loop(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    let quarter = RATE / 4;
    for frame in 0..RATE {
        let since = (frame % quarter) as f32;
        let click = (-since / (0.002 * RATE as f32)).exp();
        let sign = if frame % 2 == 0 { 1.0 } else { -1.0 };
        writer
            .write_sample((click * sign * 20_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    path
}

pub(crate) fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command).unwrap().response
}

pub(crate) fn add_sampler(project: &mut Project, sample: &Path) -> ChannelId {
    let command = Command::AddSamplerChannel {
        name: None,
        sample: sample.to_path_buf(),
        mixer_track: None,
        root_key: None,
    };
    match run(project, command) {
        Response::ChannelAdded { channel, .. } => channel,
        other => panic!("unexpected {other:?}"),
    }
}

pub(crate) fn create_pattern(project: &mut Project) -> PatternId {
    let command = Command::CreatePattern {
        name: None,
        color: None,
        length_steps: None,
        index: None,
    };
    match run(project, command) {
        Response::PatternCreated { pattern } => pattern,
        other => panic!("unexpected {other:?}"),
    }
}

pub(crate) fn first_track(project: &Project) -> PlaylistTrackId {
    project.playlist.tracks[0].id
}

/// Writes a tiny FL Studio 9 project: 120 BPM, one sampler channel "Kick"
/// with one note in pattern 1, and returns its path.
pub(crate) fn write_flp(dir: &Path, name: &str) -> PathBuf {
    fn text(events: &mut Vec<u8>, id: u8, value: &str) {
        events.push(id);
        events.push(u8::try_from(value.len() + 1).unwrap());
        events.extend(value.as_bytes());
        events.push(0);
    }
    let mut events = Vec::new();
    text(&mut events, 199, "9.0.0");
    events.extend([66, 120, 0]);
    events.extend([64, 0, 0, 21, 0]);
    text(&mut events, 192, "Kick");
    events.extend([65, 1, 0, 224, 24]);
    events.extend(0u32.to_le_bytes());
    events.extend([0, 0x40, 0, 0]);
    events.extend(96u32.to_le_bytes());
    events.extend([60, 0, 0, 0, 120, 0, 64, 0, 64, 100, 128, 128]);
    let mut file = b"FLhd".to_vec();
    file.extend(6u32.to_le_bytes());
    file.extend([0, 0, 1, 0, 96, 0]);
    file.extend(b"FLdt");
    file.extend(u32::try_from(events.len()).unwrap().to_le_bytes());
    file.extend(events);
    let path = dir.join(name);
    std::fs::write(&path, file).unwrap();
    path
}
