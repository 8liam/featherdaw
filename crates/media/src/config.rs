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
/// Most frames reserved per file byte before decoding. A header's frame
/// count is trusted only up to this, so a damaged header cannot reserve
/// far more memory than the file could fill; a file that decodes longer
/// still grows as needed.
pub const MAX_RESERVED_FRAMES_PER_BYTE: u64 = 4;
/// Input frames per resampler chunk.
pub const RESAMPLE_CHUNK_FRAMES: usize = 1024;
/// Input frames decoded past the head of a file before it is converted, so
/// the end of the input does not reach into it: many resampler chunks.
pub const HEAD_MARGIN_FRAMES: usize = 16 * RESAMPLE_CHUNK_FRAMES;

/// Sample rates MPEG-1, 2 and 2.5 Layer III can store.
pub const MP3_SAMPLE_RATES: [u32; 9] = [
    8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
];
/// Highest sample rate a Vorbis stream takes here.
pub const OGG_MAX_SAMPLE_RATE: u32 = 200_000;
/// Default MP3 bitrate in kbps.
pub const DEFAULT_MP3_KBPS: u32 = 320;
/// Default Ogg Vorbis quality, -1 to 10 as in oggenc.
pub const DEFAULT_OGG_QUALITY: f32 = 6.0;
/// FLAC frames per block.
pub const FLAC_BLOCK_FRAMES: usize = 4_096;
/// Byte offset of the minimum block size in a FLAC file: after `fLaC` and
/// the STREAMINFO block header.
pub const FLAC_STREAMINFO_MIN_BLOCK: usize = 8;
/// Names used in encoder errors.
pub const FLAC_NAME: &str = "FLAC";
/// Names used in encoder errors.
pub const MP3_NAME: &str = "MP3";
/// Names used in encoder errors.
pub const OGG_NAME: &str = "Ogg Vorbis";

/// Length of one time stretch grain, in seconds.
pub const STRETCH_WINDOW_SECONDS: f64 = 0.05;
/// Shortest time stretch grain, in frames.
pub const STRETCH_MIN_WINDOW: usize = 64;
/// The grain search reaches this fraction of a grain each way.
pub const STRETCH_TOLERANCE_DIVISOR: usize = 8;
/// Every this many frames take part in the grain match, to keep it fast.
pub const STRETCH_MATCH_STRIDE: usize = 4;
/// Grain starts scored at once.
pub const STRETCH_MATCH_BLOCK: usize = 32;
/// Smallest window sum divided out, where the input is too short to fill
/// the output.
pub const STRETCH_WEIGHT_FLOOR: f32 = 0.1;
