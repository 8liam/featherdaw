//! Reaching and using the controls of the real window from the keyboard.

use gpui::{KeyUpEvent, Keystroke};

use super::*;

/// More steps than the default window has controls.
const MANY_CONTROLS: usize = 1000;

impl Harness<'_> {
    /// Presses and releases a key; a control reacts to the release.
    fn press(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
        self.settle();
    }

    fn on_control(&mut self) -> bool {
        self.cx
            .update(|window, _| studio_ui::control_focused(window))
    }

    fn focus(&mut self) -> Option<gpui::FocusHandle> {
        self.cx.update(|window, cx| window.focused(cx))
    }

    fn dialog(&mut self) -> bool {
        self.cx.update(|window, cx| window.has_active_dialog(cx))
    }

    fn rack_focus(&mut self) -> gpui::FocusHandle {
        let workspace = self.workspace.clone();
        self.cx
            .update(|_, cx| workspace.read(cx).channel_rack.focus_handle(cx))
    }

    fn notes(&mut self) -> usize {
        self.cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.patterns[0]
                .lanes
                .iter()
                .map(|lane| lane.notes.len())
                .sum()
        })
    }

    /// The mixer's title names the selected track.
    fn mixer_title(&mut self) -> gpui::SharedString {
        let workspace = self.workspace.clone();
        self.cx
            .update(|_, cx| workspace.read(cx).mixer.read(cx).panel_title(cx))
    }
}

#[gpui::test]
fn control_keys_walk_the_controls_and_escape_returns_to_the_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = app.rack_focus();
    assert_eq!(app.focus(), Some(rack.clone()));
    app.keys("ctrl-tab");
    assert!(app.on_control());
    assert_eq!(app.focused(), Some(PanelKind::ChannelRack));
    let first = app.focus();
    // On a control plain Tab moves on instead of changing the panel.
    app.keys("tab");
    assert!(app.on_control());
    assert_ne!(app.focus(), first);
    app.keys("shift-tab");
    assert_eq!(app.focus(), first);
    // Enter works the control and leaves the playlist alone.
    app.press("enter");
    assert!(app.visible(PanelKind::ChannelRack) && app.visible(PanelKind::Browser));
    app.cx.update(|window, cx| window.focus(&rack, cx));
    app.keys("ctrl-tab");
    app.keys("escape");
    assert_eq!(app.focus(), Some(rack));
    assert!(app.visible(PanelKind::ChannelRack));
    app.keys("escape");
    assert!(!app.visible(PanelKind::ChannelRack));
}

#[gpui::test]
fn tab_reaches_every_open_panel_and_comes_around(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f7");
    app.keys("f9");
    app.keys("ctrl-tab");
    let start = app.focus();
    let mut seen = Vec::new();
    let mut came_around = false;
    for _ in 0..MANY_CONTROLS {
        assert!(app.focus().is_some());
        let panel = app.focused();
        if !seen.contains(&panel) {
            seen.push(panel);
        }
        app.cx.simulate_keystrokes("ctrl-tab");
        if app.focus() == start {
            came_around = true;
            break;
        }
    }
    assert!(came_around);
    // `None` is the toolbar.
    for panel in [
        None,
        Some(PanelKind::Browser),
        Some(PanelKind::Playlist),
        Some(PanelKind::ChannelRack),
        Some(PanelKind::PianoRoll),
        Some(PanelKind::Mixer),
    ] {
        assert!(seen.contains(&panel), "{panel:?} is not in {seen:?}");
    }
}

#[gpui::test]
fn a_closed_dialog_gives_the_focus_back_to_the_control(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("ctrl-tab");
    let control = app.focus();
    for open in ["f10", "f1", "secondary-shift-p"] {
        app.keys(open);
        assert!(app.dialog(), "{open}");
        assert_ne!(app.focus(), control, "{open}");
        app.keys("tab");
        assert!(app.focus().is_some(), "{open}");
        app.keys("escape");
        assert!(!app.dialog(), "{open}");
        assert_eq!(app.focus(), control, "{open}");
    }
}

#[gpui::test]
fn a_mouse_press_gives_the_keys_back_to_the_panel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("ctrl-tab");
    assert!(app.on_control());
    let desk = app.cx.debug_bounds("desk").unwrap();
    app.cx
        .simulate_mouse_down(desk.center(), MouseButton::Left, Modifiers::default());
    app.cx
        .simulate_mouse_up(desk.center(), MouseButton::Left, Modifiers::default());
    app.settle();
    assert!(!app.on_control());
    assert!(app.focused().is_some());
}

#[gpui::test]
fn the_step_cursor_edits_the_selected_channel(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let before = app.notes();
    app.keys("down");
    app.keys("right");
    app.keys("right");
    app.keys("enter");
    let after = app.notes();
    assert_eq!(after.abs_diff(before), 1);
    app.keys("enter");
    assert_eq!(app.notes(), before);
    // Escape leaves the steps first, then closes the panel.
    app.keys("escape");
    assert!(app.visible(PanelKind::ChannelRack));
    app.keys("escape");
    assert!(!app.visible(PanelKind::ChannelRack));
}

#[gpui::test]
fn arrows_pick_mixer_tracks(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f9");
    let start = app.mixer_title();
    app.keys("right");
    let next = app.mixer_title();
    assert_ne!(next, start);
    app.keys("right");
    assert_ne!(app.mixer_title(), next);
    app.keys("left");
    assert_eq!(app.mixer_title(), next);
}

#[gpui::test]
fn the_audio_editor_closes_on_escape(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let workspace = app.workspace.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.set_panel(PanelKind::AudioEditor, true, window, cx);
        });
    });
    app.settle();
    assert_eq!(app.focused(), Some(PanelKind::AudioEditor));
    app.keys("escape");
    assert!(!app.visible(PanelKind::AudioEditor));
}
