//! Checks model invariants before a file enters the editor or audio engine.

use std::collections::HashSet;
use std::hash::Hash;

use studio_core::{
    CHANNEL_VOLUME_MAX, ChannelKind, ClipSource, Controller, ControllerKind, LaunchSlot,
    MAX_CHANNELS, MAX_EFFECT_SLOTS, MAX_MIXER_SENDS, MAX_MIXER_TRACKS, MAX_PEAK_CONTROLLERS,
    MIXER_SEND_LEVEL_MAX, Mixer, MixerTrack, MixerTrackIndex, NOTE_COLOR_GROUPS,
    NOTE_FINE_PITCH_MAX, Project, STEREO_SEPARATION_MAX, STEREO_SEPARATION_MIN, TEMPO_MAX,
    TEMPO_MIN,
};

use crate::config::{MIDI_KEY_MAX, MIXER_VOLUME_MAX};
use crate::error::ProjectError;

pub(crate) fn validate(project: &mut Project) -> Result<(), ProjectError> {
    use ProjectError::InvalidProject;

    if !project.mpe.is_valid() {
        return Err(InvalidProject("MPE setting is out of range"));
    }
    if !(TEMPO_MIN..=TEMPO_MAX).contains(&project.tempo.0) {
        return Err(InvalidProject("tempo is out of range"));
    }
    let signature = project.time_signature;
    if !signature.is_valid() {
        return Err(InvalidProject("invalid time signature"));
    }
    let track_count = project.mixer.tracks.len();
    if track_count == 0 || track_count > MAX_MIXER_TRACKS {
        return Err(InvalidProject("invalid mixer track count"));
    }
    let links = &project.controller_links;
    let bad_link = links.iter().enumerate().any(|(index, link)| {
        !link.is_valid() || links[..index].iter().any(|other| other.same_control(link))
    });
    if bad_link {
        return Err(InvalidProject("invalid controller link"));
    }
    if project.channels.len() > MAX_CHANNELS {
        return Err(InvalidProject("too many channels"));
    }
    let channels = unique(
        project.channels.iter().map(|channel| channel.id),
        "duplicate channel id",
    )?;
    let patterns = unique(
        project.patterns.iter().map(|pattern| pattern.id),
        "duplicate pattern id",
    )?;
    let tracks = unique(
        project.playlist.tracks.iter().map(|track| track.id),
        "duplicate playlist track id",
    )?;
    let effects = unique(
        project
            .mixer
            .tracks
            .iter()
            .flat_map(|track| &track.effects)
            .map(|slot| slot.id),
        "duplicate effect slot id",
    )?;
    drop_orphan_envelopes(project, &patterns);
    let automation = unique(
        project.automation.iter().map(|automation| automation.id),
        "duplicate automation id",
    )?;
    let markers = unique(
        project.playlist.markers.iter().map(|marker| marker.id),
        "duplicate marker id",
    )?;
    let controllers = unique(
        project.controllers.iter().map(|controller| controller.id),
        "duplicate controller id",
    )?;
    if project.controllers.len() > MAX_PEAK_CONTROLLERS
        || project
            .controllers
            .iter()
            .any(|controller| !controller_in_range(controller, track_count))
    {
        return Err(InvalidProject(
            "controller source, setting or target is out of range",
        ));
    }
    project
        .playlist
        .markers
        .sort_by_key(|marker| (marker.at, marker.id));
    if project
        .playlist
        .markers
        .iter()
        .filter_map(|marker| marker.signature)
        .any(|signature| !signature.is_valid())
    {
        return Err(InvalidProject("invalid time signature marker"));
    }
    if project
        .playlist
        .loop_region
        .is_some_and(|region| region.end <= region.start)
    {
        return Err(InvalidProject("time selection ends before it starts"));
    }
    let mut max_id = channels
        .iter()
        .map(|id| u64::from(id.0))
        .chain(patterns.iter().map(|id| u64::from(id.0)))
        .chain(tracks.iter().map(|id| u64::from(id.0)))
        .chain(project.samples.iter().map(|sample| sample.id.0))
        .chain(project.playlist.clips.iter().map(|clip| clip.id.0))
        .chain(effects.iter().map(|id| id.0))
        .chain(automation.iter().map(|id| u64::from(id.0)))
        .chain(markers.iter().map(|id| id.0))
        .chain(controllers.iter().map(|id| u64::from(id.0)))
        .max()
        .unwrap_or(0);

    for channel in &mut project.channels {
        if let ChannelKind::Instrument { processor } = &mut channel.kind {
            processor.state.normalize();
        }
        channel.loop_steps = channel
            .loop_steps
            .map(|steps| steps.clamp(1, studio_core::MAX_LOOP_STEPS));
        if let Some(group) = &mut channel.group {
            *group = group
                .chars()
                .take(studio_core::MAX_CHANNEL_GROUP_CHARS)
                .collect();
        }
        if !(0.0..=CHANNEL_VOLUME_MAX).contains(&channel.volume)
            || !(-1.0..=1.0).contains(&channel.pan)
            || matches!(channel.kind, ChannelKind::Sampler { root_key, .. } if root_key > MIDI_KEY_MAX)
            || usize::from(channel.mixer_track.0) >= track_count
        {
            return Err(InvalidProject(
                "channel gain, pan, root key, or routing is out of range",
            ));
        }
    }
    for (index, track) in project.mixer.tracks.iter_mut().enumerate() {
        repair_sends(index, track, track_count);
        if track.effects.len() > MAX_EFFECT_SLOTS
            || track
                .effects
                .iter()
                .any(|slot| !(0.0..=1.0).contains(&slot.mix))
        {
            return Err(InvalidProject(
                "too many effects or effect mix out of range",
            ));
        }
        for slot in &mut track.effects {
            slot.processor.state.normalize();
        }
        if !(0.0..=MIXER_VOLUME_MAX).contains(&track.volume)
            || !(-1.0..=1.0).contains(&track.pan)
            || !(STEREO_SEPARATION_MIN..=STEREO_SEPARATION_MAX).contains(&track.stereo_separation)
            || usize::from(track.route_to.0) >= track_count
        {
            return Err(InvalidProject(
                "mixer gain, pan, separation, or routing is out of range",
            ));
        }
    }
    break_routing_loops(&mut project.mixer);
    for pattern in &mut project.patterns {
        pattern.lanes.sort_by_key(|lane| lane.channel);
        if pattern
            .lanes
            .windows(2)
            .any(|lanes| lanes[0].channel == lanes[1].channel)
        {
            return Err(InvalidProject("duplicate pattern lane"));
        }
        for lane in &mut pattern.lanes {
            if !channels.contains(&lane.channel) {
                return Err(InvalidProject("pattern lane channel is missing"));
            }
            unique(
                lane.notes.iter().map(|note| note.id),
                "duplicate note id in lane",
            )?;
            for note in &lane.notes {
                if note.key > MIDI_KEY_MAX
                    || !(0.0..=1.0).contains(&note.velocity)
                    || !(-1.0..=1.0).contains(&note.pan)
                {
                    return Err(InvalidProject("note key, velocity, or pan is out of range"));
                }
                let expr = &note.expr;
                if [expr.release, expr.mod_x, expr.mod_y]
                    .iter()
                    .any(|value| !(0.0..=1.0).contains(value))
                    || expr.color.0 >= NOTE_COLOR_GROUPS
                    || !(-NOTE_FINE_PITCH_MAX..=NOTE_FINE_PITCH_MAX).contains(&expr.fine_pitch)
                {
                    return Err(InvalidProject(
                        "note release, modulation, color, or fine pitch is out of range",
                    ));
                }
                if expr
                    .curves
                    .as_ref()
                    .is_some_and(|curves| !curves.is_valid())
                {
                    return Err(InvalidProject("note curve is out of order or range"));
                }
                max_id = max_id.max(note.id.0);
            }
            lane.notes.sort_by_key(|note| (note.start, note.id));
        }
    }
    for envelope in &mut project.automation {
        if envelope.points.iter().any(|point| {
            !(0.0..=1.0).contains(&point.value) || !(-1.0..=1.0).contains(&point.tension)
        }) {
            return Err(InvalidProject(
                "automation value or tension is out of range",
            ));
        }
        envelope.points.sort_by_key(|point| point.time);
    }
    unique(
        project.playlist.clips.iter().map(|clip| clip.id),
        "duplicate clip id",
    )?;
    for clip in &project.playlist.clips {
        let source_exists = match clip.source {
            ClipSource::Pattern { pattern, .. } => patterns.contains(&pattern),
            ClipSource::Audio { channel, .. } => channels.contains(&channel),
            ClipSource::Automation { automation: id, .. } => automation.contains(&id),
        };
        if !tracks.contains(&clip.track) || !source_exists {
            return Err(InvalidProject("playlist clip track or source is missing"));
        }
    }
    project
        .playlist
        .clips
        .sort_by_key(|clip| (clip.start, clip.id));
    repair_launch_slots(project);
    project.samples.sort_by_key(|sample| sample.id);
    if project
        .samples
        .windows(2)
        .any(|samples| samples[0].id == samples[1].id)
    {
        return Err(InvalidProject("duplicate sample id"));
    }
    for group in &project.takes {
        if group.active as usize >= group.len() {
            return Err(InvalidProject("active take is out of range"));
        }
        max_id = max_id.max(u64::from(group.id.0));
        if let studio_core::TakeSource::Notes { takes, .. } = &group.source {
            let notes = takes
                .iter()
                .flat_map(|take| take.lanes.iter().flat_map(|lane| lane.notes.iter()));
            for note in notes {
                if let Some(curves) = &note.expr.curves
                    && !curves.is_valid()
                {
                    return Err(InvalidProject("note curve is out of order or range"));
                }
                max_id = max_id.max(note.id.0);
            }
        }
    }
    unique(
        project.takes.iter().map(|group| group.id),
        "duplicate take group id",
    )?;
    let next_id = project.id_counter();
    if next_id <= max_id || next_id >= u64::from(u32::MAX) {
        return Err(InvalidProject("id counter is out of range"));
    }
    Ok(())
}

/// Drops the note edits of clips that are gone or play another file now. No
/// undo can bring those back after a load.
pub(crate) fn keep_live_pitch_edits(project: &mut Project) {
    let mut edits = std::mem::take(&mut project.pitch_edits);
    edits.retain(|edit| {
        project.clip_sample(edit.clip) == Some(edit.played) && project.sample(edit.source).is_some()
    });
    edits.sort_by_key(|edit| edit.clip);
    edits.dedup_by_key(|edit| edit.clip);
    project.pitch_edits = edits;
}

/// Drops envelopes owned by a pattern the file no longer has, with any clip
/// that plays them.
fn drop_orphan_envelopes(project: &mut Project, patterns: &HashSet<studio_core::PatternId>) {
    let (orphans, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.automation)
        .into_iter()
        .partition(|envelope| envelope.pattern.is_some_and(|id| !patterns.contains(&id)));
    project.automation = kept;
    if orphans.is_empty() {
        return;
    }
    let dropped: HashSet<_> = orphans.iter().map(|envelope| envelope.id).collect();
    project.playlist.clips.retain(|clip| {
        !matches!(clip.source, ClipSource::Automation { automation, .. } if dropped.contains(&automation))
    });
    tracing::warn!(
        count = orphans.len(),
        "envelopes of missing patterns dropped"
    );
}

/// Whether a peak controller's source exists, its settings are in range and
/// each target appears once. Targets that no longer exist are kept: they are
/// skipped when the song is compiled, like automation targets.
fn controller_in_range(controller: &Controller, track_count: usize) -> bool {
    let source_ok = match &controller.kind {
        ControllerKind::Peak(peak) => usize::from(peak.source.0) < track_count,
        _ => true,
    };
    source_ok
        && controller.kind.is_valid()
        && studio_core::targets_valid(controller.kind.tag(), &controller.targets)
}

/// Sorts the launch grid and drops slots outside it or without a source.
fn repair_launch_slots(project: &mut Project) {
    let mut slots = std::mem::take(&mut project.performance.slots);
    let before = slots.len();
    slots.retain(|slot| slot.is_valid(project));
    slots.sort_by_key(LaunchSlot::cell);
    slots.dedup_by_key(|slot| slot.cell());
    if slots.len() != before {
        tracing::warn!("invalid launch slots dropped");
    }
    project.performance.slots = slots;
}

/// Drops sends a hand-edited or damaged file should not have, and clamps levels.
fn repair_sends(index: usize, track: &mut MixerTrack, track_count: usize) {
    let before = track.sends.len();
    track.sends.sort_by_key(|send| send.to);
    track.sends.dedup_by_key(|send| send.to);
    track.sends.retain(|send| {
        index != 0
            && usize::from(send.to.0) != index
            && usize::from(send.to.0) < track_count
            && send.level.is_finite()
    });
    track.sends.truncate(MAX_MIXER_SENDS);
    for send in &mut track.sends {
        send.level = send.level.clamp(0.0, MIXER_SEND_LEVEL_MAX);
    }
    if track.sends.len() != before {
        tracing::warn!(track = index, "invalid mixer sends dropped");
    }
}

/// Removes edges until no output feeds back into itself: first the sends of a
/// track on the loop, then its route, which goes to master instead.
fn break_routing_loops(mixer: &mut Mixer) {
    while let Some(track) = mixer.find_cycle() {
        tracing::warn!(track = track.0, "mixer routing loop broken");
        let strip = &mut mixer.tracks[usize::from(track.0)];
        if strip.sends.is_empty() {
            strip.route_to = MixerTrackIndex::MASTER;
        } else {
            strip.sends.clear();
        }
    }
}

fn unique<T: Copy + Eq + Hash>(
    ids: impl Iterator<Item = T>,
    error: &'static str,
) -> Result<HashSet<T>, ProjectError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ProjectError::InvalidProject(error));
        }
    }
    Ok(seen)
}
