//! Sandbox helper for tests and benches: hosts the test plugin, and any
//! other plugin as the app does.

use std::process::ExitCode;

#[cfg(unix)]
#[allow(dead_code, reason = "shared with the tests")]
#[path = "mod.rs"]
mod support;

#[cfg(unix)]
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let test_plugin = std::env::var_os("SANDBOX_REAL_PLUGINS").is_none();
    let ran = if test_plugin {
        studio_hosting::run_sandbox_helper_with(&args, |_| Some(support::TestFactory::shared()))
    } else {
        studio_hosting::run_sandbox_helper(&args)
    };
    ran.unwrap_or(ExitCode::FAILURE)
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    ExitCode::FAILURE
}
