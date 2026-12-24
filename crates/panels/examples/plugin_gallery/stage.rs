//! A song played through the app's own engine, without a sound device, so an
//! editor shows what it shows during playback.

use std::borrow::Cow;
use std::path::PathBuf;
use std::time::Duration;

use gpui::HeadlessAppContext;
use studio_analysis::slices::{OnsetSlicing, SliceMode, slice_file};
use studio_core::{
    Channel, Edit, EditLabel, EffectSlot, EngineCommand, EngineControl, Note, NoteExpression, PPQ,
    ProcessorKey, Tick,
};
use studio_engine::Renderer;
use studio_plugin::builtin::{
    PRISM_ID, PadKit, SAMPLER_ID, SYNTH_ID, SlicerLoop, chain_of, sample_blob,
};
use studio_plugin::chain::NodeId;
use studio_plugin::{
    ProcessorConfig, ProcessorId, ProcessorInfo, ProcessorKind, build_factory_preset,
    builtin_params, factory_entries,
};
use studio_state::AppState;

use crate::TRACK;
use crate::config::{DRUM_LOOP, FRAME_RATE, Load, PAD_SAMPLES, Part, SAMPLE_RATE, Shot};

const STEREO: usize = 2;
/// Frames rendered at a time, as a sound device asks for.
const BLOCK: usize = 512;
const BAR: u64 = PPQ as u64 * 4;
const STEP: u64 = PPQ as u64 / 4;
const VELOCITY: f32 = 0.85;
const CHORD: [u8; 4] = [48, 60, 63, 67];
const BASS_KEY: u8 = 36;
const LEAD_KEY: u8 = 57;
/// Cents the voice is off by, so pitch displays have something to show.
const LEAD_DETUNE: f32 = -18.0;
/// Key a sample plays on at its own speed.
const ROOT_KEY: u8 = 60;
/// Key and sixteenth of each hit in the bar of drums.
const DRUMS: [(u8, u64); 14] = [
    (36, 0),
    (42, 0),
    (42, 2),
    (38, 4),
    (42, 4),
    (42, 6),
    (36, 7),
    (42, 8),
    (36, 10),
    (46, 10),
    (38, 12),
    (42, 12),
    (39, 14),
    (42, 14),
];

pub struct Stage {
    renderer: Renderer,
    block: Vec<f32>,
}

impl Stage {
    pub fn new() -> (Self, Box<dyn EngineControl>) {
        let (renderer, handle) = Renderer::new(SAMPLE_RATE, BLOCK);
        let stage = Self {
            renderer,
            block: vec![0.0; BLOCK * STEREO],
        };
        (stage, Box::new(handle))
    }

    /// Starts the current pattern from its first tick.
    pub fn start(&mut self, cx: &mut HeadlessAppContext) {
        let engine = cx.update(|cx| AppState::global(cx).engine.clone());
        engine_tick(cx);
        cx.update(|cx| {
            engine.update(cx, |bridge, cx| {
                bridge.send(EngineCommand::Stop);
                bridge.play(cx);
            });
        });
    }

    /// Plays on for one repaint.
    pub fn advance(&mut self, cx: &mut HeadlessAppContext) {
        let frames = (SAMPLE_RATE / FRAME_RATE) as usize;
        let mut left = frames;
        while left > 0 {
            let now = left.min(BLOCK);
            self.renderer.render(&mut self.block[..now * STEREO]);
            left -= now;
        }
        cx.advance_clock(Duration::from_secs(1) / FRAME_RATE);
        engine_tick(cx);
    }
}

fn engine_tick(cx: &mut HeadlessAppContext) {
    cx.update(|cx| {
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |bridge, cx| bridge.tick(cx));
    });
    cx.run_until_parked();
}

/// Adds the processor of `shot` and what it plays, as one undo step.
pub fn set_up(
    info: &ProcessorInfo,
    shot: &Shot,
    cx: &mut HeadlessAppContext,
) -> Result<ProcessorKey, String> {
    let config = configure(info.id.as_str(), shot)?;
    cx.update(|cx| {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let pattern = app.workspace.read(cx).current_pattern;
        project.update(cx, |store, cx| {
            let channel = store.allocate_channel_id();
            let index = store.project().channels.len();
            let (instrument, notes, effect) = match info.kind {
                ProcessorKind::Instrument => (config, notes(shot.part), None),
                ProcessorKind::Effect => {
                    let (source, notes) = source(shot.part)?;
                    let slot = store.allocate_effect_slot_id();
                    (source, notes, Some(EffectSlot::new(slot, config)))
                }
            };
            let key = effect
                .as_ref()
                .map_or(ProcessorKey::Channel(channel), |slot| {
                    ProcessorKey::Effect(slot.id)
                });
            let notes = notes
                .into_iter()
                .map(|(key, start, length)| Note {
                    id: store.allocate_note_id(),
                    start: Tick(start),
                    length: Tick(length),
                    key,
                    velocity: VELOCITY,
                    pan: 0.0,
                    muted: false,
                    expr: NoteExpression {
                        fine_pitch: if shot.part == Part::Lead {
                            LEAD_DETUNE
                        } else {
                            0.0
                        },
                        ..NoteExpression::default()
                    },
                })
                .collect();
            let mut edits = vec![
                Edit::AddChannel {
                    channel: Channel {
                        mixer_track: TRACK,
                        ..Channel::instrument(channel, "Gallery", instrument)
                    },
                    index,
                },
                Edit::AddNotes {
                    pattern,
                    channel,
                    notes,
                },
            ];
            edits.extend(effect.map(|slot| Edit::AddEffect {
                track: TRACK,
                slot,
                index: 0,
            }));
            let label = EditLabel(Cow::Borrowed("Gallery"));
            store
                .apply(Edit::Batch { label, edits }, cx)
                .map_err(|error| error.to_string())?;
            Ok(key)
        })
    })
}

/// The processor as the picture shows it.
fn configure(id: &str, shot: &Shot) -> Result<ProcessorConfig, String> {
    let mut config = match shot.preset {
        Some(name) => preset(id, name)?,
        None => ProcessorConfig::new(ProcessorId::new(id)),
    };
    match shot.load {
        Load::Nothing => {}
        Load::Sample(file) => config.state.blob = sample_blob(&pack_file(file)?),
        Load::Loop(file) => {
            let path = pack_file(file)?;
            let points = slice_file(&path, SliceMode::Onsets(OnsetSlicing::default()))
                .map_err(|error| error.to_string())?;
            config.state.blob =
                SlicerLoop::new(&path, points.sample_rate, points.frames, &points.starts).blob();
        }
        Load::Pads => {
            let mut kit = PadKit::default();
            for (pad, file) in PAD_SAMPLES.into_iter().enumerate() {
                kit.set_sample(pad, None, &pack_file(file)?)
                    .map_err(|error| error.to_string())?;
            }
            config.state.blob = kit.blob();
        }
    }
    let params = builtin_params(&config).ok_or("the state does not load")?;
    for (name, value) in shot.set {
        let param = params
            .iter()
            .find(|param| param.name == *name)
            .ok_or_else(|| format!("no parameter {name:?}"))?;
        config.state.set_param(param.id, Some(*value));
    }
    if !shot.places.is_empty() {
        let mut chain = chain_of(&config.processor, &config.state).ok_or("no chain")?;
        for (node, at) in shot.places {
            chain
                .place(NodeId(*node), *at)
                .map_err(|error| error.to_string())?;
        }
        config.state.chain = Some(Box::new(chain));
    }
    Ok(config)
}

fn preset(id: &str, name: &str) -> Result<ProcessorConfig, String> {
    let entries = || factory_entries().filter(|entry| entry.processor == id);
    let entry = entries().find(|entry| entry.name == name).ok_or_else(|| {
        let names: Vec<&str> = entries().map(|entry| entry.name).collect();
        format!("no preset {name:?}, only {names:?}")
    })?;
    build_factory_preset(entry)
        .map(|preset| preset.config)
        .map_err(|error| error.to_string())
}

fn pack_file(file: &str) -> Result<PathBuf, String> {
    studio_library::packs::root()
        .map(|root| root.join(file))
        .filter(|path| path.is_file())
        .ok_or_else(|| format!("no pack file {file}"))
}

/// Keys with their starts and lengths in ticks.
type Keys = Vec<(u8, u64, u64)>;

fn notes(part: Part) -> Keys {
    match part {
        Part::Chord => CHORD.map(|key| (key, 0, BAR)).to_vec(),
        Part::Bass => vec![(BASS_KEY, 0, BAR)],
        Part::Lead => vec![(LEAD_KEY, 0, BAR)],
        Part::Drums => DRUMS.map(|(key, step)| (key, step * STEP, STEP)).to_vec(),
    }
}

/// The instrument that feeds an effect, with its notes.
fn source(part: Part) -> Result<(ProcessorConfig, Keys), String> {
    let config = match part {
        Part::Chord => preset(PRISM_ID, "Wide Saw Pad")?,
        Part::Bass => preset(SYNTH_ID, "Long 808 Tail")?,
        Part::Lead => preset(PRISM_ID, "Vowel Lead")?,
        Part::Drums => {
            let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
            config.state.blob = sample_blob(&pack_file(DRUM_LOOP)?);
            return Ok((config, vec![(ROOT_KEY, 0, BAR)]));
        }
    };
    Ok((config, notes(part)))
}
