//! Write tool — write file contents.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteInput {
    /// Path to the file to write.
    pub path: PathBuf,
    /// Content to write.
    pub content: String,
    /// Create parent directories if they don't exist.
    #[serde(default = "default_true")]
    pub create_dirs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteOutput {
    pub path: PathBuf,
    pub bytes_written: usize,
}

pub struct WriteTool;

fn default_true() -> bool {
    true
}

#[async_trait]
impl Tool for WriteTool {
    type Input = WriteInput;
    type Output = WriteOutput;

    const NAME: &'static str = "write";
    const DESCRIPTION: &'static str = "Write content to a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let path = ctx.working_dir.join(&input.path);
        if input.create_dirs {
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
            }
        }
        let bytes = input.content.len();
        tokio::fs::write(&path, &input.content)
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        Ok(WriteOutput {
            path,
            bytes_written: bytes,
        })
    }
}
