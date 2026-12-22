//! Display text of parameter values.

use super::config::*;
use super::types::{ParamDescriptor, ParamKind, ParamUnit};

impl ParamDescriptor {
    /// Text for a value, such as "440 Hz", "-6.0 dB", "35%" or a choice label.
    pub fn format(&self, value: f64) -> String {
        let value = self.clamp(value);
        match &self.kind {
            ParamKind::Toggle => if value > TOGGLE_THRESHOLD { ON } else { OFF }.to_string(),
            ParamKind::Choice { labels } => {
                let index = (value - self.min).round().max(0.0) as usize;
                labels
                    .get(index)
                    .map_or_else(|| format!("{value:.0}"), ToString::to_string)
            }
            ParamKind::Stepped { unit } => with_unit(value, *unit, 0),
            ParamKind::Continuous { unit, .. } => with_unit(value, *unit, 2),
        }
    }
}

fn with_unit(value: f64, unit: ParamUnit, decimals: usize) -> String {
    match unit {
        ParamUnit::None => format!("{value:.decimals$}"),
        ParamUnit::Decibels if value <= DB_FLOOR => MINUS_INFINITY.to_string(),
        ParamUnit::Decibels => format!("{value:.1}{DB_SUFFIX}"),
        ParamUnit::Hertz if value >= KHZ_FROM => {
            format!("{:.2}{KHZ_SUFFIX}", value / THOUSAND)
        }
        // Slow rates and short times would round to "0" without decimals.
        ParamUnit::Hertz if value < FINE_BELOW => format!("{value:.2}{HZ_SUFFIX}"),
        ParamUnit::Hertz => format!("{value:.0}{HZ_SUFFIX}"),
        ParamUnit::Milliseconds if value >= SECONDS_FROM => {
            format!("{:.2}{SECONDS_SUFFIX}", value / THOUSAND)
        }
        ParamUnit::Milliseconds if value < FINE_BELOW => format!("{value:.1}{MS_SUFFIX}"),
        ParamUnit::Milliseconds => format!("{value:.0}{MS_SUFFIX}"),
        ParamUnit::Percent => format!("{:.0}{PERCENT_SUFFIX}", value * PERCENT_SCALE),
        ParamUnit::Semitones => format!("{value:+.decimals$}{SEMITONES_SUFFIX}"),
    }
}
