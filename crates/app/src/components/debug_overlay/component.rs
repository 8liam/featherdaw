//! Frame probe and overlay box.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, IntoElement, ParentElement as _, Styled as _, canvas, div, px};
use studio_state::AppState;
use studio_ui::theme;

use super::config::*;
use super::types::{DebugOverlay, FrameStats, Summary};

impl FrameStats {
    fn end(&mut self, now: Instant) {
        let Some(begun) = self.begun.take() else {
            return;
        };
        self.total += 1;
        self.recent.push_back((now, now.duration_since(begun)));
        self.trim(now);
    }

    fn trim(&mut self, now: Instant) {
        while self
            .recent
            .front()
            .is_some_and(|(end, _)| now.duration_since(*end) > RATE_WINDOW)
        {
            self.recent.pop_front();
        }
    }

    /// Frames of the last second. No sorting or allocation, since it runs on
    /// every frame while the overlay is shown.
    fn summary(&mut self, now: Instant) -> Summary {
        self.trim(now);
        let fps = self.recent.len();
        let total: Duration = self.recent.iter().map(|(_, cost)| *cost).sum();
        let average = u32::try_from(fps)
            .ok()
            .filter(|count| *count > 0)
            .map_or(Duration::ZERO, |count| total / count);
        let slowest = self
            .recent
            .iter()
            .map(|(_, cost)| *cost)
            .max()
            .unwrap_or_default();
        Summary {
            fps,
            average,
            slowest,
            frames: self.total,
        }
    }
}

fn describe(summary: Summary, cx: &App) -> String {
    let engine = AppState::global(cx).engine.read(cx).state();
    format!(
        "{} fps  ui avg {:.2} ms  max {:.2} ms  audio load {:.1}%  xruns {}",
        summary.fps,
        summary.average.as_secs_f64() * MS_PER_SECOND,
        summary.slowest.as_secs_f64() * MS_PER_SECOND,
        engine.cpu_load * PERCENT,
        engine.xruns,
    )
}

impl DebugOverlay {
    pub(crate) fn new(launched: Instant) -> Self {
        Self {
            stats: Rc::new(RefCell::new(FrameStats::default())),
            launched,
            shown: false,
            log: None,
        }
    }

    /// Shows or hides the box. While shown, the numbers are also logged.
    pub(crate) fn set_shown(&mut self, shown: bool, cx: &mut App) {
        self.shown = shown;
        let stats = self.stats.clone();
        self.log = shown.then(|| {
            cx.spawn(async move |cx| {
                let mut counted = 0;
                loop {
                    cx.background_executor().timer(LOG_INTERVAL).await;
                    cx.update(|cx| {
                        let summary = stats.borrow_mut().summary(Instant::now());
                        let drawn = summary.frames - counted;
                        counted = summary.frames;
                        let ticks = AppState::global(cx).engine.read(cx).state().playhead.0;
                        tracing::info!(
                            drawn,
                            playhead = ticks,
                            "overlay: {}",
                            describe(summary, cx)
                        );
                    });
                }
            })
        });
    }

    pub(crate) fn shown(&self) -> bool {
        self.shown
    }

    /// Frames drawn since launch and the cost of the last one, for benches.
    #[cfg(test)]
    pub(crate) fn last_frame(&self) -> (u64, Option<Duration>) {
        let stats = self.stats.borrow();
        (stats.total, stats.recent.back().map(|(_, cost)| *cost))
    }

    /// Call at the start of the root view's render.
    pub(crate) fn begin_frame(&self) {
        self.stats.borrow_mut().begun = Some(Instant::now());
    }

    /// Call last in the root view, so it paints after everything else.
    pub(crate) fn probe(&self) -> impl IntoElement {
        let stats = self.stats.clone();
        let launched = self.launched;
        canvas(
            |_, _, _| (),
            move |_, (), _, _| {
                let mut stats = stats.borrow_mut();
                if stats.total == 0 {
                    tracing::info!(
                        ms = launched.elapsed().as_secs_f64() * 1000.0,
                        "first frame"
                    );
                }
                stats.end(Instant::now());
            },
        )
        .absolute()
        .size_0()
    }

    /// The box, describing the frames before this one.
    pub(crate) fn element(&self, cx: &App) -> Option<AnyElement> {
        if !self.shown {
            return None;
        }
        let summary = self.stats.borrow_mut().summary(Instant::now());
        let colors = theme(cx).colors;
        Some(
            div()
                .absolute()
                .top(px(INSET))
                .right(px(INSET))
                .p(px(PADDING))
                .bg(colors.panel_header)
                .border_1()
                .border_color(colors.accent)
                .text_xs()
                .child(describe(summary, cx))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn average_and_slowest_cover_the_last_second() {
        let mut stats = FrameStats::default();
        let start = Instant::now();
        for n in 1..=100_u64 {
            let end = start + Duration::from_millis(10 * n);
            stats.begun = Some(end - Duration::from_millis(n % 5 + 1));
            stats.end(end);
        }
        let summary = stats.summary(start + Duration::from_millis(1000));
        // Frames ended at 10 ms steps, so the last second holds all 100.
        assert_eq!(summary.fps, 100);
        assert_eq!(summary.average, Duration::from_millis(3));
        assert_eq!(summary.slowest, Duration::from_millis(5));
        assert_eq!(summary.frames, 100);
        // Half a second later only the frames from 500 ms on count.
        let later = stats.summary(start + Duration::from_millis(1500));
        assert_eq!(later.fps, 51);
        let idle = stats.summary(start + Duration::from_secs(5));
        assert_eq!(
            (idle.fps, idle.average, idle.slowest),
            (0, Duration::ZERO, Duration::ZERO)
        );
    }
}
