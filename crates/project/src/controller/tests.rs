#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use studio_core::{CHANNEL_VOLUME_MAX, MixerTrackIndex, ProcessorKey};
use studio_plugin::ParamId;

use super::*;
use crate::{automation_position, load_project, save_project};

fn link(cc: u8, target: AutomationTarget) -> ControllerLink {
    ControllerLink::cc(cc, target)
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
            ..link(10, pan)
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
    assert_eq!(matched, vec![LinkTarget::Value(volume)]);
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
            ..link(1, target)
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

#[test]
fn full_links_with_every_setting_survive_save_and_load() {
    use studio_core::{EncoderMode, LinkCurve, LinkSource, TransportControl};

    let mut project = Project::new_default();
    let send = LinkTarget::Action(LinkAction::MixerSend {
        track: MixerTrackIndex(1),
        to: MixerTrackIndex(2),
    });
    let links = vec![
        ControllerLink {
            midi_channel: Some(3),
            source: LinkSource::Note,
            min: 0.2,
            max: 0.6,
            curve: LinkCurve::Log,
            pickup: true,
            ..ControllerLink::cc(36, send)
        },
        ControllerLink {
            encoder: EncoderMode::SignMagnitude,
            ..ControllerLink::cc(20, AutomationTarget::Tempo)
        },
        ControllerLink::cc(
            21,
            LinkTarget::Action(LinkAction::Transport(TransportControl::Record)),
        ),
    ];
    studio_core::apply(
        &mut project,
        Edit::SetControllerLinks {
            links: links.clone(),
        },
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("full.osp");
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project.controller_links, links);
}

#[test]
fn old_project_files_with_plain_links_still_load() {
    let project = Project::new_default();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.osp");
    save_project(&project, &path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    // The link layout of files saved before link settings existed.
    value["controller_links"] = serde_json::json!([
        {"cc": 7, "target": "Tempo"},
        {"midi_channel": 1, "cc": 10, "target": {"MixerTrack": {"track": 1, "param": "Pan"}}}
    ]);
    std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
    let links = load_project(&path).unwrap().project.controller_links;
    assert_eq!(links[0], link(7, AutomationTarget::Tempo));
    assert_eq!(links[1].midi_channel, Some(1));
    assert_eq!((links[1].min, links[1].max), (0.0, 1.0));
}

#[test]
fn sends_and_values_read_back_their_knob_position() {
    let mut project = Project::new_default();
    let send = LinkTarget::Action(LinkAction::MixerSend {
        track: MixerTrackIndex(1),
        to: MixerTrackIndex(2),
    });
    assert_eq!(link_current(&project, send, None), Some(0.0), "no send yet");
    let (edit, plain) = link_edit(&project, send, 0.5, None).unwrap();
    assert!((plain - f64::from(MIXER_SEND_LEVEL_MAX) / 2.0).abs() < 1e-9);
    studio_core::apply(&mut project, edit).unwrap();
    let current = link_current(&project, send, None).unwrap();
    assert!((current - 0.5).abs() < 1e-6);

    let tempo = LinkTarget::Value(AutomationTarget::Tempo);
    let (edit, _) = link_edit(&project, tempo, 1.0, None).unwrap();
    studio_core::apply(&mut project, edit).unwrap();
    assert!((link_current(&project, tempo, None).unwrap() - 1.0).abs() < 1e-6);
    let play = LinkTarget::Action(LinkAction::Transport(studio_core::TransportControl::Play));
    assert!(link_edit(&project, play, 1.0, None).is_none());
    assert!(link_current(&project, play, None).is_none());
}

#[test]
fn automation_position_reads_the_latest_clip_and_holds_its_last_value() {
    use studio_core::{
        Automation, AutomationPoint, Clip, ClipSource, CurveShape, DEFAULT_CHANNEL_COLOR, Tick,
    };
    let mut project = Project::new_default();
    let tempo = AutomationTarget::Tempo;
    let point = |time: u64, value: f32| AutomationPoint {
        time: Tick(time),
        value,
        shape: CurveShape::Single,
        tension: 0.0,
    };
    let (rise, flat) = (
        project.allocate_automation_id(),
        project.allocate_automation_id(),
    );
    for (id, points) in [
        (rise, vec![point(0, 0.0), point(100, 1.0)]),
        (flat, vec![point(0, 0.25)]),
    ] {
        project.automation.push(Automation {
            id,
            name: String::new(),
            color: DEFAULT_CHANNEL_COLOR,
            target: tempo,
            points,
            pattern: None,
        });
    }
    let track = project.playlist.tracks[0].id;
    for (start, automation) in [(100, rise), (400, flat)] {
        let id = project.allocate_clip_id();
        project.playlist.clips.push(Clip {
            id,
            track,
            start: Tick(start),
            length: Tick(100),
            source: ClipSource::Automation {
                automation,
                offset: Tick(0),
            },
            muted: false,
        });
    }
    assert_eq!(automation_position(&project, tempo, 50.0), None);
    assert!((automation_position(&project, tempo, 150.0).unwrap() - 0.5).abs() < 1e-6);
    assert_eq!(automation_position(&project, tempo, 300.0), Some(1.0));
    assert_eq!(automation_position(&project, tempo, 450.0), Some(0.25));
    let volume = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(0),
        param: MixerAutomation::Volume,
    };
    assert_eq!(automation_position(&project, volume, 150.0), None);
}

#[test]
fn links_set_send_levels_and_effect_slots_and_survive_save_and_load() {
    use studio_core::{EffectSlot, SlotAutomation};
    use studio_plugin::{ProcessorConfig, ProcessorId, builtin};

    let mut project = Project::new_default();
    let slot = project.allocate_effect_slot_id();
    let delay = ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID));
    project.mixer.tracks[1].effects = vec![EffectSlot::new(slot, delay)];
    project.mixer.tracks[1].sends = vec![MixerSend::audio(MixerTrackIndex(2), 1.0)];
    let send = AutomationTarget::SendLevel {
        track: MixerTrackIndex(1),
        to: MixerTrackIndex(2),
    };
    let mix = AutomationTarget::EffectSlot {
        slot,
        param: SlotAutomation::Mix,
    };
    let enabled = AutomationTarget::EffectSlot {
        slot,
        param: SlotAutomation::Enabled,
    };
    assert_eq!(
        link_current(&project, LinkTarget::Value(send), None),
        Some(0.5)
    );
    assert_eq!(
        link_current(&project, LinkTarget::Value(enabled), None),
        Some(1.0)
    );

    for (target, value) in [(send, 127), (mix, 0), (enabled, 0)] {
        let edit = controller_edit(&project, target, value, None).unwrap();
        studio_core::apply(&mut project, edit).unwrap();
    }
    let track = &project.mixer.tracks[1];
    assert_eq!(track.sends[0].level, MIXER_SEND_LEVEL_MAX);
    assert_eq!(track.effects[0].mix, 0.0);
    assert!(!track.effects[0].enabled);

    let links = vec![link(1, send), link(2, mix), link(3, enabled)];
    studio_core::apply(&mut project, Edit::SetControllerLinks { links }).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("slots.osp");
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}
