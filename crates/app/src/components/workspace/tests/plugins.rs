//! Plugin editors as panels of the real window, and the typing keyboard in
//! them.

use gpui::{KeyUpEvent, Keystroke, ModifiersChangedEvent};
use studio_core::{AutomationTarget, ChannelId, ProcessorKey};
use studio_host_common::TypedKey;
use studio_panels::ParamEditor;
use studio_ui::PanelWindowState;

use super::super::plugin_place::Area;
use super::panels::PLAIN;
use super::window_shot::add_plugin;
use super::*;

const SYNTH: &str = "openstudio.synth";
const EQ: &str = "openstudio.eq";
const LIMITER: &str = "openstudio.limiter";
const SAMPLER: &str = "openstudio.sampler";
const SPECTRUM: &str = "openstudio.spectrum";
/// Title bar controls named in `param_editor`.
const PRESET_BROWSER: &str = "preset-browse";
const PRESET_MENU: &str = "preset-menu";

/// Channel index and MIDI key of notes.
type Notes = Vec<(u32, u8)>;

impl Harness<'_> {
    /// Adds the processor `id` and opens its editor.
    fn open_new(&mut self, id: &str) -> ProcessorKey {
        let (key, name) = self.cx.update(|_, cx| add_plugin(id, cx));
        self.settle();
        self.open(key, &name);
        key
    }

    fn open(&mut self, key: ProcessorKey, title: &str) {
        let title = title.to_owned();
        self.cx.update(|_, cx| ParamEditor::open(key, title, cx));
        self.settle();
    }

    /// The panels in front of the others last.
    fn plugin_stack(&mut self) -> Vec<ProcessorKey> {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            let stack = &workspace.read(cx).stack;
            stack
                .iter()
                .filter_map(|id| match id {
                    PanelId::Plugin(key) => Some(*key),
                    PanelId::Fixed(_) => None,
                })
                .collect()
        })
    }

    fn front(&mut self) -> Option<PanelId> {
        let workspace = self.workspace.clone();
        self.cx
            .update(|_, cx| workspace.read(cx).stack.last().copied())
    }

    fn focused_plugin(&mut self) -> Option<ProcessorKey> {
        let workspace = self.workspace.clone();
        let id = self
            .cx
            .update(|window, cx| workspace.update(cx, |this, cx| this.focused_panel(window, cx)));
        match id? {
            PanelId::Plugin(key) => Some(key),
            PanelId::Fixed(_) => None,
        }
    }

    fn plugin_place(&mut self, key: ProcessorKey) -> Area {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            let panel = workspace.read(cx).floating(key).unwrap();
            let geometry = panel.frame.read(cx).geometry();
            Area {
                x: geometry.x,
                y: geometry.y,
                width: geometry.width,
                height: geometry.height,
            }
        })
    }

    /// Window position of a point of a panel, from its corners: negative
    /// values count from the right and the bottom.
    fn on(&mut self, key: ProcessorKey, x: f32, y: f32) -> gpui::Point<gpui::Pixels> {
        let (place, desk) = (self.plugin_place(key), self.desk());
        let from =
            |start: f32, length: f32, at: f32| start + if at < 0.0 { length } else { 0.0 } + at;
        desk.origin
            + point(
                px(from(place.x, place.width, x)),
                px(from(place.y, place.height, y)),
            )
    }

    fn click_at(&mut self, at: gpui::Point<gpui::Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.settle();
    }

    fn click_on(&mut self, selector: &'static str) {
        let bounds = self.cx.debug_bounds(selector).unwrap();
        self.click_at(bounds.center());
    }

    fn key_up(&mut self, key: &'static str) {
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
        self.settle();
    }

    fn set_typing(&mut self, on: bool) {
        self.cx.update(|_, cx| {
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |state, cx| {
                state.typing_piano = on;
                cx.notify();
            });
        });
        self.settle();
    }

    fn channel_index(&mut self, id: ChannelId) -> u32 {
        self.cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.channel_index(id).unwrap() as u32
        })
    }

    /// Channel and key of every note started and ended since the last call.
    fn take_notes(&mut self) -> (Notes, Notes) {
        let (mut on, mut off) = (Notes::new(), Notes::new());
        for command in self.commands.borrow_mut().drain(..) {
            match command {
                EngineCommand::NoteOn { channel, key, .. } => on.push((channel, key)),
                EngineCommand::NoteOff { channel, key } => off.push((channel, key)),
                _ => {}
            }
        }
        (on, off)
    }

    fn no_dialog(&mut self) -> bool {
        !self.cx.update(|window, cx| window.has_active_dialog(cx))
    }
}

fn channel(key: ProcessorKey) -> ChannelId {
    match key {
        ProcessorKey::Channel(id) => id,
        _ => unreachable!("an instrument"),
    }
}

#[gpui::test]
fn editors_open_as_panels_in_one_stack(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let edits = app.history_len();
    let synth = app.open_new(SYNTH);
    assert!(app.no_dialog());
    assert_eq!(app.focused_plugin(), Some(synth));
    assert_eq!(app.front(), Some(synth.into()));
    let eq = app.open_new(EQ);
    let limiter = app.open_new(LIMITER);
    assert_eq!(app.plugin_stack(), [synth, eq, limiter]);
    let desk = app.desk().size;
    for key in [synth, eq, limiter] {
        let place = app.plugin_place(key);
        assert!(place.x >= 0.0 && place.y >= 0.0, "{place:?}");
        assert!(place.x + place.width <= f32::from(desk.width), "{place:?}");
        assert!(place.y + place.height <= f32::from(desk.height));
    }
    // Opening an open one raises it and makes no second panel.
    app.open(synth, "Synth");
    assert_eq!(app.plugin_stack(), [eq, limiter, synth]);
    assert_eq!(app.focused_plugin(), Some(synth));
    // The keys of the window work with a panel in front.
    app.keys("f6");
    assert!(!app.visible(PanelKind::ChannelRack));
    app.keys("f6");
    assert_eq!(app.front(), Some(PanelKind::ChannelRack.into()));
    // A click anywhere on a panel brings it back to the front.
    let eq_corner = app.on(eq, -4.0, -30.0);
    app.click_at(eq_corner);
    // Three processors were added; opening and raising is no edit.
    assert_eq!(app.history_len(), edits + 3);
}

#[gpui::test]
fn a_click_raises_and_escape_closes_the_front_one(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    let limiter = app.open_new(LIMITER);
    let title = app.on(synth, 8.0, 12.0);
    app.click_at(title);
    assert_eq!(app.front(), Some(synth.into()));
    assert_eq!(app.focused_plugin(), Some(synth));
    app.keys("escape");
    assert_eq!(app.plugin_stack(), [limiter]);
    assert_eq!(app.focused_plugin(), Some(limiter), "the next one down");
    app.keys("escape");
    assert_eq!(app.plugin_stack(), []);
    assert!(app.focused().is_some(), "another panel has the keyboard");
    let again = app.open_new(SYNTH);
    app.keys("f12");
    assert_eq!(app.plugin_stack(), [], "{again:?} closes with the others");
}

#[gpui::test]
fn tab_walks_plugin_panels_and_enter_hides_them(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    let limiter = app.open_new(LIMITER);
    let mut seen = Vec::new();
    for _ in 0..8 {
        app.keys("tab");
        seen.extend(app.focused_plugin());
    }
    assert!(seen.contains(&synth) && seen.contains(&limiter), "{seen:?}");
    app.keys("enter");
    assert_eq!(app.focused(), Some(PanelKind::Playlist));
    app.keys("tab");
    assert_eq!(app.focused(), Some(PanelKind::Playlist), "alone");
    app.keys("enter");
    app.open(synth, "Synth");
    assert_eq!(app.focused_plugin(), Some(synth));
}

#[gpui::test]
fn a_place_lasts_until_the_project_closes(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let limiter = app.open_new(LIMITER);
    let (saved, edits) = app.cx.update(|_, cx| {
        let store = AppState::global(cx).project.read(cx);
        (store.project().panels.clone(), store.history_len())
    });
    let first = app.plugin_place(limiter);
    let title = app.on(limiter, 8.0, 12.0);
    app.drag_by(title, (30.0, 40.0), PLAIN);
    let moved = app.plugin_place(limiter);
    assert_ne!((moved.x, moved.y), (first.x, first.y));
    let grip = app.on(limiter, -5.0, -5.0);
    app.drag_by(grip, (-60.0, -50.0), PLAIN);
    let sized = app.plugin_place(limiter);
    assert!(sized.width < first.width && sized.height < first.height);
    app.keys("escape");
    app.open(limiter, "Limiter");
    assert_eq!(app.plugin_place(limiter), sized);
    // Neither the file nor the undo history hears of it.
    app.cx.update(|_, cx| {
        let store = AppState::global(cx).project.read(cx);
        assert_eq!(store.project().panels, saved);
        assert_eq!(store.history_len(), edits);
    });
    let workspace = app.workspace.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.new_from_template(studio_project::BuiltinTemplate::Empty, window, cx);
        });
    });
    app.settle();
    assert_eq!(app.plugin_stack(), []);
    app.cx
        .update(|_, cx| assert!(workspace.read(cx).plugin_places.is_empty()));
}

#[gpui::test]
fn a_plugin_panel_sticks_to_other_panels(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = app.geometry(PanelKind::ChannelRack);
    let limiter = app.open_new(LIMITER);
    // Its left edge ends 6 points off the right side of the rack.
    let from = app.plugin_place(limiter);
    let title = app.on(limiter, 8.0, 12.0);
    let delta = rack.x + rack.width + 6.0 - from.x;
    app.drag_by(title, (delta, 90.0), PLAIN);
    let stuck = app.plugin_place(limiter);
    assert_eq!(stuck.x, rack.x + rack.width);
    // A second one sticks below the first.
    let gate = app.open_new(EQ);
    let from = app.plugin_place(gate);
    let title = app.on(gate, 8.0, 12.0);
    let by = (
        stuck.x - 5.0 - from.x,
        stuck.y + stuck.height + 5.0 - from.y,
    );
    app.drag_by(title, by, PLAIN);
    let below = app.plugin_place(gate);
    assert_eq!((below.x, below.y), (stuck.x, stuck.y + stuck.height));
}

#[gpui::test]
fn a_plugin_panel_fills_half_of_the_room(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let limiter = app.open_new(LIMITER);
    let title = app.on(limiter, 8.0, 12.0);
    let desk = app.desk();
    let left = desk.origin.x - title.x + px(1.0);
    app.drag_by(title, (f32::from(left), 300.0), PLAIN);
    let half = app.plugin_place(limiter);
    assert_eq!(half.width, f32::from(desk.size.width) / 2.0);
    assert_eq!(half.height, f32::from(desk.size.height));
    // Its editor does not pull it back to the height it wants.
    app.cx.simulate_resize(gpui::size(px(1440.0), px(800.0)));
    app.settle();
    assert_eq!(app.plugin_place(limiter), half);
}

#[gpui::test]
fn a_removed_processor_closes_its_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    let eq = app.open_new(EQ);
    app.keys(studio_ui::primary_shortcut!("z"));
    assert_eq!(app.plugin_stack(), [synth], "undo took {eq:?} away");
    app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        let id = channel(synth);
        project.update(cx, |store, cx| {
            store.apply(Edit::RemoveChannel { id }, cx).unwrap();
        });
    });
    app.settle();
    assert_eq!(app.plugin_stack(), []);
    assert!(app.focused().is_some());
}

#[gpui::test]
fn minimized_and_maximized_as_any_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let limiter = app.open_new(LIMITER);
    let state = |app: &mut Harness| {
        let workspace = app.workspace.clone();
        app.cx.update(|_, cx| {
            let panel = workspace.read(cx).floating(limiter).unwrap();
            panel.frame.read(cx).window_state()
        })
    };
    let minimize = app.on(limiter, -54.0, 15.0);
    app.click_at(minimize);
    assert_eq!(state(&mut app), PanelWindowState::Minimized);
    app.open(limiter, "Limiter");
    assert_eq!(state(&mut app), PanelWindowState::Normal);
    let maximize = app.on(limiter, -34.0, 15.0);
    app.click_at(maximize);
    assert_eq!(state(&mut app), PanelWindowState::Maximized);
    app.keys("escape");
    assert_eq!(app.plugin_stack(), []);
}

#[gpui::test]
fn a_low_window_scrolls_the_editor(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let eq = app.open_new(EQ);
    let whole = app.plugin_place(eq).height;
    app.cx.simulate_resize(gpui::size(px(1440.0), px(520.0)));
    app.settle();
    let desk = f32::from(app.desk().size.height);
    let low = app.plugin_place(eq);
    assert!(
        low.height < whole && low.height <= desk,
        "{low:?} in {desk}"
    );
    let page = app.cx.debug_bounds("param-page").unwrap();
    let body = app.cx.debug_bounds("param-body").unwrap();
    assert!(page.size.height > body.size.height);
    app.cx.simulate_resize(gpui::size(px(1440.0), px(900.0)));
    app.settle();
    assert_eq!(app.plugin_place(eq).height, whole, "it grows back");
}

#[gpui::test]
fn typed_keys_play_the_instrument_in_front(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let first = app.open_new(SYNTH);
    let second = app.open_new(SYNTH);
    let eq = app.open_new(EQ);
    let index = [first, second].map(|key| app.channel_index(channel(key)));
    app.set_typing(true);
    app.take_notes();
    // An effect in front leaves the selected channel alone.
    app.keys("z");
    app.key_up("z");
    assert_eq!(
        app.take_notes(),
        (vec![(index[1], 60)], vec![(index[1], 60)])
    );
    app.keys("escape");
    assert!(!app.plugin_stack().contains(&eq));
    // Clicking an instrument's editor selects its channel.
    let title = app.on(first, 8.0, 12.0);
    app.click_at(title);
    app.keys("x");
    assert_eq!(app.take_notes(), (vec![(index[0], 62)], vec![]));
    app.key_up("x");
    assert_eq!(app.take_notes(), (vec![], vec![(index[0], 62)]));
    // Chords with Command or Alt are no notes.
    app.keys("alt-z");
    app.keys("cmd-c");
    app.keys("ctrl-z");
    assert_eq!(app.take_notes().0, []);
}

#[gpui::test]
fn no_typed_note_hangs(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    let index = app.channel_index(channel(synth));
    app.set_typing(true);
    app.cx.update(|window, _| window.activate_window());
    app.settle();
    let held = (vec![], vec![(index, 60)]);
    app.keys("z");
    app.take_notes();
    app.keys("escape");
    assert_eq!(app.take_notes(), held, "the panel closed");
    app.open(synth, "Synth");
    app.keys("z");
    app.take_notes();
    app.cx.deactivate_window();
    app.settle();
    assert_eq!(app.take_notes(), held, "another app came to the front");
    app.cx.update(|window, _| window.activate_window());
    app.settle();
    app.keys("z");
    app.take_notes();
    app.cx.simulate_event(ModifiersChangedEvent {
        modifiers: Modifiers {
            platform: true,
            ..Modifiers::default()
        },
        capslock: Default::default(),
    });
    app.settle();
    assert_eq!(app.take_notes(), held, "Command went down");
}

/// Keys arrive like this from the windows of third-party plugins.
#[gpui::test]
fn keys_of_a_plugin_window_play(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    let index = app.channel_index(channel(synth));
    let typed = |app: &mut Harness, key| {
        let workspace = app.workspace.clone();
        app.cx
            .update(|_, cx| workspace.update(cx, |this, cx| this.typed(key, cx)));
        app.take_notes()
    };
    app.take_notes();
    assert_eq!(typed(&mut app, TypedKey::Down('z')).0, [], "typing is off");
    app.set_typing(true);
    assert_eq!(typed(&mut app, TypedKey::Down('p')).0, []);
    assert_eq!(typed(&mut app, TypedKey::Down('z')).0, [(index, 60)]);
    assert_eq!(typed(&mut app, TypedKey::Up('z')).1, [(index, 60)]);
    typed(&mut app, TypedKey::Down('2'));
    assert_eq!(typed(&mut app, TypedKey::ReleaseAll).1, [(index, 73)]);
    typed(&mut app, TypedKey::Down('x'));
    app.set_typing(false);
    assert_eq!(app.take_notes().1, [(index, 62)], "typing went off");
}

#[gpui::test]
fn recording_takes_notes_typed_in_a_plugin(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    app.set_typing(true);
    let workspace = app.workspace.clone();
    app.cx
        .update(|window, cx| workspace.update(cx, |this, cx| this.begin_take(window, cx)));
    app.keys("z");
    app.key_up("z");
    app.cx
        .update(|window, cx| workspace.update(cx, |this, cx| this.finish_take(window, cx)));
    let notes = app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project
            .patterns
            .iter()
            .filter_map(|pattern| pattern.lane(channel(synth)))
            .flat_map(|lane| lane.notes.iter().map(|note| note.key))
            .collect::<Vec<_>>()
    });
    assert_eq!(notes, [60]);
}

#[gpui::test]
fn a_text_field_in_an_editor_keeps_its_keys(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    app.set_typing(true);
    app.take_notes();
    app.click_on(PRESET_BROWSER);
    let search = app.cx.debug_bounds("preset-search").unwrap();
    app.click_at(search.center());
    app.keys("z");
    assert_eq!(app.take_notes().0, []);
    assert_eq!(app.focused_plugin(), Some(synth));
    // Back on the panel itself they play again.
    let title = app.on(synth, 8.0, 12.0);
    app.click_at(title);
    app.keys("z");
    assert_eq!(app.take_notes().0.len(), 1);
}

#[gpui::test]
fn the_preset_menu_opens_over_the_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let synth = app.open_new(SYNTH);
    app.click_on(PRESET_MENU);
    // Escape closes the menu first, then the panel.
    app.keys("escape");
    assert_eq!(app.plugin_stack(), [synth]);
    app.keys("escape");
    assert_eq!(app.plugin_stack(), []);
}

#[gpui::test]
fn the_link_dialog_opens_over_the_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let limiter = app.open_new(LIMITER);
    app.cx.update(|window, cx| {
        studio_panels::link_dialog::open_link(AutomationTarget::Tempo.into(), window, cx);
    });
    app.settle();
    assert!(!app.no_dialog());
    app.keys("escape");
    assert!(app.no_dialog());
    assert_eq!(app.plugin_stack(), [limiter]);
}

#[gpui::test]
fn a_knob_drag_is_one_edit_and_leaves_the_panel_in_place(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let limiter = app.open_new(LIMITER);
    let (place, edits) = (app.plugin_place(limiter), app.history_len());
    let page = app.cx.debug_bounds("param-page").unwrap();
    // The first knob, wherever the page puts it.
    let mut at = page.origin + point(px(10.0), px(10.0));
    while app.history_len() == edits {
        assert!(at.y < page.bottom(), "no knob on the page");
        app.drag_by(at, (0.0, -40.0), PLAIN);
        at.x += px(20.0);
        if at.x >= page.right() {
            at = point(page.origin.x + px(10.0), at.y + px(20.0));
        }
    }
    assert_eq!(app.history_len(), edits + 1);
    assert_eq!(app.plugin_place(limiter), place);
    let changed = app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        !project.processor(limiter).unwrap().state.params.is_empty()
    });
    assert!(changed);
}

#[gpui::test]
fn a_sample_drops_from_the_browser_onto_an_editor(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = launch(cx);
    super::samples::open_user_folder(app.cx, dir.path());
    let sampler = app.open_new(SAMPLER);
    let from = app.cx.debug_bounds("browser-row-user-hit.wav").unwrap();
    let to = app.cx.debug_bounds("sampler-file").unwrap();
    let way = to.center() - from.center();
    app.drag_by(from.center(), (way.x.into(), way.y.into()), PLAIN);
    let blob = app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project.processor(sampler).unwrap().state.blob.clone()
    });
    assert!(String::from_utf8_lossy(&blob.0).contains("user-hit.wav"));
}

#[gpui::test]
fn nothing_is_drawn_at_rest_with_plugin_panels_open(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    for id in [SPECTRUM, EQ, LIMITER, SAMPLER] {
        app.open_new(id);
    }
    for _ in 0..5 {
        app.settle();
    }
    let workspace = app.workspace.clone();
    let mut frames = || {
        app.settle();
        app.cx
            .update(|_, cx| workspace.read(cx).overlay.last_frame().0)
    };
    let before = frames();
    for _ in 0..20 {
        assert_eq!(frames(), before);
    }
}
