//! Audio, MIDI and recording settings.

use cpal::traits::{DeviceTrait, HostTrait};
use gpui::component::{
    Disableable as _, IndexPath, WindowExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::DialogFooter,
    notification::Notification,
    select::{Select, SelectState},
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use studio_project::{AudioSettings, load_settings, save_settings};

use super::recording::RecordingOptions;
use super::types::Workspace;
use crate::audio::{self, input, midi};

type Choice = Entity<SelectState<Vec<SharedString>>>;

struct Draft {
    recording: RecordingOptions,
    midi_all: bool,
    midi_selected: Vec<String>,
}

struct Fields {
    output: Choice,
    input: Choice,
    rate: Choice,
    buffer: Choice,
    output_default: SharedString,
    input_default: SharedString,
}

impl Workspace {
    pub(super) fn audio_midi_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let current = audio::settings(cx);
        let host = cpal::default_host();
        let output = studio_engine::AudioEngine::output_devices()
            .unwrap_or_default()
            .into_iter()
            .map(|device| device.name)
            .collect();
        let input = input::input_devices().unwrap_or_default();
        let fields = Fields {
            output_default: default_label(host.default_output_device()),
            input_default: default_label(host.default_input_device()),
            output: device_choice(
                output,
                current.device_name,
                default_label(host.default_output_device()),
                window,
                cx,
            ),
            input: device_choice(
                input,
                current.input_device_name,
                default_label(host.default_input_device()),
                window,
                cx,
            ),
            rate: numeric_choice(
                &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
                current.sample_rate,
                window,
                cx,
            ),
            buffer: numeric_choice(
                &[32, 64, 128, 256, 512, 1024, 2048, 4096],
                current.buffer_frames,
                window,
                cx,
            ),
        };
        let mut ports = midi::ports().unwrap_or_default();
        for id in current.midi_inputs.iter().flatten() {
            if !ports.iter().any(|(port, _)| port == id) {
                ports.push((id.clone(), format!("{id} (disconnected)")));
            }
        }
        let recording = self.recording_options;
        let draft = cx.new(|_| Draft {
            recording,
            midi_all: current.midi_inputs.is_none(),
            midi_selected: current.midi_inputs.unwrap_or_default(),
        });
        let workspace = cx.weak_entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let draft_state = draft.read(cx);
            let recording = draft_state.recording;
            let output = fields.output.clone();
            let input = fields.input.clone();
            let output_default = fields.output_default.clone();
            let input_default = fields.input_default.clone();
            let rate = fields.rate.clone();
            let buffer = fields.buffer.clone();
            let apply = {
                let draft = draft.clone();
                let workspace = workspace.clone();
                move |window: &mut Window, cx: &mut App| {
                    let state = draft.read(cx);
                    let recording = state.recording;
                    if !recording.notes && !recording.audio {
                        window.push_notification(
                            Notification::error("Enable notes or audio recording."),
                            cx,
                        );
                        return;
                    }
                    let mut audio = audio::settings(cx);
                    audio.device_name = selected_device(&output, &output_default, cx);
                    audio.input_device_name = selected_device(&input, &input_default, cx);
                    if let Some(value) = rate.read(cx).selected_value().and_then(|v| v.parse().ok())
                    {
                        audio.sample_rate = value;
                    }
                    if let Some(value) = buffer
                        .read(cx)
                        .selected_value()
                        .and_then(|v| v.parse().ok())
                    {
                        audio.buffer_frames = value;
                    }
                    audio.midi_inputs = (!state.midi_all).then(|| state.midi_selected.clone());
                    if let Err(error) = persist(&audio) {
                        window.push_notification(
                            Notification::error(format!("Could not save settings. {error}")),
                            cx,
                        );
                        return;
                    }
                    let previous = audio::settings(cx);
                    let restart = previous.device_name != audio.device_name
                        || previous.sample_rate != audio.sample_rate
                        || previous.buffer_frames != audio.buffer_frames;
                    let selected = audio.midi_inputs.clone();
                    audio::set_settings(audio, cx);
                    window.close_dialog(cx);
                    let _ = workspace.update(cx, |this, cx| {
                        this.recording_options = recording;
                        this.select_midi(selected, cx);
                        if restart {
                            this.restart_audio(window, cx);
                        }
                    });
                }
            };
            dialog
                .title("Audio and MIDI settings")
                .w(px(580.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(row("Output device", &fields.output))
                        .child(row("Input device", &fields.input))
                        .child(row("Preferred sample rate (Hz)", &fields.rate))
                        .child(row("Preferred buffer (frames)", &fields.buffer))
                        .child(div().mt_2().child("MIDI inputs"))
                        .child(option(
                            &draft,
                            "midi-all",
                            "All available MIDI inputs",
                            draft_state.midi_all,
                            |draft, value| draft.midi_all = value,
                        ))
                        .child(
                            div()
                                .id("midi-ports")
                                .max_h(px(110.0))
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .when(ports.is_empty(), |div| div.child("No MIDI inputs detected"))
                                .children(ports.iter().enumerate().map(|(index, (id, name))| {
                                    let id = id.clone();
                                    Checkbox::new(("midi-port", index))
                                        .checked(
                                            draft_state.midi_all
                                                || draft_state.midi_selected.contains(&id),
                                        )
                                        .label(name.clone())
                                        .disabled(draft_state.midi_all)
                                        .on_click({
                                            let draft = draft.clone();
                                            move |checked, _, cx| {
                                                draft.update(cx, |draft, cx| {
                                                    if *checked
                                                        && !draft.midi_selected.contains(&id)
                                                    {
                                                        draft.midi_selected.push(id.clone());
                                                    } else if !checked {
                                                        draft
                                                            .midi_selected
                                                            .retain(|port| *port != id);
                                                    }
                                                    cx.notify();
                                                })
                                            }
                                        })
                                })),
                        )
                        .child(div().mt_2().child("Recording"))
                        .child(option(
                            &draft,
                            "record-notes",
                            "Record notes",
                            recording.notes,
                            |draft, value| draft.recording.notes = value,
                        ))
                        .child(option(
                            &draft,
                            "record-audio",
                            "Record audio input to playlist",
                            recording.audio,
                            |draft, value| draft.recording.audio = value,
                        ))
                        .child(option(
                            &draft,
                            "record-quantize",
                            "Snap recorded note starts to the toolbar grid",
                            recording.quantize,
                            |draft, value| draft.recording.quantize = value,
                        )),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("audio-settings-cancel")
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("audio-settings-apply")
                                .primary()
                                .label("Apply")
                                .on_click(move |_, window, cx| apply(window, cx)),
                        ),
                )
        });
    }
}

fn persist(audio: &AudioSettings) -> Result<(), studio_project::ProjectError> {
    let mut settings = load_settings()?;
    settings.audio = audio.clone();
    save_settings(&settings)
}

fn default_label(device: Option<cpal::Device>) -> SharedString {
    device
        .and_then(|device| device.description().ok())
        .map_or_else(
            || "System default".into(),
            |info| format!("System default ({})", info.name()).into(),
        )
}

fn device_choice(
    mut devices: Vec<String>,
    selected: Option<String>,
    default: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Choice {
    devices.sort();
    devices.dedup();
    if let Some(name) = &selected
        && !devices.contains(name)
    {
        devices.push(name.clone());
    }
    let selected = selected
        .as_ref()
        .and_then(|name| devices.iter().position(|device| device == name))
        .map_or(0, |index| index + 1);
    let choices = std::iter::once(default)
        .chain(devices.into_iter().map(Into::into))
        .collect();
    make_choice(choices, selected, window, cx)
}

fn numeric_choice(values: &[u32], current: u32, window: &mut Window, cx: &mut App) -> Choice {
    let mut values = values.to_vec();
    values.push(current);
    values.sort_unstable();
    values.dedup();
    let selected = values
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    make_choice(
        values
            .iter()
            .map(|value| value.to_string().into())
            .collect(),
        selected,
        window,
        cx,
    )
}

fn make_choice(
    values: Vec<SharedString>,
    selected: usize,
    window: &mut Window,
    cx: &mut App,
) -> Choice {
    cx.new(|cx| SelectState::new(values, Some(IndexPath::default().row(selected)), window, cx))
}

fn selected_device(choice: &Choice, default: &SharedString, cx: &App) -> Option<String> {
    choice
        .read(cx)
        .selected_value()
        .filter(|value| *value != default)
        .map(ToString::to_string)
}

fn row(label: &'static str, choice: &Choice) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().w(px(218.0)).flex_shrink_0().child(label))
        .child(div().min_w_0().flex_1().child(Select::new(choice).w_full()))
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
