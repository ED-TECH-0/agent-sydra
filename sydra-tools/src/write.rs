//! Write tool — write file contents

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteInput {
    /// Path to the file to write
    pub path: PathBuf,
    /// Content to write
    pub content: String,
    /// Create parent directories if they don't exist
    #[serde(default = "default_true")]
    pub create_dirs: bool,
}

fn default_true() -> bool { true }

impl ToolInput for WriteInput {
    const NAME: &'static str = "write";
    const DESCRIPTION: &'static str = "Write content to a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteOutput {
    pub path: PathBuf,
    pub bytes_written: usize,
}

pub struct WriteTool;

#[async_trait]
impl Tool for WriteTool {
    type Input = WriteInput;
    type Output = WriteOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let path = ctx.sandbox.canonicalize(&input.path).await?;
        
        if input.create_dirs {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            }
        }
        
        let bytes = input.content.len();
        fs::write(&path, &input.content).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        Ok(WriteOutput { path, bytes_written: bytes })
    }
}