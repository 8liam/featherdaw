//! Frame probe and overlay box.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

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
        self.costs.push_back(now.duration_since(begun));
        if self.costs.len() > SAMPLE_FRAMES {
            self.costs.pop_front();
        }
        self.ends.push_back(now);
        self.trim(now);
    }

    fn trim(&mut self, now: Instant) {
        while self
            .ends
            .front()
            .is_some_and(|end| now.duration_since(*end) > RATE_WINDOW)
        {
            self.ends.pop_front();
        }
    }

    fn summary(&mut self, now: Instant) -> Summary {
        self.trim(now);
        let mut sorted: Vec<_> = self.costs.iter().copied().collect();
        sorted.sort_unstable();
        let at = |fraction: f64| {
            let rank = (sorted.len() as f64 * fraction).ceil() as usize;
            sorted
                .get(rank.saturating_sub(1))
                .copied()
                .unwrap_or_default()
        };
        Summary {
            fps: self.ends.len(),
            p50: at(MEDIAN),
            p99: at(TAIL),
            frames: self.total,
        }
    }
}

fn describe(summary: Summary, cx: &App) -> String {
    let engine = AppState::global(cx).engine.read(cx).state();
    format!(
        "{} fps  p50 {:.2} ms  p99 {:.2} ms  cpu {:.1}%  xruns {}",
        summary.fps,
        summary.p50.as_secs_f64() * 1000.0,
        summary.p99.as_secs_f64() * 1000.0,
        engine.cpu_load * 100.0,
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
    use std::time::Duration;

    use super::*;

    #[test]
    fn percentiles_and_rate_cover_recent_frames() {
        let mut stats = FrameStats::default();
        let start = Instant::now();
        for n in 1..=100_u64 {
            stats.begun = Some(start);
            stats.end(start + Duration::from_millis(n));
        }
        let summary = stats.summary(start + Duration::from_millis(100));
        assert_eq!(summary.p50, Duration::from_millis(50));
        assert_eq!(summary.p99, Duration::from_millis(99));
        assert_eq!(summary.fps, 100);
        assert_eq!(stats.summary(start + Duration::from_secs(5)).fps, 0);
    }
}
