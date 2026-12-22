//! The row under the graph: the controls of the selected node, cable or
//! macro.

use gpui::component::Sizable as _;
use gpui::component::input::Input;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_core::ProcessorKey;
use studio_plugin::builtin::note_name;
use studio_plugin::chain::config::{CABLE_GAIN_MAX_DB, CABLE_GAIN_MIN_DB, KEYS_TRANSPOSE_MAX};
use studio_plugin::chain::{
    Cable, Chain, ChainNode, MacroCurve, MacroLink, NodeId, NodeKind, Port,
};
use studio_plugin::config::MIDI_KEY_MAX;
use studio_state::AppState;
use studio_ui::{Knob, KnobSize, ThemeColors, TooltipExt as _, format_db};

use super::super::types::ParamEditor;
use super::config::*;
use super::edits::{connect, disconnect, edit_chain, open_node, remove_node};
use super::types::Selected;

const CURVES: [(MacroCurve, &str); 4] = [
    (MacroCurve::Linear, "Linear"),
    (MacroCurve::SlowStart, "Slow start"),
    (MacroCurve::FastStart, "Fast start"),
    (MacroCurve::Smooth, "Smooth"),
];

fn curve_name(curve: MacroCurve) -> &'static str {
    CURVES
        .into_iter()
        .find(|(own, _)| *own == curve)
        .map_or("", |(_, name)| name)
}

/// A dial with its name beside it.
fn dial(knob: Knob, name: &'static str, colors: ThemeColors) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(KNOB_GAP))
        .text_xs()
        .text_color(colors.text_muted)
        .child(knob.size(KnobSize::Compact).label(name.into()))
        .child(name)
        .into_any_element()
}

/// A dial over the whole numbers `low` to `high`.
fn whole(
    id: &'static str,
    value: i32,
    [low, high]: [i32; 2],
    text: fn(i32) -> String,
    commit: impl Fn(i32, &mut App) + 'static,
) -> Knob {
    let span = (high - low).max(1) as f32;
    let at = move |position: f32| low + (position * span).round() as i32;
    Knob::new(id, (value - low) as f32 / span)
        .step(span.recip())
        .value_text(move |position| text(at(position)).into())
        .on_commit(move |position, _, cx| commit(at(position), cx))
}

fn key_text(key: i32) -> String {
    note_name(key.clamp(0, i32::from(MIDI_KEY_MAX)) as u8)
}

fn semitones(value: i32) -> String {
    format!("{value:+} {SEMITONES}")
}

impl ParamEditor {
    pub(super) fn inspector(
        &self,
        chain: &Chain,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = match self.weave.selected {
            Selected::Nothing => None,
            Selected::Node(id) => chain.node(id).map(|node| self.node_row(node, colors, cx)),
            Selected::Cable(ends) => chain
                .cables
                .iter()
                .find(|cable| cable.ends == ends)
                .map(|cable| self.cable_row(chain, *cable, colors, cx)),
            Selected::Macro(knob) => Some(self.macro_rows(chain, knob, colors, cx)),
        };
        div()
            .min_h(px(INSPECTOR_HEIGHT))
            .text_sm()
            .text_color(colors.text)
            .child(row.unwrap_or_else(|| muted(HINT, colors)))
            .into_any_element()
    }

    fn node_row(
        &self,
        node: &ChainNode,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (key, id) = (self.key, node.id);
        let title = self.node_title(node, cx);
        let row = strip().child(name(title.clone()));
        let row = match &node.kind {
            NodeKind::Input | NodeKind::Output => return row.into_any_element(),
            NodeKind::Plugin { enabled, mix, .. } => {
                let on = *enabled;
                let mix = Knob::new(MIX_ID, *mix)
                    .default_value(1.0)
                    .value_text(|value| percent(value).into())
                    .on_commit(move |value, _, cx| {
                        edit_chain(key, CHANGE_NODE_EDIT, cx, |chain| {
                            chain.set_plugin(id, Some(value), None)
                        });
                    });
                row.child(
                    studio_ui::button(OPEN_ID)
                        .small()
                        .label(OPEN)
                        .tip(OPEN_TOOLTIP)
                        .on_click(move |_, window, cx| {
                            open_node(key, id, title.clone(), window, cx);
                        }),
                )
                .child(
                    gpui::component::Selectable::selected(
                        studio_ui::button(BYPASS_ID).small().label(BYPASS),
                        !on,
                    )
                    .tip(BYPASS_TOOLTIP)
                    .on_click(move |_, _, cx| {
                        edit_chain(key, CHANGE_NODE_EDIT, cx, |chain| {
                            chain.set_plugin(id, None, Some(!on))
                        });
                    }),
                )
                .child(dial(mix, MIX, colors))
            }
            NodeKind::Keys {
                low,
                high,
                transpose,
            } => {
                let (low, high, shift) = (*low, *high, *transpose);
                let set = move |low: i32, high: i32, shift: i32, cx: &mut App| {
                    edit_chain(key, CHANGE_NODE_EDIT, cx, |chain| {
                        chain.set_keys(id, low as u8, high as u8, shift as i8)
                    });
                };
                let [bottom, top] = [i32::from(low), i32::from(high)];
                let shift = i32::from(shift);
                let last = i32::from(MIDI_KEY_MAX);
                let reach = i32::from(KEYS_TRANSPOSE_MAX);
                // An end pushed past the other takes it along.
                let low = whole(LOW_ID, bottom, [0, last], key_text, move |low, cx| {
                    set(low, top.max(low), shift, cx);
                });
                let high = whole(HIGH_ID, top, [0, last], key_text, move |high, cx| {
                    set(bottom.min(high), high, shift, cx);
                });
                let shift = whole(
                    TRANSPOSE_ID,
                    shift,
                    [-reach, reach],
                    semitones,
                    move |shift, cx| set(bottom, top, shift, cx),
                )
                .bipolar(true);
                row.child(dial(low, LOW, colors))
                    .child(dial(high, HIGH, colors))
                    .child(dial(shift, TRANSPOSE, colors))
            }
        };
        row.child(remove_button(REMOVE_NODE_TOOLTIP, move |cx| {
            remove_node(key, id, cx);
        }))
        .into_any_element()
    }

    fn cable_row(
        &self,
        chain: &Chain,
        cable: Cable,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (key, ends) = (self.key, cable.ends);
        let title = |id: NodeId| {
            chain
                .node(id)
                .map(|node| self.node_title(node, cx))
                .unwrap_or_default()
        };
        let label = format!("{} to {}", title(ends.from), title(ends.to));
        let span = CABLE_GAIN_MAX_DB - CABLE_GAIN_MIN_DB;
        let gain = move |position: f32| CABLE_GAIN_MIN_DB + position.clamp(0.0, 1.0) * span;
        let position = |gain: f32| (gain - CABLE_GAIN_MIN_DB) / span;
        let row = strip().child(name(label.into()));
        let row = if ends.from_port == Port::Notes {
            row
        } else {
            let knob = Knob::new(GAIN_ID, position(cable.gain_db))
                .default_value(position(0.0))
                .value_text(move |at| format_db(gain(at)).into())
                .on_change(move |at, _, cx| {
                    let engine = AppState::global(cx).engine.clone();
                    engine.update(cx, |engine, _| engine.set_cable_gain(key, ends, gain(at)));
                })
                .on_commit(move |at, _, cx| {
                    connect(key, ends, gain(at), GAIN_EDIT, cx);
                });
            row.child(dial(knob, GAIN, colors))
        };
        row.child(remove_button(REMOVE_CABLE_TOOLTIP, move |cx| {
            disconnect(key, ends, cx);
        }))
        .into_any_element()
    }

    /// The name of a macro and a line per parameter it moves.
    fn macro_rows(
        &self,
        chain: &Chain,
        knob: usize,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let input = self
            .weave
            .rename
            .as_ref()
            .filter(|rename| rename.knob == knob)
            .map(|rename| {
                div()
                    .w(px(NAME_WIDTH))
                    .child(Input::new(&rename.input).small())
            });
        let links: Vec<AnyElement> = chain
            .links
            .iter()
            .filter(|link| usize::from(link.knob) == knob)
            .enumerate()
            .map(|(row, link)| {
                let title = self.link_title(chain, link, cx);
                link_row(self.key, row, *link, title, colors)
            })
            .collect();
        let body = if links.is_empty() {
            muted(NO_LINKS, colors)
        } else {
            div()
                .id(LINKS_ID)
                .flex()
                .flex_col()
                .gap(px(KNOB_GAP))
                .max_h(px(LINKS_HEIGHT))
                .overflow_y_scroll()
                .children(links)
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(KNOB_GAP))
            .children(input)
            .child(body)
            .into_any_element()
    }

    /// The node and parameter a link moves.
    fn link_title(&self, chain: &Chain, link: &MacroLink, cx: &App) -> SharedString {
        let node = chain
            .node(link.node)
            .map(|node| self.node_title(node, cx))
            .unwrap_or_default();
        let engine = AppState::global(cx).engine.read(cx);
        let param = engine
            .processors()
            .controller(self.key.with_node(link.node))
            .and_then(|controller| {
                let own = controller.params().iter().find(|own| own.id == link.param);
                own.map(|own| own.name.to_string())
            })
            .unwrap_or_else(|| link.param.0.to_string());
        format!("{node}{LINK_SEPARATOR}{param}").into()
    }
}

fn link_row(
    key: ProcessorKey,
    row: usize,
    link: MacroLink,
    title: SharedString,
    colors: ThemeColors,
) -> AnyElement {
    let save = move |link: MacroLink, cx: &mut App| {
        edit_chain(key, MAP_EDIT, cx, |chain| chain.link_macro(link));
    };
    let end = |id: &'static str, value: f64, set: fn(&mut MacroLink, f64)| {
        Knob::new((id, row), value as f32)
            .value_text(|value| percent(value).into())
            .on_commit(move |value, _, cx| {
                let mut link = link;
                set(&mut link, f64::from(value.clamp(0.0, 1.0)));
                save(link, cx);
            })
    };
    let min = end(LINK_MIN_ID, link.min, |link, value| link.min = value);
    let max = end(LINK_MAX_ID, link.max, |link, value| link.max = value).default_value(1.0);
    let curve = studio_ui::button((LINK_CURVE_ID, row))
        .xsmall()
        .w(px(LINK_CURVE_WIDTH))
        .label(curve_name(link.curve))
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            CURVES.into_iter().fold(menu, |menu, (curve, name)| {
                menu.item(
                    PopupMenuItem::new(name)
                        .checked(curve == link.curve)
                        .on_click(move |_, _, cx| save(MacroLink { curve, ..link }, cx)),
                )
            })
        });
    strip()
        .child(name(title).flex_1())
        .child(dial(min, LINK_MIN, colors))
        .child(dial(max, LINK_MAX, colors))
        .child(curve)
        .child(
            studio_ui::button((LINK_REMOVE_ID, row))
                .xsmall()
                .label(LINK_REMOVE)
                .tip(LINK_REMOVE_TOOLTIP)
                .on_click(move |_, _, cx| {
                    edit_chain(key, UNMAP_EDIT, cx, |chain| {
                        chain.unlink_macro(usize::from(link.knob), link.node, link.param)
                    });
                }),
        )
        .into_any_element()
}

fn strip() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap_2()
}

fn name(text: SharedString) -> gpui::Div {
    div().min_w(px(NAME_WIDTH)).truncate().child(text)
}

fn muted(text: &'static str, colors: ThemeColors) -> AnyElement {
    div()
        .text_xs()
        .text_color(colors.text_muted)
        .child(text)
        .into_any_element()
}

fn remove_button(tooltip: &'static str, remove: impl Fn(&mut App) + 'static) -> AnyElement {
    studio_ui::button(REMOVE_ID)
        .small()
        .label(REMOVE)
        .tip(tooltip)
        .on_click(move |_, _, cx| remove(cx))
        .into_any_element()
}
