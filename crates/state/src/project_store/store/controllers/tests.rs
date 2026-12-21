#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use std::sync::{Mutex, MutexGuard, PoisonError};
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

/// Global links live in `settings.json`, which every test in this process
/// shares. Tests here set and clear them, so they take turns.
static GLOBAL_LINKS: Mutex<()> = Mutex::new(());

#[must_use = "the lock must be held for the whole test"]
fn setup(cx: &mut TestAppContext) -> MutexGuard<'static, ()> {
    let guard = GLOBAL_LINKS.lock().unwrap_or_else(PoisonError::into_inner);
    studio_utils::paths::isolate_config_dir();
    cx.update(AppState::init_demo);
    guard
}

fn master_volume(cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| AppState::global(cx).project.read(cx).project().mixer.tracks[0].volume)
}

#[gpui::test]
fn learning_links_the_moved_control_and_later_moves_drive_it(cx: &mut TestAppContext) {
    let _links = setup(cx);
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
    let _links = setup(cx);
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
    let _links = setup(cx);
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
    let _links = setup(cx);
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

#[gpui::test]
fn editing_a_link_replaces_it_and_undo_brings_it_back(cx: &mut TestAppContext) {
    let _links = setup(cx);
    let volume = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(0),
        param: MixerAutomation::Volume,
    };
    let old = ControllerLink::cc(74, volume);
    let now = Instant::now();
    let links = |cx: &mut gpui::App| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .controller_links
            .clone()
    };
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project
            .update(cx, |store, cx| {
                store.apply(
                    studio_core::Edit::SetControllerLinks { links: vec![old] },
                    cx,
                )
            })
            .unwrap();
        // Re-learn: the dialog opens on the saved link and a new control fills it.
        update_controller_learn(
            |learn| {
                learn.edit(old, false);
                learn.set_auto_detect(true);
            },
            cx,
        );
        assert!(control_input(cc(75, 10), now, cx).consumed);
        let new = accept_controller_learn(false, cx).unwrap();
        assert_eq!(new.cc, 75);
        assert_eq!(links(cx), vec![new], "the old link is gone");
        assert!(
            !control_input(cc(74, 127), now, cx).consumed,
            "the old control no longer moves the value"
        );

        // Typing another number in and turning on pickup replaces it too.
        update_controller_learn(
            |learn| {
                learn.edit(new, false);
                learn.update(|draft| {
                    draft.cc = 76;
                    draft.pickup = true;
                });
            },
            cx,
        );
        let typed = accept_controller_learn(false, cx).unwrap();
        assert_eq!(links(cx), vec![typed]);

        project.update(cx, |store, cx| store.undo(cx));
        assert_eq!(links(cx), vec![new], "undo restores the edited link");
        project.update(cx, |store, cx| store.undo(cx));
        assert_eq!(links(cx), vec![old], "and the one before it");
        assert!(control_input(cc(74, 127), now, cx).consumed);

        // Moving a global link into the project removes the global one.
        set_global_links(vec![old], cx).unwrap();
        update_controller_learn(|learn| learn.edit(old, true), cx);
        update_controller_learn(|learn| learn.update(|draft| draft.cc = 80), cx);
        accept_controller_learn(false, cx).unwrap();
        assert!(
            AppState::global(cx)
                .workspace
                .read(cx)
                .global_links
                .is_empty()
        );
        assert_eq!(links(cx).last().map(|link| link.cc), Some(80));
    });
}

#[gpui::test]
fn feedback_sends_moved_values_once_and_not_back_to_the_moving_hand(cx: &mut TestAppContext) {
    let _links = setup(cx);
    let pan = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(1),
        param: MixerAutomation::Pan,
    };
    let quiet = ControllerLink::cc(
        20,
        AutomationTarget::MixerTrack {
            track: MixerTrackIndex(2),
            param: MixerAutomation::Pan,
        },
    );
    let link = ControllerLink {
        midi_channel: Some(3),
        feedback: true,
        ..ControllerLink::cc(10, pan)
    };
    let now = Instant::now();
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        let set_pan = |pan: f32, cx: &mut gpui::App| {
            project
                .update(cx, |store, cx| {
                    store.apply(
                        studio_core::Edit::SetMixerTrack {
                            index: MixerTrackIndex(1),
                            field: studio_core::MixerTrackField::Pan(pan),
                        },
                        cx,
                    )
                })
                .unwrap();
        };
        assert!(controller_feedback(now, cx).is_empty(), "no links");
        project
            .update(cx, |store, cx| {
                store.apply(
                    studio_core::Edit::SetControllerLinks {
                        links: vec![link, quiet],
                    },
                    cx,
                )
            })
            .unwrap();
        // The first call brings the controller up to date: pan at center.
        let first = controller_feedback(now, cx);
        assert_eq!(
            first,
            vec![LinkFeedback {
                link,
                message: [0xb3, 10, 64],
            }]
        );
        assert!(controller_feedback(now, cx).is_empty(), "nothing moved");

        set_pan(1.0, cx);
        let moved = controller_feedback(now, cx);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].message, [0xb3, 10, 127]);

        // The control moves the value: no echo while the hand is on it.
        control_input(
            ControlInput {
                channel: 3,
                ..cc(10, 0)
            },
            now,
            cx,
        );
        assert!(controller_feedback(now, cx).is_empty());
        set_pan(0.0, cx);
        let later = now + std::time::Duration::from_secs(1);
        let after = controller_feedback(later, cx);
        assert_eq!(after.len(), 1, "after the hold the value is sent again");
        assert_eq!(after[0].message, [0xb3, 10, 64]);
    });
}
