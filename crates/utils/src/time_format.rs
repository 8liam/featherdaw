//! Song position formatting.

use crate::config::{BAR_DIGITS, STEP_DIGITS, TICK_DIGITS};

/// Formats a tick position as `bar:step:tick`, for example `001:01:00`.
/// Bars and steps count from one, ticks from zero. A zero divisor is treated as one.
pub fn format_bars_steps_ticks(
    ticks: u64,
    ppq: u32,
    steps_per_beat: u32,
    beats_per_bar: u32,
) -> String {
    let steps_per_beat = u64::from(steps_per_beat.max(1));
    let ticks_per_step = (u64::from(ppq) / steps_per_beat).max(1);
    let steps_per_bar = steps_per_beat * u64::from(beats_per_bar.max(1));
    let total_steps = ticks / ticks_per_step;
    let bar = total_steps / steps_per_bar + 1;
    let step = total_steps % steps_per_bar + 1;
    let tick = ticks % ticks_per_step;
    format!("{bar:0BAR_DIGITS$}:{step:0STEP_DIGITS$}:{tick:0TICK_DIGITS$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(ticks: u64) -> String {
        format_bars_steps_ticks(ticks, 96, 4, 4)
    }

    #[test]
    fn start_of_song() {
        assert_eq!(format(0), "001:01:00");
    }

    #[test]
    fn counts_ticks_steps_and_bars() {
        assert_eq!(format(23), "001:01:23");
        assert_eq!(format(24), "001:02:00");
        assert_eq!(format(383), "001:16:23");
        assert_eq!(format(384), "002:01:00");
    }

    #[test]
    fn zero_divisors_do_not_panic() {
        assert_eq!(format_bars_steps_ticks(0, 0, 0, 0), "001:01:00");
    }
}
