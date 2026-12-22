//! `featherdaw-mcp`: the FeatherDAW MCP server over stdio, or
//! `featherdaw-mcp call <tool> '<json>'` to run one tool from a shell.

use std::process::ExitCode;

use rmcp::ServiceExt;
use studio_mcp::FeatherDawServer;
use studio_mcp::cli;
use studio_mcp::config::{CALL_LOG_FILTER, DEFAULT_LOG_FILTER, LOG_ENV};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(code) = studio_hosting::run_sandbox_helper(&args) {
        return code;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let calling = cli::is_call(&args);
    let default_filter = if calling {
        CALL_LOG_FILTER
    } else {
        DEFAULT_LOG_FILTER
    };
    // stdout carries the protocol or the call result, so logs go to stderr only.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_env(LOG_ENV).unwrap_or_else(|_| EnvFilter::new(default_filter)),
        )
        .init();
    if calling {
        return cli::run(&args);
    }
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("featherdaw-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main]
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let server = FeatherDawServer::new()?;
    tracing::info!(
        tools = server.tools().names().len(),
        "featherdaw-mcp ready on stdio"
    );
    let running = server.serve(rmcp::transport::stdio()).await?;
    running.waiting().await?;
    Ok(())
}
