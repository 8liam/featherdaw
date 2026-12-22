//! Turning audio into notes off the UI thread, shared by the Convert to MIDI
//! dialog and the control server.

use gpui::{App, Task};
use studio_control::{
    Applied, AudioToMidiPlan, AudioToMidiSpec, ControlError, Response, explain, plan_audio_to_midi,
};
use studio_state::AppState;

/// Decodes the audio and finds its notes on a background thread. Changes
/// nothing.
pub(crate) fn plan(
    spec: AudioToMidiSpec,
    cx: &mut App,
) -> Task<Result<AudioToMidiPlan, ControlError>> {
    let project = AppState::global(cx).project.read(cx).project().clone();
    cx.background_executor().spawn(async move {
        plan_audio_to_midi(&project, &spec).map_err(|error| explain(&project, error))
    })
}

/// Plans the notes, then writes them through the project store as one undo
/// step.
pub(crate) fn convert(spec: AudioToMidiSpec, cx: &mut App) -> Task<Result<Response, ControlError>> {
    let store = AppState::global(cx).project.clone();
    let task = plan(spec, cx);
    cx.spawn(async move |cx| {
        let plan = task.await?;
        cx.update(|cx| {
            store.update(cx, |store, cx| {
                store.apply_with(
                    |project| {
                        let Applied { response, undo } = plan.apply(project)?;
                        let undo = undo.map(|undo| (undo.label, undo.inverse));
                        Ok::<_, ControlError>((response, undo))
                    },
                    cx,
                )
            })
        })
    })
}
