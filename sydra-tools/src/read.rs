//! Read tool — read file contents.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::AsyncBufReadExt;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadInput {
    /// Path to the file to read.
    pub path: PathBuf,
    /// Optional offset (line number).
    #[serde(default)]
    pub offset: Option<usize>,
    /// Optional limit (number of lines).
    #[serde(default)]
    pub limit: Option<usize>,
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

    const NAME: &'static str = "read";
    const DESCRIPTION: &'static str = "Read the contents of a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let path = ctx.working_dir.join(&input.path);
        let file = tokio::fs::File::open(&path)
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let reader = tokio::io::BufReader::new(file);
        let mut lines = reader.lines();
        let mut content = String::new();
        let mut count = 0;
        let mut start = 0;
        let mut end = usize::MAX;

        if let Some(offset) = input.offset {
            start = offset;
        }
        if let Some(limit) = input.limit {
            end = start + limit;
        }

        while let Some(line) = lines
            .next_line()
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?
        {
            if count >= start && count < end {
                if !content.is_empty() {
                    content.push('\n');
                }
                content.push_str(&line);
            }
            if count >= end {
                break;
            }
            count += 1;
        }

        Ok(ReadOutput {
            content,
            path,
            lines: count,
        })
    }
}
