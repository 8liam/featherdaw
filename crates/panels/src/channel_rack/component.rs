//! Channel rack view.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher as _, Hasher as _};
use std::rc::Rc;
use studio_ui::TooltipExt as _;

use gpui::component::Sizable as _;
use gpui::component::button::ButtonVariants as _;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::scroll::{Scrollbar, ScrollbarMode};
use gpui::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
    canvas, div, px,
};
use studio_core::config::DEFAULT_PATTERN_STEPS;
use studio_core::rack::StepTransform;
use studio_core::{Edit, EngineCommand, PatternField, PatternLength};
use studio_plugin::ProcessorKind;
use studio_state::{AppState, ChangeScope, DraggedSample, EngineEvent, ProjectEvent};
use studio_ui::{FlGlyph, FlIcon, theme};

use super::actions::RackCommand;
use super::channel_row::{SampleTarget, assign_sample, row_channel};
use super::config::*;
use super::step_grid::pattern_steps;
use super::types::{ChannelRack, apply};
use crate::plugin_menu::{OnPick, add_processors};

#[path = "channel_edits.rs"]
mod channel_edits;
#[path = "filter_groups.rs"]
mod filter_groups;
pub(super) use filter_groups::filter_choices;
#[path = "step_edits.rs"]
mod step_edits;

impl ChannelRack {
    /// Creates the view.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let workspace = app.workspace.clone();
        let engine = app.engine.clone();
        let state = workspace.read(cx);
        let selection = (state.current_pattern, state.selected_channels.clone());
        let subscriptions = vec![
            cx.subscribe(&project, |this, _, event, cx| {
                match event {
                    ProjectEvent::Loaded => {
                        this.stop_preview(cx);
                        this.gesture = None;
                        this.rename = None;
                        this.solo = None;
                        this.group_rename = None;
                    }
                    ProjectEvent::Changed(ChangeScope::Pattern(id)) if *id == this.selection.0 => {}
                    ProjectEvent::Changed(
                        ChangeScope::Channels | ChangeScope::Patterns | ChangeScope::All,
                    ) => {}
                    _ => return,
                }
                this.drop_empty_filter(cx);
                this.grid_revision = this.grid_revision.wrapping_add(1);
                cx.notify();
            }),
            cx.observe(&workspace, |this, state, cx| {
                let state = state.read(cx);
                let changed = this.selection.0 != state.current_pattern;
                if changed || this.selection.1 != state.selected_channels {
                    if changed {
                        this.gesture = None;
                        this.grid_revision = this.grid_revision.wrapping_add(1);
                    }
                    this.selection = (state.current_pattern, state.selected_channels.clone());
                    cx.notify();
                }
            }),
            cx.subscribe(&engine, |_, _, event, cx| {
                if matches!(event, EngineEvent::CrashesChanged) {
                    cx.notify();
                }
            }),
            // The mouse up that ends a Ctrl+click preview never comes once
            // the window is in the background.
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.stop_preview(cx);
                }
            }),
            cx.on_release(move |this, cx| {
                if let Some((channel, key)) = this.preview.take() {
                    engine.update(cx, |engine, _| {
                        engine.send(EngineCommand::NoteOff { channel, key })
                    });
                }
            }),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            selection,
            gesture: None,
            rename: None,
            views: Default::default(),
            grid_revision: 0,
            step_cursor: None,
            reveal: Default::default(),
            steps_scroll: Default::default(),
            clipboard: Vec::new(),
            solo: None,
            graph: Default::default(),
            graph_lane: None,
            preview: None,
            last_color: None,
            filter: None,
            group_rename: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn command(
        &mut self,
        command: &RackCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match *command {
            RackCommand::Mute(index) => self.mute_index(index, cx),
            RackCommand::Solo(index) => self.solo_index(index, cx),
            RackCommand::Select(delta) => {
                self.select_adjacent(delta, cx);
                self.reveal.request();
            }
            RackCommand::Move(delta) => self.move_channels(delta, cx),
            RackCommand::Clone => self.clone_channels(cx),
            RackCommand::Delete => self.delete_channels(cx),
            RackCommand::Route => self.route_channels(cx),
            RackCommand::Copy => self.copy_steps(false, cx),
            RackCommand::Cut => self.copy_steps(true, cx),
            RackCommand::Paste => self.paste_steps(cx),
            RackCommand::Shift(delta) => self.shift_steps(delta, cx),
            RackCommand::Fill { every, offset } => self.fill_selected(every, offset, cx),
            RackCommand::ToggleGraph => self.toggle_graph(cx),
            RackCommand::StepCursor(delta) => self.move_step_cursor(delta, cx),
            RackCommand::ToggleStep => self.toggle_step(window, cx),
            RackCommand::LeaveSteps => self.leave_steps(cx),
            RackCommand::CycleFilter(delta) => self.cycle_filter(delta, cx),
            RackCommand::AutoLength => self.toggle_auto_length(cx),
            RackCommand::Reverse => self.transform_selected(StepTransform::Reverse, cx),
            RackCommand::Randomize => {
                let transform = StepTransform::Randomize {
                    seed: RandomState::new().build_hasher().finish(),
                    density: RANDOM_STEP_DENSITY,
                    velocity: STEP_VELOCITY,
                };
                self.transform_selected(transform, cx);
            }
        }
    }

    /// Steps in the current pattern.
    pub(super) fn steps(&self, cx: &App) -> u32 {
        let project = AppState::global(cx).project.read(cx).project();
        project
            .pattern(self.selection.0)
            .map_or(DEFAULT_PATTERN_STEPS, |pattern| {
                pattern_steps(pattern, project.time_signature)
            })
    }

    /// Scrolls the steps sideways for a wheel at `x` over the controls, which
    /// do not scroll that way themselves. Returns whether they moved.
    fn scroll_steps(&self, x: Pixels, delta: Point<Pixels>) -> bool {
        if x >= self.steps_scroll.bounds().left() || delta.x.abs() <= delta.y.abs() {
            return false;
        }
        let mut offset = self.steps_scroll.offset();
        let x = (offset.x + delta.x)
            .max(-self.steps_scroll.max_offset().x)
            .min(px(0.0));
        let moved = x != offset.x;
        offset.x = x;
        self.steps_scroll.set_offset(offset);
        moved
    }

    /// Whether the current pattern's length follows its notes.
    pub(super) fn auto_length(&self, cx: &App) -> bool {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .pattern(self.selection.0)
            .is_some_and(|pattern| pattern.length == PatternLength::Auto)
    }

    /// FL's Auto pattern length: the end of the last note rounded up to a
    /// bar. Off keeps the length the pattern has now.
    pub(super) fn toggle_auto_length(&mut self, cx: &mut Context<Self>) {
        let length = if self.auto_length(cx) {
            PatternLength::Steps(self.steps(cx))
        } else {
            PatternLength::Auto
        };
        apply(
            Edit::SetPattern {
                id: self.selection.0,
                field: PatternField::Length(length),
            },
            cx,
        );
    }

    pub(super) fn change_length(&mut self, delta: i32, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(pattern) = project.pattern(self.selection.0) else {
            return;
        };
        let current = pattern_steps(pattern, project.time_signature);
        let new = current.saturating_add_signed(delta).max(1);
        if new != current {
            apply(
                Edit::SetPattern {
                    id: pattern.id,
                    field: PatternField::Length(PatternLength::Steps(new)),
                },
                cx,
            );
        }
    }
}

impl Focusable for ChannelRack {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ChannelRack {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let colors = palette.colors;
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let steps = self.steps(cx);
        let channels: Vec<_> = project.channels.iter().map(row_channel).collect();
        let engine = app.engine.clone();
        self.views
            .retain(|id, _| channels.iter().any(|channel| channel.id == *id));
        let filter = self.filter.clone();
        let rows = channels
            .into_iter()
            .enumerate()
            .filter(|(_, channel)| {
                filter
                    .as_ref()
                    .is_none_or(|filter| filter.shows(channel.group.as_deref()))
            })
            .map(|(index, channel)| self.render_channel(channel, index, steps, &engine, cx))
            .collect::<Vec<_>>();
        let tool = palette.sizes.title_tool;
        let footer = div()
            .relative()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .flex()
            .items_center()
            // Centers the "+" under the names.
            .pl(px(NAME_LEFT) + (px(NAME_WIDTH) - tool) / 2.0)
            .bg(colors.panel_header)
            .child(add_menu(cx.weak_entity(), tool))
            .child(
                div()
                    .absolute()
                    .left(px(STEPS_LEFT))
                    .right(px(STEPS_RIGHT))
                    .bottom_0()
                    .h(px(SCROLLBAR_WIDTH))
                    .child(styled_bar(Scrollbar::horizontal(&self.steps_scroll))),
            );
        let mouse_rack = cx.weak_entity();

        div()
            .id("channel-rack")
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(PANEL_LABEL)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::command))
            .on_drop(cx.listener(|this, sample: &DraggedSample, window, cx| {
                window.focus(&this.focus_handle, cx);
                assign_sample(
                    SampleTarget::NewChannel { mixer_track: None },
                    sample.path.clone(),
                    sample.name.clone(),
                    cx,
                );
                cx.stop_propagation();
            }))
            .on_scroll(cx.listener(move |this, event: &gpui::ScrollEvent, _, cx| {
                let offset = event.delta.pixel_delta(palette.sizes.channel_row_height);
                if event.modifiers.shift {
                    let delta = if offset.y == px(0.0) {
                        offset.x
                    } else {
                        offset.y
                    };
                    // FL: Shift+wheel over the rack moves the selected channels.
                    if delta != px(0.0) {
                        this.move_channels(if delta > px(0.0) { -1 } else { 1 }, cx);
                        cx.stop_propagation();
                    }
                } else if this.scroll_steps(event.position.x, offset) {
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(colors.panel)
            .text_color(colors.text)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("rack-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(self.reveal.scroll())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .w_full()
                                    .pt(px(LIST_PADDING))
                                    .children(rows),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(px(SCROLLBAR_EDGE))
                            .w(px(SCROLLBAR_WIDTH))
                            .child(styled_bar(Scrollbar::vertical(self.reveal.scroll()))),
                    ),
            )
            .child(footer)
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        Self::track_step_release(&mouse_rack, window);
                    },
                )
                .absolute()
                .size_0(),
            )
    }
}

/// A bar that shows as long as there is something to scroll to, as long as
/// the element around it.
fn styled_bar(bar: Scrollbar) -> Scrollbar {
    let thumb = |style: gpui::component::scroll::ScrollbarThumbStyle| {
        style
            .width(px(SCROLLBAR_THUMB))
            .inset(px(SCROLLBAR_INSET))
            .radius(px(SCROLLBAR_THUMB / 2.0))
    };
    bar.viewport_from_layout()
        .mode(ScrollbarMode::Always)
        .styles(|styles| {
            styles
                .track(|track| track.width(px(SCROLLBAR_WIDTH)))
                .thumb(thumb)
                .thumb_hover(thumb)
                .thumb_active(thumb)
        })
}

/// The "+" button: a sampler or any registered instrument.
fn add_menu(rack: WeakEntity<ChannelRack>, size: Pixels) -> impl IntoElement {
    studio_ui::button("add-channel")
        .ghost()
        .xsmall()
        .size(size)
        .child(FlGlyph::new(FlIcon::Add).size(px(TOOL_GLYPH_SIZE)))
        .tip(ADD_CHANNEL)
        .dropdown_menu(move |menu, window, cx| {
            let sampler = rack.clone();
            let layer = rack.clone();
            let menu = menu
                .item(
                    PopupMenuItem::new(ADD_MENU_SAMPLER).on_click(move |_, window, cx| {
                        let _ = sampler.update(cx, |this, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.add_channel(cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new(ADD_MENU_LAYER).on_click(move |_, window, cx| {
                        let _ = layer.update(cx, |this, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.add_layer(cx);
                        });
                    }),
                );
            let registry = AppState::global(cx)
                .engine
                .read(cx)
                .processors()
                .registry()
                .clone();
            let rack = rack.clone();
            let on_pick: OnPick = Rc::new(move |id, name, window, cx| {
                let _ = rack.update(cx, |this, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.add_instrument(id, &name, cx);
                });
            });
            add_processors(
                menu,
                &registry,
                ProcessorKind::Instrument,
                on_pick,
                window,
                cx,
            )
        })
}

#[cfg(all(test, debug_assertions))]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "bench.rs"]
mod bench;
