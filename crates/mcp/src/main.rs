//! `openstudio-mcp`: the openstudio MCP server over stdio.

use rmcp::ServiceExt;
use studio_mcp::OpenStudioServer;
use studio_mcp::config::{DEFAULT_LOG_FILTER, LOG_ENV};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // stdout carries the protocol, so logs go to stderr only.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_env(LOG_ENV).unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER)),
        )
        .init();
    let server = OpenStudioServer::new()?;
    tracing::info!(
        tools = server.tools().names().len(),
        "openstudio-mcp ready on stdio"
    );
    let running = server.serve(rmcp::transport::stdio()).await?;
    running.waiting().await?;
    Ok(())
}
