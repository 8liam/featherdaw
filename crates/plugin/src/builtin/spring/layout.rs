//! The spring's editor: the echoes over time and the wet tone beside the
//! meters, then the controls.

use super::config::{DECAY, PICTURE_ECHOES, TENSION, TONE, TONE_Q};
use super::spring::{tone_hz, transit_ms};
use crate::builtin::display::config::{DECAY_FLOOR_DB, PREVIEW_RATE};
use crate::builtin::display::{decay, read, response, to_db};
use crate::builtin::dsp::{Coeffs, MS_PER_SECOND};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph, timeline,
};

/// The tail falling 60 dB over the decay time, with a stem at each round
/// trip of the first spring.
fn decay_picture(value: ValueOf<'_>) -> CurvePoints {
    let seconds = (read(value, DECAY) / MS_PER_SECOND).max(f64::EPSILON);
    let transit = transit_ms(read(value, TENSION)) / MS_PER_SECOND;
    let level = move |t: f64| {
        if t < transit {
            DECAY_FLOOR_DB
        } else {
            DECAY_FLOOR_DB * (t - transit) / seconds
        }
    };
    let echoes = (1..=PICTURE_ECHOES).map(|echo| {
        let at = transit * echo as f64;
        (at, DECAY_FLOOR_DB * (at - transit) / seconds)
    });
    decay(level, echoes)
}

/// The low-pass Tone puts on the wet signal.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let coeffs = Coeffs::low_pass(tone_hz(read(value, TONE)), TONE_Q, PREVIEW_RATE);
    response(|hz| to_db(coeffs.magnitude(hz, PREVIEW_RATE)))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Decay").row([timeline(decay_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Tank").params(["Springs", "Tension", "Decay", "Drip"]),
            SectionSpec::new("Tone")
                .row([response_graph(tone_picture)])
                .params(["Tone"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
