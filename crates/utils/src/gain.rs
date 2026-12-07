//! Decibel conversion and the pan law.

use std::f32::consts::FRAC_PI_4;

use crate::config::{DB_PER_AMPLITUDE_DECADE, MIN_DB};

/// Converts decibels to a linear amplitude factor. `MIN_DB` and below is silence.
pub fn db_to_linear(db: f32) -> f32 {
    if db <= MIN_DB {
        0.0
    } else {
        10.0_f32.powf(db / DB_PER_AMPLITUDE_DECADE)
    }
}

/// Converts a linear amplitude factor to decibels, floored at `MIN_DB`.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 {
        MIN_DB
    } else {
        (DB_PER_AMPLITUDE_DECADE * linear.log10()).max(MIN_DB)
    }
}

/// Constant-power pan law: returns `(left, right)` gains for `pan` in -1.0..=1.0.
/// The center is -3 dB on both sides.
pub fn pan_law(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (angle.cos(), angle.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 1e-4;

    #[test]
    fn unity_is_zero_db() {
        assert!((db_to_linear(0.0) - 1.0).abs() < EPSILON);
        assert!(linear_to_db(1.0).abs() < EPSILON);
    }

    #[test]
    fn silence_is_floored() {
        assert_eq!(db_to_linear(MIN_DB), 0.0);
        assert_eq!(linear_to_db(0.0), MIN_DB);
        assert_eq!(linear_to_db(-1.0), MIN_DB);
    }

    #[test]
    fn conversion_round_trips() {
        for db in [-40.0, -6.0, 0.0, 5.6] {
            assert!((linear_to_db(db_to_linear(db)) - db).abs() < EPSILON);
        }
    }

    #[test]
    fn center_pan_is_minus_three_db() {
        let (left, right) = pan_law(0.0);
        assert!((left - right).abs() < EPSILON);
        assert!((linear_to_db(left) + 3.0103).abs() < 0.001);
    }

    #[test]
    fn hard_pan_silences_one_side() {
        let (left, right) = pan_law(-1.0);
        assert!((left - 1.0).abs() < EPSILON && right.abs() < EPSILON);
        let (left, right) = pan_law(2.0);
        assert!(left.abs() < EPSILON && (right - 1.0).abs() < EPSILON);
    }

    #[test]
    fn power_is_constant() {
        for pan in [-0.8, -0.3, 0.0, 0.5, 0.9] {
            let (left, right) = pan_law(pan);
            assert!((left * left + right * right - 1.0).abs() < EPSILON);
        }
    }
}
