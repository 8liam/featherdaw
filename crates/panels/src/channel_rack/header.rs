//! Channel rack controls for the floating panel title bar.

use gpui::component::button::ButtonVariants as _;
use gpui::component::input::Input;
use gpui::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div,
    prelude::FluentBuilder as _, px,
};
use studio_core::{Edit, SWING_MAX};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, Knob, KnobSize, Lcd, LcdSize, theme};

use super::actions::RackCommand;
use super::channel_menu::{fill_label, group_items};
use super::component::filter_choices;
use super::config::*;
use super::types::{ChannelRack, GraphTarget, GraphView, RackFilter, apply, batch};

/// Menu arrow, display filter and pattern length, shown in the panel title bar.
pub struct ChannelRackHeader {
    rack: WeakEntity<ChannelRack>,
    _subscriptions: [Subscription; 2],
}

impl ChannelRackHeader {
    /// Header controls that follow `rack` and the project's swing.
    pub fn new(rack: &Entity<ChannelRack>, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            rack: rack.downgrade(),
            _subscriptions: [
                cx.observe(rack, |_, _, cx| cx.notify()),
                cx.subscribe(&project, |_, _, event, cx| {
                    if matches!(
                        event,
                        ProjectEvent::Loaded
                            | ProjectEvent::Changed(
                                ChangeScope::Patterns | ChangeScope::Channels | ChangeScope::All,
                            )
                    ) {
                        cx.notify();
                    }
                }),
            ],
        }
    }
}

impl ChannelRack {
    /// The title bar controls for `rack`, for `FloatingPanel::set_header_controls`.
    pub fn header_controls(rack: &Entity<Self>, cx: &mut App) -> AnyView {
        cx.new(|cx| ChannelRackHeader::new(rack, cx)).into()
    }
}

impl Render for ChannelRackHeader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let (steps, auto, graph, filter) = self
            .rack
            .upgrade()
            .map(|rack| {
                let rack = rack.read(cx);
                (
                    rack.steps(cx),
                    rack.auto_length(cx),
                    rack.graph,
                    rack.filter.clone(),
                )
            })
            .unwrap_or_default();
        let choices = filter_choices(cx);
        let renaming = self.rack.upgrade().and_then(|rack| {
            let (_, input, _) = rack.read(cx).group_rename.as_ref()?;
            Some(input.clone())
        });
        let swing = AppState::global(cx).project.read(cx).project().swing;
        let drag = self.rack.clone();
        let step = self.rack.clone();
        div()
            .id("rack-header")
            .flex()
            .items_center()
            .gap(px(HEADER_GAP))
            // FL: Shift+wheel on the rack title bar changes the pattern.
            .on_scroll(|event: &gpui::ScrollEvent, _, cx| {
                if !event.modifiers.shift {
                    return;
                }
                let offset = event.delta.pixel_delta(px(HEADER_BUTTON_SIZE));
                let delta = if offset.y == px(0.0) {
                    offset.x
                } else {
                    offset.y
                };
                if delta == px(0.0) {
                    return;
                }
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |state, cx| {
                    if delta > px(0.0) {
                        state.prev_pattern(cx);
                    } else {
                        state.next_pattern(cx);
                    }
                });
                cx.stop_propagation();
            })
            .child(options_menu(self.rack.clone(), auto, colors.text))
            .child(match renaming {
                Some(input) => div()
                    .w(px(GROUP_NAME_WIDTH))
                    .child(Input::new(&input).xsmall())
                    .into_any_element(),
                None => filter_menu(self.rack.clone(), filter, choices).into_any_element(),
            })
            .child(swing_knob(swing))
            .child(
                Lcd::new("pattern-steps", steps.to_string().into())
                    .size(LcdSize::Compact)
                    .min_chars(LENGTH_CHARS)
                    .tip(if auto {
                        PATTERN_LENGTH_AUTO
                    } else {
                        PATTERN_LENGTH
                    })
                    .on_drag(move |delta, _, cx| {
                        let _ = drag.update(cx, |this, cx| this.change_length(delta, cx));
                    })
                    .on_step(move |delta, _, cx| {
                        let _ = step.update(cx, |this, cx| this.change_length(delta, cx));
                    }),
            )
            .child(graph_toggle(self.rack.clone(), graph, colors))
            .when(graph.visible, |header| {
                header.child(graph_target(self.rack.clone(), graph.target))
            })
    }
}

/// FL's display filter: All, Unsorted or one channel group.
fn filter_menu(
    rack: WeakEntity<ChannelRack>,
    current: Option<RackFilter>,
    choices: Vec<Option<RackFilter>>,
) -> impl IntoElement {
    let label: SharedString = match &current {
        None => FILTER_ALL.into(),
        Some(RackFilter::Unsorted) => FILTER_UNSORTED.into(),
        Some(RackFilter::Group(name)) => name.clone(),
    };
    studio_ui::button("rack-filter")
        .ghost()
        .xsmall()
        .h(px(HEADER_BUTTON_SIZE))
        .label(label)
        .dropdown_caret(true)
        .tip(DISPLAY_FILTER)
        .dropdown_menu(move |menu, _, _| {
            let menu =
                choices.iter().cloned().fold(menu, |menu, choice| {
                    let label: SharedString = match &choice {
                        None => FILTER_ALL.into(),
                        Some(RackFilter::Unsorted) => FILTER_UNSORTED.into(),
                        Some(RackFilter::Group(name)) => name.clone(),
                    };
                    let checked = choice == current;
                    let rack = rack.clone();
                    menu.item(PopupMenuItem::new(label).checked(checked).on_click(
                        move |_, _, cx| {
                            let choice = choice.clone();
                            let _ = rack.update(cx, |this, cx| this.set_filter(choice, cx));
                        },
                    ))
                });
            match &current {
                Some(RackFilter::Group(group)) => {
                    group_items(menu.separator(), rack.clone(), group.clone())
                }
                _ => menu,
            }
        })
}

/// The global swing knob. It commits on release as one undo step.
fn swing_knob(swing: f32) -> Knob {
    Knob::new("rack-swing", swing.clamp(0.0, SWING_MAX) / SWING_MAX)
        .size(KnobSize::Compact)
        .label(SWING.into())
        .value_text(|normalized| format!("{:.0}%", normalized * PERCENT).into())
        .default_value(0.0)
        .on_commit(|normalized, _, cx| {
            let swing = (normalized * SWING_MAX).clamp(0.0, SWING_MAX);
            if AppState::global(cx).project.read(cx).project().swing != swing {
                apply(batch(SET_SWING, vec![Edit::SetSwing { swing }]), cx);
            }
        })
}

/// Shows or hides the graph editor; lit while it is shown.
fn graph_toggle(
    rack: WeakEntity<ChannelRack>,
    graph: GraphView,
    colors: studio_ui::ThemeColors,
) -> impl IntoElement {
    let color = if graph.visible {
        colors.accent
    } else {
        colors.text
    };
    studio_ui::button("rack-graph-toggle")
        .ghost()
        .xsmall()
        .size(px(HEADER_BUTTON_SIZE))
        .selected(graph.visible)
        .action_tip(
            GRAPH_TOGGLE,
            Some(std::rc::Rc::new(RackCommand::ToggleGraph)),
        )
        .child(
            FlGlyph::new(FlIcon::GraphEditor)
                .size(px(HEADER_GLYPH_SIZE))
                .color(color),
        )
        .on_click(move |_, _, cx| {
            let _ = rack.update(cx, |this, cx| this.toggle_graph(cx));
        })
}

/// Picks the value the graph editor edits.
fn graph_target(rack: WeakEntity<ChannelRack>, current: GraphTarget) -> impl IntoElement {
    studio_ui::button("rack-graph-target")
        .ghost()
        .xsmall()
        .h(px(HEADER_BUTTON_SIZE))
        .label(current.label())
        .dropdown_caret(true)
        .tip(GRAPH_TARGET)
        .dropdown_menu(move |menu, _, _| {
            GraphTarget::ALL.into_iter().fold(menu, |menu, target| {
                let rack = rack.clone();
                menu.item(
                    PopupMenuItem::new(target.label())
                        .checked(target == current)
                        .on_click(move |_, _, cx| {
                            let _ = rack.update(cx, |this, cx| this.set_graph_target(target, cx));
                        }),
                )
            })
        })
}

/// The menu arrow: channel options built from the rack commands.
fn options_menu(
    rack: WeakEntity<ChannelRack>,
    auto_length: bool,
    color: gpui::Hsla,
) -> impl IntoElement {
    let glyph = FlGlyph::new(FlIcon::ChannelOptions)
        .size(px(HEADER_GLYPH_SIZE))
        .color(color);
    studio_ui::button("rack-options")
        .ghost()
        .xsmall()
        .size(px(HEADER_BUTTON_SIZE))
        .tip(CHANNEL_OPTIONS)
        .child(glyph)
        .dropdown_menu(move |menu, _, _| {
            let sampler = rack.clone();
            let menu = menu
                .item(
                    PopupMenuItem::new(MENU_ADD_SAMPLER).on_click(move |_, _, cx| {
                        let _ = sampler.update(cx, |this, cx| this.add_channel(cx));
                    }),
                )
                .separator();
            let menu = [
                (MENU_CLONE, RackCommand::Clone),
                (MENU_DELETE, RackCommand::Delete),
                (MENU_MOVE_UP, RackCommand::Move(-1)),
                (MENU_MOVE_DOWN, RackCommand::Move(1)),
                (MENU_ROUTE, RackCommand::Route),
            ]
            .into_iter()
            .fold(menu, |menu, item| command_item(menu, &rack, item));
            let menu = [
                (MENU_COPY, RackCommand::Copy),
                (MENU_CUT, RackCommand::Cut),
                (MENU_PASTE, RackCommand::Paste),
                (MENU_SHIFT_LEFT, RackCommand::Shift(-1)),
                (MENU_SHIFT_RIGHT, RackCommand::Shift(1)),
                (MENU_REVERSE, RackCommand::Reverse),
                (MENU_RANDOMIZE, RackCommand::Randomize),
            ]
            .into_iter()
            .fold(menu.separator(), |menu, item| {
                command_item(menu, &rack, item)
            });
            let menu = FILL_SPACINGS
                .into_iter()
                .fold(menu.separator(), |menu, (every, offset)| {
                    let rack = rack.clone();
                    let label = fill_label(every, offset);
                    menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                        let _ = rack.update(cx, |this, cx| {
                            this.command(&RackCommand::Fill { every, offset }, window, cx);
                        });
                    }))
                });
            let length = rack.clone();
            let menu = menu.separator().item(
                PopupMenuItem::new(MENU_AUTO_LENGTH)
                    .checked(auto_length)
                    .on_click(move |_, window, cx| {
                        let _ = length.update(cx, |this, cx| {
                            this.command(&RackCommand::AutoLength, window, cx)
                        });
                    }),
            );
            command_item(
                menu.separator(),
                &rack,
                (MENU_GRAPH_EDITOR, RackCommand::ToggleGraph),
            )
        })
}

/// Calls the rack directly: a title bar click does not focus the rack, so a
/// dispatched action would miss its key context.
fn command_item(
    menu: PopupMenu,
    rack: &WeakEntity<ChannelRack>,
    (label, command): (&'static str, RackCommand),
) -> PopupMenu {
    let rack = rack.clone();
    menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
        let _ = rack.update(cx, |this, cx| this.command(&command, window, cx));
    }))
}
