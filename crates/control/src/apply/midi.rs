//! MIDI file import and controller link commands.

use std::path::Path;

use studio_core::{
    Channel, ChannelId, ChannelKind, ControllerLink, Edit, LinkAction, LinkSource, LinkTarget,
    MIDI_CHANNELS, MIDI_DATA_MAX, Note, NoteExpression, Pattern, PatternId, Project, TimeSignature,
    with_link,
};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorState};
use studio_project::midi::{MidiNote, load_midi};

use super::automation::check_target;
use super::types::Built;
use super::validate;
use crate::config::DEFAULT_MIDI_INSTRUMENT;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// Where an import puts its notes.
pub(super) struct ImportInto {
    pub(super) channel: Option<ChannelId>,
    pub(super) pattern: Option<PatternId>,
    pub(super) processor: Option<String>,
    pub(super) replace: bool,
    pub(super) set_tempo: Option<bool>,
}

fn notes(project: &mut Project, notes: &[MidiNote]) -> Vec<Note> {
    notes
        .iter()
        .map(|note| Note {
            id: project.allocate_note_id(),
            start: note.start,
            length: note.length,
            key: note.key,
            velocity: note.velocity.clamp(0.0, 1.0),
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        })
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub(super) fn import(
    project: &mut Project,
    path: &Path,
    into: ImportInto,
) -> Result<Built, ControlError> {
    if !path.is_absolute() {
        return Err(Invalid::MidiPath(path.to_path_buf()).into());
    }
    if let Some(channel) = into.channel
        && matches!(
            validate::channel(project, channel)?.kind,
            ChannelKind::AudioClip { .. }
        )
    {
        return Err(Invalid::NoPianoRoll.into());
    }
    if let Some(pattern) = into.pattern {
        validate::pattern(project, pattern)?;
    }
    let song = load_midi(path)?;
    let mut edits = Vec::new();
    let pattern = match into.pattern {
        Some(pattern) => pattern,
        None => {
            let id = project.allocate_pattern_id();
            let mut pattern = Pattern::numbered(id, project.patterns.len() + 1);
            pattern.name = file_name(path);
            edits.push(Edit::AddPattern {
                pattern,
                index: project.patterns.len(),
            });
            id
        }
    };
    let mut channels = Vec::new();
    let mut added = 0;
    match into.channel {
        Some(channel) => {
            if into.replace
                && let Some(lane) = project.pattern(pattern).and_then(|p| p.lane(channel))
                && !lane.notes.is_empty()
            {
                edits.push(Edit::RemoveNotes {
                    pattern,
                    channel,
                    ids: lane.notes.iter().map(|note| note.id).collect(),
                });
            }
            let mut merged: Vec<MidiNote> = song
                .parts
                .iter()
                .flat_map(|part| part.notes.iter().copied())
                .collect();
            merged.sort_by_key(|note| (note.start, note.key));
            let notes = notes(project, &merged);
            added = notes.len();
            edits.push(Edit::AddNotes {
                pattern,
                channel,
                notes,
            });
            channels.push(channel);
        }
        None => {
            let processor = into
                .processor
                .unwrap_or_else(|| DEFAULT_MIDI_INSTRUMENT.to_owned());
            for part in &song.parts {
                let id = project.allocate_channel_id();
                let config = ProcessorConfig {
                    processor: ProcessorId::new(processor.clone()),
                    state: ProcessorState::default(),
                    sandbox: None,
                };
                edits.push(Edit::AddChannel {
                    channel: Channel::instrument(id, part.name.clone(), config),
                    index: project.channels.len() + channels.len(),
                });
                let notes = notes(project, &part.notes);
                added += notes.len();
                edits.push(Edit::AddNotes {
                    pattern,
                    channel: id,
                    notes,
                });
                channels.push(id);
            }
        }
    }
    let mut tempo_bpm = project.tempo.0;
    if into.set_tempo.unwrap_or(into.channel.is_none()) {
        let tempo = song.tempo().clamped();
        tempo_bpm = tempo.0;
        edits.push(Edit::SetTempo { tempo });
        if let Some(signature) = song.time_signature.filter(|s: &TimeSignature| s.is_valid()) {
            edits.push(Edit::SetTimeSignature { signature });
        }
    }
    let response = Response::MidiImported {
        pattern,
        channels,
        notes: added,
        tempo_bpm,
    };
    Ok(Built::new(edits, response))
}

fn check_control(cc: u8, midi_channel: Option<u8>) -> Result<(), Invalid> {
    if cc > MIDI_DATA_MAX {
        return Err(Invalid::ControllerNumber(cc));
    }
    match midi_channel {
        Some(channel) if channel >= MIDI_CHANNELS => Err(Invalid::MidiChannel(channel)),
        _ => Ok(()),
    }
}

pub(super) fn link(project: &Project, link: ControllerLink) -> Result<Built, ControlError> {
    check_control(link.cc, link.midi_channel)?;
    if !link.is_valid() {
        return Err(Invalid::ControllerLinkSettings.into());
    }
    match link.target {
        LinkTarget::Value(target) => check_target(project, target)?,
        LinkTarget::Action(LinkAction::MixerSend { track, to }) => {
            validate::mixer_track(project, track)?;
            validate::mixer_track(project, to)?;
        }
        LinkTarget::Action(LinkAction::Transport(_)) => {}
    }
    let links = with_link(&project.controller_links, link);
    Ok(Built::done(vec![Edit::SetControllerLinks { links }]))
}

pub(super) fn unlink(
    project: &Project,
    cc: u8,
    midi_channel: Option<u8>,
    source: LinkSource,
) -> Result<Built, ControlError> {
    check_control(cc, midi_channel)?;
    let before = project.controller_links.len();
    let links: Vec<_> = project
        .controller_links
        .iter()
        .filter(|link| {
            !(link.source == source && link.cc == cc && link.midi_channel == midi_channel)
        })
        .copied()
        .collect();
    if links.len() == before {
        return Err(Invalid::NoControllerLink {
            cc,
            channel: midi_channel.map_or_else(
                || "on every channel".to_owned(),
                |channel| format!("on channel {channel}"),
            ),
        }
        .into());
    }
    Ok(Built::done(vec![Edit::SetControllerLinks { links }]))
}
