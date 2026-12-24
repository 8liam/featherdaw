//! Time signature editing, with separate beat count and beat unit controls.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{
    Context, DispatchPhase, IntoElement, MouseButton, MouseUpEvent, ParentElement as _, Render,
    Styled as _, Window, canvas, div, px,
};
use studio_core::{TIME_SIGNATURE_DENOMINATOR_MAX, TIME_SIGNATURE_NUMERATOR_MAX, TimeSignature};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::{Lcd, theme};

use super::config::{
    DENOMINATOR_HINT, NUMERATOR_HINT, RECESS_CORNER, ROW_HEIGHT, TIME_SIGNATURE_PRESETS,
    TIME_SIGNATURE_SEPARATOR, TIME_SIGNATURE_WIDTH,
};

pub(crate) struct TimeSignatureDisplay {
    preview: Option<TimeSignature>,
}

/// Formats a signature as `numerator/denominator`, for example `6/8`.
pub(crate) fn format_time_signature(signature: TimeSignature) -> String {
    format!(
        "{}{TIME_SIGNATURE_SEPARATOR}{}",
        signature.numerator, signature.denominator
    )
}

/// Reads `numerator/denominator`, ignoring spaces. Only valid signatures pass.
pub(crate) fn parse_time_signature(text: &str) -> Option<TimeSignature> {
    let (numerator, denominator) = text.split_once(TIME_SIGNATURE_SEPARATOR)?;
    let signature = TimeSignature {
        numerator: numerator.trim().parse().ok()?,
        denominator: denominator.trim().parse().ok()?,
    };
    signature.is_valid().then_some(signature)
}

/// Adds `delta` beats per bar, kept in the valid range.
pub(crate) fn step_numerator(signature: TimeSignature, delta: i32) -> TimeSignature {
    let numerator = (i32::from(signature.numerator) + delta)
        .clamp(1, i32::from(TIME_SIGNATURE_NUMERATOR_MAX)) as u8;
    TimeSignature {
        numerator,
        ..signature
    }
}

/// Doubles the beat unit `delta` times, or halves it for a negative `delta`,
/// kept to powers of two in the valid range.
pub(crate) fn step_denominator(signature: TimeSignature, delta: i32) -> TimeSignature {
    let max = i32::from(TIME_SIGNATURE_DENOMINATOR_MAX).ilog2() as i32;
    let current = i32::from(signature.denominator.max(1)).ilog2() as i32;
    let power = (current + delta).clamp(0, max);
    TimeSignature {
        denominator: 1 << power,
        ..signature
    }
}

impl TimeSignatureDisplay {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |this, _, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::Tempo | ChangeScope::All)
            ) {
                this.preview = None;
                cx.notify();
            }
        })
        .detach();
        Self { preview: None }
    }

    fn shown(&self, cx: &Context<Self>) -> TimeSignature {
        self.preview.unwrap_or_else(|| {
            AppState::global(cx)
                .project
                .read(cx)
                .project()
                .time_signature
        })
    }

    fn adjust(
        &mut self,
        step: fn(TimeSignature, i32) -> TimeSignature,
        delta: i32,
        cx: &mut Context<Self>,
    ) {
        let current = self.shown(cx);
        let next = step(current, delta);
        if next != current {
            self.preview = Some(next);
            cx.notify();
        }
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        if let Some(signature) = self.preview.take() {
            set_time_signature(signature, cx);
            cx.notify();
        }
    }

    fn field(
        id: &'static str,
        text: String,
        hint: &'static str,
        step: fn(TimeSignature, i32) -> TimeSignature,
        cx: &Context<Self>,
    ) -> Lcd {
        let drag = cx.weak_entity();
        let click = drag.clone();
        Lcd::new(id, text.into())
            .min_chars(2)
            .tip(hint)
            .on_drag(move |delta, _, cx| {
                let _ = drag.update(cx, |this, cx| this.adjust(step, delta, cx));
            })
            .on_step(move |delta, _, cx| {
                let _ = click.update(cx, |this, cx| {
                    this.adjust(step, delta, cx);
                    this.commit(cx);
                });
            })
    }
}

fn set_time_signature(signature: TimeSignature, cx: &mut gpui::App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.set_time_signature(signature, cx)) {
        tracing::warn!(%error, "could not set time signature");
    }
}

impl Render for TimeSignatureDisplay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let signature = self.shown(cx);
        let view = cx.weak_entity();
        div()
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap_1()
            .w(px(TIME_SIGNATURE_WIDTH))
            .h(px(ROW_HEIGHT))
            .rounded(px(RECESS_CORNER))
            .bg(theme(cx).colors.tool_face)
            .child(Self::field(
                "time-signature-numerator",
                signature.numerator.to_string(),
                NUMERATOR_HINT,
                step_numerator,
                cx,
            ))
            .child(TIME_SIGNATURE_SEPARATOR)
            .child(Self::field(
                "time-signature-denominator",
                signature.denominator.to_string(),
                DENOMINATOR_HINT,
                step_denominator,
                cx,
            ))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        // The LCD emits drag deltas only. Commit on release anywhere.
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left
                            {
                                let _ = view.update(cx, Self::commit);
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .context_menu(move |menu, _, _| {
                TIME_SIGNATURE_PRESETS
                    .iter()
                    .filter_map(|text| parse_time_signature(text))
                    .fold(menu, |menu, preset| {
                        menu.item(
                            PopupMenuItem::new(format_time_signature(preset))
                                .checked(preset == signature)
                                .on_click(move |_, _, cx| set_time_signature(preset, cx)),
                        )
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signature(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    #[test]
    fn formats_and_parses_round_trip() {
        assert_eq!(format_time_signature(signature(4, 4)), "4/4");
        assert_eq!(format_time_signature(signature(6, 8)), "6/8");
        for text in ["4/4", "6/8", "7/8", "12/8", "3/2"] {
            let parsed = parse_time_signature(text).unwrap();
            assert_eq!(format_time_signature(parsed), text);
        }
        assert_eq!(parse_time_signature(" 5 / 4 "), Some(signature(5, 4)));
    }

    #[test]
    fn parsing_rejects_invalid_signatures() {
        for text in [
            "6/7", "0/4", "4/0", "4/64", "33/4", "4", "4/", "a/4", "", "-1/4",
        ] {
            assert_eq!(parse_time_signature(text), None, "{text}");
        }
    }

    #[test]
    fn every_preset_parses() {
        for text in TIME_SIGNATURE_PRESETS {
            assert!(parse_time_signature(text).is_some(), "{text}");
        }
    }

    #[test]
    fn numerator_steps_stay_in_range() {
        assert_eq!(step_numerator(signature(4, 4), 1), signature(5, 4));
        assert_eq!(step_numerator(signature(1, 4), -3), signature(1, 4));
        assert_eq!(
            step_numerator(signature(30, 4), 10),
            signature(TIME_SIGNATURE_NUMERATOR_MAX, 4)
        );
    }

    #[test]
    fn denominator_steps_through_powers_of_two() {
        assert_eq!(step_denominator(signature(4, 4), 1), signature(4, 8));
        assert_eq!(step_denominator(signature(4, 4), -1), signature(4, 2));
        assert_eq!(step_denominator(signature(4, 2), -5), signature(4, 1));
        assert_eq!(
            step_denominator(signature(4, 16), 9),
            signature(4, TIME_SIGNATURE_DENOMINATOR_MAX)
        );
        assert!(step_denominator(signature(4, 4), 2).is_valid());
    }
}
