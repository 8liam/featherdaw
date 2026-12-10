//! Decibel, pan and tooltip text.

use gpui::SharedString;

use super::config::*;

/// A linear gain as decibels with one decimal, such as `-3.2 dB` or `+1.5 dB`.
pub fn format_db(linear: f32) -> String {
    if !linear.is_finite() || linear <= 0.0 {
        return SILENCE.to_owned();
    }
    let db = DB_PER_DECADE * linear.log10();
    if db <= SILENCE_DB {
        SILENCE.to_owned()
    } else if db.abs() < ZERO_DB {
        "0.0 dB".to_owned()
    } else {
        format!("{db:+.1} dB")
    }
}

/// A pan in -1.0 to 1.0 as `Center`, `40% left` or `25% right`.
pub fn format_pan(pan: f32) -> String {
    let pan = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if pan.abs() < CENTER_PAN {
        return CENTER.to_owned();
    }
    let side = if pan < 0.0 { LEFT } else { RIGHT };
    format!("{:.0}% {side}", pan.abs() * PERCENT)
}

/// Tooltip text naming a control and its value, such as `Volume: -3.2 dB`.
pub fn labeled(name: &str, value: &str) -> SharedString {
    format!("{name}: {value}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decibels_have_one_decimal_and_a_sign() {
        assert_eq!(format_db(1.0), "0.0 dB");
        assert_eq!(format_db(0.5), "-6.0 dB");
        assert_eq!(format_db(2.0), "+6.0 dB");
        assert_eq!(format_db(0.1), "-20.0 dB");
        assert_eq!(format_db(0.999), "0.0 dB");
    }

    #[test]
    fn silence_and_bad_input_read_as_minus_infinity() {
        for value in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e-6] {
            assert_eq!(format_db(value), "-inf dB", "{value}");
        }
    }

    #[test]
    fn pan_names_the_side() {
        assert_eq!(format_pan(0.0), "Center");
        assert_eq!(format_pan(0.001), "Center");
        assert_eq!(format_pan(-0.4), "40% left");
        assert_eq!(format_pan(0.25), "25% right");
        assert_eq!(format_pan(3.0), "100% right");
        assert_eq!(format_pan(f32::NAN), "Center");
    }

    #[test]
    fn labeled_joins_name_and_value() {
        assert_eq!(labeled("Volume", "-3.0 dB").as_ref(), "Volume: -3.0 dB");
    }
}
