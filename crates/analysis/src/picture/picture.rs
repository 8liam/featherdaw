//! The raster and its panels.

use super::config::{
    AXIS_HEIGHT, BACKGROUND, CLIP_LEVEL, CLIPPED, CLOSE_UP_SECS, COLOR_STOPS, FONT_SCALE,
    FREQUENCY_MARKS, GRID, GRID_ALPHA, HIGH_HZ, LOW_HZ, MARGIN_LEFT, MARGIN_RIGHT, PLOT_WIDTH,
    RANGE_DB, SECTION, SPECTRUM_HEIGHT, TEXT, TILT_DB_PER_OCTAVE, TIME_MARKS_MAX, TIME_STEPS,
    TITLE_HEIGHT, WAVE, WAVE_HEIGHT, WINDOW_LONG_SECS, WINDOW_SHORT_SECS,
};
use super::font::{GLYPH_HEIGHT, GLYPH_WIDTH, glyph};
use crate::error::AnalysisError;
use crate::features::{FrameLayout, for_each_frame, to_db};

/// Where bars fall in a panel, to label the time axis in bars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarGrid {
    /// Length of a bar in seconds.
    pub bar_secs: f64,
    /// Bar number at the panel's left edge, counted from 1.
    pub first_bar: f64,
}

/// One file to draw.
#[derive(Debug, Clone)]
pub struct Panel<'a> {
    /// Line above the plot.
    pub title: String,
    /// Mono samples.
    pub samples: &'a [f32],
    /// Frames per second.
    pub sample_rate: u32,
    /// Time in the file at the left edge, for the axis without bars.
    pub start_secs: f64,
    /// Labels the axis in bars instead of seconds.
    pub bars: Option<BarGrid>,
    /// Named positions in seconds from the left edge.
    pub sections: Vec<(f64, String)>,
}

/// An RGB image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
    /// Three bytes per pixel, rows from the top.
    pub pixels: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: BACKGROUND.repeat(width * height),
        }
    }

    fn set(&mut self, x: usize, y: usize, color: [u8; 3]) {
        self.blend(x, y, color, 1.0);
    }

    fn blend(&mut self, x: usize, y: usize, color: [u8; 3], alpha: f32) {
        if x >= self.width {
            return;
        }
        let at = (y * self.width + x) * 3;
        if let Some(pixel) = self.pixels.get_mut(at..at + 3) {
            for (old, new) in pixel.iter_mut().zip(color) {
                *old = (f32::from(*old) * (1.0 - alpha) + f32::from(new) * alpha) as u8;
            }
        }
    }

    fn text(&mut self, x: usize, y: usize, text: &str, color: [u8; 3]) {
        let mut left = x;
        for character in text.chars() {
            for (row, bits) in glyph(character).into_iter().enumerate() {
                for column in 0..GLYPH_WIDTH {
                    if bits >> (GLYPH_WIDTH - 1 - column) & 1 == 0 {
                        continue;
                    }
                    for dot in 0..FONT_SCALE * FONT_SCALE {
                        self.set(
                            left + column * FONT_SCALE + dot % FONT_SCALE,
                            y + row * FONT_SCALE + dot / FONT_SCALE,
                            color,
                        );
                    }
                }
            }
            left += (GLYPH_WIDTH + 1) * FONT_SCALE;
        }
    }
}

/// Draws the panels below each other on one color scale, so a quiet file
/// looks darker than a loud one.
pub fn draw(panels: &[Panel<'_>]) -> Result<Picture, AnalysisError> {
    let panel_height = TITLE_HEIGHT + WAVE_HEIGHT + SPECTRUM_HEIGHT + AXIS_HEIGHT;
    let mut picture = Picture::new(
        MARGIN_LEFT + PLOT_WIDTH + MARGIN_RIGHT,
        panel_height * panels.len(),
    );
    let spectra = panels.iter().map(spectrum).collect::<Result<Vec<_>, _>>()?;
    let loudest = spectra
        .iter()
        .flatten()
        .flatten()
        .copied()
        .fold(f32::MIN, f32::max);
    for (index, (panel, columns)) in panels.iter().zip(&spectra).enumerate() {
        let top = index * panel_height;
        picture.text(MARGIN_LEFT, top + 6, &panel.title, TEXT);
        draw_wave(&mut picture, top + TITLE_HEIGHT, panel.samples);
        draw_spectrum(
            &mut picture,
            top + TITLE_HEIGHT + WAVE_HEIGHT,
            columns,
            loudest,
        );
        draw_axes(&mut picture, top + TITLE_HEIGHT, panel);
    }
    Ok(picture)
}

/// Frequency of a spectrogram row, 0 at the top.
fn row_hz(row: usize) -> f32 {
    let from_bottom = 1.0 - row as f32 / (SPECTRUM_HEIGHT - 1) as f32;
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(from_bottom)
}

/// Row of a frequency.
fn hz_row(hz: f32) -> usize {
    let from_bottom = (hz / LOW_HZ).log2() / (HIGH_HZ / LOW_HZ).log2();
    ((1.0 - from_bottom) * (SPECTRUM_HEIGHT - 1) as f32).round() as usize
}

/// The level of every row in every plot column, in dB with the tilt added.
/// A column takes the loudest frame it covers, so short hits stay visible.
fn spectrum(panel: &Panel<'_>) -> Result<Vec<Vec<f32>>, AnalysisError> {
    let rate = panel.sample_rate.max(1);
    let seconds = panel.samples.len() as f64 / f64::from(rate);
    let window = if seconds <= CLOSE_UP_SECS {
        WINDOW_SHORT_SECS
    } else {
        WINDOW_LONG_SECS
    };
    let mut layout = FrameLayout::for_duration(rate, window, 4);
    // At least one frame per column, so a close-up has no gaps.
    layout.hop = layout
        .hop
        .min((panel.samples.len() / PLOT_WIDTH).max(1))
        .max(1);
    let frames = panel.samples.len().div_ceil(layout.hop).max(1);
    // Neighbouring rows of the lowest octaves share a bin, so read between
    // bins there, and take the loudest bin where a row covers several.
    let rows: Vec<(f32, f32, f32)> = (0..SPECTRUM_HEIGHT)
        .map(|row| {
            let bin = |hz: f32| hz * layout.size as f32 / rate as f32;
            let half = (HIGH_HZ / LOW_HZ).powf(0.5 / (SPECTRUM_HEIGHT - 1) as f32);
            let hz = row_hz(row);
            let tilt = (hz / 1_000.0).log2().max(0.0) * TILT_DB_PER_OCTAVE;
            (bin(hz / half), bin(hz * half), tilt)
        })
        .collect();
    let mut columns = vec![vec![crate::config::DB_FLOOR; SPECTRUM_HEIGHT]; PLOT_WIDTH];
    let mut frame = 0;
    for_each_frame(panel.samples, layout, |magnitudes| {
        let column = (frame * PLOT_WIDTH / frames).min(PLOT_WIDTH - 1);
        frame += 1;
        let Some(levels) = columns.get_mut(column) else {
            return;
        };
        for (level, (low, high, tilt)) in levels.iter_mut().zip(&rows) {
            let (first, last) = (low.ceil() as usize, high.floor() as usize);
            let magnitude = if first <= last {
                magnitudes
                    .get(first..=last)
                    .map_or(0.0, |bins| bins.iter().copied().fold(0.0, f32::max))
            } else {
                let (at, share) = (low.floor() as usize, (low + high) / 2.0 - low.floor());
                let read = |bin: usize| magnitudes.get(bin).copied().unwrap_or(0.0);
                read(at) * (1.0 - share) + read(at + 1) * share
            };
            *level = level.max(to_db(magnitude) + tilt);
        }
    })?;
    Ok(columns)
}

fn color(level: f32) -> [u8; 3] {
    let last = COLOR_STOPS.len() - 1;
    let position = level.clamp(0.0, 1.0) * last as f32;
    let below = (position as usize).min(last - 1);
    let share = position - below as f32;
    let (from, to) = (COLOR_STOPS[below], COLOR_STOPS[below + 1]);
    std::array::from_fn(|i| {
        (f32::from(from[i]) * (1.0 - share) + f32::from(to[i]) * share).round() as u8
    })
}

fn draw_spectrum(picture: &mut Picture, top: usize, columns: &[Vec<f32>], loudest: f32) {
    for (x, column) in columns.iter().enumerate() {
        for (row, level) in column.iter().enumerate() {
            let share = 1.0 - (loudest - level) / RANGE_DB;
            picture.set(MARGIN_LEFT + x, top + row, color(share));
        }
    }
}

/// Peaks per column around the middle line, full scale at the edges.
fn draw_wave(picture: &mut Picture, top: usize, samples: &[f32]) {
    let half = (WAVE_HEIGHT / 2) as f32 - 1.0;
    for x in 0..PLOT_WIDTH {
        let at = |x: usize| x * samples.len() / PLOT_WIDTH;
        let part = samples.get(at(x)..at(x + 1).max(at(x) + 1)).unwrap_or(&[]);
        let (low, high) = part.iter().fold((0.0_f32, 0.0_f32), |(low, high), v| {
            (low.min(*v), high.max(*v))
        });
        let color = if high >= CLIP_LEVEL || low <= -CLIP_LEVEL {
            CLIPPED
        } else {
            WAVE
        };
        let row = |value: f32| (half - value.clamp(-1.0, 1.0) * half).round() as usize;
        for y in row(high)..=row(low) {
            picture.set(MARGIN_LEFT + x, top + y, color);
        }
    }
}

fn draw_axes(picture: &mut Picture, top: usize, panel: &Panel<'_>) {
    let spectrum_top = top + WAVE_HEIGHT;
    let axis = spectrum_top + SPECTRUM_HEIGHT;
    let half_text = GLYPH_HEIGHT * FONT_SCALE / 2;
    for (hz, label) in FREQUENCY_MARKS {
        let y = spectrum_top + hz_row(hz);
        picture.text(4, y.saturating_sub(half_text), label, TEXT);
        for x in (0..PLOT_WIDTH).step_by(6) {
            picture.blend(MARGIN_LEFT + x, y, GRID, GRID_ALPHA);
        }
    }
    let seconds = panel.samples.len() as f64 / f64::from(panel.sample_rate.max(1));
    if seconds <= 0.0 {
        return;
    }
    let (unit, first) = match panel.bars {
        Some(grid) if grid.bar_secs > 0.0 => (grid.bar_secs, grid.first_bar),
        _ => (1.0, panel.start_secs),
    };
    let span = seconds / unit;
    let step = TIME_STEPS
        .into_iter()
        .find(|step| span / step <= TIME_MARKS_MAX as f64)
        .unwrap_or(span);
    // Bars count from 1, so whole steps start at the first bar.
    let origin = if panel.bars.is_some() { 1.0 } else { 0.0 };
    let mut mark = ((first - origin) / step).ceil() * step + origin;
    while mark < first + span {
        let x = MARGIN_LEFT + ((mark - first) / span * PLOT_WIDTH as f64) as usize;
        for y in top..axis {
            picture.blend(x, y, GRID, GRID_ALPHA);
        }
        let label = format!("{:.2}", mark);
        let label = label.trim_end_matches('0').trim_end_matches('.');
        picture.text(x + 2, axis + 5, label, TEXT);
        mark += step;
    }
    for (at, name) in &panel.sections {
        if !(0.0..seconds).contains(at) {
            continue;
        }
        let x = MARGIN_LEFT + (at / seconds * PLOT_WIDTH as f64) as usize;
        for y in top..axis {
            picture.set(x, y, SECTION);
        }
        picture.text(x + 4, top + 2, name, SECTION);
    }
}

/// The picture as a PNG file.
pub fn encode_png(picture: &Picture) -> Result<Vec<u8>, AnalysisError> {
    let failed = |error: png::EncodingError| AnalysisError::Picture(error.to_string());
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width as u32, picture.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&picture.pixels).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(bytes)
}
