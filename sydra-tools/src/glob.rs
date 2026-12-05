//! Glob tool — find files by glob pattern.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use glob::glob;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobInput {
    /// Glob pattern (e.g., "**/*.rs").
    pub pattern: String,
    /// Root directory to search from.
    pub root: PathBuf,
    /// Max results.
    #[serde(default = "default_max")]
    pub max_results: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobOutput {
    pub files: Vec<PathBuf>,
    pub total: usize,
    pub truncated: bool,
}

pub struct GlobTool;

fn default_max() -> usize {
    1000
}

#[async_trait]
impl Tool for GlobTool {
    type Input = GlobInput;
    type Output = GlobOutput;

    const NAME: &'static str = "glob";
    const DESCRIPTION: &'static str = "Find files matching a glob pattern";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let root = ctx.working_dir.join(&input.root);
        let mut files = Vec::new();
        let pattern_str = root.join(&input.pattern).to_string_lossy().to_string();

        for entry in glob(&pattern_str).map_err(|e| ToolError::ExecutionFailed(e.to_string()))? {
            if let Ok(path) = entry {
                files.push(path);
                if files.len() >= input.max_results {
                    break;
                }
            }
        }

        Ok(GlobOutput {
            total: files.len(),
            truncated: files.len() >= input.max_results,
            files,
        })
    }
}
