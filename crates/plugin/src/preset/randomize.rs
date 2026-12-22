//! Randomizing a processor's parameters, gently or wildly, inside each
//! parameter's range. Level parameters stay put so a sound never jumps in
//! volume.

use serde::{Deserialize, Serialize};

use super::config::{LEVEL_WORDS, RISKY_CEILING, RISKY_WORDS, SUBTLE_SPAN, SUBTLE_STEP_CHANCE};
use crate::param::{ParamDescriptor, ParamKind};
use crate::state::ProcessorState;

/// How far randomize moves the parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RandomAmount {
    /// Nudges continuous knobs a little around their value and now and then
    /// moves a stepped one by one step. Choices and switches stay.
    Subtle,
    /// Any value in each range, with runaway parameters such as feedback
    /// kept below their top.
    Wild,
}

/// A small, seedable generator (SplitMix64), so a seed always gives the
/// same result in the app, headless and tests.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in 0..1.
    fn unit(&mut self) -> f64 {
        // 53 bits fill an f64 mantissa exactly.
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

fn has_word(name: &str, words: &[&str]) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .any(|word| words.iter().any(|known| word.eq_ignore_ascii_case(known)))
}

/// Whether randomize leaves this parameter alone: a gain, output or other
/// level control.
pub fn is_level_param(param: &ParamDescriptor) -> bool {
    has_word(&param.name, LEVEL_WORDS)
}

/// A new value for one parameter, or `None` to keep it.
fn pick(param: &ParamDescriptor, current: f64, amount: RandomAmount, rng: &mut Rng) -> Option<f64> {
    if param.max <= param.min {
        return None;
    }
    match (amount, &param.kind) {
        (RandomAmount::Subtle, ParamKind::Continuous { .. }) => {
            let position = param.to_normalized(current);
            let nudge = (rng.unit() * 2.0 - 1.0) * SUBTLE_SPAN;
            Some(param.from_normalized(position + nudge))
        }
        (RandomAmount::Subtle, ParamKind::Stepped { .. }) => {
            if rng.unit() >= SUBTLE_STEP_CHANCE {
                return None;
            }
            let step = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            Some(param.clamp(current + step))
        }
        (RandomAmount::Subtle, ParamKind::Choice { .. } | ParamKind::Toggle) => None,
        (RandomAmount::Wild, ParamKind::Continuous { .. }) => {
            let top = if has_word(&param.name, RISKY_WORDS) {
                RISKY_CEILING
            } else {
                1.0
            };
            Some(param.from_normalized(rng.unit() * top))
        }
        (RandomAmount::Wild, _) => {
            let span = param.max - param.min;
            Some(param.clamp(param.min + (rng.unit() * (span + 1.0)).floor()))
        }
    }
}

/// `state` with its parameters randomized by `amount`. Every value stays
/// inside its parameter's range; level parameters and the processor's own
/// data (samples, wavetables) are kept. The same seed gives the same result.
pub fn randomize_state(
    state: &ProcessorState,
    params: &[ParamDescriptor],
    amount: RandomAmount,
    seed: u64,
) -> ProcessorState {
    let mut rng = Rng(seed);
    let mut out = state.clone();
    for param in params {
        if is_level_param(param) {
            continue;
        }
        let current = state.param(param.id).unwrap_or(param.default);
        if let Some(value) = pick(param, current, amount, &mut rng) {
            out.set_param(param.id, Some(value));
        }
    }
    out
}
