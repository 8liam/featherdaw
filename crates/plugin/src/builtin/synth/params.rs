//! Synth parameter list.

use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};

use super::config::*;

/// Every synth parameter, in editor order.
pub(super) fn params() -> Vec<ParamDescriptor> {
    use ParamCurve::{Linear, Logarithmic};
    use ParamDescriptor as P;
    use ParamUnit::{Decibels, Milliseconds, Percent};
    vec![
        P::choice(WAVE, WAVE_NAME, &WAVE_LABELS, 0),
        P::continuous(
            ATTACK,
            ATTACK_NAME,
            ATTACK_RANGE,
            ATTACK_DEFAULT,
            Milliseconds,
            Logarithmic,
        ),
        P::continuous(
            DECAY,
            DECAY_NAME,
            DECAY_RANGE,
            DECAY_DEFAULT,
            Milliseconds,
            Logarithmic,
        ),
        P::continuous(
            SUSTAIN,
            SUSTAIN_NAME,
            UNIT_RANGE,
            SUSTAIN_DEFAULT,
            Percent,
            Linear,
        ),
        P::continuous(
            RELEASE,
            RELEASE_NAME,
            RELEASE_RANGE,
            RELEASE_DEFAULT,
            Milliseconds,
            Logarithmic,
        ),
        P::continuous(
            CUTOFF,
            CUTOFF_NAME,
            CUTOFF_RANGE,
            CUTOFF_DEFAULT,
            ParamUnit::Hertz,
            Logarithmic,
        ),
        P::continuous(
            RESONANCE,
            RESONANCE_NAME,
            UNIT_RANGE,
            RESONANCE_DEFAULT,
            Percent,
            Linear,
        ),
        P::continuous(GAIN, GAIN_NAME, GAIN_RANGE, GAIN_DEFAULT, Decibels, Linear),
    ]
}
