//! Single-precision functions written so the compiler can run them over
//! whole slices of partials at once.

use std::f32::consts::TAU;

/// 1.5 * 2^23: adding it rounds a small float to an integer held in the low
/// bits, with no call to a rounding function.
const ROUNDER: f32 = 12_582_912.0;
const EXPONENT_BIAS: u32 = 127;
const MANTISSA_BITS: u32 = 23;
/// Exponents outside this would leave the normal floats.
const EXP2_LIMIT: f32 = 120.0;
/// Taylor terms of `2^x - 1`, from the first power up.
const EXP2_TERMS: [f32; 6] = [
    std::f32::consts::LN_2,
    0.240_226_5,
    0.055_504_11,
    0.009_618_129,
    0.001_333_355_8,
    0.000_154_035_3,
];
/// Taylor terms of `sin(y) / y - 1` in `y^2`.
const SINE_TERMS: [f32; 5] = [
    -0.166_666_67,
    0.008_333_333,
    -0.000_198_412_7,
    2.755_731_9e-6,
    -2.505_210_8e-8,
];

/// `x` rounded to the nearest whole number, for `x` within +-2^22.
#[inline]
fn nearest(x: f32) -> f32 {
    (x + ROUNDER) - ROUNDER
}

/// `2^x`, accurate to a few parts in ten million.
#[inline]
pub(super) fn exp2(x: f32) -> f32 {
    let x = x.clamp(-EXP2_LIMIT, EXP2_LIMIT);
    let shifted = x + ROUNDER;
    let t = x - (shifted - ROUNDER);
    let whole = shifted.to_bits().wrapping_sub(ROUNDER.to_bits());
    let scale = f32::from_bits(whole.wrapping_add(EXPONENT_BIAS) << MANTISSA_BITS);
    let [a, b, c, d, e, f] = EXP2_TERMS;
    let fraction = 1.0 + t * (a + t * (b + t * (c + t * (d + t * (e + t * f)))));
    fraction * scale
}

/// `x` wrapped into -1/2 to 1/2.
#[inline]
pub(super) fn wrap(x: f32) -> f32 {
    x - nearest(x)
}

/// The sine of `phase` cycles.
#[inline]
pub(super) fn sine(phase: f32) -> f32 {
    let x = wrap(phase);
    // Folded about the quarter points, where sin(pi - y) = sin(y).
    let folded = 0.25 - (0.25 - x.abs()).abs();
    let y = folded.copysign(x) * TAU;
    let z = y * y;
    let [a, b, c, d, e] = SINE_TERMS;
    y + y * z * (a + z * (b + z * (c + z * (d + z * e))))
}

/// The cosine of `phase` cycles.
#[inline]
pub(super) fn cosine(phase: f32) -> f32 {
    sine(phase + 0.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fast_functions_match_the_exact_ones() {
        for step in 0..100_000 {
            let x = (step as f32 / 100_000.0 - 0.5) * 60.0;
            let exact = f64::from(x).exp2();
            let error = (f64::from(exp2(x)) / exact - 1.0).abs();
            assert!(error < 1e-6, "2^{x}: {error:e}");
            let turn = f64::from(x) * std::f64::consts::TAU;
            // The phase itself is only as fine as an f32 of its size.
            assert!((f64::from(sine(x)) - turn.sin()).abs() < 2e-5, "sin {x}");
            assert!((f64::from(cosine(x)) - turn.cos()).abs() < 2e-5, "cos {x}");
        }
    }
}
