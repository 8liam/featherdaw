//! The plate's editor: the decay over time and the tail's tone beside
//! the meters, then the controls.

use super::config::{DAMPING, DAMPING_MAX_COEF, DECAY, PICTURE_START_DB, PREDELAY, TRIPS_DRAWN};
use crate::builtin::display::config::{DECAY_FLOOR_DB, PREVIEW_RATE};
use crate::builtin::display::{decay, read, response, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph, timeline,
};

/// Silence through the predelay, then the tail falling 60 dB over the
/// decay time.
fn decay_picture(value: ValueOf<'_>) -> CurvePoints {
    let predelay = read(value, PREDELAY) / MS_PER_SECOND;
    let seconds = read(value, DECAY) / MS_PER_SECOND;
    decay(
        |t| {
            if t < predelay {
                DECAY_FLOOR_DB
            } else {
                PICTURE_START_DB + DECAY_FLOOR_DB * (t - predelay) / seconds.max(f64::EPSILON)
            }
        },
        [],
    )
}

/// The tail's tone after a few trips round the tank: the damping low-pass
/// dulls the top.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let coef = read(value, DAMPING) * f64::from(DAMPING_MAX_COEF);
    response(|hz| {
        let w = std::f64::consts::TAU * hz / PREVIEW_RATE;
        let trip = (1.0 - coef) / (1.0 - 2.0 * coef * w.cos() + coef * coef).sqrt();
        to_db(trip.powi(TRIPS_DRAWN))
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Decay").row([timeline(decay_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Plate").params(["Predelay", "Decay", "Modulation"]),
            SectionSpec::new("Tone")
                .row([response_graph(tone_picture)])
                .params(["Damping"]),
            SectionSpec::new("Output").params(["Width", "Mix"]),
        ],
    )
}
