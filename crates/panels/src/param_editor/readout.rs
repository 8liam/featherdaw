//! Live values a processor reports: the note a tuner hears, and what a
//! pitch corrector hears and pulls it to, with a keyboard of the notes it
//! allows, and the lanes of a harmonizer. The editor repaints on a timer while it shows one.

use gpui::{
    AnyElement, App, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::builtin::note_name;
use studio_plugin::builtin::pitch_corrector_params::{
    CUSTOM_SCALE, KEY, KEY_DEFAULT, NOTE_DEFAULT, NOTE_FIRST, SCALE, SCALE_DEFAULT, scale_mask,
};
use studio_plugin::{
    CorrectionReading, GainMeter, GainReadout, HarmonyReading, ParamId, PitchReading,
    ProcessorConfig, Readout,
};
use studio_state::AppState;
use studio_ui::ControlExt as _;
use studio_ui::ThemeColors;

use super::config::*;
use super::types::ParamEditor;

impl ParamEditor {
    /// The panel that shows `readout`. Repaints once it moves.
    pub(super) fn readout_row(
        &mut self,
        config: &ProcessorConfig,
        readout: Readout,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.refresh.is_none() {
            self.refresh = Some(cx.spawn(async |this, cx| {
                loop {
                    cx.background_executor().timer(READOUT_REFRESH).await;
                    let moved = this.update(cx, |this, cx| {
                        let moved = this.live_changed(cx);
                        if moved {
                            this.refresh = None;
                            cx.notify();
                        }
                        moved
                    });
                    // The next drawing starts the wait again.
                    if !matches!(moved, Ok(false)) {
                        return;
                    }
                }
            }));
        }
        match readout {
            Readout::Pitch(reading) => tuner_panel(reading, colors),
            Readout::Correction(reading) => correction_panel(self.key, config, reading, colors),
            Readout::Harmony(reading) => harmony_panel(reading, colors),
            Readout::Gain(gain) => gain_row(gain, colors),
            // Slackline draws its playheads on its own curve editor.
            Readout::Slots(_) => div().into_any_element(),
        }
    }
}

/// The frame every readout sits in.
fn panel(colors: ThemeColors) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
}

/// A meter from -50 to +50 cents with a marker at `cents`, green inside
/// the in-tune band.
fn cents_meter(cents: Option<f32>, width: f32, colors: ThemeColors) -> AnyElement {
    let half = width / 2.0;
    let band = IN_TUNE_CENTS / METER_SPAN_CENTS * half;
    let marker = cents.map(|cents| {
        let cents = cents.clamp(-METER_SPAN_CENTS, METER_SPAN_CENTS);
        let color = if cents.abs() <= IN_TUNE_CENTS {
            colors.success
        } else {
            colors.accent
        };
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(px(METER_MARKER))
            .left(px(
                half + cents / METER_SPAN_CENTS * half - METER_MARKER / 2.0
            ))
            .rounded(px(METER_MARKER / 2.0))
            .bg(color)
    });
    let ticks = (1..PITCH_METER_TICKS).map(|tick| {
        let left = width * tick as f32 / PITCH_METER_TICKS as f32;
        div()
            .absolute()
            .bottom_0()
            .h(px(METER_HEIGHT / 2.0))
            .w(px(1.0))
            .left(px(left))
            .bg(colors.grid_beat)
    });
    div()
        .relative()
        .w(px(width))
        .h(px(METER_HEIGHT))
        .rounded(px(SECTION_CORNER))
        .bg(colors.step_off)
        .children(ticks)
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(band * 2.0))
                .left(px(half - band))
                .bg(colors.success.opacity(IN_TUNE_ALPHA)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(METER_LINE))
                .left(px(half - METER_LINE / 2.0))
                .bg(colors.border),
        )
        .children(marker)
        .into_any_element()
}

/// A big note name over a small caption.
fn big_note(caption: &'static str, note: String, color: Hsla, colors: ThemeColors) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .min_w(px(PITCH_NOTE_WIDTH))
        .child(div().text_xs().text_color(colors.text_muted).child(caption))
        .child(div().text_3xl().text_color(color).child(note))
        .into_any_element()
}

/// The note, a meter from -50 to +50 cents and the frequency.
fn tuner_panel(reading: Option<PitchReading>, colors: ThemeColors) -> AnyElement {
    let (note, detail) = reading.map_or_else(
        || (NO_PITCH.to_owned(), String::new()),
        |reading| {
            (
                note_name(reading.key),
                pitch_detail(reading.cents, reading.frequency),
            )
        },
    );
    panel(colors)
        .child(big_note(HEARD_CAPTION, note, colors.text, colors))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(CONTROL_GAP))
                .child(cents_meter(
                    reading.map(|reading| reading.cents),
                    METER_WIDTH,
                    colors,
                ))
                .child(div().text_xs().text_color(colors.text_muted).child(detail)),
        )
        .into_any_element()
}

/// What the corrector hears and the note it pulls to, the input's cents
/// and the shift, over a keyboard of the allowed notes.
fn correction_panel(
    key: ProcessorKey,
    config: &ProcessorConfig,
    reading: Option<CorrectionReading>,
    colors: ThemeColors,
) -> AnyElement {
    let heard = reading.map_or_else(|| NO_PITCH.to_owned(), |r| note_name(r.input.key));
    let target = reading.map_or_else(|| NO_PITCH.to_owned(), |r| note_name(r.target));
    let detail = reading.map_or_else(String::new, |r| {
        format!(
            "{}   {SHIFT_CAPTION} {:+.0} ct",
            pitch_detail(r.input.cents, r.input.frequency),
            r.shift_cents
        )
    });
    let display = panel(colors)
        .child(big_note(HEARD_CAPTION, heard, colors.text, colors))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(CONTROL_GAP))
                .child(cents_meter(
                    reading.map(|r| r.input.cents),
                    METER_WIDTH,
                    colors,
                ))
                .child(div().text_xs().text_color(colors.text_muted).child(detail)),
        )
        .child(big_note(TARGET_CAPTION, target, colors.accent, colors));
    let mask = allowed(config);
    let classes = reading.map(|r| (r.input.key % 12, r.target % 12));
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(display)
        .child(keyboard(key, config, mask, classes, colors))
        .into_any_element()
}

/// A parameter's saved value, or `default`.
fn value(config: &ProcessorConfig, id: u32, default: f64) -> f64 {
    config.state.param(ParamId(id)).unwrap_or(default)
}

/// The note switches, C first.
fn switches(config: &ProcessorConfig) -> [bool; 12] {
    let default = f64::from(u8::from(NOTE_DEFAULT));
    std::array::from_fn(|class| value(config, NOTE_FIRST + class as u32, default) >= 0.5)
}

/// The pitch classes the key and scale allow now, C first.
fn allowed(config: &ProcessorConfig) -> [bool; 12] {
    let key = value(config, KEY, KEY_DEFAULT as f64).round().max(0.0) as usize;
    let scale = value(config, SCALE, SCALE_DEFAULT as f64).round().max(0.0) as usize;
    scale_mask(key % 12, scale, switches(config))
}

/// Flips `class`. A key and scale become a custom scale of the same notes
/// first, so the click changes only that note. One undo step.
fn toggle(key: ProcessorKey, config: &ProcessorConfig, class: usize, cx: &mut App) {
    let custom = value(config, SCALE, SCALE_DEFAULT as f64).round() as usize == CUSTOM_SCALE;
    let mut mask = allowed(config);
    mask[class] = !mask[class];
    let set = |id: u32, value: f64| Edit::SetProcessorParam {
        target: key,
        param: ParamId(id),
        value: Some(value),
    };
    let on = |allowed: bool| f64::from(u8::from(allowed));
    let edits = if custom {
        vec![set(NOTE_FIRST + class as u32, on(mask[class]))]
    } else {
        std::iter::once(set(SCALE, CUSTOM_SCALE as f64))
            .chain((0..12).map(|class| set(NOTE_FIRST + class as u32, on(mask[class]))))
            .collect()
    };
    let edit = Edit::Batch {
        label: EditLabel(TOGGLE_NOTE_LABEL.into()),
        edits,
    };
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| state.set_hint(error.to_string(), cx));
    }
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C sharp", "D", "D sharp", "E", "F", "F sharp", "G", "G sharp", "A", "A sharp", "B",
];

/// Pitch classes of the white keys from C, and of the black keys with the
/// white key each sits after.
const WHITE: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
const BLACK: [(usize, usize); 5] = [(1, 0), (3, 1), (6, 3), (8, 4), (10, 5)];

/// One octave of keys. Allowed notes are lit; the heard note gets a ring
/// and the target note the accent. A click turns a note on or off.
fn keyboard(
    key: ProcessorKey,
    config: &ProcessorConfig,
    mask: [bool; 12],
    classes: Option<(u8, u8)>,
    colors: ThemeColors,
) -> AnyElement {
    let heard = classes.map(|(heard, _)| usize::from(heard));
    let target = classes.map(|(_, target)| usize::from(target));
    let face = |class: usize, black: bool| {
        if target == Some(class) {
            colors.accent
        } else if !mask[class] {
            colors.step_off
        } else if black {
            colors.black_key
        } else {
            colors.white_key
        }
    };
    let key_cell = |class: usize, black: bool| {
        let config = config.clone();
        let (width, height) = if black {
            (BLACK_KEY_WIDTH, BLACK_KEY_HEIGHT)
        } else {
            (WHITE_KEY_WIDTH, WHITE_KEY_HEIGHT)
        };
        let ring = if heard == Some(class) {
            colors.accent_active
        } else {
            colors.border
        };
        let lamp = if mask[class] {
            colors.led_on
        } else {
            colors.led_off
        };
        div()
            .id((PITCH_KEY_ID, class))
            .absolute()
            .top_0()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .pb(px(KEY_LAMP_SIZE))
            .rounded_b(px(SECTION_CORNER))
            .border(px(if heard == Some(class) { KEY_RING } else { 1.0 }))
            .border_color(ring)
            .bg(face(class, black))
            .cursor_pointer()
            .control_in(Role::Switch, colors)
            .aria_label(NOTE_NAMES[class])
            .aria_toggled(mask[class].into())
            .on_click(move |_, _, cx| toggle(key, &config, class, cx))
            .child(
                div()
                    .size(px(KEY_LAMP_SIZE))
                    .rounded(px(KEY_LAMP_SIZE / 2.0))
                    .bg(lamp),
            )
    };
    let whites = WHITE
        .iter()
        .enumerate()
        .map(|(index, &class)| key_cell(class, false).left(px(index as f32 * WHITE_KEY_WIDTH)));
    let blacks = BLACK.iter().map(|&(class, after)| {
        let left = (after + 1) as f32 * WHITE_KEY_WIDTH - BLACK_KEY_WIDTH / 2.0;
        key_cell(class, true).left(px(left))
    });
    div()
        .flex()
        .items_end()
        .gap(px(GAP))
        .child(
            div()
                .relative()
                .w(px(WHITE.len() as f32 * WHITE_KEY_WIDTH))
                .h(px(WHITE_KEY_HEIGHT))
                .children(whites)
                .children(blacks),
        )
        .child(
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(KEYBOARD_HINT),
        )
        .into_any_element()
}

/// Each gain meter: its name, a bar from the center (reduction left, boost
/// right) and its value. The playhead of a `GainReadout` is drawn on the
/// layout's curve instead, so a readout of only a playhead shows nothing.
fn gain_row(gain: GainReadout, colors: ThemeColors) -> AnyElement {
    if gain.meters.iter().all(Option::is_none) {
        return div().into_any_element();
    }
    let meters = gain
        .meters
        .into_iter()
        .flatten()
        .map(|meter| gain_meter(meter, colors));
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
        .children(meters)
        .into_any_element()
}

fn gain_meter(meter: GainMeter, colors: ThemeColors) -> AnyElement {
    let half = GAIN_METER_WIDTH / 2.0;
    let share = (meter.db / GAIN_METER_SPAN_DB).clamp(-1.0, 1.0);
    let width = share.abs() * half;
    let fill = div()
        .absolute()
        .top_0()
        .h_full()
        .w(px(width))
        .left(px(if share < 0.0 { half - width } else { half }))
        .bg(colors.accent);
    let bar = div()
        .relative()
        .w(px(GAIN_METER_WIDTH))
        .h(px(METER_HEIGHT))
        .rounded(px(SECTION_CORNER))
        .bg(colors.step_off)
        .child(fill)
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(METER_LINE))
                .left(px(half - METER_LINE / 2.0))
                .bg(colors.border),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(CONTROL_GAP))
        .child(div().text_xs().text_color(colors.text).child(meter.label))
        .child(bar)
        .child(
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(gain_detail(meter.db)),
        )
        .into_any_element()
}

/// One lane per voice, highest pitch to the right, with the lead on top. A
/// line through every lane marks the lead, so each interval shows as the
/// distance from it.
fn harmony_panel(reading: HarmonyReading, colors: ThemeColors) -> AnyElement {
    let lead = reading.lead;
    let voices = reading
        .voices
        .into_iter()
        .enumerate()
        .map(|(index, voice)| lane(voice_label(index), voice, lead, colors.step_on, colors));
    panel(colors)
        .flex_col()
        .items_start()
        .gap(px(CONTROL_GAP))
        .debug_selector(|| HARMONY_SELECTOR.to_owned())
        .child(lane(LEAD.to_owned(), lead, lead, colors.accent, colors))
        .children(voices)
        .into_any_element()
}

/// A named lane with a pill at `reading` and a line at `lead`.
fn lane(
    name: String,
    reading: Option<PitchReading>,
    lead: Option<PitchReading>,
    pill: Hsla,
    colors: ThemeColors,
) -> AnyElement {
    let (note, detail) = reading.map_or_else(
        || (NO_PITCH.to_owned(), String::new()),
        |reading| {
            (
                note_name(reading.key),
                pitch_detail(reading.cents, reading.frequency),
            )
        },
    );
    let line = |at: f32, color: Hsla| {
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(px(LANE_LINE))
            .left(px(at - LANE_LINE / 2.0))
            .bg(color)
    };
    let octaves = (LANE_LOW_KEY..=LANE_HIGH_KEY)
        .step_by(LANE_KEYS_PER_LINE)
        .map(|key| line(lane_position(f32::from(key)), colors.border));
    let lead = lead.map(|lead| line(lane_position(pitch_of(lead)), colors.accent));
    let pill = reading.map(|reading| {
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(px(LANE_PILL))
            .left(px(lane_position(pitch_of(reading)) - LANE_PILL / 2.0))
            .rounded_full()
            .bg(pill)
    });
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .text_xs()
        .child(
            div()
                .w(px(LANE_NAME_WIDTH))
                .text_color(colors.text_muted)
                .child(name),
        )
        .child(
            div()
                .w(px(LANE_NOTE_WIDTH))
                .text_color(colors.text)
                .child(note),
        )
        .child(
            div()
                .relative()
                .flex_none()
                .w(px(LANE_WIDTH))
                .h(px(LANE_HEIGHT))
                .rounded_full()
                .overflow_hidden()
                .bg(colors.step_off)
                .children(octaves)
                .children(lead)
                .children(pill),
        )
        .child(div().text_color(colors.text_muted).child(detail))
        .into_any_element()
}

/// A reading in fractional MIDI keys.
fn pitch_of(reading: PitchReading) -> f32 {
    f32::from(reading.key) + reading.cents / CENTS_PER_KEY
}

/// Where a pitch in MIDI keys sits along a lane, kept inside it.
fn lane_position(pitch: f32) -> f32 {
    let (low, high) = (f32::from(LANE_LOW_KEY), f32::from(LANE_HIGH_KEY));
    let edge = LANE_PILL / 2.0;
    edge + ((pitch - low) / (high - low)).clamp(0.0, 1.0) * (LANE_WIDTH - LANE_PILL)
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use studio_core::{Edit, EffectSlot, MixerTrackIndex, ProcessorKey};
    use studio_plugin::builtin::DESCANT_ID;
    use studio_plugin::{ProcessorConfig, ProcessorId};
    use studio_state::AppState;

    use super::*;

    #[test]
    fn lanes_keep_every_pitch_inside() {
        assert_eq!(lane_position(0.0), LANE_PILL / 2.0);
        assert_eq!(lane_position(127.0), LANE_WIDTH - LANE_PILL / 2.0);
        assert!(lane_position(69.0) < lane_position(73.0));
    }

    #[gpui::test]
    fn the_harmonizer_editor_renders(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_utils::paths::isolate_config_dir();
            AppState::init_demo(cx);
        });
        let slot = cx.update(|cx| {
            let project = AppState::global(cx).project.clone();
            project.update(cx, |store, cx| {
                let id = store.allocate_effect_slot_id();
                let config = ProcessorConfig::new(ProcessorId::new(DESCANT_ID));
                let edit = Edit::AddEffect {
                    track: MixerTrackIndex(1),
                    slot: EffectSlot::new(id, config),
                    index: 0,
                };
                store.apply(edit, cx).unwrap();
                id
            })
        });
        cx.run_until_parked();
        let (_, cx) = cx.add_window_view(|_, cx| ParamEditor::new(ProcessorKey::Effect(slot), cx));
        cx.run_until_parked();
        let lanes = cx.debug_bounds(HARMONY_SELECTOR).unwrap();
        assert!(lanes.size.width >= px(LANE_WIDTH), "{lanes:?}");
        assert!(lanes.size.height >= px(5.0 * LANE_HEIGHT), "{lanes:?}");
    }
}
