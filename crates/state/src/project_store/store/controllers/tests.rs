#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use std::time::Instant;

use gpui::TestAppContext;
use studio_core::{
    AutomationTarget, ControlInput, ControllerLink, LinkAction, LinkSource, LinkTarget,
    MixerAutomation, MixerTrackIndex, TransportControl,
};

use super::*;

fn cc(number: u8, value: u16) -> ControlInput {
    ControlInput {
        channel: 0,
        source: LinkSource::Cc,
        number,
        value,
    }
}

fn setup(cx: &mut TestAppContext) {
    studio_utils::paths::isolate_config_dir();
    cx.update(AppState::init_demo);
}

fn master_volume(cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| AppState::global(cx).project.read(cx).project().mixer.tracks[0].volume)
}

#[gpui::test]
fn learning_links_the_moved_control_and_later_moves_drive_it(cx: &mut TestAppContext) {
    setup(cx);
    let volume = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(0),
        param: MixerAutomation::Volume,
    };
    let now = Instant::now();
    cx.update(|cx| {
        start_controller_learn(volume, cx);
        update_controller_learn(|learn| learn.update(|draft| draft.max = 0.25), cx);
        let taken = control_input(cc(74, 10), now, cx);
        assert!(taken.consumed, "the dialog takes the move");
        let link = accept_controller_learn(false, cx).unwrap();
        assert_eq!((link.cc, link.midi_channel), (74, Some(0)));
    });
    let before = master_volume(cx);
    cx.update(|cx| {
        let moved = control_input(cc(74, 127), now, cx);
        assert!(moved.consumed);
        assert!(moved.transport.is_empty());
    });
    let after = master_volume(cx);
    assert_ne!(before, after);
    // max 0.25 of the 0..MIXER_VOLUME_MAX range.
    let expected = studio_project::link_scale(LinkTarget::Value(volume), None)
        .unwrap()
        .to_plain(0.25) as f32;
    assert!((after - expected).abs() < 1e-4, "{after} vs {expected}");
    cx.update(|cx| {
        let other = control_input(cc(75, 127), now, cx);
        assert!(!other.consumed, "an unlinked control passes through");
    });
}

#[gpui::test]
fn pickup_waits_and_transport_links_press_buttons(cx: &mut TestAppContext) {
    setup(cx);
    let pan = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(1),
        param: MixerAutomation::Pan,
    };
    let now = Instant::now();
    let links = vec![
        ControllerLink {
            pickup: true,
            ..ControllerLink::cc(1, pan)
        },
        ControllerLink::cc(
            2,
            LinkTarget::Action(LinkAction::Transport(TransportControl::Stop)),
        ),
    ];
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project
            .update(cx, |store, cx| {
                store.apply(studio_core::Edit::SetControllerLinks { links }, cx)
            })
            .unwrap();
        // Pan sits at the center; the knob far left is ignored.
        control_input(cc(1, 0), now, cx);
        assert_eq!(
            AppState::global(cx).project.read(cx).project().mixer.tracks[1].pan,
            0.0
        );
        // Crossing the center catches it.
        control_input(cc(1, 127), now, cx);
        assert_eq!(
            AppState::global(cx).project.read(cx).project().mixer.tracks[1].pan,
            1.0
        );

        let pressed = control_input(cc(2, 127), now, cx);
        assert_eq!(pressed.transport, vec![TransportControl::Stop]);
        let held = control_input(cc(2, 127), now, cx);
        assert!(held.transport.is_empty());
    });
}

#[gpui::test]
fn project_links_override_global_links_and_removal_works(cx: &mut TestAppContext) {
    setup(cx);
    let tempo = ControllerLink::cc(7, AutomationTarget::Tempo);
    let pan = ControllerLink::cc(
        7,
        AutomationTarget::MixerTrack {
            track: MixerTrackIndex(0),
            param: MixerAutomation::Pan,
        },
    );
    let now = Instant::now();
    cx.update(|cx| {
        set_global_links(vec![pan], cx).unwrap();
        assert_eq!(
            studio_project::load_settings().unwrap().controller_links,
            vec![pan]
        );
        control_input(cc(7, 127), now, cx);
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.mixer.tracks[0].pan, 1.0, "global link drives");

        let store = AppState::global(cx).project.clone();
        store
            .update(cx, |store, cx| {
                store.apply(
                    studio_core::Edit::SetControllerLinks { links: vec![tempo] },
                    cx,
                )
            })
            .unwrap();
        control_input(cc(7, 0), now, cx);
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.mixer.tracks[0].pan, 1.0, "the project link wins");

        remove_controller_link(pan, true, cx).unwrap();
        assert!(
            AppState::global(cx)
                .workspace
                .read(cx)
                .global_links
                .is_empty()
        );
        remove_controller_link(tempo, false, cx).unwrap();
        let project = AppState::global(cx).project.read(cx).project();
        assert!(project.controller_links.is_empty());
    });
}

#[gpui::test]
fn last_tweaked_needs_a_tweak(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| {
        assert!(!start_last_tweaked_learn(cx));
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |engine, _| {
            engine.touch_automation(AutomationTarget::Tempo, 120.0);
        });
        assert!(start_last_tweaked_learn(cx));
        let learn = AppState::global(cx).workspace.read(cx).controller_learn;
        assert_eq!(
            learn.draft().map(|draft| draft.target),
            Some(LinkTarget::Value(AutomationTarget::Tempo))
        );
    });
}
