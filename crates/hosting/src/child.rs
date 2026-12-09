//! The scan child: `openstudio --scan-plugin <format> <path> <out>`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use studio_host_common::{PluginDescriptor, PluginFormat};

use crate::config::{CHILD_FAILED, SCAN_FLAG};

/// Scans one file in this process.
pub(crate) fn scan_in_process(
    format: PluginFormat,
    path: &Path,
) -> Result<Vec<PluginDescriptor>, String> {
    let result = match format {
        PluginFormat::Clap => studio_host_clap::scan_file(path),
        PluginFormat::Vst3 => studio_host_vst3::scan_file(path),
        PluginFormat::Au => return Ok(studio_host_au::list_plugins()),
    };
    result.map_err(|error| error.reason)
}

/// When the arguments (without the program name) start with
/// `--scan-plugin`, scans the named file, writes the result as JSON to the
/// out file and returns the exit code. Returns `None` for a normal start.
pub fn run_scan_child(args: &[OsString]) -> Option<ExitCode> {
    let (flag, rest) = args.split_first()?;
    if flag != SCAN_FLAG {
        return None;
    }
    let [format, path, out] = rest else {
        eprintln!("usage: {SCAN_FLAG} <clap|vst3> <plugin path> <result file>");
        return Some(ExitCode::from(CHILD_FAILED));
    };
    let Some(format) = format.to_str().and_then(PluginFormat::from_key) else {
        eprintln!("unknown plugin format {}", format.to_string_lossy());
        return Some(ExitCode::from(CHILD_FAILED));
    };
    let result = scan_in_process(format, &PathBuf::from(path));
    let written = serde_json::to_string(&result)
        .map_err(|error| error.to_string())
        .and_then(|text| std::fs::write(out, text).map_err(|error| error.to_string()));
    Some(match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("could not write the scan result: {error}");
            ExitCode::from(CHILD_FAILED)
        }
    })
}
