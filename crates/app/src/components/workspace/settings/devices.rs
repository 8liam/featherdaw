//! Audio device lists, numeric choices and the settings file.

use cpal::traits::{DeviceTrait, HostTrait};
use gpui::component::IndexPath;
use gpui::component::select::SelectState;
use gpui::{App, AppContext as _, SharedString, Window};
use studio_project::{AudioSettings, update_settings};

use super::config::*;
use super::types::{Choice, Devices};
use crate::audio::midi::{Backend as _, Midir};
use crate::audio::{self, input};

/// Device, rate and buffer choices for the current audio settings.
pub(super) fn devices(current: &AudioSettings, window: &mut Window, cx: &mut App) -> Devices {
    let host = cpal::default_host();
    let output = studio_engine::AudioEngine::output_devices()
        .unwrap_or_default()
        .into_iter()
        .map(|device| device.name)
        .collect();
    let input = input::input_devices().unwrap_or_default();
    let output_default = default_label(host.default_output_device());
    let input_default = default_label(host.default_input_device());
    let latency = f64::from(current.record_offset_us) / MICROS_PER_MS;
    Devices {
        latency: cx.new(|cx| {
            gpui::component::input::InputState::new(window, cx).default_value(latency.to_string())
        }),
        output: device_choice(
            output,
            current.device_name.clone(),
            output_default.clone(),
            window,
            cx,
        ),
        input: device_choice(
            input,
            current.input_device_name.clone(),
            input_default.clone(),
            window,
            cx,
        ),
        rate: numeric_choice(&SAMPLE_RATES, current.sample_rate, window, cx),
        buffer: numeric_choice(&BUFFER_FRAMES, current.buffer_frames, window, cx),
        output_default,
        input_default,
    }
}

/// MIDI ports by id and name. Chosen ports that are gone stay listed.
pub(super) fn midi_ports(current: &AudioSettings) -> Vec<(String, String)> {
    let mut ports: Vec<(String, String)> = Midir
        .inputs()
        .unwrap_or_default()
        .into_iter()
        .map(|port| (port.id, port.name))
        .collect();
    for id in current.midi_inputs.iter().flatten() {
        if !ports.iter().any(|(port, _)| port == id) {
            ports.push((id.clone(), format!("{id} {MIDI_DISCONNECTED}")));
        }
    }
    ports
}

/// Reads the device choices into audio settings.
pub(super) fn read_devices(devices: &Devices, cx: &App) -> AudioSettings {
    let mut audio = audio::settings(cx);
    audio.device_name = selected_device(&devices.output, &devices.output_default, cx);
    audio.input_device_name = selected_device(&devices.input, &devices.input_default, cx);
    if let Some(value) = selected_number(&devices.rate, cx) {
        audio.sample_rate = value;
    }
    if let Some(value) = selected_number(&devices.buffer, cx) {
        audio.buffer_frames = value;
    }
    audio
}

pub(super) fn persist(audio: &AudioSettings) -> Result<(), studio_project::ProjectError> {
    update_settings(|settings| settings.audio = audio.clone())
}

fn default_label(device: Option<cpal::Device>) -> SharedString {
    device
        .and_then(|device| device.description().ok())
        .map_or_else(
            || SYSTEM_DEFAULT.into(),
            |info| format!("{SYSTEM_DEFAULT} ({})", info.name()).into(),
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

/// A choice of `values` plus `current`, with `current` selected.
pub(super) fn numeric_choice(
    values: &[u32],
    current: u32,
    window: &mut Window,
    cx: &mut App,
) -> Choice {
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

/// The number a numeric choice shows.
pub(super) fn selected_number(choice: &Choice, cx: &App) -> Option<u32> {
    choice
        .read(cx)
        .selected_value()
        .and_then(|value| value.parse().ok())
}

pub(super) fn make_choice(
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
