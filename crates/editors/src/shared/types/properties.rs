//! Property popover for notes, clip sources, playlist tracks and time
//! markers.

use gpui::component::input::{Input, InputState};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_core::{
    Bpm, CLIP_GAIN_MILLIBELS_MAX, CLIP_GAIN_MILLIBELS_MIN, ChannelField, ClipId, ClipSource, Edit,
    MILLIBELS_PER_DB, MarkerField, MarkerId, PatternField, PlaylistTrackField, PlaylistTrackId,
    Project, Rgb, TEMPO_MAX, TEMPO_MIN,
};
use studio_state::AppState;
use studio_ui::theme;

use super::editor::audio_menu::rescaled;
use super::{Change, Editor, Item, Layout};
use crate::piano_roll::note_properties;
use crate::playlist::config::{GAIN_FIELD, MARKER_PROPERTIES, TEMPO_FIELD, TRACK_PROPERTIES};
use crate::shared::config::*;

/// What the popover edits.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// A note, or a clip's source.
    Item(Item),
    /// A playlist track's name and color.
    Track(PlaylistTrackId),
    /// A time marker's name.
    Marker(MarkerId),
}

pub(super) struct Properties {
    target: Target,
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
        self.open_target(Target::Item(item), at, window, cx);
    }

    /// Opens the popover for a note, clip source, track or marker.
    pub(crate) fn open_target(
        &mut self,
        target: Target,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let item = match target.clone() {
            Target::Item(item) => item,
            Target::Track(id) => {
                let Some(track) = project.track(id) else {
                    return;
                };
                let fields = vec![
                    (NAME, track.name.clone()),
                    (COLOR, color_string(track.color)),
                ];
                return self.show_properties(target, at, TRACK_PROPERTIES, fields, window, cx);
            }
            Target::Marker(id) => {
                let Some(marker) = project.playlist.markers.iter().find(|m| m.id == id) else {
                    return;
                };
                let fields = vec![(NAME, marker.name.clone())];
                return self.show_properties(target, at, MARKER_PROPERTIES, fields, window, cx);
            }
        };
        let (title, fields) = match item {
            Item::Note(note) => (
                PROPERTIES,
                note_properties::LABELS
                    .into_iter()
                    .zip(note_properties::format(&note))
                    .collect(),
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
                ClipSource::Audio { channel, audio, .. } => {
                    let Some(channel) = project.channel(channel) else {
                        return;
                    };
                    (
                        AUDIO_PROPERTIES,
                        vec![
                            (NAME, channel.name.clone()),
                            (COLOR, color_string(channel.color)),
                            (
                                GAIN_FIELD,
                                (f32::from(audio.gain_millibels) / MILLIBELS_PER_DB).to_string(),
                            ),
                            (
                                TEMPO_FIELD,
                                audio
                                    .source_bpm()
                                    .map_or(String::new(), |bpm| bpm.0.to_string()),
                            ),
                        ],
                    )
                }
            },
        };
        self.show_properties(target, at, title, fields, window, cx);
    }

    fn show_properties(
        &mut self,
        target: Target,
        at: Point<Pixels>,
        title: &'static str,
        fields: Vec<(&'static str, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            target,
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
            .find(|item| self.selection.contains(&item.id()))
            .cloned()
        else {
            return false;
        };
        self.open_item_properties(item, window, cx);
        true
    }

    /// Opens the properties of `item` at its top left.
    pub(super) fn open_item_properties(
        &mut self,
        item: Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self
            .model
            .item_bounds(&item, self.layout.get(), self.viewport)
            .origin;
        self.open_properties(item, at, window, cx);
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
        match properties.target.clone() {
            Target::Track(id) => valid = self.save_track(id, &values, cx),
            Target::Marker(id) => valid = self.save_marker(id, &values, cx),
            Target::Item(Item::Note(note)) => {
                let current = self
                    .model
                    .items
                    .iter()
                    .cloned()
                    .find_map(|item| match item {
                        Item::Note(current) if current.id == note.id => Some(current),
                        _ => None,
                    });
                if let Some(current) = current
                    && let Some(edited) = note_properties::parse(current.clone(), &values)
                {
                    let mut changed: Vec<Item> = self
                        .selected()
                        .into_iter()
                        .filter_map(|item| match item {
                            Item::Note(other) if other.id != current.id => {
                                let applied = note_properties::apply(&current, &edited, &other);
                                (applied != other).then_some(Item::Note(applied))
                            }
                            _ => None,
                        })
                        .collect();
                    if edited != current {
                        changed.push(Item::Note(edited));
                    }
                    if !changed.is_empty() {
                        self.apply_items(PROPERTIES, vec![(Change::Replace, changed)], cx);
                    }
                    valid = true;
                }
            }
            Target::Item(Item::Clip { clip, .. }) => {
                if let [name, color, clip_fields @ ..] = values.as_slice()
                    && !name.trim().is_empty()
                    && let Some(color) = parse_color(color)
                {
                    let project = AppState::global(cx).project.clone();
                    let name = name.trim().to_owned();
                    valid = project.update(cx, |store, cx| {
                        let Some(clip_edit) = clip_edit(store.project(), clip.id, clip_fields)
                        else {
                            return false;
                        };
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
                        .chain(clip_edit)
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

impl Editor {
    fn save_track(
        &mut self,
        id: PlaylistTrackId,
        values: &[gpui::SharedString],
        cx: &mut Context<Self>,
    ) -> bool {
        let [name, color] = values else {
            return false;
        };
        let (name, Some(color)) = (name.trim(), parse_color(color)) else {
            return false;
        };
        if name.is_empty() {
            return false;
        }
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let Some(old) = store.project().track(id) else {
                return false;
            };
            let edits: Vec<_> = [
                (old.name != name).then(|| PlaylistTrackField::Name(name.to_owned())),
                (old.color != color).then_some(PlaylistTrackField::Color(color)),
            ]
            .into_iter()
            .flatten()
            .map(|field| Edit::SetPlaylistTrack { id, field })
            .collect();
            edits.is_empty()
                || super::editor::edits::apply_batch(store, TRACK_PROPERTIES, edits, cx)
        })
    }

    fn save_marker(
        &mut self,
        id: MarkerId,
        values: &[gpui::SharedString],
        cx: &mut Context<Self>,
    ) -> bool {
        let [name] = values else {
            return false;
        };
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let Some(old) = store.project().playlist.markers.iter().find(|m| m.id == id) else {
                return false;
            };
            old.name == name
                || super::editor::edits::apply_batch(
                    store,
                    MARKER_PROPERTIES,
                    vec![Edit::SetMarker {
                        id,
                        field: MarkerField::Name(name.to_owned()),
                    }],
                    cx,
                )
        })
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
            .rounded(px(studio_ui::SURFACE_CORNER))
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

/// The edit that gives clip `id` the typed gain and tempo, `Some(None)` when
/// nothing changes and `None` when a value is not valid. Clips without
/// those fields never change.
fn clip_edit(project: &Project, id: ClipId, fields: &[SharedString]) -> Option<Option<Edit>> {
    let [gain, tempo] = fields else {
        return Some(None);
    };
    let old = *project.clip(id)?;
    let ClipSource::Audio { mut audio, .. } = old.source else {
        return None;
    };
    let gain = gain.trim().parse::<f32>().ok()? * MILLIBELS_PER_DB;
    let range = f32::from(CLIP_GAIN_MILLIBELS_MIN)..=f32::from(CLIP_GAIN_MILLIBELS_MAX);
    if !range.contains(&gain) {
        return None;
    }
    let mut clip = old;
    audio.gain_millibels = gain.round() as i16;
    let tempo = tempo.trim();
    if tempo.is_empty() {
        // A clip that follows the tempo needs to know its own.
        if audio.follows_tempo() {
            return None;
        }
        audio.source_bpm_milli = 0;
    } else {
        let bpm: f64 = tempo.parse().ok()?;
        if !(TEMPO_MIN..=TEMPO_MAX).contains(&bpm) {
            return None;
        }
        rescaled(&mut clip, &mut audio, project.tempo, |audio| {
            audio.set_source_bpm(Bpm(bpm));
        });
    }
    if let ClipSource::Audio { audio: target, .. } = &mut clip.source {
        *target = audio;
    }
    Some((clip != old).then(|| Edit::ReplaceClips { clips: vec![clip] }))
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
