//! Creating automation clips from a control, as FL's "Create automation clip".

use gpui::App;
use studio_core::{
    Automation, AutomationId, AutomationTarget, ChannelAutomation, Clip, ClipSource, Edit,
    EditLabel, MixerAutomation, PlayMode, PlaylistTrack, PlaylistTrackId, ProcessorKey, Project,
    SlotAutomation, Tick, labels, ticks_per_bar,
};
use studio_project::{ProcessorHost, automation_scale};

use super::ProjectStore;
use crate::app_state::AppState;
use crate::project_store::config::*;

/// A display name for a target and its current value as an envelope value
/// (0.0 to 1.0). `None` when the target is gone or its plugin has no
/// parameter list yet.
pub fn automation_source(
    project: &Project,
    host: &ProcessorHost,
    target: AutomationTarget,
) -> Option<(String, f32)> {
    let (name, plain) = match target {
        AutomationTarget::Channel { channel, param } => {
            let channel = project.channel(channel)?;
            let (part, value) = match param {
                ChannelAutomation::Volume => (VOLUME_NAME, f64::from(channel.volume)),
                ChannelAutomation::Pan => (PAN_NAME, f64::from(channel.pan)),
                ChannelAutomation::Pitch => (PITCH_NAME, 0.0),
            };
            (format!("{} {part}", channel.name), value)
        }
        AutomationTarget::MixerTrack { track, param } => {
            let strip = project.mixer_track(track)?;
            let (part, value) = match param {
                MixerAutomation::Volume => (VOLUME_NAME, f64::from(strip.volume)),
                MixerAutomation::Pan => (PAN_NAME, f64::from(strip.pan)),
            };
            (format!("{} {part}", strip.name), value)
        }
        AutomationTarget::SendLevel { track, to } => {
            let strip = project.mixer_track(track)?;
            let send = strip.sends.iter().find(|send| send.to == to)?;
            let destination = project.mixer_track(to)?;
            let name = format!("{} {SEND_NAME} {}", strip.name, destination.name);
            (name, f64::from(send.level))
        }
        AutomationTarget::EffectSlot { slot, param } => {
            let effect = project.effect(slot)?;
            let (part, value) = match param {
                SlotAutomation::Mix => (MIX_NAME, f64::from(effect.mix)),
                SlotAutomation::Enabled => (ENABLED_NAME, f64::from(u8::from(effect.enabled))),
            };
            let label = match &effect.name {
                Some(name) => name.clone(),
                None => effect.processor.processor.0.rsplit('.').next()?.to_owned(),
            };
            (format!("{label} {part}"), value)
        }
        AutomationTarget::Processor { owner, param } => {
            let descriptor = host
                .controller(owner)?
                .params()
                .iter()
                .find(|descriptor| descriptor.id == param)?
                .clone();
            let config = project.processor(owner)?;
            let value = config.state.param(param).unwrap_or(descriptor.default);
            let owner_name = match owner {
                ProcessorKey::Channel(id) => project.channel(id)?.name.clone(),
                ProcessorKey::Effect(_) => config.processor.0.rsplit('.').next()?.to_owned(),
            };
            let scale = automation_scale(target, Some(&descriptor))?;
            let name = format!("{owner_name} {}", descriptor.name.to_lowercase());
            return Some((name, scale.to_normalized(value) as f32));
        }
        AutomationTarget::Tempo => (TEMPO_NAME.to_owned(), project.tempo.0),
    };
    let scale = automation_scale(target, None)?;
    Some((name, scale.to_normalized(plain) as f32))
}

/// The first playlist track with no clip between `start` and `end`.
pub fn free_track(project: &Project, start: Tick, end: Tick) -> Option<PlaylistTrackId> {
    project
        .playlist
        .tracks
        .iter()
        .find(|track| {
            !project.playlist.clips.iter().any(|clip| {
                clip.track == track.id
                    && clip.start < end
                    && clip.start.saturating_add(clip.length) > start
            })
        })
        .map(|track| track.id)
}

impl ProjectStore {
    /// Edits that add an envelope holding `value` and one clip of it at
    /// `start`, on a free track or a new one at the bottom.
    pub fn automation_clip_edits(
        &mut self,
        target: AutomationTarget,
        name: String,
        value: f32,
        start: Tick,
    ) -> (AutomationId, Vec<Edit>) {
        let length = Tick(ticks_per_bar(self.project.time_signature).0 * AUTOMATION_CLIP_BARS);
        let id = self.allocate_automation_id();
        let automation = Automation::flat(id, name, target, value, length);
        let mut edits = vec![Edit::AddAutomation {
            automation,
            index: self.project.automation.len(),
        }];
        let end = start.saturating_add(length);
        let track = match free_track(&self.project, start, end) {
            Some(track) => track,
            None => {
                let id = self.allocate_playlist_track_id();
                let index = self.project.playlist.tracks.len();
                edits.push(Edit::AddPlaylistTrack {
                    track: PlaylistTrack::numbered(id, index + 1),
                    index,
                });
                id
            }
        };
        let clip = Clip {
            id: self.allocate_clip_id(),
            track,
            start,
            length,
            source: ClipSource::Automation {
                automation: id,
                offset: Tick::ZERO,
            },
            muted: false,
        };
        edits.push(Edit::AddClips { clips: vec![clip] });
        (id, edits)
    }
}

/// Creates an automation clip for `target` at the song playhead, or at the
/// song start in pattern mode, and reports the result in the hint bar.
pub fn create_automation_clip(target: AutomationTarget, cx: &mut App) -> Option<AutomationId> {
    let app = AppState::global(cx);
    let (project, engine, workspace) = (
        app.project.clone(),
        app.engine.clone(),
        app.workspace.clone(),
    );
    let source = automation_source(
        project.read(cx).project(),
        engine.read(cx).processors(),
        target,
    );
    let Some((name, value)) = source else {
        workspace.update(cx, |state, cx| {
            state.set_hint(AUTOMATION_UNAVAILABLE_HINT.to_owned(), cx);
        });
        return None;
    };
    let state = engine.read(cx).state();
    let start = if state.mode == PlayMode::Song {
        state.playhead
    } else {
        Tick::ZERO
    };
    let hint = format!("{AUTOMATION_CREATED_HINT}: {name}");
    let result = project.update(cx, |store, cx| {
        let (id, edits) = store.automation_clip_edits(target, name, value, start);
        let edit = Edit::Batch {
            label: EditLabel(labels::ADD_AUTOMATION.into()),
            edits,
        };
        store.apply(edit, cx).map(|()| id)
    });
    let message = match &result {
        Ok(_) => hint,
        Err(error) => error.to_string(),
    };
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
    result.ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{MixerTrackIndex, Project};

    #[test]
    fn new_clips_take_the_first_free_track() {
        let mut project = Project::new_default();
        let first = project.playlist.tracks[0].id;
        let second = project.playlist.tracks[1].id;
        assert_eq!(free_track(&project, Tick(0), Tick(96)), Some(first));
        let clip = Clip {
            id: project.allocate_clip_id(),
            track: first,
            start: Tick(48),
            length: Tick(96),
            source: ClipSource::Pattern {
                pattern: project.patterns[0].id,
                offset: Tick::ZERO,
            },
            muted: false,
        };
        project.playlist.clips.push(clip);
        assert_eq!(free_track(&project, Tick(0), Tick(96)), Some(second));
        assert_eq!(free_track(&project, Tick(144), Tick(200)), Some(first));
    }

    #[test]
    fn sources_name_the_control_and_read_its_value() {
        let project = Project::new_default();
        let host = ProcessorHost::new(
            std::sync::Arc::new(studio_plugin::Registry::with_builtins()),
            studio_plugin::ProcessSetup {
                sample_rate: 48_000,
                max_block_frames: 512,
            },
        );
        let pan = AutomationTarget::MixerTrack {
            track: MixerTrackIndex(1),
            param: MixerAutomation::Pan,
        };
        let (name, value) = automation_source(&project, &host, pan).unwrap();
        assert_eq!(name, "Insert 1 pan");
        assert_eq!(value, 0.5);
        let (name, value) = automation_source(&project, &host, AutomationTarget::Tempo).unwrap();
        assert_eq!(name, "Tempo");
        assert!((value - (130.0 - 60.0) / 120.0).abs() < 1e-6);
    }
}
