//! Sydra Tools — Typed tool implementations with permission levels and JSON Schema.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

/// Permission level required to execute a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionLevel {
    Allow,
    Ask,
    Deny,
}

/// Tool output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    pub tool: String,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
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
    #[error("timeout after {secs}s")]
    Timeout { secs: u64 },
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// Context provided to tool during execution.
pub struct ExecutionContext {
    pub working_dir: PathBuf,
}

/// Async tool execution trait.
#[async_trait]
pub trait Tool: Send + Sync {
    type Input: serde::de::DeserializeOwned + JsonSchema + Send + Sync + 'static;
    type Output: serde::Serialize + Send + 'static;

    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const PERMISSION: PermissionLevel;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError>;
}

/// Tool registry — holds all available tools with their schemas.
pub struct ToolRegistry {
    tools: std::collections::HashMap<String, ToolEntry>,
}

type ToolExecutor = Box<
    dyn Fn(
            serde_json::Value,
            ExecutionContext,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<serde_json::Value, ToolError>> + Send>,
        > + Send
        + Sync,
>;

struct ToolEntry {
    permission: PermissionLevel,
    executor: ToolExecutor,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: std::collections::HashMap::new(),
        }
    }

    pub fn register<T: Tool + 'static>(&mut self, tool: T)
    where
        T::Input: JsonSchema,
    {
        let name = T::NAME.to_string();
        let permission = T::PERMISSION;
        let tool = Arc::new(tool);
        let executor: ToolExecutor =
            Box::new(move |input: serde_json::Value, ctx: ExecutionContext| {
                let tool = Arc::clone(&tool);
                Box::pin(async move {
                    let typed: T::Input = serde_json::from_value(input)
                        .map_err(|e| ToolError::InvalidInput(e.to_string()))?;
                    let result = tool.execute(typed, &ctx).await;
                    result.map(|o| serde_json::to_value(o).unwrap())
                })
                    as std::pin::Pin<
                        Box<
                            dyn std::future::Future<Output = Result<serde_json::Value, ToolError>>
                                + Send,
                        >,
                    >
            });
        self.tools.insert(
            name,
            ToolEntry {
                permission,
                executor,
            },
        );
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

    pub fn with_defaults() -> Self {
        let mut registry = Self::new();
        registry.register(read::ReadTool);
        registry.register(write::WriteTool);
        registry.register(edit::EditTool);
        registry.register(bash::BashTool);
        registry.register(grep::GrepTool);
        registry.register(glob::GlobTool);
        registry.register(webfetch::WebFetchTool);
        registry.register(lsp::LSPTool);
        registry.register(treesitter::TreeSitterTool);
        registry.register(patch::PatchTool);
        registry.register(fast::FastTool);
        registry
    }
}

mod bash;
mod edit;
mod fast;
mod glob;
mod grep;
mod lsp;
mod patch;
mod read;
mod treesitter;
mod webfetch;
mod write;
