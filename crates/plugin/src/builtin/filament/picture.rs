//! Pictures as sound: columns are moments, left to right, and rows are
//! harmonics, the bottom row the first. Brighter is louder.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use super::config::*;
use super::map::{GRID, Moment, PartialMap};

/// Weights of red, green and blue in the brightness of a pixel.
const LUMA: [f32; 3] = [0.299, 0.587, 0.114];

/// Reads a PNG into a map.
pub(super) fn load(path: &Path) -> Result<PartialMap, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let (width, height) = reader.info().size();
    if width.max(height) > MAX_PICTURE {
        return Err(format!(
            "the picture is {width} by {height}; the most is {MAX_PICTURE} a side"
        ));
    }
    let size = reader
        .output_buffer_size()
        .ok_or("the picture is too large")?;
    let mut pixels = vec![0; size];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    let samples = frame.color_type.samples();
    let brightness = |column: usize, row: usize| {
        let at = row * frame.line_size + column * samples;
        let Some(pixel) = pixels.get(at..at + samples) else {
            return 0.0;
        };
        let level = |index: usize| f32::from(pixel[index]) / f32::from(u8::MAX);
        match samples {
            1 => level(0),
            2 => level(0) * level(1),
            _ => {
                let light: f32 = LUMA
                    .iter()
                    .enumerate()
                    .map(|(channel, weight)| weight * level(channel))
                    .sum();
                light * if samples == 4 { level(3) } else { 1.0 }
            }
        }
    };
    spectrum(frame.width as usize, frame.height as usize, brightness)
        .ok_or_else(|| "the picture is black".to_owned())
}

/// The map of a picture `width` by `height`, or `None` when it is silent.
fn spectrum(
    width: usize,
    height: usize,
    brightness: impl Fn(usize, usize) -> f32,
) -> Option<PartialMap> {
    let harmonics = height.min(MAX_PARTIALS);
    let count = width.min(PICTURE_MOMENTS);
    let mut moments: Vec<Moment> = (0..count)
        .map(|moment| {
            let column = moment * width / count;
            Moment {
                pitch: (1..=harmonics).map(|n| (n as f32).log2()).collect(),
                amp: (0..harmonics)
                    .map(|n| {
                        let row = height - 1 - n * height / harmonics;
                        // Squared, so mid greys do not drown the lines, and
                        // falling with the harmonic as natural sounds do.
                        brightness(column, row).powi(2) / ((n + 1) as f32).sqrt()
                    })
                    .collect(),
                drift: 0.0,
                noise: [0.0; GRID],
            }
        })
        .collect();
    let power = |moment: &Moment| -> f32 { moment.amp.iter().map(|amp| amp * amp * 0.5).sum() };
    let loudest = moments.iter().map(power).fold(0.0, f32::max);
    if loudest <= 0.0 {
        return None;
    }
    let gain = SOURCE_RMS / loudest.sqrt();
    for amp in moments.iter_mut().flat_map(|moment| &mut moment.amp) {
        *amp *= gain;
    }
    Some(PartialMap::new(UNPITCHED_ROOT, PICTURE_SECONDS, &moments))
}
