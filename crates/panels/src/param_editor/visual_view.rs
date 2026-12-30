//! The live display of the Visualizer and the Spectrum Analyzer: scope,
//! spectrum, spectrogram and meters, redrawn every frame from the tap.

use std::collections::VecDeque;

use gpui::{
    AnyElement, Bounds, Context, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    Styled as _, Task, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px, size,
};
use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::visual_params::*;
use studio_plugin::builtin::{SPECTRUM_ID, VISUALIZER_ID};
use studio_plugin::visual::{FFT_SIZE, Levels, SILENCE_DB, SpectrumAnalyzer, TAP_FRAMES};
use studio_state::AppState;
use studio_ui::ThemeColors;

use super::config::*;
use super::types::ParamEditor;

/// What the display keeps between frames.
#[derive(Default)]
pub struct VisualState {
    analyzer: SpectrumAnalyzer,
    left: Vec<f32>,
    right: Vec<f32>,
    mono: Vec<f32>,
    bands: Vec<f32>,
    /// Spectrogram columns, oldest first.
    history: VecDeque<Vec<f32>>,
    /// Tap frames seen at the last column.
    seen: usize,
    /// Fractional columns owed, from the speed.
    owed: f64,
    /// Audio and levels of the drawing before, to tell when nothing moves.
    last: [Vec<f32>; 2],
    levels: Levels,
    /// Waits for sound while the display stands still.
    watch: Option<Task<()>>,
}

/// Which display a processor gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Visualizer,
    Spectrum,
}

/// Everything one paint needs, copied out of the editor.
struct Frame {
    kind: Kind,
    scope: [Vec<f32>; 2],
    bands: Vec<f32>,
    history: Vec<Vec<f32>>,
    peak: [f32; 2],
    rms: [f32; 2],
    range_db: f32,
    colors: ThemeColors,
}

fn param(config: &ProcessorConfig, id: u32, default: f64) -> f64 {
    config
        .state
        .param(studio_plugin::ParamId(id))
        .unwrap_or(default)
}

fn db(amplitude: f32) -> f32 {
    if amplitude > 0.0 {
        (20.0 * amplitude.log10()).max(SILENCE_DB)
    } else {
        SILENCE_DB
    }
}

impl ParamEditor {
    /// The live display for a visualizer, or nothing for other processors.
    /// It re-renders on the next frame, so it animates while open.
    pub(super) fn visual_row(
        &mut self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kind = match config.processor.as_str() {
            VISUALIZER_ID => Kind::Visualizer,
            SPECTRUM_ID => Kind::Spectrum,
            _ => return None,
        };
        // Fetched every frame: a reinstall makes a new controller and tap.
        let tap = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)?
            .visual_tap()?;
        let rate = tap.sample_rate().max(1);
        let state = self.visual.get_or_insert_with(Box::default);
        let scope_ms = param(config, SCOPE_TIME, SCOPE_TIME_DEFAULT);
        let scope_frames = ((scope_ms / 1000.0 * f64::from(rate)) as usize).clamp(2, TAP_FRAMES);
        std::mem::swap(&mut state.left, &mut state.last[0]);
        std::mem::swap(&mut state.right, &mut state.last[1]);
        tap.snapshot(
            scope_frames.max(FFT_SIZE),
            &mut state.left,
            &mut state.right,
        );
        state.mono.clear();
        state.mono.extend(
            state
                .left
                .iter()
                .zip(&state.right)
                .map(|(l, r)| 0.5 * (l + r)),
        );
        state
            .analyzer
            .analyze(&state.mono, rate, VISUAL_BANDS, &mut state.bands);
        let tilt = param(config, TILT, TILT_DEFAULT) as f32;
        if kind == Kind::Spectrum && tilt != 0.0 {
            tilt_bands(&mut state.bands, tilt, rate);
        }
        if kind == Kind::Spectrum {
            let written = tap.frames_written();
            if written != state.seen {
                state.seen = written;
                state.owed += param(config, SPEED, SPEED_DEFAULT);
                while state.owed >= 1.0 {
                    state.owed -= 1.0;
                    state.history.push_back(state.bands.clone());
                    while state.history.len() > SPECTROGRAM_COLUMNS {
                        state.history.pop_front();
                    }
                }
            }
        }
        let tail = |plane: &[f32]| plane[plane.len().saturating_sub(scope_frames)..].to_vec();
        let levels = tap.levels();
        let moved = state.last != [&state.left, &state.right].map(Clone::clone)
            || std::mem::replace(&mut state.levels, levels) != levels
            || state.history.iter().any(|column| *column != state.bands);
        if moved {
            // Render again next frame; a cached view would otherwise stay still.
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        } else if state.watch.is_none() {
            state.watch = Some(watch(cx));
        }
        let frame = Frame {
            kind,
            scope: [tail(&state.left), tail(&state.right)],
            bands: state.bands.clone(),
            history: state.history.iter().cloned().collect(),
            peak: levels.peak,
            rms: levels.rms,
            range_db: param(config, RANGE, RANGE_DEFAULT) as f32,
            colors,
        };
        Some(frame.element())
    }
}

/// Repaints once the tap holds other audio than was drawn.
fn watch(cx: &Context<ParamEditor>) -> Task<()> {
    cx.spawn(async |this, cx| {
        loop {
            cx.background_executor().timer(ANALYZER_REFRESH).await;
            let moved = this.update(cx, |this, cx| {
                let tap = AppState::global(cx)
                    .engine
                    .read(cx)
                    .processors()
                    .controller(this.key)
                    .and_then(|controller| controller.visual_tap());
                let Some((tap, state)) = tap.zip(this.visual.as_mut()) else {
                    return true;
                };
                let [left, right] = &mut state.last;
                tap.snapshot(state.left.len().max(FFT_SIZE), left, right);
                let moved =
                    *left != state.left || *right != state.right || tap.levels() != state.levels;
                if moved {
                    state.watch = None;
                    cx.notify();
                }
                moved
            });
            if !matches!(moved, Ok(false)) {
                return;
            }
        }
    })
}

/// Adds `tilt` dB per octave around 1 kHz to log-spaced bands.
fn tilt_bands(bands: &mut [f32], tilt: f32, rate: u32) {
    let count = bands.len().max(1) as f32;
    let top = (studio_plugin::visual::SPECTRUM_MAX_HZ as f32).min(rate as f32 / 2.0);
    let low = studio_plugin::visual::SPECTRUM_MIN_HZ as f32;
    let octaves = (top / low).log2();
    for (index, band) in bands.iter_mut().enumerate() {
        let hz = low * 2.0_f32.powf(octaves * (index as f32 + 0.5) / count);
        *band += tilt * (hz / TILT_PIVOT_HZ).log2();
    }
}

impl Frame {
    fn element(self) -> AnyElement {
        let colors = self.colors;
        let frame = std::rc::Rc::new(self);
        // `width` of none stretches across the editor.
        let panel =
            |width: Option<f32>, height: f32, paint: fn(&Frame, Bounds<Pixels>, &mut Window)| {
                let frame = frame.clone();
                div()
                    .map(|panel| match width {
                        Some(width) => panel.w(px(width)).flex_shrink_0(),
                        None => panel.flex_1().min_w_0(),
                    })
                    .h(px(height))
                    .rounded(px(SECTION_CORNER))
                    .overflow_hidden()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, _| paint(&frame, bounds, window),
                        )
                        .size_full(),
                    )
            };
        let row = div().flex().gap(px(GAP));
        match frame.kind {
            Kind::Visualizer => row
                .child(panel(None, VISUAL_HEIGHT, paint_scope))
                .child(panel(None, VISUAL_HEIGHT, paint_spectrum))
                .child(panel(Some(LEVEL_METER_WIDTH), VISUAL_HEIGHT, paint_meters))
                .into_any_element(),
            Kind::Spectrum => div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(
                    div()
                        .flex()
                        .child(panel(None, VISUAL_HEIGHT, paint_spectrum)),
                )
                .child(
                    div()
                        .flex()
                        .child(panel(None, SPECTROGRAM_HEIGHT, paint_spectrogram)),
                )
                .into_any_element(),
        }
    }

    /// 0 at the floor of the range, 1 at 0 dBFS.
    fn level(&self, db: f32) -> f32 {
        (1.0 + db / self.range_db.max(1.0)).clamp(0.0, 1.0)
    }
}

/// Level guides every `LEVEL_GUIDE_DB` down from full scale.
fn guides(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window) {
    let mut db = -LEVEL_GUIDE_DB;
    while db > -frame.range_db {
        let y = bounds.origin.y + bounds.size.height * (1.0 - frame.level(db));
        window.paint_quad(fill(
            Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, px(1.0))),
            frame.colors.grid_beat,
        ));
        db -= LEVEL_GUIDE_DB;
    }
}

fn background(bounds: Bounds<Pixels>, frame: &Frame, window: &mut Window) {
    window.paint_quad(fill(bounds, frame.colors.background));
}

pub(super) fn line(points: &[Point<Pixels>], color: Hsla, window: &mut Window) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    let mut path = PathBuilder::stroke(px(LINE_WIDTH));
    path.move_to(*first);
    for point in rest {
        path.line_to(*point);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_scope(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window) {
    background(bounds, frame, window);
    let mid = bounds.origin.y + bounds.size.height / 2.0;
    window.paint_quad(fill(
        Bounds::new(
            point(bounds.origin.x, mid),
            size(bounds.size.width, px(1.0)),
        ),
        frame.colors.grid_beat,
    ));
    let width = f32::from(bounds.size.width);
    let half = bounds.size.height / 2.0;
    let colors = [frame.colors.accent, frame.colors.clip_audio];
    for (plane, color) in frame.scope.iter().zip(colors) {
        if plane.len() < 2 {
            continue;
        }
        let last = plane.len() - 1;
        let columns = (width as usize).clamp(2, plane.len());
        let points: Vec<Point<Pixels>> = (0..columns)
            .filter_map(|column| {
                let sample = plane.get(column * last / (columns - 1))?;
                let x =
                    bounds.origin.x + bounds.size.width * (column as f32 / (columns - 1) as f32);
                Some(point(x, mid - half * sample.clamp(-1.0, 1.0)))
            })
            .collect();
        line(&points, color, window);
    }
}

fn paint_spectrum(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window) {
    background(bounds, frame, window);
    guides(frame, bounds, window);
    let count = frame.bands.len();
    if count < 2 {
        return;
    }
    let width = bounds.size.width;
    let height = bounds.size.height;
    let points: Vec<Point<Pixels>> = frame
        .bands
        .iter()
        .enumerate()
        .map(|(index, db)| {
            let x = bounds.origin.x + width * (index as f32 / (count - 1) as f32);
            let y = bounds.origin.y + height * (1.0 - frame.level(*db));
            point(x, y)
        })
        .collect();
    line(&points, frame.colors.accent, window);
}

fn paint_spectrogram(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window) {
    background(bounds, frame, window);
    let columns = SPECTROGRAM_COLUMNS as f32;
    let column_width = bounds.size.width / columns;
    let offset = SPECTROGRAM_COLUMNS.saturating_sub(frame.history.len());
    for (column, bands) in frame.history.iter().enumerate() {
        let count = bands.len().max(1);
        let band_height = bounds.size.height / count as f32;
        let x = bounds.origin.x + column_width * (offset + column) as f32;
        for (index, db) in bands.iter().enumerate() {
            let level = frame.level(*db);
            if level <= 0.0 {
                continue;
            }
            let y = bounds.origin.y + bounds.size.height - band_height * (index + 1) as f32;
            let color = frame.colors.accent.opacity(level);
            window.paint_quad(fill(
                Bounds::new(
                    point(x, y),
                    size(column_width + px(0.5), band_height + px(0.5)),
                ),
                color,
            ));
        }
    }
}

fn paint_meters(frame: &Frame, bounds: Bounds<Pixels>, window: &mut Window) {
    background(bounds, frame, window);
    let gap = px(METER_GAP);
    let bar = (bounds.size.width - gap * 3.0) / 2.0;
    for channel in 0..2 {
        let x = bounds.origin.x + gap + (bar + gap) * channel as f32;
        let full = bounds.size.height;
        for (amplitude, color) in [
            (frame.peak[channel], frame.colors.accent.opacity(PEAK_ALPHA)),
            (frame.rms[channel], frame.colors.accent),
        ] {
            let height = full * frame.level(db(amplitude));
            let y = bounds.origin.y + full - height;
            window.paint_quad(fill(Bounds::new(point(x, y), size(bar, height)), color));
        }
    }
}
