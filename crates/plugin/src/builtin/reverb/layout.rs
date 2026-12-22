//! The reverb's editor: the decay over time and the tail's tone, the
//! meters, then the controls in groups.

use super::config::{
    DAMPING, DAMPING_MAX_COEF, DECAY, DECAY_SCALE, EARLY, EARLY_MAX_MS, FREEZE, LATE, LOW_DAMPING,
    LOW_DAMPING_HZ, LOW_DAMPING_MAX, PICTURE_REFLECTION_FALL_DB, PICTURE_REFLECTIONS,
    PICTURE_TRIPS, PREDELAY, SIZE, SIZE_SCALE_MAX, SIZE_SCALE_MIN,
};
use crate::builtin::display::config::{DECAY_FLOOR_DB, PREVIEW_RATE};
use crate::builtin::display::{decay, read, response, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param,
    response as response_graph, timeline,
};

/// Predelay, early reflections spread over the room's size, then the late
/// tail falling 60 dB over the decay time (flat while frozen).
fn decay_picture(value: ValueOf<'_>) -> CurvePoints {
    let predelay = read(value, PREDELAY) / MS_PER_SECOND;
    let seconds = read(value, DECAY) * read(value, DECAY_SCALE) / MS_PER_SECOND;
    let frozen = read(value, FREEZE) >= 0.5;
    let late_db = to_db(read(value, LATE));
    let early_db = to_db(read(value, EARLY));
    let scale = SIZE_SCALE_MIN + (SIZE_SCALE_MAX - SIZE_SCALE_MIN) * read(value, SIZE);
    let spread = EARLY_MAX_MS * scale / SIZE_SCALE_MAX / MS_PER_SECOND;
    let spikes = (1..=PICTURE_REFLECTIONS).map(|index| {
        let share = index as f64 / PICTURE_REFLECTIONS as f64;
        (
            predelay + spread * share,
            early_db - PICTURE_REFLECTION_FALL_DB * share,
        )
    });
    decay(
        |t| {
            if t < predelay {
                DECAY_FLOOR_DB
            } else if frozen {
                late_db
            } else {
                late_db + DECAY_FLOOR_DB * (t - predelay) / seconds.max(f64::EPSILON)
            }
        },
        spikes,
    )
}

/// The tone of the tail after a few trips round the loop: the damping
/// low-pass dulls the top, low damping thins the bottom.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let damping = read(value, DAMPING) * f64::from(DAMPING_MAX_COEF);
    let low = read(value, LOW_DAMPING) * f64::from(LOW_DAMPING_MAX);
    let low_coef = (-std::f64::consts::TAU * LOW_DAMPING_HZ / PREVIEW_RATE).exp();
    response(|hz| {
        let w = std::f64::consts::TAU * hz / PREVIEW_RATE;
        let pole = |coef: f64| (1.0 - coef) / (1.0 - 2.0 * coef * w.cos() + coef * coef).sqrt();
        let low_band = pole(low_coef);
        let trip = pole(damping) * (1.0 - low * low_band).abs();
        to_db(trip.powi(PICTURE_TRIPS))
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Decay").row([timeline(decay_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Room").params([
                "Mode",
                "Size",
                "Decay",
                "Decay scale",
                "Diffusion",
                "Freeze",
            ]),
            SectionSpec::new("Tone")
                .row([response_graph(tone_picture)])
                .params(["Damping", "Low damping"]),
            SectionSpec::new("Shimmer").row([
                param("Shimmer").label("Amount"),
                param("Shimmer pitch").label("Pitch"),
            ]),
            SectionSpec::new("Space").params(["Predelay", "Predelay sync", "Width"]),
            SectionSpec::new("Modulation")
                .prefix("Mod ")
                .params(["Mod depth", "Mod rate"]),
            SectionSpec::new("Output").params(["Early", "Late", "Mix"]),
        ],
    )
}
