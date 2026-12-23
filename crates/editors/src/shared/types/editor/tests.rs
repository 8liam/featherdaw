//! Editor tests through GPUI's platform event dispatcher.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use studio_core::{Edit, PanelKind, PatternField, PatternLength, PlayMode, Tick};
use studio_state::{AppState, EditTool, ProjectEvent, ProjectStore};

use super::{Editor, Kind};
use crate::playlist::config::{
    PICKER_ITEM_GAP, PICKER_ITEM_HEIGHT, PICKER_ITEM_WIDTH, PICKER_LIST_INSET, PICKER_TABS_HEIGHT,
};
use crate::shared::config::{
    PATTERN_PICKER_GAP, PATTERN_PICKER_WIDTH, TRACK_LED_INSET, TRACK_LED_SIZE,
};

pub(super) fn init(cx: &mut TestAppContext) -> Entity<ProjectStore> {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(crate::key_bindings());
        AppState::global(cx).project.clone()
    })
}

pub(super) fn at(editor: &Editor, tick: u64, row: usize) -> Point<Pixels> {
    let grid = editor.layout.get().grid();
    point(
        grid.left() + px(editor.viewport.x(Tick(tick))),
        editor.model.row_top(row, editor.viewport, grid) + editor.model.row_height(row) / 2.0,
    )
}

pub(super) fn position(
    editor: &Entity<Editor>,
    tick: u64,
    row: usize,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    cx.update(|_, cx| at(editor.read(cx), tick, row))
}

/// Zoom levels that tests of snapped drags count on.
const CLIP_ZOOM: f64 = 0.15;
const NOTE_ZOOM: f64 = 0.45;

fn zoom(editor: &Entity<Editor>, scale: f64, cx: &mut VisualTestContext) {
    editor.update(cx, |editor, cx| {
        editor.viewport.scale = scale;
        cx.notify();
    });
    cx.run_until_parked();
}

/// The mute switch at the right end of track `row`'s chip.
pub(super) fn mute_switch(editor: &Editor, row: usize) -> Point<Pixels> {
    let layout = editor.layout.get();
    let top = editor.model.row_top(row, editor.viewport, layout.grid());
    let chip = layout.track_chip(top, editor.model.row_height(row));
    let light = TRACK_LED_INSET + TRACK_LED_SIZE / 2.0;
    chip.bottom_right() - point(px(light), px(light))
}

/// The middle of the picker's item `index`, counted from the top of the list.
pub(super) fn picker_item(editor: &Editor, index: usize) -> Point<Pixels> {
    let canvas = editor.layout.get().bounds;
    let left = canvas.left() - px(PATTERN_PICKER_GAP + PATTERN_PICKER_WIDTH);
    let pitch = PICKER_ITEM_HEIGHT + PICKER_ITEM_GAP;
    point(
        left + px(PICKER_LIST_INSET + PICKER_ITEM_WIDTH / 2.0),
        canvas.top() + px(PICKER_TABS_HEIGHT + pitch * index as f32 + PICKER_ITEM_HEIGHT / 2.0),
    )
}

pub(super) fn count_items(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> usize {
    cx.update(|_, cx| editor.read(cx).model.items.len())
}

#[gpui::test]
fn piano_roll_mouse_gestures_emit_one_project_edit_and_keys_dispatch(cx: &mut TestAppContext) {
    let project = init(cx);
    let kinds = Rc::new(Cell::new(0));
    let count = kinds.clone();
    let _edits = cx.update(|cx| {
        cx.subscribe(&project, move |_, event, _| {
            if matches!(event, ProjectEvent::Changed(_)) {
                count.set(count.get() + 1);
            }
        })
    });
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let row = usize::from(127_u8 - 64);
    let place = position(&editor, 51, row, cx);
    let end = position(&editor, 99, row + 1, cx);
    let plain = Modifiers::default();

    cx.simulate_mouse_down(place, MouseButton::Left, plain);
    cx.simulate_mouse_move(end, MouseButton::Left, plain);
    assert_eq!(kinds.get(), 0);
    cx.simulate_mouse_up(end, MouseButton::Left, plain);
    assert_eq!(kinds.get(), 1);
    cx.update(|_, cx| {
        let item = editor.read(cx).model.items[0].clone();
        assert_eq!(item.start(), Tick(96));
        assert_eq!(item.row(), row + 1);
    });

    cx.simulate_keystrokes("secondary-a secondary-up alt-right secondary-alt-q");
    cx.update(|_, cx| {
        let item = editor.read(cx).model.items[0].clone();
        assert_eq!(item.start(), Tick(96));
        assert_eq!(item.row(), row + 1 - 12);
    });
    cx.simulate_keystrokes("secondary-c secondary-x secondary-v secondary-b");
    assert_eq!(count_items(&editor, cx), 2);
    cx.simulate_keystrokes("alt-m");
    cx.update(|_, cx| assert!(editor.read(cx).model.items.iter().any(|item| item.muted())));
    cx.simulate_keystrokes(
        "alt-shift-m shift-i shift-right shift-up shift-down shift-left secondary-d",
    );
    cx.update(|_, cx| assert!(editor.read(cx).selection.is_empty()));
    cx.simulate_keystrokes(
        "pageup pagedown shift-0 shift-1 shift-2 shift-3 shift-4 shift-5 shift-6",
    );
    cx.simulate_keystrokes("shift-enter");
    cx.update(|_, cx| assert!(!editor.read(cx).velocity));
    cx.simulate_keystrokes("secondary-a delete");
    assert_eq!(count_items(&editor, cx), 0);

    for (key, tool) in [
        ("p", EditTool::Draw),
        ("b", EditTool::Paint),
        ("d", EditTool::Delete),
        ("e", EditTool::Select),
        ("c", EditTool::Slice),
        ("t", EditTool::Mute),
        ("z", EditTool::Zoom),
    ] {
        cx.simulate_keystrokes(key);
        cx.update(|_, cx| assert_eq!(AppState::global(cx).workspace.read(cx).tool, tool));
    }

    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let id = store.project().patterns[0].id;
            store
                .apply(
                    Edit::SetPattern {
                        id,
                        field: PatternField::Length(PatternLength::Steps(8)),
                    },
                    cx,
                )
                .unwrap();
        })
    });
    cx.update(|_, cx| assert_eq!(editor.read(cx).model.pattern_end, Tick(192)));
}

pub(super) fn double_click(
    position: Point<Pixels>,
    modifiers: Modifiers,
    cx: &mut VisualTestContext,
) {
    cx.simulate_click(position, modifiers);
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(position, MouseButton::Left, modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn double_clicking_a_pattern_clip_opens_its_editor_and_f2_its_properties(cx: &mut TestAppContext) {
    let project = init(cx);
    // A long note makes the pattern a piano roll pattern for the second channel.
    let (pattern, channel) = project.update(cx, |store, cx| {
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
                Edit::AddNotes {
                    pattern,
                    channel,
                    notes: vec![note],
                },
                cx,
            )
            .unwrap();
        (pattern, channel)
    });
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let plain = Modifiers::default();
    let place = position(&editor, 50, 0, cx);
    cx.simulate_click(place, plain);
    assert_eq!(count_items(&editor, cx), 1);
    let clip = position(&editor, 60, 0, cx);
    let visible = |kind, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            AppState::global(cx)
                .workspace
                .read(cx)
                .panels
                .is_visible(kind)
        })
    };
    let hide = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            AppState::global(cx)
                .workspace
                .clone()
                .update(cx, |state, cx| {
                    state.set_panel_visible(PanelKind::PianoRoll, false, cx);
                    state.set_panel_visible(PanelKind::ChannelRack, false, cx);
                })
        })
    };

    hide(cx);
    double_click(clip, plain, cx);
    cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.read(cx);
        assert_eq!(workspace.current_pattern, pattern);
        assert_eq!(workspace.selected_channels.first(), Some(&channel));
        assert!(editor.read(cx).properties.is_none());
    });
    assert!(visible(PanelKind::PianoRoll, cx));
    assert!(!visible(PanelKind::ChannelRack, cx));

    hide(cx);
    let alt = Modifiers { alt: true, ..plain };
    double_click(clip, alt, cx);
    assert!(visible(PanelKind::ChannelRack, cx));
    assert!(!visible(PanelKind::PianoRoll, cx));

    // F2 with nothing selected leaves the properties closed for the app.
    cx.update(|_, cx| editor.update(cx, |editor, _| editor.selection.clear()));
    cx.simulate_keystrokes("f2");
    cx.update(|_, cx| assert!(editor.read(cx).properties.is_none()));
    cx.update(|_, cx| {
        editor.update(cx, |editor, _| {
            let id = editor.model.items[0].id();
            editor.selection.insert(id);
        })
    });
    cx.simulate_keystrokes("f2");
    cx.update(|_, cx| assert!(editor.read(cx).properties.is_some()));
}

#[gpui::test]
fn playlist_clip_tools_change_project_and_track_state(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let plain = Modifiers::default();
    let place = position(&editor, 50, 0, cx);
    cx.simulate_click(place, plain);
    assert_eq!(count_items(&editor, cx), 1);

    let down = position(&editor, 200, 0, cx);
    let end = position(&editor, 248, 1, cx);
    cx.simulate_mouse_down(down, MouseButton::Left, plain);
    cx.simulate_mouse_move(end, MouseButton::Left, plain);
    cx.simulate_mouse_up(end, MouseButton::Left, plain);
    cx.update(|_, cx| {
        let item = editor.read(cx).model.items[0].clone();
        assert_eq!((item.start(), item.row()), (Tick(96), 1));
    });

    let edge = position(&editor, 477, 1, cx);
    let resize = position(&editor, 573, 1, cx);
    cx.simulate_mouse_down(edge, MouseButton::Left, plain);
    cx.simulate_mouse_move(resize, MouseButton::Left, plain);
    cx.simulate_mouse_up(resize, MouseButton::Left, plain);
    cx.update(|_, cx| assert_eq!(editor.read(cx).model.items[0].length(), Tick(480)));

    let shift = Modifiers {
        shift: true,
        ..plain
    };
    let clone = position(&editor, 114, 1, cx);
    let clone_end = position(&editor, 114, 2, cx);
    cx.simulate_mouse_down(clone, MouseButton::Left, shift);
    cx.simulate_mouse_move(clone_end, MouseButton::Left, shift);
    cx.simulate_mouse_up(clone_end, MouseButton::Left, shift);
    assert_eq!(count_items(&editor, cx), 2);

    cx.simulate_keystrokes("c");
    let slice = position(&editor, 192, 2, cx);
    cx.simulate_click(slice, plain);
    assert_eq!(count_items(&editor, cx), 3);
    cx.simulate_keystrokes("t");
    let muted_clip = position(&editor, 128, 2, cx);
    cx.simulate_click(muted_clip, plain);
    cx.update(|_, cx| {
        assert!(
            editor
                .read(cx)
                .model
                .items
                .iter()
                .any(|item| item.row() == 2 && item.muted())
        )
    });

    let right_side = position(&editor, 200, 2, cx);
    cx.simulate_mouse_down(right_side, MouseButton::Right, plain);
    cx.simulate_mouse_up(right_side, MouseButton::Right, plain);
    assert_eq!(count_items(&editor, cx), 2);

    let mute = cx.update(|_, cx| mute_switch(editor.read(cx), 1));
    cx.simulate_click(mute, plain);
    cx.update(|_, cx| assert!(project.read(cx).project().playlist.tracks[1].muted));
}

/// Drags with the left button from one point to another.
fn drag(from: Point<Pixels>, to: Point<Pixels>, modifiers: Modifiers, cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(from, MouseButton::Left, modifiers);
    cx.simulate_mouse_move(to, MouseButton::Left, modifiers);
    cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
}

/// Start and length of every item, in model order.
fn times(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> Vec<(u64, u64)> {
    cx.update(|_, cx| {
        let items = &editor.read(cx).model.items;
        items
            .iter()
            .map(|item| (item.start().0, item.length().0))
            .collect()
    })
}

#[gpui::test]
fn dragging_note_edges_resizes_the_whole_selection(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    for (tick, row) in [(2, 63), (98, 64)] {
        let place = position(&editor, tick, row, cx);
        cx.simulate_click(place, plain);
    }
    assert_eq!(times(&editor, cx), [(0, 24), (96, 24)]);

    // The end of one note, alone.
    let (from, to) = (position(&editor, 22, 63, cx), position(&editor, 94, 63, cx));
    cx.simulate_mouse_move(from, None, plain);
    cx.update(|_, cx| assert!(editor.read(cx).resize_hover));
    drag(from, to, plain, cx);
    assert_eq!(times(&editor, cx), [(0, 96), (96, 24)]);
    let middle = position(&editor, 48, 63, cx);
    cx.simulate_mouse_move(middle, None, plain);
    cx.update(|_, cx| assert!(!editor.read(cx).resize_hover));

    // Both notes, with the paint tool, as one undo step.
    cx.simulate_keystrokes("secondary-a b");
    let (from, to) = (
        position(&editor, 94, 63, cx),
        position(&editor, 142, 63, cx),
    );
    drag(from, to, plain, cx);
    assert_eq!(times(&editor, cx), [(0, 144), (96, 72)]);
    cx.update(|_, cx| project.update(cx, |store, cx| store.undo(cx)));
    assert_eq!(times(&editor, cx), [(0, 96), (96, 24)]);

    // The start of a note keeps its end.
    cx.simulate_keystrokes("secondary-d");
    let (from, to) = (position(&editor, 2, 63, cx), position(&editor, 50, 63, cx));
    drag(from, to, plain, cx);
    assert_eq!(times(&editor, cx), [(48, 48), (96, 24)]);
}

#[gpui::test]
fn dragging_a_clip_start_keeps_the_pattern_in_place(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let plain = Modifiers::default();
    zoom(&editor, CLIP_ZOOM, cx);
    let place = position(&editor, 390, 0, cx);
    cx.simulate_click(place, plain);
    let placed = times(&editor, cx);
    assert_eq!(placed, [(384, 384)]);
    let clip = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let clip = project.read(cx).project().playlist.clips[0];
            let offset = match clip.source {
                studio_core::ClipSource::Pattern { offset, .. } => Some(offset.0),
                _ => None,
            };
            (clip.start.0, clip.length.0, offset)
        })
    };
    // Below the caption, clear of the type icon.
    let low = |tick, cx: &mut VisualTestContext| {
        let at = position(&editor, tick, 0, cx);
        point(at.x, at.y + px(8.0))
    };
    let (from, to) = (low(390, cx), low(486, cx));
    drag(from, to, plain, cx);
    assert_eq!(clip(cx), (480, 288, Some(96)));
    let (from, to) = (low(486, cx), low(294, cx));
    drag(from, to, plain, cx);
    assert_eq!(clip(cx), (288, 480, Some(288)));
}

#[gpui::test]
fn properties_input_accepts_letters_without_selecting_tools(cx: &mut TestAppContext) {
    init(cx);
    let mut editor = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| Editor::new(Kind::PianoRoll, window, cx));
        editor = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    let editor = editor.unwrap();
    let position = position(&editor, 51, 63, cx);
    let plain = Modifiers::default();
    cx.simulate_click(position, plain);
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: plain,
        click_count: 2,
        first_mouse: false,
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(editor.read(cx).properties.is_some()));
    cx.simulate_input("bdetz");
    cx.update(|_, cx| {
        let first = &editor.read(cx).properties.as_ref().unwrap().fields[0].1;
        assert!(first.read(cx).value().contains("bdetz"));
    });
    cx.update(|_, cx| assert_eq!(AppState::global(cx).workspace.read(cx).tool, EditTool::Draw));
}

#[gpui::test]
fn piano_roll_paint_selection_and_velocity_are_editable(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    zoom(&editor, NOTE_ZOOM, cx);
    let start = position(&editor, 27, 63, cx);
    let end = position(&editor, 105, 63, cx);
    cx.simulate_click(start, plain);
    cx.simulate_keystrokes("b");
    cx.simulate_mouse_down(start, MouseButton::Left, plain);
    cx.simulate_mouse_move(end, MouseButton::Left, plain);
    cx.simulate_mouse_up(end, MouseButton::Left, plain);
    assert!(count_items(&editor, cx) >= 3);

    cx.simulate_keystrokes("e");
    let from = position(&editor, 15, 62, cx);
    let to = position(&editor, 115, 64, cx);
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    cx.update(|_, cx| {
        assert_eq!(
            editor.read(cx).selection.len(),
            editor.read(cx).model.items.len()
        )
    });

    let (from, to) = cx.update(|_, cx| {
        let view = editor.read(cx);
        let lane = crate::piano_roll::velocity_lane::bounds(view.layout.get());
        let x = lane.left() + px(view.viewport.x(Tick(24))) + px(1.0);
        (
            point(x, lane.top() + lane.size.height * 0.2),
            point(x, lane.top() + lane.size.height * 0.6),
        )
    });
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    cx.update(|_, cx| {
        assert!(matches!(
            editor.read(cx).model.items[0].clone(),
            super::Item::Note(note) if (note.velocity - 0.4).abs() < 0.001
        ));
    });
}

#[gpui::test]
fn the_event_lane_draws_and_erases_pattern_automation(cx: &mut TestAppContext) {
    use crate::piano_roll::lane_target::LaneTarget;
    use studio_core::{AutomationTarget, ChannelAutomation};
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.piano.lane = LaneTarget::ChannelVolume;
            cx.notify();
        })
    });
    let (from, to) = cx.update(|_, cx| {
        let view = editor.read(cx);
        let lane = crate::piano_roll::velocity_lane::bounds(view.layout.get());
        let at = |tick| lane.left() + px(view.viewport.x(Tick(tick))) + px(1.0);
        (
            point(at(0), lane.top() + lane.size.height * 0.75),
            point(at(48), lane.top() + lane.size.height * 0.25),
        )
    });
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        assert_eq!(project.automation.len(), 1);
        let envelope = &project.automation[0];
        assert_eq!(envelope.pattern, Some(project.patterns[0].id));
        assert!(matches!(
            envelope.target,
            AutomationTarget::Channel {
                param: ChannelAutomation::Volume,
                ..
            }
        ));
        assert_eq!(envelope.points.len(), 2, "{:?}", envelope.points);
        assert!((envelope.points[0].value - 0.25).abs() < 0.01);
        assert!((envelope.points[1].value - 0.75).abs() < 0.01);
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(editor.read(cx).model.envelopes.len(), 1));
    cx.simulate_mouse_down(from, MouseButton::Right, plain);
    cx.simulate_mouse_move(to, MouseButton::Right, plain);
    cx.simulate_mouse_up(to, MouseButton::Right, plain);
    cx.update(|_, cx| assert!(project.read(cx).project().automation.is_empty()));
}

#[gpui::test]
fn the_event_lane_draws_and_erases_a_note_bend_curve(cx: &mut TestAppContext) {
    use crate::piano_roll::lane_target::LaneTarget;
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    let long = cx.update(|_, cx| {
        editor.update(cx, |editor, cx| {
            editor.piano.lane = LaneTarget::NoteBend;
            editor.last_length = Tick(96);
            cx.notify();
        });
        at(editor.read(cx), 0, 63)
    });
    cx.simulate_click(long, plain);
    let lane_at = |tick: u64, height: f32, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let view = editor.read(cx);
            let lane = crate::piano_roll::velocity_lane::bounds(view.layout.get());
            point(
                lane.left() + px(view.viewport.x(Tick(tick))) + px(1.0),
                lane.bottom() - lane.size.height * height,
            )
        })
    };
    let bend = |cx: &mut VisualTestContext| -> Vec<(u64, f32)> {
        cx.update(|_, cx| {
            let project = project.read(cx).project();
            let note = project.patterns[0]
                .lanes
                .iter()
                .flat_map(|lane| &lane.notes)
                .find(|note| note.key == 64)
                .unwrap();
            let curves = note.expr.curves.as_ref();
            curves.map_or_else(Vec::new, |curves| {
                curves.bend.iter().map(|p| (p.at.0, p.value)).collect()
            })
        })
    };
    let (from, to) = (lane_at(0, 0.5, cx), lane_at(48, 0.75, cx));
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
    let drawn = bend(cx);
    assert_eq!(drawn.len(), 2, "{drawn:?}");
    assert_eq!((drawn[0].0, drawn[1].0), (0, 48));
    assert!(drawn[0].1.abs() < 0.3, "{drawn:?}");
    assert!((drawn[1].1 - 6.0).abs() < 0.3, "{drawn:?}");

    cx.simulate_mouse_down(to, MouseButton::Right, plain);
    cx.simulate_mouse_up(to, MouseButton::Right, plain);
    assert_eq!(bend(cx).len(), 1);
    cx.update(|_, cx| project.update(cx, |store, cx| store.undo(cx)));
    assert_eq!(bend(cx), drawn);
}

#[gpui::test]
fn dragging_pattern_picker_places_clip_on_target_track(cx: &mut TestAppContext) {
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let plain = Modifiers::default();
    let target = position(&editor, 174, 3, cx);
    let start = cx.update(|_, cx| picker_item(editor.read(cx), 0));
    cx.simulate_mouse_down(start, MouseButton::Left, plain);
    cx.simulate_mouse_move(point(start.x + px(8.0), start.y), MouseButton::Left, plain);
    cx.update(|_, cx| assert!(cx.has_active_drag()));
    cx.simulate_mouse_move(target, MouseButton::Left, plain);
    cx.simulate_mouse_up(target, MouseButton::Left, plain);
    cx.update(|_, cx| {
        let project = project.read(cx).project();
        assert_eq!(project.playlist.clips.len(), 1);
        let clip = project.playlist.clips[0];
        assert_eq!(clip.track, project.playlist.tracks[3].id);
        assert_eq!(clip.start, Tick(168));
    });
}

#[gpui::test]
fn drawing_with_scale_snap_lands_on_scale_keys(cx: &mut TestAppContext) {
    use crate::piano_roll::scale::{Scale, ScaleKind};
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|_, cx| {
        editor.update(cx, |editor, _| {
            editor.piano.scale = Scale {
                root: 0,
                kind: ScaleKind::Major,
            };
            editor.piano.snap_to_scale = true;
        })
    });
    let c_sharp = usize::from(127_u8 - 61);
    let place = position(&editor, 24, c_sharp, cx);
    cx.simulate_click(place, Modifiers::default());
    cx.update(|_, cx| {
        let items = &editor.read(cx).model.items;
        assert!(matches!(&items[..], [super::Item::Note(note)] if note.key == 60));
    });
}

#[gpui::test]
fn ghost_notes_come_from_other_channels_only(cx: &mut TestAppContext) {
    use studio_core::Note;
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|_, cx| {
        let selected = editor.read(cx).settings.channel;
        project.update(cx, |store, cx| {
            let pattern = store.project().patterns[0].id;
            let other = store
                .project()
                .channels
                .iter()
                .map(|channel| channel.id)
                .find(|id| Some(*id) != selected)
                .unwrap();
            let id = store.allocate_note_id();
            let note = Note {
                id,
                start: Tick(0),
                length: Tick(24),
                key: 60,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            };
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel: other,
                        notes: vec![note],
                    },
                    cx,
                )
                .unwrap();
        });
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-a");
    cx.update(|_, cx| {
        let editor = editor.read(cx);
        assert_eq!(editor.model.ghosts.len(), 1);
        assert!(editor.model.items.is_empty());
        assert!(editor.selection.is_empty());
        assert!(editor.settings.ghosts);
    });
    // The ghost channel menu hides one channel's ghosts and shows them again.
    let other = cx.update(|_, cx| {
        *editor
            .read(cx)
            .model
            .ghost_channels
            .values()
            .next()
            .unwrap()
    });
    for shown in [false, true] {
        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.command(
                    crate::shared::actions::Command::GhostChannel(other),
                    window,
                    cx,
                )
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(editor.read(cx).model.ghosts.len(), usize::from(shown)));
    }
    let ghost = position(&editor, 6, usize::from(127_u8 - 60), cx);
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: ghost,
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let editor = editor.read(cx);
        assert!(
            editor.model.ghosts.is_empty(),
            "the ghost's channel is now the target"
        );
        assert_eq!(editor.model.items.len(), 1);
    });
    cx.simulate_keystrokes("alt-v");
    cx.update(|_, cx| assert!(!editor.read(cx).settings.ghosts));
}

#[gpui::test]
fn glide_keys_lane_cycle_strum_and_key_select(cx: &mut TestAppContext) {
    use crate::piano_roll::lane_target::LaneTarget;
    use studio_core::Glide;
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    cx.update(|window, cx| {
        let focus = editor.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    cx.simulate_keystrokes("s");
    cx.update(|_, cx| assert_eq!(editor.read(cx).piano.glide, Glide::Slide));
    let at_60 = position(&editor, 0, usize::from(127_u8 - 60), cx);
    cx.simulate_click(at_60, plain);
    cx.simulate_keystrokes("o");
    cx.update(|_, cx| assert_eq!(editor.read(cx).piano.glide, Glide::Portamento));
    let at_64 = position(&editor, 0, usize::from(127_u8 - 64), cx);
    cx.simulate_click(at_64, plain);
    cx.simulate_keystrokes("o");
    cx.update(|_, cx| {
        let editor = editor.read(cx);
        assert_eq!(editor.piano.glide, Glide::Off);
        let glides: Vec<(u8, Glide)> = editor
            .model
            .items
            .iter()
            .filter_map(|item| match item {
                super::Item::Note(note) => Some((note.key, note.expr.glide)),
                super::Item::Clip { .. } => None,
            })
            .collect();
        assert!(glides.contains(&(60, Glide::Slide)), "{glides:?}");
        assert!(glides.contains(&(64, Glide::Portamento)), "{glides:?}");
    });

    cx.simulate_keystrokes("shift-f shift-f");
    cx.update(|_, cx| assert_eq!(editor.read(cx).piano.lane, LaneTarget::Release));

    cx.simulate_keystrokes("secondary-d alt-s");
    cx.update(|_, cx| {
        let starts: Vec<(u8, Tick)> = editor
            .read(cx)
            .model
            .items
            .iter()
            .map(|item| (127 - item.row() as u8, item.start()))
            .collect();
        assert!(starts.contains(&(60, Tick(0))), "{starts:?}");
        assert!(starts.contains(&(64, Tick(24))), "{starts:?}");
    });

    let key = cx.update(|_, cx| {
        let view = editor.read(cx);
        let grid = view.layout.get().grid();
        let row = usize::from(127_u8 - 64);
        point(
            grid.left() - px(4.0),
            view.model.row_top(row, view.viewport, grid) + view.model.row_height(row) / 2.0,
        )
    });
    let secondary = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(key, secondary);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), 1));
}

#[gpui::test]
fn quantize_and_humanize_keys_edit_all_notes_without_selection(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let plain = Modifiers::default();
    let alt = Modifiers { alt: true, ..plain };
    zoom(&editor, NOTE_ZOOM, cx);
    for tick in [30, 130] {
        let place = position(&editor, tick, 63, cx);
        cx.simulate_click(place, alt);
    }
    cx.update(|_, cx| editor.update(cx, |editor, _| editor.selection.clear()));
    let starts = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            editor
                .read(cx)
                .model
                .items
                .iter()
                .map(|item| item.start().0)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(starts(cx), [30, 130]);
    cx.simulate_keystrokes("alt-q");
    let quantized = starts(cx);
    assert!(
        quantized.iter().all(|start| start % 24 == 0),
        "{quantized:?}"
    );
    cx.simulate_keystrokes("alt-r");
    cx.update(|_, cx| assert_eq!(editor.read(cx).piano.seed, 1));
}

#[gpui::test]
fn chop_and_glue_keys_round_trip_a_long_note(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let start = position(&editor, 0, 63, cx);
    let end = position(&editor, 96, 63, cx);
    let plain = Modifiers::default();
    cx.simulate_click(start, plain);
    let edge = cx.update(|_, cx| {
        let view = editor.read(cx);
        let bounds = view
            .model
            .item_bounds(&view.model.items[0], view.layout.get(), view.viewport);
        point(bounds.right() - px(1.0), bounds.center().y)
    });
    cx.simulate_mouse_down(edge, MouseButton::Left, plain);
    cx.simulate_mouse_move(end, MouseButton::Left, plain);
    cx.simulate_mouse_up(end, MouseButton::Left, plain);
    cx.update(|_, cx| assert_eq!(editor.read(cx).model.items[0].length(), Tick(96)));
    cx.simulate_keystrokes("secondary-u");
    assert_eq!(count_items(&editor, cx), 4);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), 4));
    cx.simulate_keystrokes("secondary-g");
    assert_eq!(count_items(&editor, cx), 1);
    cx.update(|_, cx| assert_eq!(editor.read(cx).model.items[0].length(), Tick(96)));
}

#[gpui::test]
fn chord_stamp_draws_whole_chord_and_snaps_its_root(cx: &mut TestAppContext) {
    use crate::piano_roll::chord::ChordKind;
    use crate::piano_roll::scale::{Scale, ScaleKind};
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|_, cx| {
        editor.update(cx, |editor, _| {
            editor.piano.chord = Some(ChordKind::Major7);
            editor.piano.scale = Scale {
                root: 0,
                kind: ScaleKind::Major,
            };
            editor.piano.snap_to_scale = true;
        })
    });
    let c_sharp = usize::from(127_u8 - 61);
    let place = position(&editor, 24, c_sharp, cx);
    cx.simulate_click(place, Modifiers::default());
    let keys = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let mut keys: Vec<u8> = editor
                .read(cx)
                .model
                .items
                .iter()
                .filter_map(|item| match item {
                    super::Item::Note(note) => Some(note.key),
                    super::Item::Clip { .. } => None,
                })
                .collect();
            keys.sort_unstable();
            keys
        })
    };
    assert_eq!(keys(cx), [60, 64, 67, 71]);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), 4));
}

#[gpui::test]
fn piano_roll_reveals_the_requested_time_and_key(cx: &mut TestAppContext) {
    let _project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.run_until_parked();
    let channel = cx.update(|_, cx| AppState::global(cx).project.read(cx).project().channels[1].id);
    let at = Tick(studio_core::time::ticks_per_step().0 * 40);
    cx.update(|_, cx| {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| {
                state.open_piano_roll_at(None, channel, at, Some(96), cx)
            })
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let editor = editor.read(cx);
        let width = editor.layout.get().width();
        let x = editor.viewport.x(at);
        assert!(editor.viewport.left > 0.0, "scrolled right");
        assert!(x >= 0.0 && x < width, "revealed tick at x {x} of {width}");
        let grid = editor.layout.get().grid();
        let row = usize::from(127_u8 - 96);
        let top = editor.model.row_top(row, editor.viewport, grid);
        assert!(
            top >= grid.top() && top < grid.bottom(),
            "key 96 row at {top:?} outside {grid:?}"
        );
    });
}

#[gpui::test]
fn a_piano_key_audition_ends_on_any_mouse_up_and_in_the_background(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let key = cx.update(|_, cx| {
        let view = editor.read(cx);
        let grid = view.layout.get().grid();
        let row = usize::from(127_u8 - 60);
        point(
            grid.left() - px(4.0),
            view.model.row_top(row, view.viewport, grid) + view.model.row_height(row) / 2.0,
        )
    });
    let plain = Modifiers::default();
    let auditioning = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.audition);
    cx.simulate_mouse_move(key, None, plain);
    cx.simulate_mouse_down(key, MouseButton::Left, plain);
    assert!(auditioning(cx).is_some());
    // Released far from the keyboard.
    cx.simulate_mouse_up(point(px(2_000.0), px(2_000.0)), MouseButton::Left, plain);
    assert!(auditioning(cx).is_none());
    cx.simulate_mouse_down(key, MouseButton::Left, plain);
    assert!(auditioning(cx).is_some());
    cx.deactivate_window();
    assert!(auditioning(cx).is_none());
}

#[gpui::test]
fn note_tool_keys_arpeggiate_select_flip_and_undo_one_step_each(cx: &mut TestAppContext) {
    use studio_core::{Edit, Note};
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|window, cx| {
        let focus = editor.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    let (pattern, channel) = cx.update(|_, cx| {
        let editor = editor.read(cx);
        (editor.settings.pattern, editor.settings.channel)
    });
    let channel = channel.expect("the demo selects a channel");
    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let notes = [60, 64, 67]
                .map(|key| Note {
                    id: store.allocate_note_id(),
                    start: Tick(0),
                    length: Tick(192),
                    key,
                    velocity: 0.8,
                    pan: 0.0,
                    muted: false,
                    expr: Default::default(),
                })
                .to_vec();
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel,
                        notes,
                    },
                    cx,
                )
                .expect("the chord goes in");
        })
    });
    cx.run_until_parked();
    let notes = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let mut notes: Vec<(u64, u8)> = editor
                .read(cx)
                .model
                .items
                .iter()
                .filter_map(|item| match item {
                    super::Item::Note(note) => Some((note.start.0, note.key)),
                    super::Item::Clip { .. } => None,
                })
                .collect();
            notes.sort_unstable();
            notes
        })
    };
    let chord = notes(cx);
    assert_eq!(chord, [(0, 60), (0, 64), (0, 67)]);

    cx.simulate_keystrokes("alt-a");
    let arpeggio = notes(cx);
    assert!(arpeggio.len() > 3, "{arpeggio:?}");
    let keys: Vec<u8> = arpeggio.iter().map(|(_, key)| *key).take(3).collect();
    assert_eq!(keys, [60, 64, 67]);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), arpeggio.len()));

    cx.simulate_keystrokes("secondary-d alt-o");
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), arpeggio.len().div_ceil(2)));
    cx.simulate_keystrokes("alt-shift-y");
    assert_ne!(notes(cx), arpeggio);
    cx.update(|_, cx| project.update(cx, |store, cx| store.undo(cx)));
    assert_eq!(notes(cx), arpeggio);
    cx.update(|_, cx| project.update(cx, |store, cx| store.undo(cx)));
    assert_eq!(notes(cx), chord);
}

#[gpui::test]
fn grouped_notes_select_together_until_ungrouped(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.update(|window, cx| {
        let focus = editor.read(cx).focus.clone();
        focus.focus(window, cx);
    });
    let plain = Modifiers::default();
    let alt = Modifiers { alt: true, ..plain };
    for tick in [0, 192] {
        let place = position(&editor, tick, 63, cx);
        cx.simulate_click(place, alt);
    }
    cx.simulate_keystrokes("secondary-a shift-g");
    let first = position(&editor, 10, 63, cx);
    cx.update(|_, cx| editor.update(cx, |editor, _| editor.selection.clear()));
    cx.simulate_click(first, plain);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), 2));
    cx.simulate_keystrokes("alt-g");
    cx.update(|_, cx| editor.update(cx, |editor, _| editor.selection.clear()));
    cx.simulate_click(first, plain);
    cx.update(|_, cx| assert_eq!(editor.read(cx).selection.len(), 1));
}

#[gpui::test]
fn a_looped_channel_shows_its_repeats(cx: &mut TestAppContext) {
    use studio_core::{ChannelField, Note, PatternField, PatternLength};
    let project = init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let channel = cx.update(|_, cx| editor.read(cx).settings.channel).unwrap();
    let set_loop = |steps, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            project.update(cx, |store, cx| {
                let field = ChannelField::LoopSteps(steps);
                store
                    .apply(Edit::SetChannel { id: channel, field }, cx)
                    .unwrap();
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let model = &editor.read(cx).model;
            let repeats: Vec<_> = model.repeats.iter().map(|item| item.start().0).collect();
            (model.items.len(), repeats)
        })
    };
    cx.update(|_, cx| {
        project.update(cx, |store, cx| {
            let pattern = store.project().patterns[0].id;
            let notes = [(0, false), (24, true), (96, false)]
                .into_iter()
                .map(|(start, muted)| Note {
                    id: store.allocate_note_id(),
                    start: Tick(start),
                    length: Tick(24),
                    key: 60,
                    velocity: 1.0,
                    pan: 0.0,
                    muted,
                    expr: Default::default(),
                })
                .collect();
            for edit in [
                Edit::SetPattern {
                    id: pattern,
                    field: PatternField::Length(PatternLength::Steps(8)),
                },
                Edit::AddNotes {
                    pattern,
                    channel,
                    notes,
                },
            ] {
                store.apply(edit, cx).unwrap();
            }
        });
    });
    // The muted note and the one past the loop do not repeat.
    assert_eq!(set_loop(Some(3), cx), (3, vec![72, 144]));
    assert_eq!(set_loop(None, cx), (3, vec![]));
}

#[gpui::test]
fn only_the_editor_the_playhead_runs_in_draws_it(cx: &mut TestAppContext) {
    init(cx);
    let (playlist, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let mode = cx.update(|_, cx| AppState::global(cx).engine.read(cx).state().mode);
    cx.run_until_parked();
    cx.update(|_, cx| {
        let editor = playlist.read(cx);
        let drawn = editor.playhead.read(cx).drawn.get();
        assert_eq!(drawn, editor.playhead_column(cx));
        assert_eq!(drawn.is_some(), mode == PlayMode::Song);
    });
}

#[gpui::test]
fn any_editor_change_repaints_the_cached_surface(cx: &mut TestAppContext) {
    init(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    cx.run_until_parked();
    let repaints = Rc::new(Cell::new(0));
    let count = repaints.clone();
    let _watch = cx.update(|_, cx| {
        let surface = editor.read(cx).surface.clone();
        cx.observe(&surface, move |_, _| count.set(count.get() + 1))
    });
    cx.update(|_, cx| editor.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    assert_eq!(repaints.get(), 1);
}
