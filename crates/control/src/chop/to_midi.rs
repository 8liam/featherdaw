//! Turns audio into the notes of a pattern.

use std::ops::RangeInclusive;

use studio_analysis::config::NATIVE_SAMPLE_RATE;
use studio_analysis::notes::config::{DEFAULT_CHORD_VOICES, DEFAULT_MIN_NOTE_SECS};
use studio_analysis::notes::{
    ChordOptions, DrumHit, DrumOptions, DrumPart, MelodicOptions, chord_notes, drum_hits,
    melodic_notes,
};
use studio_analysis::slices::config::DEFAULT_SENSITIVITY;
use studio_analysis::{SampleClass, class_from_name, mono};
use studio_core::time::ticks_per_step;
use studio_core::{
    Channel, ChannelId, ChannelKind, ClipId, ClipSource, DEFAULT_ROOT_KEY, Edit, EditError,
    HeardNote, Note, NoteId, NoteOp, Pattern, PatternId, Project, QuantizeParts, Scale, Tick,
    place_heard_notes, transform_notes,
};
use studio_plugin::builtin::{DRUMS_ID, GM_CLOSED_HAT, GM_KICK, GM_SNARE, SYNTH_ID};
use studio_plugin::{ProcessorConfig, ProcessorId};

use super::config::*;
use super::source::{resolve, stem};
use super::types::{AudioSourceSpec, AudioToMidiSpec, MidiModeSpec, MidiPartView};
use crate::apply::{Applied, apply_edits, scale_kind};
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// What was heard, in frames from the start of the file.
#[derive(Debug, Clone, PartialEq)]
enum Heard {
    Notes(Vec<HeardNote>),
    Hits(Vec<DrumHit>),
}

/// A conversion worked out from the audio, ready to apply.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioToMidiPlan {
    spec: AudioToMidiSpec,
    heard: Heard,
    sample_rate: u32,
    name: String,
}

/// The rack's kick, snare and hat channels by name, a clap standing in for a
/// missing snare. A channel that only plays audio clips never counts.
pub fn drum_channels(project: &Project) -> [Option<ChannelId>; 3] {
    let named = |class: SampleClass| {
        project
            .channels
            .iter()
            .find(|channel| {
                !matches!(channel.kind, ChannelKind::AudioClip { .. })
                    && class_from_name(&channel.name) == Some(class)
            })
            .map(|channel| channel.id)
    };
    [
        named(SampleClass::Kick),
        named(SampleClass::Snare).or_else(|| named(SampleClass::Clap)),
        named(SampleClass::Hat).or_else(|| named(SampleClass::OpenHat)),
    ]
}

/// Decodes the audio `spec` names and finds its notes. Changes nothing.
/// Blocking.
pub fn plan_audio_to_midi(
    project: &Project,
    spec: &AudioToMidiSpec,
) -> Result<AudioToMidiPlan, ControlError> {
    check(project, spec)?;
    let source = resolve(project, &spec.source)?;
    let buffer = studio_media::decode_file(&source.path, NATIVE_SAMPLE_RATE)?;
    let samples = mono(&buffer);
    let rate = buffer.sample_rate;
    let (first, end) = match source.window {
        Some(window) => window.frames(rate, samples.len()),
        None => (0, samples.len()),
    };
    if end <= first {
        return Err(Invalid::EmptyAudio(source.path).into());
    }
    let seconds = (end - first) as f64 / f64::from(rate);
    if seconds > TO_MIDI_MAX_SECS {
        return Err(Invalid::AudioTooLong(seconds, TO_MIDI_MAX_SECS).into());
    }
    let samples = &samples[first..end];
    let min_note_secs = spec
        .min_note_ms
        .map_or(DEFAULT_MIN_NOTE_SECS, |ms| ms / MS_PER_SEC);
    let sensitivity = spec.sensitivity.unwrap_or(DEFAULT_SENSITIVITY);
    let mut heard = match spec.mode {
        MidiModeSpec::Melodic => Heard::Notes(melodic_notes(
            samples,
            rate,
            MelodicOptions {
                min_note_secs,
                bends: spec.bends,
            },
        )?),
        MidiModeSpec::Chords => Heard::Notes(chord_notes(
            samples,
            rate,
            ChordOptions {
                voices: spec.voices.map_or(DEFAULT_CHORD_VOICES, usize::from),
                min_note_secs,
                sensitivity,
            },
        )?),
        MidiModeSpec::Drums => Heard::Hits(drum_hits(samples, rate, DrumOptions { sensitivity })?),
    };
    let empty = match &mut heard {
        Heard::Notes(notes) => {
            for note in notes.iter_mut() {
                note.start += first;
                note.end += first;
                for point in &mut note.bend {
                    point.frame += first;
                }
            }
            notes.is_empty()
        }
        Heard::Hits(hits) => {
            for hit in hits.iter_mut() {
                hit.start += first;
            }
            hits.is_empty()
        }
    };
    if empty {
        return Err(Invalid::NoNotesHeard(source.path).into());
    }
    Ok(AudioToMidiPlan {
        spec: spec.clone(),
        heard,
        sample_rate: rate,
        name: stem(&source.path),
    })
}

/// Refuses settings out of range and targets that cannot play notes, before
/// any slow work.
fn check(project: &Project, spec: &AudioToMidiSpec) -> Result<(), ControlError> {
    let ranged = [
        (spec.min_note_ms, MIN_NOTE_MS),
        (spec.voices.map(f64::from), VOICES),
        (spec.sensitivity.map(f64::from), SENSITIVITY),
        (spec.grid.map(|grid| grid as f64), GRID),
        (spec.root.map(f64::from), ROOT),
    ];
    for (value, range) in ranged {
        within(value, range)?;
    }
    if let Some(pattern) = spec.pattern
        && project.pattern(pattern).is_none()
    {
        return Err(EditError::PatternNotFound(pattern).into());
    }
    let targets = DrumPart::ALL.map(|part| spec.target(part));
    for target in targets {
        within(target.key.map(f64::from), KEY)?;
    }
    for id in targets
        .into_iter()
        .map(|target| target.channel)
        .chain([spec.channel])
        .flatten()
    {
        let channel = project.channel(id).ok_or(EditError::ChannelNotFound(id))?;
        if matches!(channel.kind, ChannelKind::AudioClip { .. }) {
            return Err(EditError::NoPianoRoll(id).into());
        }
    }
    // Backwards audio has its notes in the wrong places.
    if let Some(id) = clip_of(spec)
        && let Some(clip) = project.clip(id)
        && matches!(clip.source, ClipSource::Audio { audio, .. } if audio.reverse)
    {
        return Err(EditError::ReversedClip(id).into());
    }
    Ok(())
}

fn within(
    value: Option<f64>,
    (name, range): (&'static str, RangeInclusive<f64>),
) -> Result<(), Invalid> {
    match value {
        Some(value) if !range.contains(&value) => Err(Invalid::NoteTool {
            name,
            value,
            min: *range.start(),
            max: *range.end(),
        }),
        _ => Ok(()),
    }
}

fn clip_of(spec: &AudioToMidiSpec) -> Option<ClipId> {
    match spec.source {
        AudioSourceSpec::Clip { clip } => Some(clip),
        AudioSourceSpec::File { .. } | AudioSourceSpec::Channel { .. } => None,
    }
}

/// Notes of one drum, or of the whole voice, for one channel.
struct Lane {
    channel: ChannelId,
    drum: Option<DrumPart>,
    notes: Vec<Note>,
}

impl AudioToMidiPlan {
    /// Writes the notes into the pattern, or into a new one, as one undo
    /// step. With a clip as the source they line up with it when the pattern
    /// starts where the clip does.
    pub fn apply(&self, project: &mut Project) -> Result<Applied, ControlError> {
        // The project may have changed while the audio was read.
        check(project, &self.spec)?;
        let mut edits = Vec::new();
        let lanes = match &self.heard {
            Heard::Notes(heard) => self.pitched(project, heard, &mut edits)?,
            Heard::Hits(hits) => self.drums(project, hits, &mut edits)?,
        };
        if lanes.is_empty() {
            return Err(Invalid::NoNotesHeard(self.name.clone().into()).into());
        }
        let pattern = self.pattern(project, &lanes, &mut edits);
        let parts = lanes
            .iter()
            .map(|lane| MidiPartView {
                channel: lane.channel,
                drum: lane.drum.map(Into::into),
                low: lane.notes.iter().map(|note| note.key).min().unwrap_or(0),
                high: lane.notes.iter().map(|note| note.key).max().unwrap_or(0),
                notes: lane.notes.len(),
            })
            .collect();
        edits.extend(lanes.into_iter().map(|lane| Edit::AddNotes {
            pattern,
            channel: lane.channel,
            notes: lane.notes,
        }));
        let response = Response::AudioToMidi { pattern, parts };
        apply_edits(project, TO_MIDI_LABEL, edits, response)
    }

    fn pitched(
        &self,
        project: &mut Project,
        heard: &[HeardNote],
        edits: &mut Vec<Edit>,
    ) -> Result<Vec<Lane>, ControlError> {
        let mut notes = place_heard_notes(project, clip_of(&self.spec), self.sample_rate, heard)?;
        self.quantize(&mut notes, QuantizeParts::StartEnd);
        if let Some(kind) = self.spec.scale {
            let scale = Scale {
                root: self.spec.root.unwrap_or(0),
                kind: scale_kind(kind),
            };
            transform(&mut notes, &NoteOp::SnapToScale { scale });
        }
        // Two short notes of one voice can land on the same grid line.
        let one_voice = self.spec.mode == MidiModeSpec::Melodic;
        keep_one(&mut notes, |a, b| one_voice || a.key == b.key);
        if notes.is_empty() {
            return Ok(Vec::new());
        }
        let channel = match self.spec.channel {
            Some(channel) => channel,
            None => add_channel(project, &self.name, SYNTH_ID, edits),
        };
        Ok(vec![Lane {
            channel,
            drum: None,
            notes,
        }])
    }

    /// One lane per drum heard, of notes one step long.
    fn drums(
        &self,
        project: &mut Project,
        hits: &[DrumHit],
        edits: &mut Vec<Edit>,
    ) -> Result<Vec<Lane>, ControlError> {
        let length = (HIT_SECS * f64::from(self.sample_rate)) as usize;
        let mut kit = self.spec.channel;
        let mut lanes = Vec::new();
        for part in DrumPart::ALL {
            let heard: Vec<HeardNote> = hits
                .iter()
                .filter(|hit| hit.part == part)
                .map(|hit| HeardNote {
                    start: hit.start,
                    end: hit.start + length,
                    key: DEFAULT_ROOT_KEY,
                    velocity: hit.velocity,
                    bend: Vec::new(),
                })
                .collect();
            let mut notes =
                place_heard_notes(project, clip_of(&self.spec), self.sample_rate, &heard)?;
            if notes.is_empty() {
                continue;
            }
            let target = self.spec.target(part);
            let channel = match target.channel.or(kit) {
                Some(channel) => channel,
                None => *kit.insert(add_channel(project, &self.name, DRUMS_ID, edits)),
            };
            let key = target
                .key
                .unwrap_or_else(|| drum_key(project, channel, part));
            for note in &mut notes {
                note.key = key;
                note.length = ticks_per_step();
            }
            self.quantize(&mut notes, QuantizeParts::Start);
            keep_one(&mut notes, |_, _| true);
            lanes.push(Lane {
                channel,
                drum: Some(part),
                notes,
            });
        }
        Ok(lanes)
    }

    fn quantize(&self, notes: &mut [Note], parts: QuantizeParts) {
        let grid = self.spec.grid.unwrap_or(match self.spec.mode {
            MidiModeSpec::Drums => DRUM_GRID_TICKS,
            MidiModeSpec::Melodic | MidiModeSpec::Chords => 0,
        });
        // A grid of 0 or 1 ticks moves nothing.
        transform(
            notes,
            &NoteOp::Quantize {
                grid: Tick(grid),
                parts,
                strength: 100,
                swing: 0,
            },
        );
    }

    /// The pattern the notes go to, with the edits that add it or empty the
    /// lanes of `lanes` in it.
    fn pattern(&self, project: &mut Project, lanes: &[Lane], edits: &mut Vec<Edit>) -> PatternId {
        let Some(id) = self.spec.pattern else {
            let id = project.allocate_pattern_id();
            let index = project.patterns.len();
            edits.push(Edit::AddPattern {
                pattern: Pattern {
                    name: self.name.clone(),
                    ..Pattern::numbered(id, index + 1)
                },
                index,
            });
            return id;
        };
        if self.spec.replace
            && let Some(pattern) = project.pattern(id)
        {
            let old = pattern
                .lanes
                .iter()
                .filter(|lane| lanes.iter().any(|new| new.channel == lane.channel))
                .map(|lane| Edit::RemoveNotes {
                    pattern: id,
                    channel: lane.channel,
                    ids: lane
                        .notes
                        .iter()
                        .map(|note| note.id)
                        .collect::<Vec<NoteId>>(),
                });
            edits.extend(old);
        }
        id
    }
}

/// Runs a note tool that only gives notes new values.
fn transform(notes: &mut [Note], op: &NoteOp) {
    for changed in transform_notes(notes, notes, op).replaced {
        if let Some(note) = notes.iter_mut().find(|note| note.id == changed.id) {
            *note = changed;
        }
    }
}

/// Keeps the loudest of the notes that start together and `clash`.
fn keep_one(notes: &mut Vec<Note>, clash: impl Fn(&Note, &Note) -> bool) {
    let mut kept: Vec<Note> = Vec::with_capacity(notes.len());
    for note in notes.drain(..) {
        match kept
            .iter_mut()
            .rev()
            .take_while(|other| other.start == note.start)
            .find(|other| clash(other, &note))
        {
            Some(other) if other.velocity < note.velocity => *other = note,
            Some(_) => {}
            None => kept.push(note),
        }
    }
    *notes = kept;
}

/// The edit that adds an instrument channel after the last one, and its id.
fn add_channel(
    project: &mut Project,
    name: &str,
    processor: &str,
    edits: &mut Vec<Edit>,
) -> ChannelId {
    let id = project.allocate_channel_id();
    let config = ProcessorConfig::new(ProcessorId::new(processor));
    edits.push(Edit::AddChannel {
        channel: Channel::instrument(id, name, config),
        index: project.channels.len(),
    });
    id
}

/// The key `part` plays on: a sampler's own, else the General MIDI one.
fn drum_key(project: &Project, channel: ChannelId, part: DrumPart) -> u8 {
    match project.channel(channel).map(|channel| &channel.kind) {
        Some(ChannelKind::Sampler { root_key, .. }) => *root_key,
        _ => match part {
            DrumPart::Kick => GM_KICK,
            DrumPart::Snare => GM_SNARE,
            DrumPart::Hat => GM_CLOSED_HAT,
        },
    }
}
