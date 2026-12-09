//! Writes the factory presets: `cargo run -p studio-plugin --example gen_presets -- assets/presets`.

use std::path::PathBuf;
use std::process::ExitCode;

use studio_plugin::{Registry, factory_presets};

fn main() -> ExitCode {
    let Some(root) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: gen_presets <output folder>");
        return ExitCode::FAILURE;
    };
    let presets = match factory_presets(&Registry::with_builtins()) {
        Ok(presets) => presets,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    for (entry, preset) in presets {
        let path = root.join(entry.relative_path());
        let written = preset
            .to_json()
            .map_err(|error| error.to_string())
            .and_then(|text| {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                }
                std::fs::write(&path, text).map_err(|error| error.to_string())
            });
        if let Err(error) = written {
            eprintln!("{}: {error}", path.display());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
