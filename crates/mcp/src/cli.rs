//! `openstudio-mcp call <tool> '<json>'`: runs one tool and prints its JSON
//! result, for shell scripts. Same tool table and backend as the MCP server.

use std::process::ExitCode;

use serde_json::Value;

use crate::backend::Studio;
use crate::config::{CALL_SUBCOMMAND, CALL_USAGE};
use crate::error::ToolError;
use crate::tools::all_tools;

/// Why a `call` invocation failed before or while running the tool.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// Wrong number of arguments.
    #[error("{CALL_USAGE}")]
    Usage,
    /// The arguments are not a JSON object.
    #[error("arguments must be a JSON object: {0}")]
    Arguments(String),
    /// The tool ran and failed.
    #[error(transparent)]
    Tool(#[from] ToolError),
}

/// Whether the command line asks for the `call` subcommand.
pub fn is_call(args: &[String]) -> bool {
    args.first().map(String::as_str) == Some(CALL_SUBCOMMAND)
}

/// Runs `call <tool> [json]` (the subcommand name already removed from
/// `args`) and returns the tool's JSON result.
pub fn call(args: &[String]) -> Result<Value, CliError> {
    let (name, json) = match args {
        [name] => (name, None),
        [name, json] => (name, Some(json)),
        _ => return Err(CliError::Usage),
    };
    let arguments = match json {
        None => Value::Object(Default::default()),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(value @ Value::Object(_)) => value,
            Ok(other) => return Err(CliError::Arguments(format!("got {other}"))),
            Err(error) => return Err(CliError::Arguments(error.to_string())),
        },
    };
    let mut studio = Studio::default();
    Ok(all_tools().call(&mut studio, name, arguments)?)
}

/// Runs the subcommand: JSON on stdout and exit 0, or the error on stderr
/// and exit 1 (2 for a usage error).
pub fn run(args: &[String]) -> ExitCode {
    match call(args.get(1..).unwrap_or_default()) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            match error {
                CliError::Usage => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}
