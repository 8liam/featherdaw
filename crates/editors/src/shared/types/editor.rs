//! View composition, state subscriptions and playhead isolation.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Bounds, ContentMask, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, WeakEntity,
    Window, canvas, div,
};
use studio_core::time::ticks_per_step;
use studio_core::{EngineCommand, PatternId, PlayMode, Tick};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent, WorkspaceEvent};
use studio_ui::theme;

use super::{
    EditorParts, Gesture, Item, Kind, Layout, Model, Preview, Properties, Settings, SharedLayout,
    ToolbarPlacement, paint_play_marker,
};
use crate::piano_roll::view::PianoView;
use crate::playlist::cache::ClipCache;
use crate::playlist::preview::{PatternPreview, PreviewCache};
use crate::playlist::ruler::RulerMode;
use crate::{piano_roll, playlist};
mod arrangement;
pub(super) mod audio_menu;
mod controls;
pub(crate) mod edits;
mod envelope;
mod pointer;
use crate::shared::{config::*, selection::Selection, viewport::Viewport};

pub(crate) struct Editor {
    pub(in crate::shared) kind: Kind,
    pub(in crate::shared) settings: Settings,
    pub(in crate::shared) model: Model,
    pub(in crate::shared) viewport: Viewport,
    pub(in crate::shared) layout: SharedLayout,
    pub(in crate::shared) selection: Selection,
    pub(in crate::shared) clipboard: Vec<Item>,
    pub(in crate::shared) previews: PreviewCache,
    pub(in crate::shared) clips: ClipCache,
    pub(in crate::shared) preview_peaks: std::collections::HashMap<
        studio_core::SampleId,
        std::sync::Arc<studio_core::WaveformPeaks>,
    >,
    pub(in crate::shared) gesture: Option<Gesture>,
    pub(in crate::shared) preview: Preview,
    /// Whether the pointer is over a resize handle, for the cursor.
    pub(in crate::shared) resize_hover: bool,
    /// Whether the pointer is over the event lane's divider, for the cursor.
    pub(in crate::shared) divider_hover: bool,
    pub(super) properties: Option<Properties>,
    pub(in crate::shared) velocity: bool,
    /// Height of the event lane, before the limit of a low panel.
    pub(in crate::shared) lane_height: f32,
    pub(crate) piano: PianoView,
    pub(in crate::shared) ruler: RulerMode,
    pub(in crate::shared) last_length: Tick,
    pub(in crate::shared) selected_row: usize,
    pub(in crate::shared) audition: Option<(u32, u8)>,
    pub(in crate::shared) arrangement: playlist::Arrangement,
    pub(super) generation: u64,
    pub(in crate::shared) focus: FocusHandle,
    surface: Entity<Surface>,
    playhead: Entity<Playhead>,
    _subscriptions: Vec<Subscription>,
}

impl Editor {
    pub(crate) fn new(kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let layout = Rc::new(Cell::new(Layout::default()));
        let (surface, playhead, subscriptions, focus) = Self::connect(window, cx);
        let settings = Settings::read(cx);
        let mut viewport = Viewport {
            scale: initial_scale(kind),
            ..Viewport::default()
        };
        if kind == Kind::PianoRoll {
            viewport.scroll_y = (f32::from(MAX_KEY - studio_core::config::DEFAULT_ROOT_KEY) - 9.0)
                * PIANO_ROW_HEIGHT;
        }
        Self {
            kind,
            settings,
            model: Model::read(kind, settings, cx),
            viewport,
            layout,
            selection: Selection::new(),
            clipboard: Vec::new(),
            previews: PreviewCache::default(),
            clips: ClipCache::default(),
            preview_peaks: Default::default(),
            gesture: None,
            preview: Preview::default(),
            resize_hover: false,
            divider_hover: false,
            properties: None,
            velocity: kind == Kind::PianoRoll,
            lane_height: VELOCITY_LANE_HEIGHT,
            piano: PianoView::default(),
            ruler: RulerMode::default(),
            last_length: ticks_per_step(),
            selected_row: 0,
            audition: None,
            arrangement: playlist::Arrangement::default(),
            generation: 0,
            focus,
            surface,
            playhead,
            _subscriptions: subscriptions,
        }
    }

    fn connect(window: &mut Window, cx: &mut Context<Self>) -> EditorParts {
        let state = AppState::global(cx);
        let project = state.project.clone();
        let workspace = state.workspace.clone();
        let engine = state.engine.clone();
        let samples = state.samples.clone();
        let owner = cx.entity().downgrade();
        let surface = cx.new(|_| Surface {
            owner: owner.clone(),
        });
        let playhead = cx.new(|cx| Playhead::new(owner, cx));
        let focus = cx.focus_handle();
        let subscriptions = vec![
            // The surface is cached and paints this view's state.
            cx.observe_self(|this, cx| this.surface.update(cx, |_, cx| cx.notify())),
            cx.subscribe(&project, |this, _, event, cx| {
                this.previews.invalidate(*event);
                this.clips.invalidate(*event);
                if this.affects_model(*event) {
                    if *event == ProjectEvent::Loaded {
                        this.generation = this.generation.wrapping_add(1);
                        this.clipboard.clear();
                        this.preview_peaks.clear();
                        this.selection.clear();
                        this.properties = None;
                        this.stop_audition(cx);
                    }
                    this.refresh_model(cx);
                } else if *event == ProjectEvent::Changed(ChangeScope::Channels) {
                    // Only a new loop length changes what the piano roll
                    // shows; a refresh would end a drag in progress.
                    let project = AppState::global(cx).project.read(cx).project();
                    if Model::lane_loop(this.kind, this.settings, project) != this.model.lane_loop {
                        this.refresh_model(cx);
                    }
                }
            }),
            cx.observe(&workspace, |this, _, cx| {
                let settings = Settings::read(cx);
                let target_changed = this.kind == Kind::PianoRoll
                    && (this.settings.pattern != settings.pattern
                        || this.settings.channel != settings.channel);
                if target_changed {
                    this.selection.clear();
                    this.properties = None;
                    this.stop_audition(cx);
                    this.settings = settings;
                    this.refresh_model(cx);
                } else if this.settings.ghost_revision != settings.ghost_revision {
                    this.settings = settings;
                    this.refresh_model(cx);
                } else if this.settings != settings {
                    this.settings = settings;
                    cx.notify();
                }
            }),
            cx.subscribe(&workspace, |this, _, event, cx| {
                if let WorkspaceEvent::RevealPianoRoll { at, key } = *event
                    && this.kind == Kind::PianoRoll
                {
                    this.reveal(at, key, cx);
                }
            }),
            cx.subscribe(&engine, |this, _, event, cx| {
                if matches!(
                    event,
                    EngineEvent::PlayheadMoved | EngineEvent::TransportChanged
                ) {
                    this.follow_playhead(cx);
                }
            }),
            cx.observe(&samples, |this, _, cx| {
                if this.kind == Kind::Playlist {
                    this.redraw(cx);
                }
            }),
            cx.on_blur(&focus, window, |this, _, cx| this.stop_audition(cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.stop_audition(cx);
                    if this.gesture.take().is_some() {
                        this.preview = Preview::default();
                        this.redraw(cx);
                    }
                }
            }),
            cx.on_release(move |this, cx| {
                if let Some((channel, key)) = this.audition.take() {
                    engine.update(cx, |engine, _| {
                        engine.send(EngineCommand::NoteOff { channel, key })
                    });
                }
            }),
        ];
        (surface, playhead, subscriptions, focus)
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The cached name and notes of `pattern`, for the picker.
    pub(crate) fn pattern_preview(
        &self,
        pattern: PatternId,
        cx: &App,
    ) -> Option<Rc<PatternPreview>> {
        let project = AppState::global(cx).project.read(cx).project();
        self.previews.pattern(project, pattern)
    }

    pub(in crate::shared) fn affects_model(&self, event: ProjectEvent) -> bool {
        match event {
            ProjectEvent::Loaded
            | ProjectEvent::Changed(
                ChangeScope::All | ChangeScope::Patterns | ChangeScope::Tempo,
            ) => true,
            ProjectEvent::Changed(ChangeScope::Pattern(pattern)) => {
                self.kind == Kind::Playlist || pattern == self.settings.pattern
            }
            // Automation edits come as playlist changes; the event lane
            // shows pattern automation on its channel targets.
            ProjectEvent::Changed(ChangeScope::Playlist) => {
                self.kind == Kind::Playlist || self.piano.lane.automation().is_some()
            }
            ProjectEvent::Changed(ChangeScope::Samples | ChangeScope::Channels) => {
                self.kind == Kind::Playlist
            }
            _ => false,
        }
    }

    pub(in crate::shared) fn refresh_model(&mut self, cx: &mut Context<Self>) {
        self.model = Model::read(self.kind, self.settings, cx);
        let valid: Selection = self.model.items.iter().map(|item| item.id()).collect();
        self.selection.retain(|id| valid.contains(id));
        self.selected_row = self
            .selected_row
            .min(self.model.row_count().saturating_sub(1));
        self.gesture = None;
        self.preview = Preview::default();
        self.viewport.scroll_y = self
            .viewport
            .scroll_y
            .min(self.model.max_scroll(self.layout.get()));
        self.redraw(cx);
    }

    pub(in crate::shared) fn redraw(&self, cx: &mut Context<Self>) {
        cx.notify();
    }

    pub(in crate::shared) fn send(command: EngineCommand, cx: &mut App) {
        AppState::global(cx)
            .engine
            .clone()
            .update(cx, |engine, _| engine.send(command));
    }

    pub(in crate::shared) fn stop_audition(&mut self, cx: &mut App) {
        if let Some((channel, key)) = self.audition.take() {
            Self::send(EngineCommand::NoteOff { channel, key }, cx);
        }
    }

    /// Scrolls so `at` sits near the left edge and `key`'s row is centered.
    pub(in crate::shared) fn reveal(&mut self, at: Tick, key: Option<u8>, cx: &mut Context<Self>) {
        let layout = self.layout.get();
        let width = f64::from(layout.width());
        self.viewport.left =
            (at.0 as f64 - width * PLAYHEAD_FOLLOW_INSET / self.viewport.scale).max(0.0);
        if let Some(key) = key {
            let height = match f32::from(layout.grid().size.height) {
                height if height > 0.0 => height,
                _ => REVEAL_FALLBACK_ROWS * PIANO_ROW_HEIGHT,
            };
            let row = f32::from(MAX_KEY.saturating_sub(key)) * PIANO_ROW_HEIGHT;
            let centered = row + PIANO_ROW_HEIGHT / 2.0 - height / 2.0;
            let max = (f32::from(MAX_KEY) + 1.0) * PIANO_ROW_HEIGHT - height;
            self.viewport.scroll_y = centered.clamp(0.0, max.max(0.0));
        }
        self.redraw(cx);
    }

    fn follow_playhead(&mut self, cx: &mut Context<Self>) {
        let Some(tick) = self.playhead_tick(cx, true) else {
            return;
        };
        let width = f64::from(self.layout.get().width());
        let x = f64::from(self.viewport.x(tick));
        if width > 0.0 && self.gesture.is_none() && (x < 0.0 || x >= width * PLAYHEAD_FOLLOW_EDGE) {
            self.viewport.left =
                (tick.0 as f64 - width * PLAYHEAD_FOLLOW_INSET / self.viewport.scale).max(0.0);
            self.redraw(cx);
        }
    }

    fn playhead_tick(&self, cx: &App, require_playing: bool) -> Option<Tick> {
        let state = AppState::global(cx).engine.read(cx).state();
        let mode = match self.kind {
            Kind::PianoRoll => PlayMode::Pattern,
            Kind::Playlist => PlayMode::Song,
        };
        (state.mode == mode && (!require_playing || state.playing)).then_some(state.playhead)
    }

    /// The pixel column of the playhead, right of the grid's left edge, while
    /// it is in view.
    fn playhead_column(&self, cx: &App) -> Option<f32> {
        let x = self.viewport.x(self.playhead_tick(cx, false)?);
        (x >= 0.0 && x < self.layout.get().width()).then_some(x.floor())
    }

    pub(in crate::shared) fn current_playhead(&self, cx: &App) -> Tick {
        self.playhead_tick(cx, false).unwrap_or(Tick::ZERO)
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let key_context = match self.kind {
            Kind::Playlist => playlist::actions::editor_context(self.settings.typing_piano),
            Kind::PianoRoll => piano_roll::actions::editor_context(self.settings.typing_piano),
        };
        let title = match self.kind {
            Kind::Playlist => PLAYLIST_TITLE,
            Kind::PianoRoll => PIANO_TITLE,
        };
        let element = div()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .key_context(key_context)
            .track_focus(&self.focus)
            .bg(match self.kind {
                Kind::Playlist => colors.background,
                // The margins read as part of the panel around the notes.
                Kind::PianoRoll => colors.panel,
            })
            .text_color(colors.text)
            .when(TOOLBAR_PLACEMENT == ToolbarPlacement::InEditor, |this| {
                this.child(self.toolbar(cx))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(
                        self.kind == Kind::Playlist && self.arrangement.picker_open,
                        |this| {
                            this.child(playlist::pattern_picker::picker(
                                cx.entity().downgrade(),
                                self.arrangement.place,
                                window,
                                cx,
                            ))
                        },
                    )
                    .child(self.render_timeline(window, cx)),
            )
            .children(self.render_menu());
        let element = match self.kind {
            Kind::Playlist => {
                playlist::clip_properties::listen(playlist::actions::listen(element, cx), cx)
            }
            Kind::PianoRoll => piano_roll::actions::listen(element, cx),
        };
        element
            .id("editor")
            .role(gpui::Role::Group)
            .aria_label(title)
    }
}

pub(super) struct Surface {
    owner: WeakEntity<Editor>,
}

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let owner = self.owner.clone();
        canvas(
            move |bounds, _, cx| {
                let started = std::time::Instant::now();
                if let Some(owner) = owner.upgrade() {
                    let editor = owner.read(cx);
                    let sizes = theme(cx).sizes;
                    let header = match editor.kind { Kind::Playlist => sizes.track_header_width, Kind::PianoRoll => sizes.piano_key_width };
                    let lane = editor.velocity.then_some(editor.lane_height);
                    editor.layout.set(Layout::new(editor.kind, bounds, header, sizes.ruler_height, lane));
                }
                (owner, started.elapsed())
            },
            |_, (owner, prepaint), window, cx| {
                let _ = owner.update(cx, |editor, cx| {
                    let started = std::time::Instant::now();
                    editor.viewport.scroll_y = editor.viewport.scroll_y.min(editor.model.max_scroll(editor.layout.get()));
                    editor.paint(window, cx);
                    tracing::debug!(editor = ?editor.kind, items = editor.model.items.len(), rows = editor.model.row_count(), paint_us = started.elapsed().as_micros() as u64, prepaint_us = prepaint.as_micros() as u64, "editor canvas");
                });
            },
        ).size_full()
    }
}

pub(super) struct Playhead {
    owner: WeakEntity<Editor>,
    /// The pixel column drawn last, if the playhead was in view.
    drawn: Rc<Cell<Option<f32>>>,
    _events: Subscription,
}

impl Playhead {
    fn new(owner: WeakEntity<Editor>, cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        let events = cx.subscribe(&engine, |this, _, event, cx| {
            if matches!(
                event,
                EngineEvent::PlayheadMoved | EngineEvent::TransportChanged
            ) {
                let column = this
                    .owner
                    .upgrade()
                    .and_then(|owner| owner.read(cx).playhead_column(cx));
                if column != this.drawn.get() {
                    cx.notify();
                }
            }
        });
        Self {
            owner,
            drawn: Rc::default(),
            _events: events,
        }
    }
}

impl Render for Playhead {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let owner = self.owner.clone();
        let drawn = self.drawn.clone();
        canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                if let Some(owner) = owner.upgrade() {
                    let editor = owner.read(cx);
                    let column = editor.playhead_column(cx);
                    drawn.set(column);
                    if let Some(x) = column {
                        let layout = editor.layout.get();
                        let color = theme(cx).colors.playhead;
                        let grid = layout.grid();
                        let ruler = layout.ruler_bounds();
                        // The line starts at the ruler, so it crosses the marker lane.
                        let track = Bounds::from_corners(ruler.bottom_left(), grid.bottom_right());
                        match editor.kind {
                            Kind::Playlist => playlist::playhead::paint(track, x, color, window),
                            Kind::PianoRoll => piano_roll::playhead::paint(track, x, color, window),
                        }
                        window.with_content_mask(Some(ContentMask { bounds: ruler }), |window| {
                            paint_play_marker(ruler, x, color, window);
                        });
                    }
                }
            },
        )
        .size_full()
    }
}

impl Editor {
    pub(in crate::shared) fn layers(&self) -> impl IntoElement {
        div()
            .absolute()
            .size_full()
            .child(
                self.surface
                    .clone()
                    .cached(StyleRefinement::default().size_full()),
            )
            .child(
                div()
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0()
                    .child(self.playhead.clone()),
            )
    }
}

/// Starting zoom of a new editor, in pixels per tick.
fn initial_scale(kind: Kind) -> f64 {
    match kind {
        Kind::Playlist => PLAYLIST_INITIAL_SCALE,
        Kind::PianoRoll => PIANO_INITIAL_SCALE,
    }
}

#[cfg(test)]
mod arrangement_tests;
#[cfg(test)]
mod bench;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod tests;
