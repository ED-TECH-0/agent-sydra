//! Sydra Tools — Typed tool implementations with permission levels and JSON Schema.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

pub mod read;
pub mod write;
pub mod edit;
pub mod bash;
pub mod grep;
pub mod glob;
pub mod webfetch;
pub mod lsp;
pub mod treesitter;
pub mod browser;
pub mod patch;
pub mod task;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

/// Permission level required to execute a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum PermissionLevel {
    /// Tool runs without asking (read-only, safe).
    Allow,
    /// Tool asks for permission each time (write, bash).
    Ask,
    /// Tool is denied by default (dangerous).
    Deny,
}

/// Input schema for a tool — implements JsonSchema for LLM function calling.
pub trait ToolInput:
    Serialize + for<'de> Deserialize<'de> + JsonSchema + Send + Sync + 'static
{
    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const PERMISSION: PermissionLevel;
}

/// Output from a tool execution.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub artifacts: Vec<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Artifact {
    pub path: String,
    pub content_type: String,
    pub size: u64,
}

/// Tool execution errors.
#[derive(Debug, Error)]
pub enum ToolError {
    #[error("permission denied: {tool} requires {level:?}")]
    PermissionDenied {
        tool: String,
        level: PermissionLevel,
    },
    #[error("execution failed: {0}")]
    ExecutionFailed(String),
    #[error("timeout after {0}s")]
    Timeout(u64),
    #[error("sandbox violation: {0}")]
    SandboxViolation(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("serialization error: {0}")]
    SerdeJson(#[from] serde_json::Error),
}

/// Async tool execution trait.
#[async_trait]
pub trait Tool: Send + Sync {
    type Input: ToolInput;
    type Output: Serialize + Send + 'static;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: ExecutionContext,
    ) -> Result<Self::Output, ToolError>;
}

/// Context provided to tool during execution.
#[derive(Clone)]
pub struct ExecutionContext {
    pub working_dir: std::path::PathBuf,
    pub sandbox: Arc<dyn SandboxExec>,
    pub cancellation: CancellationToken,
}

#[async_trait::async_trait]
#[async_trait::async_trait]
pub trait SandboxExec: Send + Sync {
    async fn spawn(&self, cmd: &str, args: &[String]) -> Result<SandboxChild, ToolError>;
    async fn read(&self, path: &std::path::Path) -> Result<String, ToolError>;
    async fn write(&self, path: &std::path::Path, content: &str) -> Result<(), ToolError>;
    async fn canonicalize(&self, path: &std::path::Path) -> Result<std::path::PathBuf, ToolError>;
    fn working_dir(&self) -> std::path::PathBuf;
}

pub struct SandboxChild {
    pub stdout: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    pub stderr: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStderr>>,
}

impl SandboxChild {
    pub async fn wait(&mut self) -> Result<i32, ToolError> {
        todo!()
    }
}

/// Tool registry — holds all available tools with their schemas.
pub struct ToolRegistry {
    tools: std::collections::HashMap<String, ToolEntry>,
}

struct ToolEntry {
    schema: serde_json::Value,
    permission: PermissionLevel,
    executor: Box<
        dyn Fn(
                serde_json::Value,
                ExecutionContext,
            ) -> std::pin::Pin<
                Box<dyn std::future::Future<Output = Result<serde_json::Value, ToolError>> + Send>,
            > + Send
            + Sync,
    >,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: std::collections::HashMap::new(),
        }
    }

    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        let schema = serde_json::to_value(schemars::schema_for!(T::Input)).unwrap_or_default();
        let name = T::Input::NAME.to_string();
        let permission = T::Input::PERMISSION;
        let tool = std::sync::Arc::new(tool);
        let executor = Box::new(move |input: serde_json::Value, ctx: ExecutionContext| {
            let tool = tool.clone();
            Box::pin(async move {
                let typed: T::Input = serde_json::from_value(input)?;
                let result = tool.execute(typed, ctx).await;
                result.map(|o| serde_json::to_value(o).unwrap())
            }) as Pin<Box<dyn Future<Output = Result<serde_json::Value, ToolError>> + Send>>
        });
        self.tools.insert(
            name,
            ToolEntry {
                schema,
                permission,
                executor,
            },
        );
    }

    pub fn get_schema(&self, name: &str) -> Option<&serde_json::Value> {
        self.tools.get(name).map(|e| &e.schema)
    }

    pub fn get_permission(&self, name: &str) -> Option<PermissionLevel> {
        self.tools.get(name).map(|e| e.permission)
    }

    pub async fn execute(
        &self,
        name: &str,
        input: serde_json::Value,
        ctx: ExecutionContext,
    ) -> Result<serde_json::Value, ToolError> {
        let entry = self
            .tools
            .get(name)
            .ok_or_else(|| ToolError::InvalidInput(format!("unknown tool: {name}")))?;
        (entry.executor)(input, ctx).await
    }

    /// Create a registry with all built-in tools registered.
    pub fn with_defaults(subagent_pool: Option<Arc<sydra_agents::SubagentPool>>) -> Self {
        let mut registry = Self::new();
        
        // Register all built-in tools
        registry.register(read::ReadTool);
        registry.register(write::WriteTool);
        registry.register(edit::EditTool);
        registry.register(bash::BashTool);
        registry.register(grep::GrepTool);
        registry.register(glob::GlobTool);
        registry.register(webfetch::WebFetchTool);
        registry.register(lsp::LSPTool::new());
        registry.register(treesitter::TreeSitterTool);
        registry.register(browser::BrowserTool);
        registry.register(patch::PatchTool);
        
        if let Some(pool) = subagent_pool {
            registry.register(task::TaskTool::new(pool));
        }
        
        registry
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
