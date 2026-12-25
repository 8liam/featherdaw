//! Rendering the files of one export, several at once.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use studio_core::{EngineCommand, RenderSong};
use studio_engine::{ExportReport, LevelMode, RenderRange};
use studio_utils::parallel;

use super::render::{render_song_file, stem_options};
use super::types::RenderOptions;
use crate::config::RENDER_FILES_AT_ONCE;
use crate::error::ControlError;

/// A compiled song and the file it renders to.
#[derive(Debug)]
pub struct RenderFile {
    /// File to write.
    pub path: PathBuf,
    /// The song.
    pub song: RenderSong,
    /// Commands that install its processors.
    pub processors: Vec<EngineCommand>,
}

/// Renders `files`, the master mix first and then its stems, and returns
/// their reports in that order. Several render at once; each file is the
/// same as when rendered alone. With a level setting the master renders
/// first, because the stems take its gain.
///
/// `progress` gets the finished share of all files, from any thread.
/// Returning `Break` stops every render, removes the partial files and
/// returns `Ok(None)`. The first error stops the others too.
pub fn render_files(
    files: Vec<RenderFile>,
    options: &RenderOptions,
    range: Option<RenderRange>,
    progress: impl Fn(f32) -> ControlFlow<()> + Sync,
) -> Result<Option<Vec<ExportReport>>, ControlError> {
    let shares: Vec<AtomicU32> = files.iter().map(|_| AtomicU32::default()).collect();
    let stop = AtomicBool::new(false);
    // Each worker takes the file it renders, so its song is dropped after.
    let files: Vec<_> = files
        .into_iter()
        .zip(&shares)
        .map(|(file, share)| (Mutex::new(Some(file)), share))
        .collect();
    let render = |(file, share): &(Mutex<Option<RenderFile>>, &AtomicU32),
                  options: &RenderOptions| {
        let file = file.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some(file) = file.filter(|_| !stop.load(Ordering::Relaxed)) else {
            return Ok(None);
        };
        let report = render_song_file(
            &file.song,
            file.processors,
            &file.path,
            options,
            range,
            |fraction| {
                share.store(fraction.to_bits(), Ordering::Relaxed);
                let done: f32 = shares
                    .iter()
                    .map(|share| f32::from_bits(share.load(Ordering::Relaxed)))
                    .sum();
                if stop.load(Ordering::Relaxed) || progress(done / shares.len() as f32).is_break() {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        );
        if !matches!(report, Ok(Some(_))) {
            stop.store(true, Ordering::Relaxed);
        }
        report
    };
    let mut reports = Vec::with_capacity(files.len());
    let mut rest = files.as_slice();
    let mut rest_options = options.clone();
    if options.level != LevelMode::Off
        && let Some((master, stems)) = files.split_first()
    {
        let Some(report) = render(master, options)? else {
            return Ok(None);
        };
        rest_options = stem_options(options, &report);
        reports.push(report);
        rest = stems;
    }
    let workers = parallel::all_cores().min(RENDER_FILES_AT_ONCE);
    let rendered = parallel::map(rest, workers, |file| render(file, &rest_options));
    // An error stops the other files, so look for it before a stopped one.
    let rendered: Vec<Option<ExportReport>> = rendered.into_iter().collect::<Result<_, _>>()?;
    let rendered: Option<Vec<ExportReport>> = rendered.into_iter().collect();
    Ok(rendered.map(|rendered| {
        reports.extend(rendered);
        reports
    }))
}
