//! Channel rack controls for the floating panel title bar.

use gpui::component::button::ButtonVariants as _;
use gpui::component::input::Input;
use gpui::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Subscription, WeakEntity,
    Window, div, px, size,
};
use studio_core::{Edit, SWING_MAX};
use studio_state::{AppState, ProjectEvent};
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
    /// Header controls that follow `rack` and the project.
    pub fn new(rack: &Entity<ChannelRack>, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            rack: rack.downgrade(),
            _subscriptions: [
                cx.observe(rack, |_, _, cx| cx.notify()),
                // The length reads the patterns and the time signature, the
                // filter the channels, and the knob the swing.
                cx.subscribe(&project, |_, _, _: &ProjectEvent, cx| cx.notify()),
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
        let palette = *theme(cx);
        let (colors, tool) = (palette.colors, palette.sizes.title_tool);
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
            .size_full()
            .flex()
            .items_center()
            // FL: Shift+wheel on the rack title bar changes the pattern.
            .on_scroll(move |event: &gpui::ScrollEvent, _, cx| {
                if !event.modifiers.shift {
                    return;
                }
                let offset = event.delta.pixel_delta(tool);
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
            .child(options_menu(
                self.rack.clone(),
                Options {
                    auto_length: auto,
                    filter: filter.clone(),
                    choices: choices.clone(),
                    target: graph.target,
                },
                tool,
                colors.text,
            ))
            // The filter sits over the names.
            .child(space(px(NAME_LEFT - HEADER_LEFT) - tool))
            .child(
                div()
                    .w(px(NAME_WIDTH))
                    .min_w(px(FILTER_MIN_WIDTH))
                    .child(match renaming {
                        Some(input) => Input::new(&input)
                            .xsmall()
                            .h(px(HEADER_FIELD_HEIGHT))
                            .into_any_element(),
                        None => filter_menu(self.rack.clone(), filter, choices).into_any_element(),
                    }),
            )
            .child(space(px(TITLE_GAP)))
            // The graph editor's target needs the room of the title.
            .children((!graph.visible).then(|| {
                div()
                    .w(px(TITLE_WIDTH))
                    .min_w_0()
                    .flex_shrink(TITLE_SHRINK)
                    .truncate()
                    .child(PANEL_LABEL)
            }))
            .child(div().flex_none().child(swing_knob(swing)))
            .child(
                div().flex_none().ml(px(HEADER_GAP)).child(
                    Lcd::new("pattern-steps", steps.to_string().into())
                        .size(LcdSize::Compact)
                        .face(size(px(LENGTH_WIDTH), px(HEADER_FIELD_HEIGHT)))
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
                ),
            )
            .child(div().flex_none().ml(px(HEADER_GAP)).child(graph_toggle(
                self.rack.clone(),
                graph,
                tool,
                colors,
            )))
            .children(graph.visible.then(|| {
                div()
                    .flex_none()
                    .ml(px(GAP))
                    .child(graph_target(self.rack.clone(), graph.target))
            }))
    }
}

/// An empty stretch that gives way before the controls do.
fn space(width: Pixels) -> impl IntoElement {
    div().w(width).min_w_0().flex_shrink(SPACE_SHRINK)
}

fn filter_label(filter: Option<&RackFilter>) -> SharedString {
    match filter {
        None => FILTER_ALL.into(),
        Some(RackFilter::Unsorted) => FILTER_UNSORTED.into(),
        Some(RackFilter::Group(name)) => name.clone(),
    }
}

/// FL's display filter: All, Unsorted or one channel group.
fn filter_menu(
    rack: WeakEntity<ChannelRack>,
    current: Option<RackFilter>,
    choices: Vec<Option<RackFilter>>,
) -> impl IntoElement {
    studio_ui::button("rack-filter")
        .ghost()
        .xsmall()
        .w_full()
        .h(px(HEADER_FIELD_HEIGHT))
        .label(filter_label(current.as_ref()))
        .dropdown_caret(true)
        .tip(DISPLAY_FILTER)
        .dropdown_menu(move |menu, _, _| filter_items(menu, &rack, current.as_ref(), &choices))
}

/// One item per filter and, for a channel group, its operations.
fn filter_items(
    menu: PopupMenu,
    rack: &WeakEntity<ChannelRack>,
    current: Option<&RackFilter>,
    choices: &[Option<RackFilter>],
) -> PopupMenu {
    let menu = choices.iter().cloned().fold(menu, |menu, choice| {
        let rack = rack.clone();
        menu.item(
            PopupMenuItem::new(filter_label(choice.as_ref()))
                .checked(choice.as_ref() == current)
                .on_click(move |_, _, cx| {
                    let choice = choice.clone();
                    let _ = rack.update(cx, |this, cx| this.set_filter(choice, cx));
                }),
        )
    });
    match current {
        Some(RackFilter::Group(group)) => {
            group_items(menu.separator(), rack.clone(), group.clone())
        }
        _ => menu,
    }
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
    size: Pixels,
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
        .size(size)
        .selected(graph.visible)
        .action_tip(
            GRAPH_TOGGLE,
            Some(std::rc::Rc::new(RackCommand::ToggleGraph)),
        )
        .child(
            FlGlyph::new(FlIcon::GraphEditor)
                .size(px(TOOL_GLYPH_SIZE))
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
        .h(px(HEADER_FIELD_HEIGHT))
        .label(current.label())
        .dropdown_caret(true)
        .tip(GRAPH_TARGET)
        .dropdown_menu(move |menu, _, _| target_items(menu, &rack, current))
}

fn target_items(
    menu: PopupMenu,
    rack: &WeakEntity<ChannelRack>,
    current: GraphTarget,
) -> PopupMenu {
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
}

/// What the channel options menu shows as checked.
struct Options {
    auto_length: bool,
    filter: Option<RackFilter>,
    choices: Vec<Option<RackFilter>>,
    target: GraphTarget,
}

/// The menu arrow: channel options built from the rack commands, and the
/// title bar controls a narrow panel cuts off.
fn options_menu(
    rack: WeakEntity<ChannelRack>,
    options: Options,
    size: Pixels,
    color: gpui::Hsla,
) -> impl IntoElement {
    let options = std::rc::Rc::new(options);
    let glyph = FlGlyph::new(FlIcon::MenuTriangle)
        .size(px(HEADER_GLYPH_SIZE))
        .color(color);
    studio_ui::button("rack-options")
        .ghost()
        .xsmall()
        .flex_none()
        .size(size)
        .tip(CHANNEL_OPTIONS)
        .child(glyph)
        .dropdown_menu(move |menu, window, cx| {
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
                    .checked(options.auto_length)
                    .on_click(move |_, window, cx| {
                        let _ = length.update(cx, |this, cx| {
                            this.command(&RackCommand::AutoLength, window, cx)
                        });
                    }),
            );
            let menu = command_item(
                menu.separator(),
                &rack,
                (MENU_GRAPH_EDITOR, RackCommand::ToggleGraph),
            );
            let (targets, filters) = (rack.clone(), rack.clone());
            let (shown, filter) = (options.clone(), options.clone());
            menu.submenu(GRAPH_TARGET, window, cx, move |menu, _, _| {
                target_items(menu, &targets, shown.target)
            })
            .submenu(DISPLAY_FILTER, window, cx, move |menu, _, _| {
                filter_items(menu, &filters, filter.filter.as_ref(), &filter.choices)
            })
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
