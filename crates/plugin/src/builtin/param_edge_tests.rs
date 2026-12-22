//! Every built-in, effect or instrument, with each parameter at its minimum,
//! its maximum and NaN: rendering must not panic or produce NaN or infinity.

use super::factories;
use super::test_support::{SAMPLE_RATE, noise};
use crate::config::MIN_SAMPLE_RATE;
use crate::param::ParamId;
use crate::processor::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, Processor};
use crate::registry::ProcessorFactory;
use crate::state::{ProcessorState, StateBlob};

/// Frames per block, smaller than the largest so partial blocks are covered.
const BLOCK: usize = 256;
/// Frames rendered with every parameter at the same edge: one second.
const LONG: usize = SAMPLE_RATE as usize;
/// Frames rendered with one parameter at an edge and the rest at defaults.
const SHORT: usize = 4_096;
/// Keys held from the start and released halfway.
const KEYS: [u8; 4] = [36, 48, 60, 72];

/// The values each parameter is pushed to.
#[derive(Clone, Copy, Debug)]
enum Edge {
    Min,
    Max,
    Nan,
}

const EDGES: [Edge; 3] = [Edge::Min, Edge::Max, Edge::Nan];

fn value(edge: Edge, min: f64, max: f64) -> f64 {
    match edge {
        Edge::Min => min,
        Edge::Max => max,
        Edge::Nan => f64::NAN,
    }
}

fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

/// Note-ons at the start and note-offs halfway through `frames`, after
/// `params` as parameter events at the first frame.
fn events(frames: usize, params: &[(ParamId, f64)]) -> Vec<Event> {
    let changes = params.iter().map(|&(id, value)| Event {
        offset: 0,
        kind: EventKind::Param { id, value },
    });
    let ons = KEYS.iter().map(|&key| Event {
        offset: 0,
        kind: EventKind::NoteOn(note(key)),
    });
    let offs = KEYS.iter().map(|&key| Event {
        offset: (frames / 2) as u32,
        kind: EventKind::NoteOff(note(key)),
    });
    changes.chain(ons).chain(offs).collect()
}

/// Renders `frames` of noise with notes, re-preparing halfway so both the
/// live and the loaded paths see the values. `params` also arrive as events.
/// Returns the first bad sample.
fn render(
    processor: &mut dyn Processor,
    frames: usize,
    params: &[(ParamId, f64)],
) -> Result<(), String> {
    render_with(processor, SAMPLE_RATE, frames, &events(frames, params))
}

/// `render` with notes only, for a processor prepared at `rate`.
fn render_at(processor: &mut dyn Processor, rate: u32, frames: usize) -> Result<(), String> {
    render_with(processor, rate, frames, &events(frames, &[]))
}

fn render_with(
    processor: &mut dyn Processor,
    rate: u32,
    frames: usize,
    events: &[Event],
) -> Result<(), String> {
    let setup = ProcessSetup {
        sample_rate: rate,
        max_block_frames: BLOCK,
    };
    let input = noise(0.8, frames, 7);
    let mut left = vec![0.0; BLOCK];
    let mut right = vec![0.0; BLOCK];
    let mut local = Vec::with_capacity(events.len());
    for start in (0..frames).step_by(BLOCK) {
        if start == frames / 2 / BLOCK * BLOCK && start > 0 {
            processor.prepare(&setup);
        }
        let end = (start + BLOCK).min(frames);
        local.clear();
        local.extend(events.iter().filter_map(|event| {
            let offset = event.offset as usize;
            (start..end).contains(&offset).then(|| Event {
                offset: (offset - start) as u32,
                kind: event.kind,
            })
        }));
        let len = end - start;
        let mut block = ProcessBlock {
            frames: len,
            inputs: [&input[start..end], &input[start..end]],
            outputs: [&mut left[..len], &mut right[..len]],
            sidechain: None,
            events: &local,
            transport: Default::default(),
        };
        processor.process(&mut block);
        for (n, sample) in left[..len].iter().chain(&right[..len]).enumerate() {
            if !sample.is_finite() {
                return Err(format!("sample {sample} at frame {}", start + n % len));
            }
        }
    }
    Ok(())
}

/// Runs `case`, recording a bad sample or a panic under `label`.
fn check(failures: &mut Vec<String>, label: String, case: impl FnOnce() -> Result<(), String>) {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => failures.push(format!("{label}: {error}")),
        Err(_) => failures.push(format!("{label}: panicked")),
    }
}

/// A parameter's id, minimum and maximum.
type Range = (ParamId, f64, f64);

fn prepared(factory: &dyn ProcessorFactory) -> (Box<dyn Processor>, Vec<Range>) {
    let mut instance = factory
        .create(&ProcessorState::default())
        .expect("built-in creates");
    instance.processor.prepare(&ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let params = instance
        .controller
        .params()
        .iter()
        .map(|param| (param.id, param.min, param.max))
        .collect();
    (instance.processor, params)
}

#[test]
fn every_builtin_survives_every_parameter_at_min_max_and_nan() {
    let mut failures = Vec::new();
    for factory in factories() {
        let factory = factory.as_ref();
        let name = &factory.info().name;
        for edge in EDGES {
            check(&mut failures, format!("{name}, all {edge:?}"), || {
                let (mut processor, params) = prepared(factory);
                let values: Vec<(ParamId, f64)> = params
                    .iter()
                    .map(|&(id, min, max)| (id, value(edge, min, max)))
                    .collect();
                for &(id, value) in &values {
                    processor.set_param(id, value);
                }
                render(processor.as_mut(), LONG, &values)
            });
        }
        let (_, params) = prepared(factory);
        for &(id, min, max) in &params {
            for edge in EDGES {
                check(
                    &mut failures,
                    format!("{name}, param {} {edge:?}", id.0),
                    || {
                        let (mut processor, _) = prepared(factory);
                        processor.set_param(id, value(edge, min, max));
                        render(processor.as_mut(), SHORT, &[])
                    },
                );
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The lowest rate hosts prepare built-ins at, a common one and a very high one.
const RATES: [u32; 3] = [MIN_SAMPLE_RATE, 44_100, 384_000];

#[test]
fn every_builtin_survives_empty_blocks_and_extreme_sample_rates() {
    let mut failures = Vec::new();
    for factory in factories() {
        let factory = factory.as_ref();
        let name = &factory.info().name;
        for rate in RATES {
            check(&mut failures, format!("{name} at {rate} Hz"), || {
                let mut instance = factory
                    .create(&ProcessorState::default())
                    .expect("built-in creates");
                let processor = instance.processor.as_mut();
                processor.prepare(&ProcessSetup {
                    sample_rate: rate,
                    max_block_frames: BLOCK,
                });
                let (mut left, mut right) = ([0.0; 0], [0.0; 0]);
                processor.process(&mut ProcessBlock {
                    frames: 0,
                    inputs: [&[], &[]],
                    outputs: [&mut left, &mut right],
                    sidechain: None,
                    events: &[],
                    transport: Default::default(),
                });
                render_at(processor, rate, SHORT)
            });
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A 16-bit mono WAV file of `samples` at 48 kHz.
pub(super) fn write_wav(path: &std::path::Path, samples: &[i16]) {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    file.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend_from_slice(&data);
    std::fs::write(path, file).expect("write WAV");
}

/// Blobs that point each file-playing built-in at `path`.
fn file_states(path: &std::path::Path) -> Vec<(&'static str, StateBlob)> {
    let mut kit = super::PadKit::default();
    for pad in &mut kit.pads {
        pad.layers = vec![path.to_string_lossy().into_owned()];
    }
    vec![
        (super::SAMPLER_ID, super::sample_blob(path)),
        (super::FILAMENT_ID, super::sample_blob(path)),
        (super::PADS_ID, kit.blob()),
        (
            super::SLICER_ID,
            super::SlicerLoop::new(path, SAMPLE_RATE, 0, &[0, 5, 10]).blob(),
        ),
        (
            super::CONVOLVER_ID,
            super::ImpulseSettings {
                file: Some(path.to_path_buf()),
                stretch: 1.0,
            }
            .to_blob(),
        ),
    ]
}

#[test]
fn file_players_survive_empty_and_one_frame_files() {
    let dir = tempfile::tempdir().expect("temp dir");
    let registry = crate::Registry::with_builtins();
    let setup = ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    };
    let mut failures = Vec::new();
    let mut played = Vec::new();
    for (label, samples) in [("empty", &[][..]), ("one frame", &[i16::MAX][..])] {
        let path = dir.path().join(format!("{label}.wav"));
        write_wav(&path, samples);
        for (id, blob) in file_states(&path) {
            let mut config = crate::ProcessorConfig::new(crate::ProcessorId::new(id));
            config.state.blob = blob;
            // Refusing the file is fine; playing it must not break.
            let Ok(mut instance) = registry.instantiate(&config, &setup) else {
                continue;
            };
            played.push(format!("{id}, {label}"));
            check(&mut failures, format!("{id}, {label} file"), || {
                let params: Vec<Range> = instance
                    .controller
                    .params()
                    .iter()
                    .map(|param| (param.id, param.min, param.max))
                    .collect();
                render(instance.processor.as_mut(), SHORT, &[])?;
                for edge in [Edge::Min, Edge::Max] {
                    for &(id, min, max) in &params {
                        instance.processor.set_param(id, value(edge, min, max));
                    }
                    render(instance.processor.as_mut(), SHORT, &[])?;
                }
                Ok(())
            });
        }
    }
    // Every player takes a one-frame file, so each case above ran.
    assert!(played.len() >= 4, "only {played:?} loaded");
    assert!(
        failures.is_empty(),
        "{} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
