//! Playlist ruler in song time: marks at round seconds that follow tempo
//! automation through the project tempo map.

use studio_core::TempoMap;

use super::config::{MIN_TIME_MARK_PX, SECONDS_PER_MINUTE, TIME_STEPS};

/// What the playlist ruler counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RulerMode {
    /// Bar numbers.
    #[default]
    Bars,
    /// Minutes and seconds from the song start.
    Time,
}

impl RulerMode {
    pub(crate) fn toggled(self) -> Self {
        match self {
            Self::Bars => Self::Time,
            Self::Time => Self::Bars,
        }
    }
}

/// Seconds between ruler marks and the decimals their labels show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TimeStep {
    pub(crate) seconds: f64,
    pub(crate) decimals: u32,
}

/// One ruler mark: where it sits in ticks and the song time it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TimeMark {
    pub(crate) tick: f64,
    pub(crate) seconds: f64,
}

/// The finest step whose marks stay `MIN_TIME_MARK_PX` apart across ticks
/// `start..end` drawn `width` pixels wide.
pub(crate) fn time_step(map: &TempoMap, start: f64, end: f64, width: f32) -> TimeStep {
    let seconds = map.seconds_at(end) - map.seconds_at(start);
    if seconds <= 0.0 || width <= 0.0 {
        return TIME_STEPS[TIME_STEPS.len() - 1];
    }
    step_for(f64::from(width) / seconds)
}

/// The finest step whose marks stay `MIN_TIME_MARK_PX` apart.
pub(crate) fn step_for(px_per_second: f64) -> TimeStep {
    TIME_STEPS
        .into_iter()
        .find(|step| step.seconds * px_per_second >= MIN_TIME_MARK_PX)
        .unwrap_or(TIME_STEPS[TIME_STEPS.len() - 1])
}

/// Marks at every multiple of `step` seconds between ticks `start` and `end`.
pub(crate) fn time_marks(
    map: &TempoMap,
    start: f64,
    end: f64,
    step: TimeStep,
) -> impl Iterator<Item = TimeMark> + '_ {
    let step = step.seconds.max(f64::MIN_POSITIVE);
    let first = (map.seconds_at(start) / step).ceil() as u64;
    let last = map.seconds_at(end);
    (first..)
        .map(move |index| index as f64 * step)
        .take_while(move |seconds| *seconds <= last)
        .map(|seconds| TimeMark {
            tick: map.tick_at(seconds),
            seconds,
        })
}

/// `m:ss`, with the step's decimals after the seconds.
pub(crate) fn format_time(seconds: f64, step: TimeStep) -> String {
    let unit = 10_u64.pow(step.decimals);
    let units = (seconds.max(0.0) * unit as f64).round() as u64;
    let per_minute = SECONDS_PER_MINUTE * unit;
    let minutes = units / per_minute;
    let rest = units % per_minute;
    let (whole, fraction) = (rest / unit, rest % unit);
    if step.decimals == 0 {
        format!("{minutes}:{whole:02}")
    } else {
        let width = step.decimals as usize;
        format!("{minutes}:{whole:02}.{fraction:0width$}")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use studio_core::{
        AutomationPoint, AutomationScale, Bpm, CurveShape, RenderAutomation, RenderAutomationSpan,
        RenderAutomationTarget, Tick,
    };

    use super::*;

    const ONE_SECOND: TimeStep = TimeStep {
        seconds: 1.0,
        decimals: 0,
    };

    /// 120 BPM, then 240 BPM from tick 384 on.
    fn doubled() -> TempoMap {
        let lane = RenderAutomation {
            target: RenderAutomationTarget::Tempo,
            scale: AutomationScale::Linear {
                min: 60.0,
                max: 240.0,
            },
            spans: vec![RenderAutomationSpan {
                start: Tick(384),
                end: Tick(768),
                offset: Tick::ZERO,
                points: Arc::from(vec![AutomationPoint {
                    time: Tick::ZERO,
                    value: 1.0,
                    shape: CurveShape::Hold,
                    tension: 0.0,
                }]),
            }],
        };
        TempoMap::new(Bpm(120.0), Some(&lane))
    }

    #[test]
    fn marks_follow_a_tempo_change() {
        let map = doubled();
        let marks: Vec<_> = time_marks(&map, 0.0, 1200.0, ONE_SECOND).collect();
        let seconds: Vec<_> = marks.iter().map(|mark| mark.seconds).collect();
        assert_eq!(seconds, [0.0, 1.0, 2.0, 3.0, 4.0]);
        // 192 ticks a second at 120 BPM, 384 at 240 BPM.
        let expected = [0.0, 192.0, 384.0, 768.0, 1152.0];
        for (mark, tick) in marks.iter().zip(expected) {
            assert!((mark.tick - tick).abs() < 1.0, "{mark:?} is not at {tick}");
        }
        // A constant 120 BPM would put three seconds at tick 576.
        let constant = TempoMap::constant(Bpm(120.0));
        let plain: Vec<_> = time_marks(&constant, 0.0, 1152.0, ONE_SECOND).collect();
        assert!((plain[3].tick - 576.0).abs() < 1e-9);
        for mark in &marks {
            assert!((map.seconds_at(mark.tick) - mark.seconds).abs() < 1e-6);
        }
    }

    #[test]
    fn marks_start_at_the_first_whole_step_in_view() {
        let map = doubled();
        let marks: Vec<_> = time_marks(&map, 200.0, 800.0, ONE_SECOND).collect();
        let seconds: Vec<_> = marks.iter().map(|mark| mark.seconds).collect();
        assert_eq!(seconds, [2.0, 3.0]);
    }

    #[test]
    fn steps_widen_as_the_view_zooms_out() {
        let map = TempoMap::constant(Bpm(120.0));
        // Four seconds across 400 px leaves 100 px a second.
        assert_eq!(time_step(&map, 0.0, 768.0, 400.0).seconds, 1.0);
        // Four seconds across 4000 px leaves room for tenths of a second.
        assert_eq!(time_step(&map, 0.0, 768.0, 4000.0).seconds, 0.1);
        // Ten minutes across 400 px.
        assert_eq!(time_step(&map, 0.0, 115_200.0, 400.0).seconds, 120.0);
    }

    #[test]
    fn labels_show_minutes_and_seconds() {
        let tenth = TimeStep {
            seconds: 0.1,
            decimals: 1,
        };
        assert_eq!(format_time(0.0, ONE_SECOND), "0:00");
        assert_eq!(format_time(75.0, ONE_SECOND), "1:15");
        assert_eq!(format_time(59.96, tenth), "1:00.0");
        assert_eq!(format_time(3.25, tenth), "0:03.3");
    }
}
