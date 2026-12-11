//! Controller links: turning a MIDI control change into a project edit.

use studio_core::{
    AutomationTarget, Bpm, ChannelAutomation, ChannelField, ControllerLink, Edit, MIDI_DATA_MAX,
    MixerAutomation, MixerTrackField, Project,
};
use studio_plugin::ParamDescriptor;

use crate::automation_scale;

/// The knob position, 0.0 to 1.0, of a controller value 0 to 127.
pub fn controller_position(value: u8) -> f64 {
    f64::from(value.min(MIDI_DATA_MAX)) / f64::from(MIDI_DATA_MAX)
}

/// The links that a control change on `channel` with number `cc` drives.
pub fn links_for(
    project: &Project,
    channel: u8,
    cc: u8,
) -> impl Iterator<Item = &ControllerLink> + '_ {
    project
        .controller_links
        .iter()
        .filter(move |link| link.matches(channel, cc))
}

/// The plain value a controller value gives `target`. `param` describes a
/// processor parameter; other targets ignore it. `None` when a processor
/// target has no descriptor.
pub fn controller_plain(
    target: AutomationTarget,
    value: u8,
    param: Option<&ParamDescriptor>,
) -> Option<f64> {
    let scale = automation_scale(target, param)?;
    Some(scale.to_plain(controller_position(value)))
}

/// The edit that sets `target` to where controller value `value` puts it.
/// `None` when the target is gone, a processor target has no descriptor, or
/// the target is not saved in the project (channel pitch).
pub fn controller_edit(
    project: &Project,
    target: AutomationTarget,
    value: u8,
    param: Option<&ParamDescriptor>,
) -> Option<Edit> {
    let plain = controller_plain(target, value, param)?;
    match target {
        AutomationTarget::Channel { channel, param } => {
            project.channel(channel)?;
            let field = match param {
                ChannelAutomation::Volume => ChannelField::Volume(plain as f32),
                ChannelAutomation::Pan => ChannelField::Pan(plain as f32),
                ChannelAutomation::Pitch => return None,
            };
            Some(Edit::SetChannel { id: channel, field })
        }
        AutomationTarget::MixerTrack { track, param } => {
            project.mixer_track(track)?;
            let field = match param {
                MixerAutomation::Volume => MixerTrackField::Volume(plain as f32),
                MixerAutomation::Pan => MixerTrackField::Pan(plain as f32),
            };
            Some(Edit::SetMixerTrack {
                index: track,
                field,
            })
        }
        AutomationTarget::Processor { owner, param } => {
            project.processor(owner)?;
            Some(Edit::SetProcessorParam {
                target: owner,
                param,
                value: Some(plain),
            })
        }
        AutomationTarget::Tempo => Some(Edit::SetTempo {
            tempo: Bpm(plain).clamped(),
        }),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

    use studio_core::{CHANNEL_VOLUME_MAX, MixerTrackIndex, ProcessorKey};
    use studio_plugin::ParamId;

    use super::*;
    use crate::{load_project, save_project};

    fn link(cc: u8, target: AutomationTarget) -> ControllerLink {
        ControllerLink {
            midi_channel: None,
            cc,
            target,
        }
    }

    #[test]
    fn a_control_change_sets_the_linked_value_and_the_link_survives_save_and_load() {
        let mut project = Project::new_default();
        let channel = project.channels[0].id;
        let volume = AutomationTarget::Channel {
            channel,
            param: ChannelAutomation::Volume,
        };
        let pan = AutomationTarget::MixerTrack {
            track: MixerTrackIndex(1),
            param: MixerAutomation::Pan,
        };
        let links = vec![
            link(7, volume),
            ControllerLink {
                midi_channel: Some(2),
                cc: 10,
                target: pan,
            },
        ];
        studio_core::apply(
            &mut project,
            Edit::SetControllerLinks {
                links: links.clone(),
            },
        )
        .unwrap();

        let matched: Vec<_> = links_for(&project, 5, 7).map(|link| link.target).collect();
        assert_eq!(matched, vec![volume]);
        assert_eq!(links_for(&project, 1, 10).count(), 0, "wrong channel");
        assert_eq!(links_for(&project, 2, 10).count(), 1);

        let edit = controller_edit(&project, volume, 127, None).unwrap();
        studio_core::apply(&mut project, edit).unwrap();
        assert_eq!(project.channels[0].volume, CHANNEL_VOLUME_MAX);
        let edit = controller_edit(&project, pan, 0, None).unwrap();
        studio_core::apply(&mut project, edit).unwrap();
        assert_eq!(project.mixer.tracks[1].pan, -1.0);
        let middle = controller_plain(pan, 64, None).unwrap();
        assert!((middle - (64.0 / 127.0 * 2.0 - 1.0)).abs() < 1e-9);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("links.osp");
        save_project(&project, &path).unwrap();
        let loaded = load_project(&path).unwrap().project;
        assert_eq!(loaded.controller_links, links);
        assert_eq!(loaded, project);
    }

    #[test]
    fn projects_without_links_keep_their_file_layout() {
        let project = Project::new_default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.osp");
        save_project(&project, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("controller_links"));
    }

    #[test]
    fn invalid_or_duplicate_links_are_refused() {
        let mut project = Project::new_default();
        let target = AutomationTarget::Tempo;
        for links in [
            vec![link(128, target)],
            vec![ControllerLink {
                midi_channel: Some(16),
                cc: 1,
                target,
            }],
            vec![link(1, target), link(1, target)],
        ] {
            assert!(studio_core::apply(&mut project, Edit::SetControllerLinks { links }).is_err());
        }
        assert!(project.controller_links.is_empty());
    }

    #[test]
    fn gone_targets_and_unsaved_pitch_give_no_edit() {
        let project = Project::new_default();
        let gone = AutomationTarget::Channel {
            channel: studio_core::ChannelId(9999),
            param: ChannelAutomation::Volume,
        };
        assert!(controller_edit(&project, gone, 64, None).is_none());
        let pitch = AutomationTarget::Channel {
            channel: project.channels[0].id,
            param: ChannelAutomation::Pitch,
        };
        assert!(controller_edit(&project, pitch, 64, None).is_none());
        let processor = AutomationTarget::Processor {
            owner: ProcessorKey::Channel(project.channels[0].id),
            param: ParamId(0),
        };
        assert!(controller_edit(&project, processor, 64, None).is_none());
        let tempo = controller_edit(&project, AutomationTarget::Tempo, 127, None).unwrap();
        assert!(matches!(tempo, Edit::SetTempo { .. }));
    }
}
