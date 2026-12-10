//! The MCP `ServerHandler`: lists tools and runs calls on the worker thread.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::backend::Studio;
use crate::config::{INSTRUCTIONS, SERVER_NAME, SERVER_VERSION};
use crate::error::ToolError;
use crate::tools::{ToolRegistry, all_tools};

type Job = Box<dyn FnOnce(&mut Studio) + Send>;

/// The openstudio MCP server. Tool calls run one at a time on a worker thread
/// that owns the backend, so blocking work never stalls the stdio reader.
pub struct OpenStudioServer {
    tools: Arc<ToolRegistry>,
    jobs: Sender<Job>,
}

impl OpenStudioServer {
    /// Builds the tool table and starts the worker thread.
    pub fn new() -> Result<Self, std::io::Error> {
        let (jobs, receiver) = channel::<Job>();
        std::thread::Builder::new()
            .name("openstudio-mcp-worker".into())
            .spawn(move || {
                let mut studio = Studio::default();
                while let Ok(job) = receiver.recv() {
                    job(&mut studio);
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
        result
            .await
            .map_err(|_| ToolError::Unexpected("worker thread dropped the call".into()))?
    }
}

impl ServerHandler for OpenStudioServer {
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
            Ok(value) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
            Err(error) => {
                tracing::info!(tool = %name, %error, "tool failed");
                CallToolResult::error(vec![ContentBlock::text(error.to_string())])
            }
        };
        Ok(result.into())
    }
}
