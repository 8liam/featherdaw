//! Note and clip source property popover.

use gpui::component::input::{Input, InputState};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_core::{ChannelField, ClipSource, Edit, PatternField, Rgb, Tick};
use studio_state::AppState;
use studio_ui::theme;

use super::{Change, Editor, Item, Layout};
use crate::shared::config::*;

pub(super) struct Properties {
    item: Item,
    at: Point<Pixels>,
    title: &'static str,
    pub(super) fields: Vec<(&'static str, Entity<InputState>)>,
    invalid: bool,
}

impl Editor {
    pub(super) fn open_properties(
        &mut self,
        item: Item,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let (title, fields) = match item {
            Item::Note(note) => (
                PROPERTIES,
                vec![
                    (START, note.start.0.to_string()),
                    (LENGTH, note.length.0.to_string()),
                    (KEY, note.key.to_string()),
                    (VELOCITY, note.velocity.to_string()),
                    (PAN, note.pan.to_string()),
                ],
            ),
            Item::Clip { clip, .. } => match clip.source {
                ClipSource::Pattern { pattern, .. } => {
                    let Some(pattern) = project.pattern(pattern) else {
                        return;
                    };
                    (
                        PATTERN_PROPERTIES,
                        vec![
                            (NAME, pattern.name.clone()),
                            (COLOR, color_string(pattern.color)),
                        ],
                    )
                }
                ClipSource::Automation { automation, .. } => {
                    crate::AutomationEditor::open(automation, window, cx);
                    return;
                }
                ClipSource::Audio { channel, .. } => {
                    let Some(channel) = project.channel(channel) else {
                        return;
                    };
                    (
                        AUDIO_PROPERTIES,
                        vec![
                            (NAME, channel.name.clone()),
                            (COLOR, color_string(channel.color)),
                        ],
                    )
                }
            },
        };
        let fields: Vec<_> = fields
            .into_iter()
            .map(|(label, value)| {
                (
                    label,
                    cx.new(|cx| InputState::new(window, cx).default_value(value)),
                )
            })
            .collect();
        if let Some((_, first)) = fields.first() {
            let first = first.clone();
            window.defer(cx, move |window, cx| {
                first.update(cx, |input, cx| input.focus(window, cx))
            });
        }
        self.properties = Some(Properties {
            item,
            at,
            title,
            fields,
            invalid: false,
        });
        cx.notify();
    }

    /// Opens the properties of the first selected item, at its top left.
    /// False when nothing is selected.
    pub(crate) fn open_selected_properties(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(item) = self
            .model
            .items
            .iter()
            .copied()
            .find(|item| self.selection.contains(&item.id()))
        else {
            return false;
        };
        let at = self
            .model
            .item_bounds(item, self.layout.get(), self.viewport)
            .origin;
        self.open_properties(item, at, window, cx);
        true
    }

    fn save_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(properties) = self.properties.take() else {
            return;
        };
        let values: Vec<_> = properties
            .fields
            .iter()
            .map(|(_, field)| field.read(cx).value())
            .collect();
        let mut valid = false;
        match properties.item {
            Item::Note(mut note) => {
                if let [start, length, key, velocity, pan] = values.as_slice()
                    && let (Ok(start), Ok(length), Ok(key), Ok(velocity), Ok(pan)) = (
                        start.parse::<u64>(),
                        length.parse::<u64>(),
                        key.parse::<u8>(),
                        velocity.parse::<f32>(),
                        pan.parse::<f32>(),
                    )
                    && length > 0
                    && key <= MAX_KEY
                    && (0.0..=1.0).contains(&velocity)
                    && (-1.0..=1.0).contains(&pan)
                    && let Some(Item::Note(current)) = self
                        .model
                        .items
                        .iter()
                        .copied()
                        .find(|item| item.id() == note.id.0)
                {
                    note = current;
                    note.start = Tick(start);
                    note.length = Tick(length);
                    note.key = key;
                    note.velocity = velocity;
                    note.pan = pan;
                    if note != current {
                        self.apply_items(
                            PROPERTIES,
                            vec![(Change::Replace, vec![Item::Note(note)])],
                            cx,
                        );
                    }
                    valid = true;
                }
            }
            Item::Clip { clip, .. } => {
                if let [name, color] = values.as_slice()
                    && !name.trim().is_empty()
                    && let Some(color) = parse_color(color)
                {
                    let project = AppState::global(cx).project.clone();
                    let name = name.trim().to_owned();
                    valid = project.update(cx, |store, cx| {
                        let edits = match clip.source {
                            ClipSource::Pattern { pattern, .. } => {
                                let Some(old) = store.project().pattern(pattern) else {
                                    return false;
                                };
                                [
                                    (old.name != name).then_some(Edit::SetPattern {
                                        id: pattern,
                                        field: PatternField::Name(name),
                                    }),
                                    (old.color != color).then_some(Edit::SetPattern {
                                        id: pattern,
                                        field: PatternField::Color(color),
                                    }),
                                ]
                            }
                            ClipSource::Audio { channel, .. } => {
                                let Some(old) = store.project().channel(channel) else {
                                    return false;
                                };
                                [
                                    (old.name != name).then_some(Edit::SetChannel {
                                        id: channel,
                                        field: ChannelField::Name(name),
                                    }),
                                    (old.color != color).then_some(Edit::SetChannel {
                                        id: channel,
                                        field: ChannelField::Color(color),
                                    }),
                                ]
                            }
                            // Automation clips open the envelope editor instead.
                            ClipSource::Automation { .. } => return false,
                        }
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>();
                        edits.is_empty()
                            || super::editor::edits::apply_batch(store, properties.title, edits, cx)
                    });
                }
            }
        }
        if valid {
            self.focus.focus(window, cx);
        } else {
            self.properties = Some(Properties {
                invalid: true,
                ..properties
            });
        }
        cx.notify();
    }
}

impl Properties {
    pub(super) fn render(&self, layout: Layout, cx: &mut Context<Editor>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let relative = self.at - layout.bounds.origin;
        let left = fit(relative.x, PROPERTIES_WIDTH, layout.bounds.size.width);
        let height = layout.bounds.size.height.min(px(PROPERTIES_HEIGHT));
        let top = fit(relative.y, f32::from(height), layout.bounds.size.height);
        let close = |editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>| {
            editor.properties = None;
            editor.focus.focus(window, cx);
            cx.notify();
        };
        div()
            .id("editor-properties")
            .absolute()
            .left(left)
            .top(top)
            .w(px(PROPERTIES_WIDTH))
            .max_h(height)
            .overflow_y_scroll()
            .occlude()
            .rounded_md()
            .bg(colors.panel_header)
            .border_1()
            .border_color(colors.border)
            .p_2()
            .gap_1()
            .flex()
            .flex_col()
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                editor.properties = None;
                cx.notify();
            }))
            .child(div().text_sm().child(self.title))
            .children(self.fields.iter().map(|(label, field)| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_xs()
                    .child(*label)
                    .child(Input::new(field))
            }))
            .when(self.invalid, |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(colors.meter_high)
                        .child(INVALID_PROPERTIES),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        div()
                            .id("cancel-properties")
                            .px_2()
                            .py_1()
                            .cursor_pointer()
                            .bg(colors.panel)
                            .on_click(
                                cx.listener(move |editor, _, window, cx| close(editor, window, cx)),
                            )
                            .child(CANCEL),
                    )
                    .child(
                        div()
                            .id("apply-properties")
                            .px_2()
                            .py_1()
                            .cursor_pointer()
                            .bg(colors.accent)
                            .text_color(colors.border)
                            .on_click(cx.listener(|editor, _, window, cx| {
                                editor.save_properties(window, cx)
                            }))
                            .child(SAVE),
                    ),
            )
    }
}

fn fit(at: Pixels, desired: f32, available: Pixels) -> Pixels {
    at.min(available - px(desired)).max(px(0.0))
}

fn parse_color(value: &str) -> Option<Rgb> {
    let digits = value.trim().strip_prefix('#').unwrap_or(value.trim());
    (digits.len() == 6)
        .then(|| u32::from_str_radix(digits, 16).ok().map(Rgb))
        .flatten()
}

fn color_string(color: Rgb) -> String {
    format!("#{:06x}", color.0)
}
