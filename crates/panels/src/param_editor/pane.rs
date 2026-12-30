//! The editor as the content of a floating panel, and its title bar controls.

use gpui::{
    AnyElement, AnyView, App, AppContext as _, AvailableSpace, Bounds, Context, Entity,
    EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, canvas, div, px, size,
};
use studio_core::ProcessorKey;
use studio_state::AppState;

use super::compare::Slot;
use super::config::*;
use super::types::ParamEditor;

/// The views of one editor panel.
pub struct EditorPanel {
    /// What the panel holds.
    pub pane: Entity<EditorPane>,
    /// Its title bar controls, for `FloatingPanel::set_header_controls`.
    pub header: AnyView,
    /// Width of the editor's page and the space around it.
    pub width: f32,
}

/// Emitted by [`EditorPane`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditorPaneEvent {
    /// The height that shows the whole editor, at most the room it was given.
    Wants {
        /// In pixels.
        height: f32,
        /// False while the plugin loads: the editor is about to grow.
        loaded: bool,
    },
}

/// Lays a [`ParamEditor`] out in a floating panel. While the panel follows
/// the editor's height it reports that height; once the user has sized the
/// panel, the editor takes what there is and scrolls.
pub struct EditorPane {
    editor: Entity<ParamEditor>,
    focus: FocusHandle,
    /// Below this width the content scrolls sideways.
    width: f32,
    /// The most height the panel may take while it follows the editor.
    room: Option<f32>,
    /// The height last reported.
    wanted: (f32, bool),
}

impl EventEmitter<EditorPaneEvent> for EditorPane {}

impl Focusable for EditorPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EditorPane {
    /// Follows the editor's height up to `room`, or stops with `None`.
    pub fn set_room(&mut self, room: Option<f32>, cx: &mut Context<Self>) {
        if self.room != room {
            self.room = room;
            self.wanted = (0.0, false);
            cx.notify();
        }
    }

    /// The editor this shows.
    pub fn editor(&self) -> &Entity<ParamEditor> {
        &self.editor
    }

    /// Reports `height` once the frame is drawn.
    fn report(&mut self, height: f32, cx: &mut Context<Self>) {
        let key = self.editor.read(cx).key;
        let host = AppState::global(cx).engine.read(cx).processors();
        let loaded = host.controller(key).is_some() || host.error(key).is_some();
        if (self.wanted.0 - height).abs() <= FIT_SLACK && self.wanted.1 == loaded {
            return;
        }
        self.wanted = (height, loaded);
        let pane = cx.entity();
        let wants = EditorPaneEvent::Wants { height, loaded };
        cx.defer(move |cx| pane.update(cx, |_, cx| cx.emit(wants)));
    }

    /// The editor laid out in `bounds`, ready to paint.
    fn lay_out(
        pane: &WeakEntity<Self>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let pane = pane.upgrade()?;
        let this = pane.read(cx);
        let (editor, room) = (this.editor.clone(), this.room);
        let width = bounds.size.width.max(px(this.width));
        let height = room.map_or(bounds.size.height, px);
        editor.update(cx, |editor, _| {
            editor.room = Some(f32::from(height) - 2.0 * DIALOG_INSET);
        });
        let page = || {
            div()
                .w(width)
                .p(px(DIALOG_INSET))
                .child(editor.clone())
                .into_any_element()
        };
        if room.is_some() {
            let mut page = page();
            let space = size(AvailableSpace::Definite(width), AvailableSpace::MaxContent);
            let whole = page.layout_as_root(space, window, cx).height;
            pane.update(cx, |pane, cx| pane.report(f32::from(whole.min(height)), cx));
            if whole <= bounds.size.height + px(FIT_SLACK) && width <= bounds.size.width {
                page.prepaint_at(bounds.origin, window, cx);
                return Some(page);
            }
        }
        let mut scroll = div()
            .id(PANE_ID)
            .w(bounds.size.width)
            .h(bounds.size.height)
            .overflow_scroll()
            .child(page())
            .into_any_element();
        let space = bounds.size.map(AvailableSpace::Definite);
        scroll.prepaint_as_root(bounds.origin, space, window, cx);
        Some(scroll)
    }
}

impl Render for EditorPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = cx.weak_entity();
        div()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .child(
                canvas(
                    move |bounds, window, cx| Self::lay_out(&pane, bounds, window, cx),
                    |_, page, window, cx| {
                        if let Some(mut page) = page {
                            page.paint(window, cx);
                        }
                    },
                )
                .size_full(),
            )
    }
}

/// What the title bar controls show, to draw them again only when it changes.
#[derive(PartialEq)]
struct Shown {
    preset: String,
    browser: bool,
    slot: Slot,
    window: Option<bool>,
}

/// The preset, compare and window controls of an editor in the title bar.
struct EditorHeader {
    editor: Entity<ParamEditor>,
    shown: Option<Shown>,
    _subscriptions: [Subscription; 2],
}

impl EditorHeader {
    fn new(editor: &Entity<ParamEditor>, cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        Self {
            editor: editor.clone(),
            shown: None,
            _subscriptions: [
                // The editor repaints often while it shows live audio.
                cx.observe(editor, |this, _, cx| this.follow(cx)),
                cx.observe(&engine, |this, _, cx| this.follow(cx)),
            ],
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }

    fn shown(&self, cx: &App) -> Option<Shown> {
        let editor = self.editor.read(cx);
        let app = AppState::global(cx);
        let config = app.project.read(cx).project().processor(editor.key)?;
        Some(Shown {
            preset: editor.preset_label(config),
            browser: editor.browser.is_some(),
            slot: editor.ab.active,
            window: editor.window_state(cx),
        })
    }
}

impl Render for EditorHeader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shown = self.shown(cx);
        let key = self.editor.read(cx).key;
        let config = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(key)
            .cloned();
        let controls = config.map(|config| {
            self.editor.update(cx, |editor, cx| {
                let window = editor.window_state(cx);
                editor.bar_controls(&config, window, cx)
            })
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(BAR_PADDING))
            .children(controls.into_iter().flatten())
    }
}

impl ParamEditor {
    /// Asks the workspace to open the editor of `key` as a panel, or to
    /// bring it to the front.
    pub fn open(key: ProcessorKey, title: impl Into<SharedString>, cx: &mut App) {
        let title = title.into();
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| state.open_plugin_editor(key, title, cx));
    }

    /// The views of a panel with the editor of `key`, at most `room` high.
    pub fn panel(key: ProcessorKey, title: SharedString, room: f32, cx: &mut App) -> EditorPanel {
        let processor = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(key)
            .map(|config| config.processor.clone());
        let width = Self::dialog_width(processor.as_ref().map(|processor| processor.as_str()));
        let editor = cx.new(|cx| Self {
            title,
            // Set before the first layout reads it; it also moves the bar
            // out of the page.
            room: Some(room),
            ..Self::new(key, cx)
        });
        EditorPanel {
            pane: cx.new(|cx| EditorPane {
                editor: editor.clone(),
                focus: cx.focus_handle(),
                width: width * PAGE_SQUEEZE,
                room: Some(room),
                wanted: (0.0, false),
            }),
            header: cx.new(|cx| EditorHeader::new(&editor, cx)).into(),
            width,
        }
    }

    /// Whether the plugin's own window is open, or `None` without one.
    pub(super) fn window_state(&self, cx: &App) -> Option<bool> {
        let controller = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)?;
        controller.has_editor().then(|| controller.editor_open())
    }
}
