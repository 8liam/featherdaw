//! The MCP `ServerHandler`: lists tools and runs calls on the worker thread.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::backend::Studio;
use crate::config::{IMAGE_MIME, INSTRUCTIONS, SERVER_NAME, SERVER_VERSION};
use crate::error::ToolError;
use crate::tools::{ToolRegistry, all_tools, image_paths};

type Job = Box<dyn FnOnce(&mut Studio) + Send>;

/// The FeatherDAW MCP server. Tool calls run one at a time on a worker thread
/// that owns the backend, so blocking work never stalls the stdio reader.
pub struct FeatherDawServer {
    tools: Arc<ToolRegistry>,
    jobs: Sender<Job>,
}

impl FeatherDawServer {
    /// Builds the tool table and starts the worker thread.
    pub fn new() -> Result<Self, std::io::Error> {
        let (jobs, receiver) = channel::<Job>();
        std::thread::Builder::new()
            .name("featherdaw-mcp-worker".into())
            .spawn(move || {
                let mut studio = Studio::default();
                while let Ok(job) = receiver.recv() {
                    // A panicking tool drops its reply sender, which the
                    // caller reports as a tool error; the worker keeps going.
                    if catch_unwind(AssertUnwindSafe(|| job(&mut studio))).is_err() {
                        tracing::error!("a tool call panicked; the worker keeps running");
                    }
                }
            })?;
        Ok(Self {
            tools: Arc::new(all_tools()),
            jobs,
        })
    }

    /// The tool table.
    pub fn tools(&self) -> &ToolRegistry {
        &self.tools
    }

    async fn run(&self, name: String, args: Value) -> Result<Value, ToolError> {
        let (reply, result) = oneshot::channel();
        let tools = Arc::clone(&self.tools);
        let job: Job = Box::new(move |studio| {
            let _ = reply.send(tools.call(studio, &name, args));
        });
        self.jobs
            .send(job)
            .map_err(|_| ToolError::Unexpected("worker thread stopped".into()))?;
        result.await.map_err(|_| {
            ToolError::Unexpected("the tool call panicked; the server keeps running".into())
        })?
    }
}

impl ServerHandler for FeatherDawServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(SERVER_NAME, SERVER_VERSION))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(self.tools.tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.to_string();
        let args = request.arguments.map_or(Value::Null, Value::Object);
        tracing::debug!(tool = %name, "tool call");
        let result = match self.run(name.clone(), args).await {
            Ok(value) => CallToolResult::success(content(&value)),
            Err(error) => {
                tracing::info!(tool = %name, %error, "tool failed");
                CallToolResult::error(vec![ContentBlock::text(error.to_string())])
            }
        };
        Ok(result.into())
    }
}

/// The result as text, plus every picture it names as an image.
fn content(value: &Value) -> Vec<ContentBlock> {
    let mut blocks = vec![ContentBlock::text(value.to_string())];
    for path in image_paths(value) {
        match std::fs::read(path) {
            Ok(bytes) => blocks.push(ContentBlock::image(STANDARD.encode(bytes), IMAGE_MIME)),
            Err(error) => tracing::warn!(%error, path = %path.display(), "picture not attached"),
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::{FeatherDawServer, Job};

    #[test]
    fn worker_survives_a_panicking_job() {
        let server = FeatherDawServer::new().unwrap();
        let panics: Job = Box::new(|_| panic!("tool bug"));
        server.jobs.send(panics).unwrap();
        let (reply, answer) = channel();
        let next: Job = Box::new(move |_| reply.send(()).unwrap());
        server.jobs.send(next).unwrap();
        answer.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}
