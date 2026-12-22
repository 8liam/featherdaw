//! FL's "Link to controller" with its Remote control settings dialog, and
//! the list of every controller link.

mod config;
mod list;

use gpui::component::WindowExt as _;
use gpui::component::button::ButtonVariants as _;
use gpui::component::{Disableable as _, Selectable as _, Sizable as _};
use gpui::{
    AnyElement, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, px,
};
use studio_core::{
    ControllerLink, LearnState, LinkAction, LinkSource, LinkTarget, MixerTrackIndex,
    TransportControl,
};
use studio_state::{
    AppState, accept_controller_learn, automation_source, start_controller_learn,
    start_last_tweaked_learn, update_controller_learn,
};
use studio_ui::{Knob, KnobSize, Lcd, LcdSize, theme};

use config::*;
pub use list::open_links;

/// Opens the dialog for `target`, auto detect on.
pub fn open_link(target: LinkTarget, window: &mut Window, cx: &mut App) {
    start_controller_learn(target, cx);
    show(window, cx);
}

/// Opens the dialog for the control moved last, as FL's Tools > Last
/// tweaked > Link to controller.
pub fn open_last_tweaked(window: &mut Window, cx: &mut App) {
    if start_last_tweaked_learn(cx) {
        show(window, cx);
    }
}

/// Opens the dialog to change `link`, saved globally with `global`.
pub(crate) fn open_edit(link: ControllerLink, global: bool, window: &mut Window, cx: &mut App) {
    update_controller_learn(|learn| learn.edit(link, global), cx);
    show(window, cx);
}

fn show(window: &mut Window, cx: &mut App) {
    let view = cx.new(LinkDialog::new);
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(TITLE).w(px(DIALOG_WIDTH)).child(view.clone())
    });
}

/// The settings of the link being made.
struct LinkDialog {
    error: Option<String>,
    _subscription: Subscription,
}

impl LinkDialog {
    fn new(cx: &mut Context<Self>) -> Self {
        let workspace = AppState::global(cx).workspace.clone();
        let subscription = cx.observe(&workspace, |_, _, cx| cx.notify());
        // Closing the dialog any way stops it taking MIDI input.
        cx.on_release(|_, cx| update_controller_learn(LearnState::cancel, cx))
            .detach();
        Self {
            error: None,
            _subscription: subscription,
        }
    }
}

/// A display name for a link target.
pub(crate) fn target_name(target: LinkTarget, cx: &App) -> String {
    let app = AppState::global(cx);
    let project = app.project.read(cx).project();
    let track = |index: MixerTrackIndex| match index.0 {
        0 => MASTER.to_owned(),
        n => project
            .mixer_track(index)
            .map_or_else(|| format!("{TRACK} {n}"), |strip| strip.name.clone()),
    };
    match target {
        LinkTarget::Value(value) => {
            automation_source(project, app.engine.read(cx).processors(), value)
                .map_or_else(|| GONE.to_owned(), |(name, _)| name)
        }
        LinkTarget::Action(LinkAction::MixerSend { track: from, to }) => {
            format!("{} {SEND} {}", track(from), track(to))
        }
        LinkTarget::Action(LinkAction::Transport(control)) => match control {
            TransportControl::Play => PLAY,
            TransportControl::Stop => STOP,
            TransportControl::Record => RECORD,
        }
        .to_owned(),
    }
}

/// The control a link listens to, as "CC 74 ch 5".
pub(crate) fn source_name(link: &ControllerLink) -> String {
    let kind = SOURCES
        .iter()
        .find(|(source, _)| *source == link.source)
        .map_or("", |(_, label)| label);
    let channel = link
        .midi_channel
        .map_or_else(|| OMNI.to_owned(), |channel| format!("ch {}", channel + 1));
    match link.source {
        LinkSource::PitchBend => format!("{kind} {channel}"),
        LinkSource::Cc | LinkSource::Note => format!("{kind} {} {channel}", link.cc),
    }
}

fn next<T: Copy + PartialEq>(choices: &[(T, &'static str)], current: T) -> T {
    let index = choices
        .iter()
        .position(|(value, _)| *value == current)
        .unwrap_or(0);
    choices[(index + 1) % choices.len()].0
}

fn label<T: Copy + PartialEq>(choices: &[(T, &'static str)], current: T) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| *value == current)
        .map_or("", |(_, label)| label)
}

/// Changes the draft and marks its control as chosen by hand.
fn choose(change: impl FnOnce(&mut ControllerLink), cx: &mut App) {
    update_controller_learn(
        |learn| {
            learn.update(change);
            learn.choose();
        },
        cx,
    );
}

fn set(change: impl FnOnce(&mut ControllerLink), cx: &mut App) {
    update_controller_learn(|learn| learn.update(change), cx);
}

fn channel_step(channel: Option<u8>, delta: i32) -> Option<u8> {
    // -1 is omni, 0 to 15 the channels.
    let current = channel.map_or(-1, i32::from);
    let next = (current + delta).clamp(-1, CHANNELS - 1);
    u8::try_from(next).ok()
}

fn number_step(number: u8, delta: i32) -> u8 {
    u8::try_from((i32::from(number) + delta).clamp(0, NUMBER_MAX)).unwrap_or(0)
}

fn knob(
    id: &'static str,
    caption: &'static str,
    value: f32,
    commit: impl Fn(f32, &mut App) + 'static,
) -> Knob {
    Knob::new(id, value.clamp(0.0, 1.0))
        .size(KnobSize::Small)
        .label(caption.into())
        .value_text(|value| format!("{:.0}%", value * 100.0).into())
        .on_commit(move |value, _, cx| commit(value, cx))
}

fn lcd(id: &'static str, text: String, tip: &'static str) -> Lcd {
    Lcd::new(id, text.into())
        .tip(tip)
        .min_chars(LCD_CHARS)
        .size(LcdSize::Compact)
}

fn captioned(control: impl IntoElement, caption: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(CAPTION_GAP))
        .child(control)
        .child(div().text_xs().child(caption))
        .into_any_element()
}

fn row(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_end()
        .gap(px(GAP))
        .children(children)
        .into_any_element()
}

impl Render for LinkDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = theme(cx).colors.text_muted;
        let LearnState::Listening {
            draft,
            auto_detect,
            detected,
            ..
        } = AppState::global(cx).workspace.read(cx).controller_learn
        else {
            return div().into_any_element();
        };
        let status = if detected {
            source_name(&draft)
        } else {
            WAITING.to_owned()
        };
        let detect = studio_ui::button("link-auto-detect")
            .xsmall()
            .label(AUTO_DETECT)
            .tooltip(AUTO_DETECT_HINT)
            .selected(auto_detect)
            .on_click(move |_, _, cx| {
                update_controller_learn(|learn| learn.set_auto_detect(!auto_detect), cx);
            });
        let source = studio_ui::button("link-source")
            .xsmall()
            .label(label(&SOURCES, draft.source))
            .on_click(move |_, _, cx| {
                let source = next(&SOURCES, draft.source);
                choose(
                    |link| {
                        link.source = source;
                        if source == LinkSource::PitchBend {
                            link.cc = 0;
                        }
                        if source != LinkSource::Cc {
                            link.encoder = studio_core::EncoderMode::Absolute;
                        }
                    },
                    cx,
                );
            });
        let channel_text = draft
            .midi_channel
            .map_or_else(|| OMNI.to_owned(), |channel| format!("{}", channel + 1));
        let change_channel = move |delta: i32, cx: &mut App| {
            let channel = channel_step(draft.midi_channel, delta);
            choose(|link| link.midi_channel = channel, cx);
        };
        let channel = lcd("link-channel", channel_text, CHANNEL_HINT)
            .on_drag(move |delta, _, cx| change_channel(delta, cx))
            .on_step(move |delta, _, cx| change_channel(delta, cx));
        let change_number = move |delta: i32, cx: &mut App| {
            if draft.source != LinkSource::PitchBend {
                let number = number_step(draft.cc, delta);
                choose(|link| link.cc = number, cx);
            }
        };
        let number = lcd("link-number", format!("{}", draft.cc), NUMBER_HINT)
            .on_drag(move |delta, _, cx| change_number(delta, cx))
            .on_step(move |delta, _, cx| change_number(delta, cx));
        let min = knob("link-min", MIN, draft.min, |value, cx| {
            set(|link| link.min = value, cx);
        });
        let max = knob("link-max", MAX, draft.max, |value, cx| {
            set(|link| link.max = value, cx);
        });
        let curve = studio_ui::button("link-curve")
            .xsmall()
            .label(label(&CURVES, draft.curve))
            .on_click(move |_, _, cx| {
                let curve = next(&CURVES, draft.curve);
                set(|link| link.curve = curve, cx);
            });
        let encoder = studio_ui::button("link-encoder")
            .xsmall()
            .label(label(&ENCODERS, draft.encoder))
            .disabled(draft.source != LinkSource::Cc)
            .on_click(move |_, _, cx| {
                let encoder = next(&ENCODERS, draft.encoder);
                set(|link| link.encoder = encoder, cx);
            });
        let pickup = studio_ui::button("link-pickup")
            .xsmall()
            .label(PICKUP)
            .tooltip(PICKUP_HINT)
            .selected(draft.pickup)
            .on_click(move |_, _, cx| set(|link| link.pickup = !draft.pickup, cx));
        let feedback = studio_ui::button("link-feedback")
            .xsmall()
            .label(FEEDBACK)
            .tooltip(FEEDBACK_HINT)
            .selected(draft.feedback)
            .disabled(draft.target.transport().is_some())
            .on_click(move |_, _, cx| set(|link| link.feedback = !draft.feedback, cx));
        let accept =
            |id: &'static str, text: &'static str, global: bool, cx: &mut Context<Self>| {
                studio_ui::button(id)
                    .small()
                    .label(text)
                    .on_click(
                        cx.listener(move |this: &mut Self, _, window: &mut Window, cx| {
                            match accept_controller_learn(global, cx) {
                                Ok(_) => window.close_dialog(cx),
                                Err(error) => this.error = Some(error),
                            }
                            cx.notify();
                        }),
                    )
            };
        let buttons = row(vec![
            accept("link-accept", ACCEPT, false, cx)
                .primary()
                .into_any_element(),
            accept("link-accept-global", ACCEPT_GLOBAL, true, cx)
                .tooltip(ACCEPT_GLOBAL_HINT)
                .into_any_element(),
            studio_ui::button("link-cancel")
                .small()
                .label(CANCEL)
                .on_click(|_, window, cx| window.close_dialog(cx))
                .into_any_element(),
        ]);
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_sm().child(target_name(draft.target, cx)))
            .child(row(vec![
                detect.into_any_element(),
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(status)
                    .into_any_element(),
            ]))
            .child(row(vec![
                source.into_any_element(),
                captioned(channel, CHANNEL),
                captioned(number, NUMBER),
            ]))
            .child(row(vec![
                min.into_any_element(),
                max.into_any_element(),
                curve.into_any_element(),
                encoder.into_any_element(),
                pickup.into_any_element(),
                feedback.into_any_element(),
            ]))
            .children(self.error.clone().map(|error| {
                div()
                    .text_xs()
                    .text_color(theme(cx).colors.record)
                    .child(error)
            }))
            .child(buttons)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_steps_run_from_omni_to_sixteen() {
        assert_eq!(channel_step(None, 1), Some(0));
        assert_eq!(channel_step(Some(0), -1), None);
        assert_eq!(channel_step(None, -1), None);
        assert_eq!(channel_step(Some(15), 1), Some(15));
        assert_eq!(number_step(127, 1), 127);
        assert_eq!(number_step(0, -1), 0);
    }

    #[test]
    fn choices_step_round() {
        assert_eq!(next(&SOURCES, LinkSource::PitchBend), LinkSource::Cc);
        assert_eq!(label(&CURVES, studio_core::LinkCurve::Log), "Log");
    }
}
