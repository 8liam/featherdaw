//! Plugin editors as floating panels. They share the frame and the stack of
//! the fixed panels, but their places are never saved in the project.

use gpui::{App, AppContext as _, Context, Entity, Focusable as _, SharedString, Window};
use studio_core::{PanelGeometry, PanelKind, ProcessorKey};
use studio_panels::{EditorPaneEvent, ParamEditor};
use studio_state::AppState;
use studio_ui::{FloatingPanel, FloatingPanelEvent, theme};

use super::config::*;
use super::plugin_place::{Area, first_place};
use super::types::{Floating, PanelId, PluginPanel, PluginPlace, Workspace};

/// The channel whose instrument, or whose instrument's chain, `key` is in.
fn channel_of(key: ProcessorKey) -> Option<studio_core::ChannelId> {
    match key.host() {
        ProcessorKey::Channel(channel) => Some(channel),
        _ => None,
    }
}

/// Selects the channel an editor belongs to: typed keys play the instrument
/// whose editor is in front. An effect leaves the selection alone.
pub(crate) fn select_channel_of(key: ProcessorKey, cx: &mut App) {
    let Some(channel) = channel_of(key) else {
        return;
    };
    let workspace = AppState::global(cx).workspace.clone();
    if workspace.read(cx).selected_channels.first() != Some(&channel) {
        workspace.update(cx, |state, cx| state.select_channel(channel, cx));
    }
}

/// The frame wants a kind. Nothing reads it: only fixed panels are saved.
fn geometry(area: Area) -> PanelGeometry {
    PanelGeometry {
        kind: PanelKind::ChannelRack,
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
        visible: true,
    }
}

fn area(geometry: PanelGeometry) -> Area {
    Area {
        x: geometry.x,
        y: geometry.y,
        width: geometry.width,
        height: geometry.height,
    }
}

/// Height of a frame around its content.
fn frame_height(cx: &App) -> f32 {
    f32::from(theme(cx).sizes.panel_title_height) + 2.0 * PANEL_BORDER
}

impl Workspace {
    pub(super) fn plugin(&self, key: ProcessorKey) -> Option<&PluginPanel> {
        self.plugins.iter().find(|panel| panel.key == key)
    }

    fn plugin_mut(&mut self, key: ProcessorKey) -> Option<&mut PluginPanel> {
        self.plugins.iter_mut().find(|panel| panel.key == key)
    }

    /// The area the panels float over, at its last drawn size.
    fn room(&self, window: &Window) -> Area {
        let room = self.desk_size.get();
        if room != Area::default() {
            return room;
        }
        let view = window.viewport_size();
        Area {
            width: f32::from(view.width),
            height: f32::from(view.height),
            ..Area::default()
        }
    }

    fn plugin_area(&self, key: ProcessorKey, cx: &App) -> Option<Area> {
        let panel = self.floating(PanelId::Plugin(key))?;
        Some(area(panel.frame.read(cx).geometry()))
    }

    /// Opens the editor of `key` as a panel, or brings it to the front.
    pub(super) fn open_plugin(
        &mut self,
        key: ProcessorKey,
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(key)
            .is_none()
        {
            return;
        }
        select_channel_of(key, cx);
        if self.plugin(key).is_none() {
            self.add_plugin_panel(key, title.clone(), window, cx);
        }
        if let Some(panel) = self.plugin_mut(key) {
            panel.visible = true;
        }
        if let Some(panel) = self.floating(PanelId::Plugin(key)) {
            let (frame, focus) = (panel.frame.clone(), panel.focus.clone());
            frame.update(cx, |frame, cx| {
                frame.set_title(title, cx);
                frame.restore(cx);
            });
            window.focus(&focus, cx);
        }
        self.raise(key, cx);
        cx.notify();
    }

    fn add_plugin_panel(
        &mut self,
        key: ProcessorKey,
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let room = self.room(window);
        let place = self.plugin_places.get(&key).copied();
        let follows = place.is_none_or(|place| place.follows);
        let views = ParamEditor::panel(key, title.clone(), room.height - frame_height(cx), cx);
        if !follows {
            views.pane.update(cx, |pane, cx| pane.set_room(None, cx));
        }
        let start = place.map_or_else(
            || Area {
                width: (views.width + 2.0 * PANEL_BORDER).min(room.width),
                ..Area::default()
            },
            |place| place.area.kept_in(room),
        );
        let opener = self
            .focused_panel(window, cx)
            .and_then(|id| self.floating(id))
            .map(|panel| area(panel.frame.read(cx).geometry()));
        let order = self.plugins.iter().map(|panel| panel.order).max();
        let order = order.map_or(FLOATING.len() as isize + 1, |last| last + 1);
        let frame = cx.new(|cx| {
            let content = views.pane.clone().into();
            let mut frame = FloatingPanel::new(title, content, geometry(start), cx);
            frame.set_space(self.space.clone(), cx);
            frame.set_header_controls(Some(views.header), cx);
            frame.set_tab_order(order, cx);
            frame
        });
        let subscriptions = [
            cx.subscribe_in(&frame, window, move |this, frame, event, window, cx| {
                this.plugin_event(key, frame, *event, window, cx);
            }),
            cx.subscribe(&views.pane, move |this, _, event, cx| {
                let EditorPaneEvent::Wants { height, loaded } = *event;
                this.fit_plugin(key, height, loaded, cx);
            }),
        ];
        self.floating.push(Floating {
            id: key.into(),
            frame,
            focus: views.pane.focus_handle(cx),
        });
        self.stack.push(key.into());
        self.plugins.push(PluginPanel {
            key,
            pane: views.pane,
            visible: true,
            placed: place.is_some(),
            settled: place.is_some(),
            size: (start.width, start.height),
            follows,
            opener,
            order,
            _subscriptions: subscriptions,
        });
    }

    fn plugin_event(
        &mut self,
        key: ProcessorKey,
        frame: &Entity<FloatingPanel>,
        event: FloatingPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FloatingPanelEvent::Focused => {
                select_channel_of(key, cx);
                self.raise(key, cx);
                self.focus_within(key.into(), window, cx);
            }
            FloatingPanelEvent::CloseRequested => self.close_plugin(key, window, cx),
            FloatingPanelEvent::StateChanged(_) => self.raise(key, cx),
            FloatingPanelEvent::Moved(place) => {
                if let Some(panel) = self.plugin_mut(key) {
                    panel.settled = true;
                    // Let go at a side of the room, it fills a half of it.
                    if panel.size != (place.width, place.height) {
                        self.keep_size(key, frame, cx);
                    }
                }
            }
            FloatingPanelEvent::Resized(_) => self.keep_size(key, frame, cx),
        }
    }

    /// From here on the panel keeps the size the user gave it.
    fn keep_size(
        &mut self,
        key: ProcessorKey,
        frame: &Entity<FloatingPanel>,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = self.plugin_mut(key) {
            panel.follows = false;
            let pane = panel.pane.clone();
            pane.update(cx, |pane, cx| pane.set_room(None, cx));
        }
        frame.update(cx, |_, cx| cx.notify());
    }

    /// Gives a panel the height its editor wants, and a new one its place.
    fn fit_plugin(
        &mut self,
        key: ProcessorKey,
        content: f32,
        loaded: bool,
        cx: &mut Context<Self>,
    ) {
        let room = self.desk_size.get();
        let Some(now) = self.plugin_area(key, cx) else {
            return;
        };
        let taken: Vec<_> = self
            .plugins
            .iter()
            .filter(|other| other.key != key && other.visible && other.placed)
            .filter_map(|other| self.plugin_area(other.key, cx))
            .collect();
        let Some(panel) = self.plugin_mut(key).filter(|panel| panel.follows) else {
            return;
        };
        let wanted = Area {
            height: (content + frame_height(cx)).min(room.height),
            ..now
        };
        let place = if panel.settled {
            wanted.kept_with(now, room)
        } else {
            first_place(wanted, room, panel.opener, &taken)
        };
        panel.placed = true;
        panel.settled |= loaded;
        panel.size = (place.width, place.height);
        self.move_plugin(key, place, cx);
        cx.notify();
    }

    fn move_plugin(&self, key: ProcessorKey, place: Area, cx: &mut Context<Self>) {
        if let Some(panel) = self.floating(PanelId::Plugin(key)) {
            let frame = panel.frame.clone();
            frame.update(cx, |frame, cx| frame.set_geometry(geometry(place), cx));
        }
    }

    /// The window or the browser changed size: editors may take as much
    /// height as there is now.
    pub(super) fn desk_resized(&mut self, cx: &mut Context<Self>) {
        let room = self.desk_size.get().height - frame_height(cx);
        for panel in self.plugins.iter().filter(|panel| panel.follows) {
            panel
                .pane
                .update(cx, |pane, cx| pane.set_room(Some(room), cx));
        }
    }

    pub(super) fn close_plugin(
        &mut self,
        key: ProcessorKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_focus = self.focused_panel(window, cx) == Some(key.into());
        if let (Some(area), Some(panel)) = (self.plugin_area(key, cx), self.plugin(key))
            && panel.placed
        {
            let follows = panel.follows;
            self.plugin_places
                .insert(key, PluginPlace { area, follows });
        }
        self.plugins.retain(|panel| panel.key != key);
        self.floating.retain(|panel| panel.id != key.into());
        self.stack.retain(|id| *id != key.into());
        self.release_notes(cx);
        if had_focus {
            self.focus_top(window, cx);
        }
        cx.notify();
    }

    pub(super) fn close_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys: Vec<_> = self.plugins.iter().map(|panel| panel.key).collect();
        for key in keys {
            self.close_plugin(key, window, cx);
        }
    }

    /// Closes the panels of processors that are gone, and follows new names.
    pub(super) fn follow_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys: Vec<_> = self.plugins.iter().map(|panel| panel.key).collect();
        for key in keys {
            let project = AppState::global(cx).project.read(cx).project();
            if project.processor(key).is_none() {
                self.close_plugin(key, window, cx);
                continue;
            }
            let title = match key {
                ProcessorKey::Channel(id) => project.channel(id).map(|it| it.name.clone()),
                ProcessorKey::Effect(id) => studio_panels::mixer::effect_title(id, cx),
                _ => None,
            };
            if let (Some(title), Some(panel)) = (title, self.floating(PanelId::Plugin(key))) {
                let frame = panel.frame.clone();
                frame.update(cx, |frame, cx| frame.set_title(title.into(), cx));
            }
        }
    }
}
