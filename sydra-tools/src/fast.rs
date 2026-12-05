//! Fast response tool — quick, low-latency tool execution for simple operations.
//! Designed for fast work: simple reads, writes, and checks without full planning overhead.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Fast tool input — minimal fields for quick execution.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FastToolInput {
    /// Operation type: "read", "write", "check", "list"
    pub operation: String,
    /// Target path.
    pub path: PathBuf,
    /// Content for write operations.
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FastToolOutput {
    pub operation: String,
    pub path: PathBuf,
    pub success: bool,
    pub content: Option<String>,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

pub struct FastTool;

impl FastTool {
    pub const NAME: &'static str = "fast";
    pub const DESCRIPTION: &'static str = "Fast response tool for quick operations";
    pub const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[async_trait]
impl Tool for FastTool {
    type Input = FastToolInput;
    type Output = FastToolOutput;

    const NAME: &'static str = "fast";
    const DESCRIPTION: &'static str = "Fast response tool for quick operations";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let start = std::time::Instant::now();
        let path = ctx.working_dir.join(&input.path);

        let result = match input.operation.as_str() {
            "read" => {
                let content = tokio::fs::read_to_string(&path)
                    .await
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                FastToolOutput {
                    operation: "read".to_string(),
                    path: input.path,
                    success: true,
                    content: Some(content),
                    error: None,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                }
            }
            "write" => {
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                }
                tokio::fs::write(&path, &input.content)
                    .await
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                FastToolOutput {
                    operation: "write".to_string(),
                    path: input.path,
                    success: true,
                    content: None,
                    error: None,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                }
            }
            "check" => {
                let exists = tokio::fs::try_exists(&path)
                    .await
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                FastToolOutput {
                    operation: "check".to_string(),
                    path: input.path,
                    success: true,
                    content: Some(if exists {
                        "exists".to_string()
                    } else {
                        "missing".to_string()
                    }),
                    error: None,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                }
            }
            "list" => {
                let mut entries = Vec::new();
                if path.is_dir() {
                    let mut read_dir = tokio::fs::read_dir(&path)
                        .await
                        .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                    while let Some(entry) = read_dir
                        .next_entry()
                        .await
                        .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?
                    {
                        entries.push(entry.file_name().to_string_lossy().to_string());
                    }
                }
                FastToolOutput {
                    operation: "list".to_string(),
                    path: input.path,
                    success: true,
                    content: Some(serde_json::to_string(&entries).unwrap()),
                    error: None,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                }
            }
            _ => FastToolOutput {
                operation: input.operation.clone(),
                path: input.path,
                success: false,
                content: None,
                error: Some(format!("unknown operation: {}", input.operation)),
                elapsed_ms: start.elapsed().as_millis() as u64,
            },
        };

        Ok(result)
    }
}
