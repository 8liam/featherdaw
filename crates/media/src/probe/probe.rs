//! Header-only inspection.

use std::path::Path;

use crate::config::MAX_OUTPUT_CHANNELS;
use crate::decode::decoder::{audio_track, open_format};
use crate::error::MediaError;
use crate::types::AudioFileInfo;

/// Reads duration, channels and rate without a full decode.
pub fn probe_info(path: &Path) -> Result<AudioFileInfo, MediaError> {
    let mut format = open_format(path)?;
    let (track_id, params) = audio_track(format.as_ref())?;
    let name = format.format_info().short_name.to_owned();
    let sample_rate = params.sample_rate.filter(|rate| *rate > 0);
    let sample_rate = sample_rate.ok_or(MediaError::NoAudio)?;
    // Some codecs only declare the layout once decoding starts.
    let channels = params
        .channels
        .as_ref()
        .map_or(MAX_OUTPUT_CHANNELS, |channels| channels.count());
    let declared = format
        .tracks()
        .iter()
        .find(|track| track.id == track_id)
        .and_then(|track| track.num_frames);
    let frames = match declared {
        Some(frames) => frames,
        // No length in the header: add up packet durations, still without decoding.
        None => {
            let mut frames = 0_u64;
            while let Some(packet) = format.next_packet()? {
                if packet.track_id == track_id {
                    frames = frames.saturating_add(packet.dur.get());
                }
            }
            frames
        }
    };
    Ok(AudioFileInfo {
        format: name,
        channels: channels as u16,
        sample_rate,
        duration_secs: frames as f64 / f64::from(sample_rate),
    })
}
