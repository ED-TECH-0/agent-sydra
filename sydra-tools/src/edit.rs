//! Edit tool — apply a unified diff to a file.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EditInput {
    /// Path to the file to edit.
    pub path: PathBuf,
    /// Unified diff to apply.
    pub diff: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EditOutput {
    pub path: PathBuf,
    pub applied: bool,
    pub hunks_applied: usize,
    pub hunks_failed: usize,
}

pub struct EditTool;

#[async_trait]
impl Tool for EditTool {
    type Input = EditInput;
    type Output = EditOutput;

    const NAME: &'static str = "edit";
    const DESCRIPTION: &'static str = "Apply a unified diff to a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let path = ctx.working_dir.join(&input.path);
        let original = tokio::fs::read_to_string(&path)
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let mut result = original.clone();
        let mut hunks_applied = 0;
        let mut hunks_failed = 0;

        for line in input.diff.lines() {
            if line.starts_with('-') && !line.starts_with("---") {
                let content = &line[1..];
                if let Some(pos) = result.find(content) {
                    result = format!("{}{}", &result[..pos], &result[pos + content.len()..]);
                    hunks_applied += 1;
                } else {
                    hunks_failed += 1;
                }
            } else if line.starts_with('+') && !line.starts_with("+++") {
                let content = &line[1..];
                result.push_str(content);
                result.push('\n');
                hunks_applied += 1;
            }
        }

        let applied = hunks_failed == 0;
        if applied {
            tokio::fs::write(&path, &result)
                .await
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        }

        Ok(EditOutput {
            path,
            applied,
            hunks_applied,
            hunks_failed,
        })
    }
}
