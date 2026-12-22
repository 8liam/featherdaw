//! The body of each settings tab.

use gpui::component::{
    Disableable as _, Sizable as _,
    button::Button,
    checkbox::Checkbox,
    input::{Input, Textarea},
    select::Select,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_state::{AppState, Punch, SettingsTab};

use super::config::*;
use super::types::{Choice, Draft, Fields};

/// The body of `tab`.
pub(super) fn body(
    tab: SettingsTab,
    draft: &Entity<Draft>,
    fields: &Fields,
    cx: &App,
) -> AnyElement {
    match tab {
        SettingsTab::Midi => midi(draft, fields, cx).into_any_element(),
        SettingsTab::Audio => audio(draft, fields, cx).into_any_element(),
        SettingsTab::General => general(draft, fields, cx).into_any_element(),
        SettingsTab::File => file(cx).into_any_element(),
        SettingsTab::Project => project(fields).into_any_element(),
        SettingsTab::Info => info(fields).into_any_element(),
        SettingsTab::About => about().into_any_element(),
        SettingsTab::Appearance => appearance(fields).into_any_element(),
    }
}

fn column() -> gpui::Div {
    div().flex().flex_col().gap_2()
}

fn heading(text: &'static str) -> impl IntoElement {
    div().mt_2().child(text)
}

fn row(label: &'static str, field: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().w(px(LABEL_WIDTH)).flex_shrink_0().child(label))
        .child(div().min_w_0().flex_1().child(field))
}

fn choice(label: &'static str, choice: &Choice) -> impl IntoElement {
    row(label, Select::new(choice).w_full())
}

fn option(
    draft: &Entity<Draft>,
    id: &'static str,
    label: &'static str,
    checked: bool,
    set: fn(&mut Draft, bool),
) -> Checkbox {
    let draft = draft.clone();
    Checkbox::new(id)
        .label(label)
        .checked(checked)
        .on_click(move |value, _, cx| {
            draft.update(cx, |draft, cx| {
                set(draft, *value);
                cx.notify();
            });
        })
}

fn midi(draft: &Entity<Draft>, fields: &Fields, cx: &App) -> impl IntoElement {
    let state = draft.read(cx);
    let ports = fields.ports.clone();
    column()
        .child(heading(MIDI_INPUTS))
        .child(option(
            draft,
            "midi-all",
            MIDI_ALL,
            state.midi_all,
            |draft, value| draft.midi_all = value,
        ))
        .child(
            div()
                .id("midi-ports")
                .max_h(px(PORT_LIST_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(ports.is_empty(), |div| div.child(MIDI_NONE))
                .children(ports.iter().enumerate().map(|(index, (id, name))| {
                    let id = id.clone();
                    let draft = draft.clone();
                    Checkbox::new(("midi-port", index))
                        .checked(state.midi_all || state.midi_selected.contains(&id))
                        .label(name.clone())
                        .disabled(state.midi_all)
                        .on_click(move |checked, _, cx| {
                            draft.update(cx, |draft, cx| {
                                if *checked && !draft.midi_selected.contains(&id) {
                                    draft.midi_selected.push(id.clone());
                                } else if !checked {
                                    draft.midi_selected.retain(|port| *port != id);
                                }
                                cx.notify();
                            })
                        })
                })),
        )
        .child(option(
            draft,
            "record-notes",
            RECORD_NOTES,
            state.recording.notes,
            |draft, value| draft.recording.notes = value,
        ))
        .child(option(
            draft,
            "record-quantize",
            RECORD_QUANTIZE,
            state.recording.quantize,
            |draft, value| draft.recording.quantize = value,
        ))
        .child(option(
            draft,
            "record-automation",
            RECORD_AUTOMATION,
            state.recording.automation,
            |draft, value| draft.recording.automation = value,
        ))
        .child(option(
            draft,
            "record-loop-takes",
            RECORD_LOOP_TAKES,
            state.recording.loop_takes,
            |draft, value| draft.recording.loop_takes = value,
        ))
        .child(option(
            draft,
            "record-punch",
            RECORD_PUNCH,
            state.recording.punch != Punch::Off,
            |draft, value| {
                draft.recording.punch = if value { Punch::Selection } else { Punch::Off };
            },
        ))
        .child(choice(COUNT_IN_BARS, &fields.count_in_bars))
}

fn audio(draft: &Entity<Draft>, fields: &Fields, cx: &App) -> impl IntoElement {
    let devices = &fields.devices;
    column()
        .child(choice(OUTPUT_DEVICE, &devices.output))
        .child(choice(INPUT_DEVICE, &devices.input))
        .child(choice(SAMPLE_RATE, &devices.rate))
        .child(choice(BUFFER, &devices.buffer))
        .child(row(LATENCY_OFFSET, Input::new(&devices.latency)))
        .child(option(
            draft,
            "record-audio",
            RECORD_AUDIO,
            draft.read(cx).recording.audio,
            |draft, value| draft.recording.audio = value,
        ))
}

fn general(draft: &Entity<Draft>, fields: &Fields, cx: &App) -> impl IntoElement {
    column()
        .child(choice(AUTOSAVE_EVERY, &fields.autosave))
        .child(div().text_xs().child(AUTOSAVE_NOTE))
        .child(option(
            draft,
            "debug-overlay",
            DEBUG_OVERLAY,
            draft.read(cx).debug_overlay,
            |draft, value| draft.debug_overlay = value,
        ))
}

fn pick_folders(cx: &mut App) {
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: true,
        prompt: Some(PICK_FOLDERS.into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = picked.await {
            cx.update(|cx| {
                let library = AppState::global(cx).library.clone();
                if let Err(error) = library.update(cx, |store, cx| store.add_folders(paths, cx)) {
                    tracing::warn!(%error, "could not add library folders");
                }
            });
        }
    })
    .detach();
}

fn file(cx: &App) -> impl IntoElement {
    let library = AppState::global(cx).library.clone();
    let folders = library.read(cx).folders().to_vec();
    let location: SharedString = studio_utils::paths::config_dir()
        .map(|config| crate::autosave::directory(&config).display().to_string())
        .unwrap_or_else(|_| UNKNOWN_LOCATION.to_owned())
        .into();
    column()
        .child(heading(LIBRARY_FOLDERS))
        .child(
            div()
                .id("library-folders")
                .max_h(px(FOLDER_LIST_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .when(folders.is_empty(), |div| div.child(NO_FOLDERS))
                .children(folders.into_iter().enumerate().map(|(index, folder)| {
                    let library = library.clone();
                    let id = folder.id;
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .child(folder.path.display().to_string()),
                        )
                        .child(
                            Button::new(("remove-folder", index))
                                .xsmall()
                                .label(REMOVE_FOLDER)
                                .on_click(move |_, _, cx| {
                                    library.update(cx, |store, cx| store.remove_folder(id, cx));
                                }),
                        )
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("add-folder")
                        .small()
                        .label(ADD_FOLDER)
                        .on_click(|_, _, cx| pick_folders(cx)),
                )
                .child(div().text_xs().child(FOLDERS_NOTE)),
        )
        .child(row(BACKUP_LOCATION, div().truncate().child(location)))
}

fn project(fields: &Fields) -> impl IntoElement {
    let project = &fields.project;
    column()
        .child(row(TEMPO, Input::new(&project.tempo)))
        .child(choice(NUMERATOR, &project.numerator))
        .child(choice(DENOMINATOR, &project.denominator))
        .child(choice(MPE_MODE, &project.mpe_mode))
        .child(choice(MPE_MEMBERS, &project.mpe_members))
        .child(choice(MPE_BEND_RANGE, &project.mpe_bend_range))
        .child(row(PPQ, studio_core::PPQ.to_string()))
}

fn info(fields: &Fields) -> impl IntoElement {
    let info = &fields.info;
    column()
        .child(row(INFO_TITLE, Input::new(&info.title)))
        .child(row(INFO_GENRE, Input::new(&info.genre)))
        .child(row(INFO_AUTHOR, Input::new(&info.author)))
        .child(row(
            INFO_TEXT,
            Textarea::new(&info.text).h(px(INFO_TEXT_HEIGHT)),
        ))
}

fn about() -> impl IntoElement {
    column()
        .child(div().text_lg().child(crate::config::APP_TITLE))
        .child(format!("{VERSION_PREFIX}{VERSION}"))
}

fn appearance(fields: &Fields) -> impl IntoElement {
    column().child(row(
        THEME,
        div()
            .debug_selector(|| THEME_SELECTOR.into())
            .child(Select::new(&fields.theme.choice).w_full()),
    ))
}
