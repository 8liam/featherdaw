//! The convolver's editor: the chosen impulse's envelope with its early
//! reflections, the meters, then the space and the blend.

use super::config::{FILE_PICTURE_FALL_DB, IMPULSE, IMPULSE_FILE, PREDELAY, SPACES, WET};
use crate::builtin::display::config::{DECAY_FLOOR_DB, DECAY_SECONDS};
use crate::builtin::display::{decay, read, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, slider, timeline,
};

/// The envelope the generated impulse is built from, after the pre-delay
/// and at the wet level, with its early reflections as stems. A loaded
/// file shows as a plain slope.
fn impulse_picture(value: ValueOf<'_>) -> CurvePoints {
    let predelay = read(value, PREDELAY) / MS_PER_SECOND;
    let wet_db = to_db(read(value, WET));
    let choice = read(value, IMPULSE).round().max(0.0) as usize;
    let Some(space) = SPACES.get(choice).filter(|_| choice < IMPULSE_FILE) else {
        return decay(
            |t| {
                if t < predelay {
                    DECAY_FLOOR_DB
                } else {
                    wet_db - FILE_PICTURE_FALL_DB * (t - predelay) / DECAY_SECONDS
                }
            },
            [],
        );
    };
    let spikes = space
        .early
        .iter()
        .map(|(at, gain)| (predelay + at, wet_db + to_db(f64::from(gain.abs()))));
    decay(
        |t| {
            let t = t - predelay;
            if t < 0.0 || t > space.length {
                return DECAY_FLOOR_DB;
            }
            let build = 1.0 - (-t / space.attack.max(f64::EPSILON)).exp();
            wet_db + DECAY_FLOOR_DB * t / space.decay.max(f64::EPSILON) + to_db(build)
        },
        spikes,
    )
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Impulse").row([timeline(impulse_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Space").params(["Impulse", "Pre-delay"]),
            SectionSpec::new("Blend").row([slider("Dry"), slider("Wet")]),
        ],
    )
}
