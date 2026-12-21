//! Sine and tanh for the hot loops of instruments whose output is not held
//! bit-exact. [`Fast`] inlines short polynomials in place of the `libm`
//! calls; [`Libm`] keeps the calls, so a test can render the old output
//! beside the new one.

use std::f64::consts::{LN_2, LOG2_E, TAU};

/// Odd Taylor coefficients of `sin(y)`, from `y^3` up to `y^15`. After the
/// fold to a quarter cycle `|y| <= pi / 2`, so the first term left out,
/// `y^17 / 17!`, is under 1e-11.
const SINE_TERMS: [f64; 7] = [
    -1.0 / 6.0,
    1.0 / 120.0,
    -1.0 / 5_040.0,
    1.0 / 362_880.0,
    -1.0 / 39_916_800.0,
    1.0 / 6_227_020_800.0,
    -1.0 / 1_307_674_368_000.0,
];
/// A quarter and a half of a cycle.
const QUARTER: f64 = 0.25;
const HALF: f64 = 0.5;

/// Taylor coefficients of `exp(t)` from `t^2` up to `t^10`. The fraction
/// left after taking out a power of two keeps `|t| <= ln 2 / 2`, so the
/// first term left out, `t^11 / 11!`, is under 1e-12 of the result.
const EXP_TERMS: [f64; 9] = [
    1.0 / 2.0,
    1.0 / 6.0,
    1.0 / 24.0,
    1.0 / 120.0,
    1.0 / 720.0,
    1.0 / 5_040.0,
    1.0 / 40_320.0,
    1.0 / 362_880.0,
    1.0 / 3_628_800.0,
];
/// Past this `tanh` is 1 to within an f64, and `exp(2x)` stays in range.
const TANH_LIMIT: f64 = 20.0;
/// Exponent bias and mantissa width of an f64.
const EXPONENT_BIAS: i64 = 1_023;
const MANTISSA_BITS: u32 = 52;

/// The functions a hot loop calls per sample.
pub(in crate::builtin) trait Maths: Send + Sync + 'static {
    /// `sin(2 pi phase)`, for `phase` in cycles.
    fn sine(phase: f64) -> f64;
    fn tanh(x: f64) -> f64;
}

/// Polynomials, within 1e-11 of `libm` for any finite input.
pub(in crate::builtin) struct Fast;

/// The `libm` calls, as the instruments made them before [`Fast`].
#[cfg_attr(not(test), allow(dead_code, reason = "the reference for tests"))]
pub(in crate::builtin) struct Libm;

impl Maths for Fast {
    #[inline]
    fn sine(phase: f64) -> f64 {
        // Into -1/2 to 1/2 of a cycle, then folded about the quarter
        // points into -1/4 to 1/4, where sin(pi - y) = sin(y).
        let x = phase - phase.round();
        let x = if x.abs() > QUARTER {
            HALF.copysign(x) - x
        } else {
            x
        };
        let y = x * TAU;
        let y2 = y * y;
        y + y * y2 * polynomial(&SINE_TERMS, y2)
    }

    #[inline]
    fn tanh(x: f64) -> f64 {
        let e = exp(2.0 * x.clamp(-TANH_LIMIT, TANH_LIMIT));
        (e - 1.0) / (e + 1.0)
    }
}

impl Maths for Libm {
    #[inline]
    fn sine(phase: f64) -> f64 {
        (phase * TAU).sin()
    }

    #[inline]
    fn tanh(x: f64) -> f64 {
        x.tanh()
    }
}

/// `e^x` for `x` within +-2 * [`TANH_LIMIT`]: a power of two times the
/// series for what is left.
#[inline]
fn exp(x: f64) -> f64 {
    let whole = (x * LOG2_E).round();
    let t = x - whole * LN_2;
    let fraction = 1.0 + t + t * t * polynomial(&EXP_TERMS, t);
    let scale = f64::from_bits(((whole as i64 + EXPONENT_BIAS) as u64) << MANTISSA_BITS);
    fraction * scale
}

/// `terms[0] + terms[1] z + terms[2] z^2 + ...` by Estrin's scheme: pairs
/// of terms first, then pairs of pairs, so the multiplies run side by side
/// rather than in one long chain as Horner's rule makes them.
#[inline]
fn polynomial<const N: usize>(terms: &[f64; N], z: f64) -> f64 {
    let mut values = *terms;
    let mut count = N;
    let mut power = z;
    while count > 1 {
        let pairs = count.div_ceil(2);
        for pair in 0..pairs {
            let low = values[2 * pair];
            values[pair] = if 2 * pair + 1 < count {
                low + values[2 * pair + 1] * power
            } else {
                low
            };
        }
        count = pairs;
        power *= power;
    }
    values[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: usize = 200_000;
    const LIMIT: f64 = 1e-11;

    #[test]
    fn the_polynomial_sums_every_term() {
        let terms = [3.0, -2.0, 0.5, 4.0, -1.0];
        let z = 1.7_f64;
        let expected: f64 = terms
            .iter()
            .enumerate()
            .map(|(power, term)| term * z.powi(power as i32))
            .sum();
        assert!((polynomial(&terms, z) - expected).abs() < 1e-12);
    }

    #[test]
    fn the_fast_sine_matches_libm_over_many_cycles() {
        let worst = (0..=STEPS)
            .map(|step| (step as f64 / STEPS as f64 - 0.5) * 64.0)
            .map(|phase| (Fast::sine(phase) - Libm::sine(phase)).abs())
            .fold(0.0, f64::max);
        assert!(worst < LIMIT, "{worst:e}");
    }

    #[test]
    fn the_fast_tanh_matches_libm_and_saturates() {
        let worst = (0..=STEPS)
            .map(|step| (step as f64 / STEPS as f64 - 0.5) * 60.0)
            .map(|x| (Fast::tanh(x) - Libm::tanh(x)).abs())
            .fold(0.0, f64::max);
        assert!(worst < LIMIT, "{worst:e}");
        assert_eq!(Fast::tanh(1e300), 1.0);
        assert_eq!(Fast::tanh(-1e300), -1.0);
        assert_eq!(Fast::tanh(0.0), 0.0);
    }
}
