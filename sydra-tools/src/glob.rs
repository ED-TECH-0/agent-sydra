//! Glob tool — find files by glob pattern

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use glob::glob;
use ignore::WalkBuilder;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobInput {
    /// Glob pattern (e.g., "**/*.rs")
    pub pattern: String,
    /// Root directory to search from
    pub root: std::path::PathBuf,
    /// Max results
    #[serde(default = "default_max")]
    pub max_results: usize,
}

fn default_max() -> usize { 1000 }

impl ToolInput for GlobInput {
    const NAME: &'static str = "glob";
    const DESCRIPTION: &'static str = "Find files matching a glob pattern";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobOutput {
    pub files: Vec<std::path::PathBuf>,
    pub total: usize,
    pub truncated: bool,
}

pub struct GlobTool;

#[async_trait]
impl Tool for GlobTool {
    type Input = GlobInput;
    type Output = GlobOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let root = ctx.sandbox.canonicalize(&input.root).await?;
        
        let mut files = Vec::new();
        let walker = WalkBuilder::new(&root)
            .follow_links(false)
            .git_ignore(true)
            .hidden(false)
            .build();
        
        let pattern = input.pattern.clone();
        
        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };
            
            let path = entry.path();
            let rel_path = path.strip_prefix(&root).unwrap_or(path);
            let rel_str = rel_path.to_string_lossy();
            
            if glob_match(&pattern, &rel_str) {
                files.push(path.to_path_buf());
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

fn glob_match(pattern: &str, path: &str) -> bool {
    // Simple glob matching - in production use glob crate
    let regex = pattern
        .replace(".", r"\.")
        .replace("*", ".*")
        .replace("?", ".");
    let regex = format!("^{}$", regex);
    regex::Regex::new(&regex).map(|r| r.is_match(path)).unwrap_or(false)
}