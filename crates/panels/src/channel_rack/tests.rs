use std::cell::Cell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use studio_core::{MixerTrackIndex, Tick};

use super::*;
use crate::channel_rack::channel_row::RowKnobs;
use crate::channel_rack::types::apply;
use studio_core::{ChannelField, Edit};

#[gpui::test]
fn drag_paints_and_erases_in_one_project_edit(cx: &mut TestAppContext) {
    let edits = Rc::new(Cell::new(0));
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(super::super::actions::key_bindings());
        let project = AppState::global(cx).project.clone();
        let edits = edits.clone();
        cx.subscribe(&project, move |_, event: &ProjectEvent, _| {
            if matches!(event, ProjectEvent::Changed(_)) {
                edits.set(edits.get() + 1);
            }
        })
        .detach();
    });
    let (_, cx) = cx.add_window_view(ChannelRack::new);
    cx.run_until_parked();
    let grid = cx.debug_bounds("rack-grid-0").unwrap();
    let width = grid.size.width / DEFAULT_PATTERN_STEPS as f32;
    let at = |step: usize| point(grid.origin.x + width * (step as f32 + 0.5), grid.center().y);
    let modifiers = Modifiers::default();

    cx.simulate_mouse_move(at(1), None, modifiers);
    cx.simulate_mouse_down(at(1), MouseButton::Left, modifiers);
    cx.simulate_mouse_move(at(4), MouseButton::Left, modifiers);
    assert_eq!(edits.get(), 0);
    cx.simulate_mouse_up(at(4), MouseButton::Left, modifiers);
    assert_eq!(edits.get(), 1);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let notes = &project.patterns[0].lanes[0].notes;
        let step = studio_core::time::ticks_per_step().0;
        assert_eq!(
            notes.iter().map(|note| note.start).collect::<Vec<_>>(),
            [Tick(step), Tick(step * 2), Tick(step * 3), Tick(step * 4),]
        );
    });

    cx.simulate_mouse_down(at(2), MouseButton::Right, modifiers);
    cx.simulate_mouse_move(at(4), MouseButton::Right, modifiers);
    cx.simulate_mouse_up(point(px(0.0), px(140.0)), MouseButton::Right, modifiers);
    assert_eq!(edits.get(), 2);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.patterns[0].lanes[0].notes.len(), 1);
    });

    cx.simulate_keystrokes(
        "secondary-c secondary-shift-right secondary-x secondary-v secondary-shift-left",
    );
    assert_eq!(edits.get(), 6);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let notes = &project.patterns[0].lanes[0].notes;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].start, studio_core::time::ticks_per_step());
    });
}

#[gpui::test]
fn rack_shortcuts_select_move_clone_route_and_delete(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(super::super::actions::key_bindings());
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let rack = ChannelRack::new(window, cx);
        window.focus(&rack.focus_handle, cx);
        rack
    });
    cx.simulate_keystrokes("down alt-up alt-c secondary-l");
    cx.update(|_, cx| {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        assert_eq!(project.channels.len(), 5);
        assert_eq!(project.channels[0].name, "Clap");
        assert_eq!(project.channels[1].name, "Clap copy");
        assert_eq!(project.channels[1].mixer_track, MixerTrackIndex(1));
        assert_eq!(
            app.workspace.read(cx).selected_channels.as_slice(),
            [project.channels[1].id]
        );
    });
    cx.simulate_keystrokes("1 secondary-2");
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert!(
            project
                .channels
                .iter()
                .enumerate()
                .all(|(index, channel)| channel.muted == (index != 1))
        );
    });
    cx.simulate_keystrokes("secondary-2 alt-delete");
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert_eq!(project.channels.len(), 4);
        assert_eq!(project.channels[0].name, "Clap");
        assert!(project.channels[0].muted);
        assert!(project.channels[1..].iter().all(|channel| !channel.muted));
    });
}

#[gpui::test]
fn instruments_added_from_the_rack_get_an_editor_and_undo(cx: &mut TestAppContext) {
    use studio_core::{ChannelKind, Edit, ProcessorKey};
    use studio_plugin::{ParamId, ProcessorId, builtin};

    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let (rack, cx) = cx.add_window_view(ChannelRack::new);
    rack.update(cx, |rack, cx| {
        rack.add_instrument(ProcessorId::new(builtin::SYNTH_ID), "Synth", cx);
    });
    let key = cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let channel = project.channels.last().unwrap();
        assert!(matches!(channel.kind, ChannelKind::Instrument { .. }));
        ProcessorKey::Channel(channel.id)
    });
    cx.update(|_, cx| {
        use gpui::AppContext as _;
        cx.open_window(Default::default(), move |_, cx| {
            cx.new(move |cx| crate::ParamEditor::new(key, cx))
        })
        .detach();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let app = AppState::global(cx);
        let params = app
            .engine
            .read(cx)
            .processors()
            .controller(key)
            .unwrap()
            .params();
        assert!(!params.is_empty());
        let project = app.project.clone();
        project.update(cx, |store, cx| {
            let edit = Edit::SetProcessorParam {
                target: key,
                param: ParamId(0),
                value: Some(1.0),
            };
            store.apply(edit, cx).unwrap();
            assert_eq!(
                store
                    .project()
                    .processor(key)
                    .unwrap()
                    .state
                    .param(ParamId(0)),
                Some(1.0)
            );
            store.undo(cx);
            assert_eq!(
                store
                    .project()
                    .processor(key)
                    .unwrap()
                    .state
                    .param(ParamId(0)),
                None
            );
        });
    });
}

#[gpui::test]
fn mini_piano_roll_clicks_show_hide_and_open_the_piano_roll(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let (project, workspace) = {
            let app = AppState::global(cx);
            (app.project.clone(), app.workspace.clone())
        };
        project.update(cx, |store, cx| {
            let (pattern, channel) = (
                store.project().patterns[0].id,
                store.project().channels[1].id,
            );
            let note = studio_core::Note {
                id: store.allocate_note_id(),
                start: Tick::ZERO,
                length: Tick(studio_core::time::ticks_per_step().0 * 3),
                key: 60,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            };
            store
                .apply(
                    studio_core::Edit::AddNotes {
                        pattern,
                        channel,
                        notes: vec![note],
                    },
                    cx,
                )
                .unwrap();
        });
        workspace.update(cx, |state, cx| {
            state.set_panel_visible(studio_core::PanelKind::PianoRoll, false, cx)
        });
    });
    let (_, cx) = cx.add_window_view(ChannelRack::new);
    cx.run_until_parked();
    let preview = cx.debug_bounds("rack-grid-1").unwrap().center();
    let state = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let app = AppState::global(cx);
            let channel = app.project.read(cx).project().channels[1].id;
            let workspace = app.workspace.read(cx);
            (
                workspace
                    .panels
                    .is_visible(studio_core::PanelKind::PianoRoll),
                workspace.selected_channels.first() == Some(&channel),
            )
        })
    };
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(preview, None, modifiers);
    cx.simulate_click(preview, modifiers);
    assert_eq!(state(cx), (true, true));
    cx.simulate_click(preview, modifiers);
    assert_eq!(state(cx), (false, true));
    cx.simulate_mouse_down(preview, MouseButton::Right, modifiers);
    cx.simulate_mouse_up(preview, MouseButton::Right, modifiers);
    assert_eq!(state(cx), (true, true));
    cx.simulate_mouse_down(preview, MouseButton::Right, modifiers);
    cx.simulate_mouse_up(preview, MouseButton::Right, modifiers);
    assert_eq!(state(cx), (true, true), "right-click never hides");

    // Right-click asks the piano roll to center on the clicked notes.
    let reveals = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = reveals.clone();
    let _watch = cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.clone();
        cx.subscribe(
            &workspace,
            move |_, event: &studio_state::WorkspaceEvent, _| {
                if let studio_state::WorkspaceEvent::RevealPianoRoll { at, key } = *event {
                    seen.borrow_mut().push((at, key));
                }
            },
        )
    });
    let start = cx.debug_bounds("rack-grid-1").unwrap().origin;
    let first_note = point(start.x + px(2.0), preview.y);
    cx.simulate_mouse_down(first_note, MouseButton::Right, modifiers);
    cx.simulate_mouse_up(first_note, MouseButton::Right, modifiers);
    let reveals = reveals.borrow();
    assert_eq!(reveals.len(), 1);
    assert_eq!(reveals[0].1, Some(60), "centers on the clicked note's key");
}

#[gpui::test]
fn channel_menu_renames_and_opens_the_piano_roll(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let (_, cx) = cx.add_window_view(ChannelRack::new);
    cx.run_until_parked();
    let name = cx.debug_bounds("rack-name-1").unwrap().center();
    let modifiers = Modifiers::default();
    let channel = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            (project.channels[1].id, project.channels[1].name.clone())
        })
    };
    let open_menu = |cx: &mut gpui::VisualTestContext| {
        cx.simulate_mouse_move(name, None, modifiers);
        cx.simulate_mouse_down(name, MouseButton::Right, modifiers);
        cx.simulate_mouse_up(name, MouseButton::Right, modifiers);
        cx.run_until_parked();
    };

    open_menu(cx);
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-a l e a d enter");
    cx.run_until_parked();
    assert_eq!(channel(cx).1, "lead");

    cx.update(|_, cx| {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| {
                state.set_panel_visible(studio_core::PanelKind::PianoRoll, false, cx)
            })
    });
    open_menu(cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    let id = channel(cx).0;
    cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.read(cx);
        assert!(
            workspace
                .panels
                .is_visible(studio_core::PanelKind::PianoRoll)
        );
        assert_eq!(workspace.selected_channels.as_slice(), &[id]);
    });
}

fn rack_window(
    cx: &mut TestAppContext,
) -> (gpui::Entity<ChannelRack>, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(super::super::actions::key_bindings());
    });
    let (rack, cx) = cx.add_window_view(|window, cx| {
        let rack = ChannelRack::new(window, cx);
        window.focus(&rack.focus_handle, cx);
        rack
    });
    cx.run_until_parked();
    (rack, cx)
}

fn first_lane(cx: &mut gpui::VisualTestContext) -> Vec<studio_core::Note> {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let channel = project.channels[0].id;
        project.patterns[0]
            .lane(channel)
            .map(|lane| lane.notes.clone())
            .unwrap_or_default()
    })
}

#[gpui::test]
fn fill_and_graph_editor_set_step_velocities(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    cx.update(|_, cx| {
        let app = AppState::global(cx);
        let first = app.project.read(cx).project().channels[0].id;
        let pattern = app.project.read(cx).project().patterns[0].id;
        app.workspace.clone().update(cx, |state, cx| {
            state.set_current_pattern(pattern, cx);
            state.set_selected_channels([first].into_iter().collect(), cx);
        });
    });
    cx.run_until_parked();
    rack.update(cx, |rack, cx| rack.fill_selected(4, 0, cx));
    let step = studio_core::time::ticks_per_step().0;
    assert_eq!(
        first_lane(cx)
            .iter()
            .map(|note| note.start.0)
            .collect::<Vec<_>>(),
        [0, 4 * step, 8 * step, 12 * step]
    );

    cx.simulate_keystrokes("secondary-k");
    cx.run_until_parked();
    assert!(rack.read_with(cx, |rack, _| rack.graph.visible));
    let graph = cx.debug_bounds("rack-graph").unwrap();
    let width = graph.size.width / DEFAULT_PATTERN_STEPS as f32;
    let low = point(
        graph.origin.x + width * 0.5,
        graph.origin.y + graph.size.height * 0.9,
    );
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(low, None, modifiers);
    cx.simulate_mouse_down(low, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(low, MouseButton::Left, modifiers);
    let notes = first_lane(cx);
    assert!(notes[0].velocity < 0.2, "{}", notes[0].velocity);
    assert_eq!(notes[1].velocity, STEP_VELOCITY);

    // The drag is one undo step, and redo puts it back.
    cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .clone()
            .update(cx, |store, cx| store.undo(cx));
    });
    assert_eq!(first_lane(cx)[0].velocity, STEP_VELOCITY);
    cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .clone()
            .update(cx, |store, cx| store.redo(cx));
    });
    assert!(first_lane(cx)[0].velocity < 0.2);

    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    cx.simulate_mouse_down(low, MouseButton::Left, alt);
    cx.simulate_mouse_up(low, MouseButton::Left, alt);
    assert_eq!(first_lane(cx)[0].velocity, STEP_VELOCITY);

    rack.update(cx, |rack, cx| {
        rack.set_graph_target(super::super::types::GraphTarget::Pan, cx)
    });
    cx.run_until_parked();
    cx.simulate_mouse_down(low, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(low, MouseButton::Left, modifiers);
    assert!(first_lane(cx)[0].pan < -0.5);

    rack.update(cx, |rack, cx| {
        rack.set_graph_target(super::super::types::GraphTarget::Release, cx)
    });
    cx.run_until_parked();
    cx.simulate_mouse_down(low, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(low, MouseButton::Left, modifiers);
    assert!(first_lane(cx)[0].expr.release < 0.2);

    // Right-drag draws a ramp from step 0 to step 12.
    rack.update(cx, |rack, cx| {
        rack.set_graph_target(super::super::types::GraphTarget::Velocity, cx)
    });
    cx.run_until_parked();
    let at = |step: f32, height: f32| {
        point(
            graph.origin.x + width * (step + 0.5),
            graph.origin.y + graph.size.height * (1.0 - height),
        )
    };
    cx.simulate_mouse_move(at(0.0, 0.1), None, modifiers);
    cx.simulate_mouse_down(at(0.0, 0.1), MouseButton::Right, modifiers);
    cx.simulate_mouse_move(at(12.0, 0.7), Some(MouseButton::Right), modifiers);
    cx.simulate_mouse_up(at(12.0, 0.7), MouseButton::Right, modifiers);
    let ramp: Vec<f32> = first_lane(cx).iter().map(|note| note.velocity).collect();
    assert!(ramp.windows(2).all(|pair| pair[0] < pair[1]), "{ramp:?}");
    assert!((ramp[1] - 0.3).abs() < 0.05, "{ramp:?}");

    // Ctrl+drag down a quarter of the lane scales every bar by 0.75.
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_mouse_down(at(4.0, 0.5), MouseButton::Left, secondary);
    cx.simulate_mouse_move(at(4.0, 0.25), Some(MouseButton::Left), secondary);
    cx.simulate_mouse_up(at(4.0, 0.25), MouseButton::Left, secondary);
    let scaled: Vec<f32> = first_lane(cx).iter().map(|note| note.velocity).collect();
    for (before, after) in ramp.iter().zip(&scaled) {
        assert!((before * 0.75 - after).abs() < 0.02, "{ramp:?} {scaled:?}");
    }

    cx.simulate_keystrokes("secondary-k");
    assert!(!rack.read_with(cx, |rack, _| rack.graph.visible));

    rack.update(cx, |rack, cx| rack.fill_selected(8, 4, cx));
    assert_eq!(
        first_lane(cx)
            .iter()
            .map(|note| note.start.0)
            .collect::<Vec<_>>(),
        [4 * step, 12 * step]
    );
}

#[gpui::test]
fn channel_button_previews_and_leds_solo_and_select_all(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    let name = cx.debug_bounds("rack-name-1").unwrap().center();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_mouse_move(name, None, secondary);
    cx.simulate_mouse_down(name, MouseButton::Left, secondary);
    assert!(rack.read_with(cx, |rack, _| rack.preview.is_some()));
    cx.simulate_mouse_up(name, MouseButton::Left, secondary);
    assert!(rack.read_with(cx, |rack, _| rack.preview.is_none()));

    let mute = cx.debug_bounds("rack-mute-2").unwrap().center();
    cx.simulate_mouse_move(mute, None, secondary);
    cx.simulate_click(mute, secondary);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert!(
            project
                .channels
                .iter()
                .enumerate()
                .all(|(index, channel)| channel.muted == (index != 2))
        );
    });

    let selector = cx.debug_bounds("rack-select-0").unwrap().center();
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(selector, None, modifiers);
    cx.simulate_event(gpui::MouseDownEvent {
        position: selector,
        button: MouseButton::Left,
        modifiers,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: selector,
        button: MouseButton::Left,
        modifiers,
        click_count: 2,
    });
    cx.update(|_, cx| {
        let app = AppState::global(cx);
        let count = app.project.read(cx).project().channels.len();
        assert_eq!(app.workspace.read(cx).selected_channels.len(), count);
    });
}

#[gpui::test]
fn a_sample_dropped_on_a_mixer_track_routes_a_new_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snare.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..1_000_i16 {
        writer.write_sample(frame % 100 * 100).unwrap();
    }
    writer.finalize().unwrap();
    let before = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .len()
    });
    cx.update(|cx| {
        assign_sample(
            SampleTarget::NewChannel {
                mixer_track: Some(MixerTrackIndex(7)),
            },
            path.clone(),
            "snare".into(),
            cx,
        )
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        assert_eq!(project.channels.len(), before + 1);
        let channel = project.channels.last().unwrap();
        assert_eq!(channel.name, "snare");
        assert_eq!(channel.mixer_track, MixerTrackIndex(7));
        assert!(matches!(
            channel.kind,
            studio_core::ChannelKind::Sampler {
                sample: Some(_),
                ..
            }
        ));
        assert_eq!(
            app.workspace.read(cx).selected_channels.as_slice(),
            &[channel.id]
        );
    });
}

#[gpui::test]
fn channel_icon_random_color_and_rename_color_keys(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    let channel = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.channels[1].clone()
        })
    };
    let id = channel(cx).id;
    rack.update(cx, |rack, cx| {
        rack.icon_on(id, Some(studio_core::ChannelIcon::Drums), cx)
    });
    assert_eq!(channel(cx).icon, Some(studio_core::ChannelIcon::Drums));
    rack.update(cx, |rack, cx| rack.icon_on(id, None, cx));
    assert_eq!(channel(cx).icon, None);

    let before = channel(cx).color;
    rack.update(cx, |rack, cx| rack.random_color_on(id, cx));
    let random = channel(cx).color;
    assert_ne!(
        random, before,
        "a random color differs from the current one"
    );

    let blue = studio_core::Rgb(0x4a_6e_b0);
    let other = cx.update(|_, cx| AppState::global(cx).project.read(cx).project().channels[0].id);
    rack.update(cx, |rack, cx| rack.color_on(other, blue, cx));
    let name = channel(cx).name;
    rack.update_in(cx, |rack, window, cx| {
        rack.start_rename(id, &name, window, cx)
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("f3");
    assert_eq!(
        channel(cx).color,
        blue,
        "F3 in the name field reuses the last color"
    );
    cx.simulate_keystrokes("f2");
    assert_ne!(channel(cx).color, blue, "F2 picks another color");
}

#[gpui::test]
fn a_locked_mute_led_keeps_its_state_through_solos(cx: &mut TestAppContext) {
    let (_rack, cx) = rack_window(cx);
    let lock = cx.debug_bounds("rack-mute-1").unwrap().center();
    cx.simulate_mouse_move(lock, None, Modifiers::shift());
    cx.simulate_click(lock, Modifiers::shift());
    let mute = cx.debug_bounds("rack-mute-2").unwrap().center();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_mouse_move(mute, None, secondary);
    cx.simulate_click(mute, secondary);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert!(project.channels[1].mute_locked);
        assert!(
            !project.channels[1].muted,
            "the locked channel keeps playing"
        );
        assert!(!project.channels[2].muted);
        assert!(project.channels[0].muted);
    });
}

#[gpui::test]
fn a_channel_preview_ends_when_the_window_goes_to_the_background(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let name = cx.debug_bounds("rack-name-1").unwrap().center();
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_mouse_move(name, None, secondary);
    cx.simulate_mouse_down(name, MouseButton::Left, secondary);
    assert!(rack.read_with(cx, |rack, _| rack.preview.is_some()));
    // The mouse up lands in another app.
    cx.deactivate_window();
    assert!(rack.read_with(cx, |rack, _| rack.preview.is_none()));
}

#[gpui::test]
fn cached_row_knobs_follow_volume_and_pan_edits(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    let (id, before) = cx.update(|_, cx| {
        let channel = &AppState::global(cx).project.read(cx).project().channels[0];
        (channel.id, RowKnobs::of(channel, true))
    });
    let shown =
        |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| rack.read(cx).shown_knobs(id, cx));
    assert_eq!(shown(cx), Some(before.clone()));
    cx.update(|_, cx| {
        for field in [ChannelField::Volume(0.25), ChannelField::Pan(-0.5)] {
            apply(Edit::SetChannel { id, field }, cx);
        }
    });
    cx.run_until_parked();
    let after = cx.update(|_, cx| {
        RowKnobs::of(
            &AppState::global(cx).project.read(cx).project().channels[0],
            true,
        )
    });
    assert_ne!(after, before);
    assert_eq!(shown(cx), Some(after));
}

#[gpui::test]
fn reverse_randomize_loop_and_toggle_lanes_edit_the_selected_steps(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    let first = cx.update(|_, cx| {
        let app = AppState::global(cx);
        let first = app.project.read(cx).project().channels[0].id;
        let pattern = app.project.read(cx).project().patterns[0].id;
        app.workspace.clone().update(cx, |state, cx| {
            state.set_current_pattern(pattern, cx);
            state.set_selected_channels([first].into_iter().collect(), cx);
        });
        first
    });
    cx.run_until_parked();
    let step = studio_core::time::ticks_per_step().0;
    let starts = |cx: &mut gpui::VisualTestContext| {
        first_lane(cx)
            .iter()
            .map(|note| note.start.0 / step)
            .collect::<Vec<_>>()
    };
    rack.update(cx, |rack, cx| rack.fill_selected(4, 0, cx));
    rack.update(cx, |rack, cx| {
        rack.transform_selected(studio_core::rack::StepTransform::Reverse, cx)
    });
    assert_eq!(starts(cx), [3, 7, 11, 15]);

    // A 5-step loop: randomize only draws inside it, and undo restores.
    rack.update(cx, |rack, cx| rack.loop_on(first, Some(5), cx));
    let looped = cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channel(first)
            .and_then(|channel| channel.loop_steps)
    });
    assert_eq!(looped, Some(5));
    let full = studio_core::rack::StepTransform::Randomize {
        seed: 5,
        density: 1.0,
        velocity: STEP_VELOCITY,
    };
    rack.update(cx, |rack, cx| rack.transform_selected(full, cx));
    assert_eq!(starts(cx), [0, 1, 2, 3, 4, 7, 11, 15]);
    cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .clone()
            .update(cx, |store, cx| store.undo(cx));
    });
    assert_eq!(starts(cx), [3, 7, 11, 15]);

    // The accent lane switches a step's accent on with a click near the top.
    rack.update(cx, |rack, cx| {
        rack.graph.visible = true;
        rack.set_graph_target(super::super::types::GraphTarget::Accent, cx)
    });
    cx.run_until_parked();
    let graph = cx.debug_bounds("rack-graph").unwrap();
    let width = graph.size.width / DEFAULT_PATTERN_STEPS as f32;
    let high = point(
        graph.origin.x + width * 3.5,
        graph.origin.y + graph.size.height * 0.1,
    );
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(high, None, modifiers);
    cx.simulate_mouse_down(high, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(high, MouseButton::Left, modifiers);
    let notes = first_lane(cx);
    assert!(notes[0].expr.accent);
    assert!(!notes[1].expr.accent);
    rack.update(cx, |rack, cx| {
        rack.set_graph_target(super::super::types::GraphTarget::Slide, cx)
    });
    cx.run_until_parked();
    cx.simulate_mouse_down(high, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(high, MouseButton::Left, modifiers);
    assert_eq!(first_lane(cx)[0].expr.glide, studio_core::Glide::Slide);
}

#[gpui::test]
fn filter_groups_hide_other_channels(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    let (first, count) = cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.channels[0].id, project.channels.len())
    });
    assert!(count > 1);
    rack.update(cx, |rack, cx| {
        rack.group_on(first, Some("Drums".into()), cx);
        rack.set_filter(
            Some(super::super::types::RackFilter::Group("Drums".into())),
            cx,
        );
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("rack-grid-0").is_some());
    assert!(cx.debug_bounds("rack-grid-1").is_none());
    rack.update(cx, |rack, cx| {
        rack.set_filter(Some(super::super::types::RackFilter::Unsorted), cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("rack-grid-0").is_none());
    assert!(cx.debug_bounds("rack-grid-1").is_some());
    rack.update(cx, |rack, cx| rack.set_filter(None, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("rack-grid-0").is_some());
}

#[gpui::test]
fn shift_right_click_on_a_step_opens_the_piano_roll_there(cx: &mut TestAppContext) {
    let (_rack, cx) = rack_window(cx);
    let reveals = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = reveals.clone();
    let _watch = cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.clone();
        cx.subscribe(
            &workspace,
            move |_, event: &studio_state::WorkspaceEvent, _| {
                if let studio_state::WorkspaceEvent::RevealPianoRoll { at, .. } = *event {
                    seen.borrow_mut().push(at);
                }
            },
        )
    });
    let grid = cx.debug_bounds("rack-grid-0").unwrap();
    let width = grid.size.width / DEFAULT_PATTERN_STEPS as f32;
    let at = point(grid.origin.x + width * 5.5, grid.center().y);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let before = first_lane(cx).len();
    cx.simulate_mouse_move(at, None, shift);
    cx.simulate_mouse_down(at, MouseButton::Right, shift);
    cx.simulate_mouse_up(at, MouseButton::Right, shift);
    assert_eq!(first_lane(cx).len(), before, "no step is erased");
    let step = studio_core::time::ticks_per_step().0;
    assert_eq!(reveals.borrow().as_slice(), [Tick(5 * step)]);
}

/// The rack under its title bar controls.
struct RackWithHeader {
    rack: gpui::Entity<ChannelRack>,
    header: gpui::AnyView,
}

impl Render for RackWithHeader {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header.clone())
            .child(self.rack.clone())
    }
}

#[gpui::test]
fn filter_groups_cycle_rename_select_and_delete(cx: &mut TestAppContext) {
    use super::super::types::RackFilter;
    use gpui::AppContext as _;
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(super::super::actions::key_bindings());
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let rack = cx.new(|cx| ChannelRack::new(window, cx));
        window.focus(&rack.read(cx).focus_handle.clone(), cx);
        let header = ChannelRack::header_controls(&rack, cx);
        RackWithHeader { rack, header }
    });
    let rack = cx.update(|_, cx| view.read(cx).rack.clone());
    cx.run_until_parked();
    let first = cx.update(|_, cx| AppState::global(cx).project.read(cx).project().channels[0].id);
    let group = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.channels[0].group.clone()
        })
    };
    let filter = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| rack.read(cx).filter.clone());
    rack.update(cx, |rack, cx| {
        rack.group_on(first, Some("Drums".into()), cx)
    });
    cx.run_until_parked();

    // All, Unsorted, Drums, and around again.
    let drums = Some(RackFilter::Group("Drums".into()));
    for expected in [Some(RackFilter::Unsorted), drums.clone(), None] {
        cx.simulate_keystrokes("pagedown");
        assert_eq!(filter(cx), expected);
    }
    cx.simulate_keystrokes("pageup");
    assert_eq!(filter(cx), drums);

    // The name field in the title bar renames the group; the filter follows.
    cx.update(|window, cx| {
        rack.update(cx, |rack, cx| {
            rack.start_group_rename("Drums".into(), window, cx)
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-a b e a t s enter");
    cx.run_until_parked();
    assert_eq!(group(cx).as_deref(), Some("beats"));
    assert_eq!(filter(cx), Some(RackFilter::Group("beats".into())));

    rack.update(cx, |rack, cx| rack.select_group("beats", cx));
    cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.read(cx);
        assert_eq!(workspace.selected_channels.as_slice(), &[first]);
    });

    // Undoing the rename leaves no "beats" channel, so every row shows.
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
    cx.run_until_parked();
    assert_eq!(group(cx).as_deref(), Some("Drums"));
    assert_eq!(filter(cx), None);

    rack.update(cx, |rack, cx| {
        rack.set_filter(drums.clone(), cx);
        rack.rename_group("Drums", None, cx);
    });
    cx.run_until_parked();
    assert_eq!((group(cx), filter(cx)), (None, None));
}

#[gpui::test]
fn loop_length_steps_by_bar_beat_and_step(cx: &mut TestAppContext) {
    use super::super::{channel_menu::loop_label, voice_settings::change_loop};
    let (_, cx) = rack_window(cx);
    let first = cx.update(|_, cx| AppState::global(cx).project.read(cx).project().channels[0].id);
    for (delta, unit, expected) in [
        (1, 16, Some(16)),
        (1, 4, Some(20)),
        (-1, 1, Some(19)),
        (-2, 16, None),
        (100, 16, Some(studio_core::MAX_LOOP_STEPS)),
    ] {
        cx.update(|_, cx| {
            change_loop(first, delta, unit, cx);
            let project = AppState::global(cx).project.read(cx).project();
            assert_eq!(project.channels[0].loop_steps, expected);
        });
    }
    assert_eq!(loop_label(5, Default::default()), "5 steps (0:1:1)");
    // The settings view draws the Loop section.
    let (_, cx) =
        cx.add_window_view(|_, cx| super::super::settings::ChannelSettings::new(first, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn auto_length_follows_the_last_note_in_whole_bars(cx: &mut TestAppContext) {
    use studio_core::PatternLength;
    let (rack, cx) = rack_window(cx);
    let shown = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| (rack.read(cx).steps(cx), rack.read(cx).auto_length(cx)))
    };
    let set_length = |steps, cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            let id = project.patterns[0].id;
            let field = studio_core::PatternField::Length(PatternLength::Steps(steps));
            apply(Edit::SetPattern { id, field }, cx);
        });
    };
    let first = cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.patterns[0].id, project.channels[0].id)
    });
    set_length(40, cx);
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let notes = vec![studio_core::Note {
                id: store.allocate_note_id(),
                start: Tick(17 * 24),
                length: Tick(24),
                key: 60,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            }];
            let (pattern, channel) = first;
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel,
                        notes,
                    },
                    cx,
                )
                .unwrap();
        });
    });
    assert_eq!(shown(cx), (40, false));
    rack.update(cx, |rack, cx| rack.toggle_auto_length(cx));
    assert_eq!(shown(cx), (32, true));
    // Off keeps the length it had.
    rack.update(cx, |rack, cx| rack.toggle_auto_length(cx));
    assert_eq!(shown(cx), (32, false));
}

/// The size of the rack's content in its default panel.
fn default_size(cx: &mut gpui::VisualTestContext) {
    cx.simulate_resize(gpui::size(px(528.0), px(222.0)));
    cx.run_until_parked();
}

fn set_steps(steps: u32, cx: &mut gpui::VisualTestContext) {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let id = project.patterns[0].id;
        let field = PatternField::Length(PatternLength::Steps(steps));
        apply(Edit::SetPattern { id, field }, cx);
    });
    cx.run_until_parked();
}

fn scroll(at: gpui::Point<gpui::Pixels>, x: f32, y: f32, cx: &mut gpui::VisualTestContext) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(x), px(y))),
        ..Default::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
fn sixteen_steps_fit_the_default_panel(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    default_size(cx);
    let mute = cx.debug_bounds("rack-mute-0").unwrap();
    let name = cx.debug_bounds("rack-name-0").unwrap();
    let select = cx.debug_bounds("rack-select-0").unwrap();
    let grid = cx.debug_bounds("rack-grid-0").unwrap();
    assert_eq!(mute.left(), px(ROW_PADDING));
    assert_eq!(name.left(), px(NAME_LEFT));
    assert_eq!(select.left(), name.right() + px(SELECT_GAP));
    assert_eq!(grid.left(), px(STEPS_LEFT + STEPS_PADDING));
    assert_eq!(grid.size.width, px(16.0 * (14.0 + STEP_GAP)));
    assert!(grid.right() <= px(528.0 - STEPS_RIGHT));
    rack.read_with(cx, |rack, _| {
        assert_eq!(rack.steps_scroll.max_offset().x, px(0.0));
    });
}

#[gpui::test]
fn steps_scroll_under_the_controls_of_every_row(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    default_size(cx);
    rack.update(cx, |rack, cx| {
        while AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .len()
            < 60
        {
            rack.add_channel(cx);
        }
    });
    set_steps(64, cx);
    let left = |name, cx: &mut gpui::VisualTestContext| cx.debug_bounds(name).unwrap().left();
    let (name, grid) = (left("rack-name-1", cx), left("rack-grid-1", cx));

    // A wheel over the steps and one over the names both move the steps.
    let over_steps = cx.debug_bounds("rack-select-1").unwrap().center() + point(px(60.0), px(0.0));
    scroll(over_steps, -100.0, 0.0, cx);
    assert_eq!(left("rack-grid-1", cx), grid - px(100.0));
    let over_name = cx.debug_bounds("rack-name-1").unwrap().center();
    scroll(over_name, -70.0, 0.0, cx);
    let shift = px(170.0);
    for row in ["rack-grid-0", "rack-grid-1", "rack-grid-3"] {
        assert_eq!(left(row, cx), grid - shift, "{row}");
    }
    assert_eq!(left("rack-name-1", cx), name);

    // Step 10 is the first one in view. A drag that ends on the controls
    // leaves the steps under them alone.
    let first = cx.debug_bounds("rack-grid-0").unwrap();
    let at = |step: f32| point(first.left() + px(17.0 * (step + 0.4)), first.center().y);
    let before = first_lane(cx).len();
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(at(12.0), None, modifiers);
    cx.simulate_mouse_down(at(12.0), MouseButton::Left, modifiers);
    cx.simulate_mouse_move(at(11.0), MouseButton::Left, modifiers);
    cx.simulate_mouse_move(at(3.0), MouseButton::Left, modifiers);
    cx.simulate_mouse_up(at(3.0), MouseButton::Left, modifiers);
    assert_eq!(first_lane(cx).len(), before + 2);

    // The far ends of both directions are in reach.
    scroll(over_name, -5_000.0, 0.0, cx);
    let end = cx.debug_bounds("rack-grid-1").unwrap().right();
    assert_eq!(end, px(528.0 - STEPS_RIGHT));
    scroll(over_steps, 0.0, -5_000.0, cx);
    let last = cx.debug_bounds("rack-name-59").unwrap();
    assert!(last.bottom() <= px(222.0 - FOOTER_HEIGHT), "{last:?}");
}

#[gpui::test]
fn a_rack_of_one_channel_keeps_its_columns(cx: &mut TestAppContext) {
    let (rack, cx) = rack_window(cx);
    default_size(cx);
    let name = cx.debug_bounds("rack-name-0").unwrap();
    cx.update(|_, cx| {
        let rest = AppState::global(cx).project.read(cx).project().channels[1..]
            .iter()
            .map(|channel| channel.id)
            .collect();
        super::super::types::select(rest, cx);
    });
    rack.update(cx, |rack, cx| rack.delete_channels(cx));
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("rack-name-0").unwrap(), name);
    assert!(cx.debug_bounds("rack-name-1").is_none());
}
