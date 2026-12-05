//! Read tool — read file contents

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadInput {
    /// Path to the file to read
    pub path: PathBuf,
    /// Optional offset (line number)
    #[serde(default)]
    pub offset: Option<usize>,
    /// Optional limit (number of lines)
    #[serde(default)]
    pub limit: Option<usize>,
}

impl ToolInput for ReadInput {
    const NAME: &'static str = "read";
    const DESCRIPTION: &'static str = "Read the contents of a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadOutput {
    pub content: String,
    pub path: PathBuf,
    pub lines: usize,
}

pub struct ReadTool;

#[async_trait]
impl Tool for ReadTool {
    type Input = ReadInput;
    type Output = ReadOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let path = ctx.sandbox.canonicalize(&input.path).await?;
        
        let content = fs::read_to_string(&path).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let lines = content.lines().count();
        let content = if let (Some(offset), Some(limit)) = (input.offset, input.limit) {
            content.lines().skip(offset).take(limit).collect::<Vec<_>>().join("\n")
        } else if let Some(offset) = input.offset {
            content.lines().skip(offset).collect::<Vec<_>>().join("\n")
        } else if let Some(limit) = input.limit {
            content.lines().take(limit).collect::<Vec<_>>().join("\n")
        } else {
            content
        };

        Ok(ReadOutput { content, path, lines })
    }
}