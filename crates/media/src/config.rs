//! Media constants.

/// Folder inside the cache directory that holds peak files.
pub const PEAK_CACHE_DIR: &str = "peaks";
/// Extension of a peak file.
pub const PEAK_FILE_EXTENSION: &str = "peaks";
/// Extension of a peak file that is still being written.
pub const PEAK_TEMP_EXTENSION: &str = "tmp";
/// Frames summarized by one bin of the finest peak level.
pub const PEAK_BASE_FRAMES_PER_BIN: u32 = 64;
/// How many bins of one level make a bin of the next.
pub const PEAK_LEVEL_FACTOR: u32 = 4;
/// The pyramid stops at the first level with this many bins or fewer.
pub const PEAK_TOP_LEVEL_BINS: usize = 256;
/// Most channels a decoded buffer keeps.
pub const MAX_OUTPUT_CHANNELS: usize = 2;
/// Weight of each channel beyond the first two when downmixing to stereo.
pub const DOWNMIX_EXTRA_GAIN: f32 = 0.5;
/// Input frames per resampler chunk.
pub const RESAMPLE_CHUNK_FRAMES: usize = 1024;
