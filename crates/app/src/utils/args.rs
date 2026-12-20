//! Command line parsing.

use std::ffi::OsString;
use std::path::PathBuf;

use super::config::{FLAG_PREFIX, OVERLAY_FLAG, PLAY_FLAG, SONG_FLAG};
use super::types::LaunchOptions;

impl LaunchOptions {
    /// Reads `featherdaw [project.osp] [--play] [--song] [--debug-overlay]`.
    pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> anyhow::Result<Self> {
        let mut options = Self::default();
        for arg in args {
            match arg.to_str() {
                Some(PLAY_FLAG) => options.play = true,
                Some(SONG_FLAG) => options.song = true,
                Some(OVERLAY_FLAG) => options.debug_overlay = true,
                Some(flag) if flag.starts_with(FLAG_PREFIX) => {
                    anyhow::bail!("unknown option {flag}")
                }
                _ if options.project.is_none() => options.project = Some(PathBuf::from(arg)),
                _ => anyhow::bail!("only one project can be opened"),
            }
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_path_and_flags_and_rejects_unknown_ones() {
        let parsed =
            LaunchOptions::parse(["a.osp", "--play", "--song"].map(OsString::from)).unwrap();
        assert_eq!(parsed.project, Some(PathBuf::from("a.osp")));
        assert!(parsed.play && parsed.song && !parsed.debug_overlay);
        assert!(LaunchOptions::parse(["--nope"].map(OsString::from)).is_err());
        assert!(LaunchOptions::parse(["a", "b"].map(OsString::from)).is_err());
    }
}
