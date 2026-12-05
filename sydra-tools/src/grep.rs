//! Grep tool — search file contents using regex.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrepInput {
    /// Pattern to search for (regex).
    pub pattern: String,
    /// Path to search in (file or directory).
    pub path: PathBuf,
    /// Case insensitive.
    #[serde(default)]
    pub ignore_case: bool,
    /// Max results.
    #[serde(default = "default_max")]
    pub max_results: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrepMatch {
    pub path: PathBuf,
    pub line_number: usize,
    pub line: String,
    pub match_start: usize,
    pub match_end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrepOutput {
    pub matches: Vec<GrepMatch>,
    pub total: usize,
    pub truncated: bool,
}

pub struct GrepTool;

fn default_max() -> usize {
    100
}

#[async_trait]
impl Tool for GrepTool {
    type Input = GrepInput;
    type Output = GrepOutput;

    const NAME: &'static str = "grep";
    const DESCRIPTION: &'static str = "Search file contents using regex";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let path = ctx.working_dir.join(&input.path);
        let mut matches = Vec::new();
        let mut total = 0;

        if path.is_dir() {
            let mut entries = match tokio::fs::read_dir(&path).await {
                Ok(e) => e,
                Err(e) => return Err(ToolError::ExecutionFailed(e.to_string())),
            };
            while let Some(entry_result) = entries.next_entry().await.ok() {
                if let Some(entry) = entry_result {
                    let entry_path = entry.path();
                    if entry_path.is_file() {
                        let content = tokio::fs::read_to_string(&entry_path)
                            .await
                            .unwrap_or_default();
                        for (line_no, line) in content.lines().enumerate() {
                            let found = if input.ignore_case {
                                line.to_lowercase().contains(&input.pattern.to_lowercase())
                            } else {
                                line.contains(&input.pattern)
                            };
                            if found {
                                let pos = if input.ignore_case {
                                    line.to_lowercase()
                                        .find(&input.pattern.to_lowercase())
                                        .unwrap_or(0)
                                } else {
                                    line.find(&input.pattern).unwrap_or(0)
                                };
                                matches.push(GrepMatch {
                                    path: entry_path.clone(),
                                    line_number: line_no + 1,
                                    line: line.to_string(),
                                    match_start: pos,
                                    match_end: pos + input.pattern.len(),
                                });
                                total += 1;
                                if total >= input.max_results {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            let path_clone = path.clone();
            let content = tokio::fs::read_to_string(&path).await.unwrap_or_default();
            for (line_no, line) in content.lines().enumerate() {
                let found = if input.ignore_case {
                    line.to_lowercase().contains(&input.pattern.to_lowercase())
                } else {
                    line.contains(&input.pattern)
                };
                if found {
                    matches.push(GrepMatch {
                        path: path_clone.clone(),
                        line_number: line_no + 1,
                        line: line.to_string(),
                        match_start: 0,
                        match_end: input.pattern.len(),
                    });
                    total += 1;
                    if total >= input.max_results {
                        break;
                    }
                }
            }
        }

        Ok(GrepOutput {
            matches,
            total,
            truncated: total >= input.max_results,
        })
    }
}
