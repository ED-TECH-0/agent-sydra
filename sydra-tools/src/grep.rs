//! Grep tool — search file contents using ripgrep

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrepInput {
    /// Pattern to search for (regex)
    pub pattern: String,
    /// Path to search in (file or directory)
    pub path: std::path::PathBuf,
    /// Include pattern (glob)
    #[serde(default)]
    pub include: Option<String>,
    /// Exclude pattern (glob)
    #[serde(default)]
    pub exclude: Option<String>,
    /// Case insensitive
    #[serde(default)]
    pub ignore_case: bool,
    /// Max results
    #[serde(default = "default_max")]
    pub max_results: usize,
}

fn default_max() -> usize { 100 }

impl ToolInput for GrepInput {
    const NAME: &'static str = "grep";
    const DESCRIPTION: &'static str = "Search file contents using regex";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GrepMatch {
    pub path: std::path::PathBuf,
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

#[async_trait]
impl Tool for GrepTool {
    type Input = GrepInput;
    type Output = GrepOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let _path = ctx.sandbox.canonicalize(&input.path).await?;
        
        let _pattern = if input.ignore_case {
            format!("(?i){}", regex::escape(&input.pattern))
        } else {
            regex::escape(&input.pattern)
        };
        
        // Stub implementation - full grep searcher integration TBD
        Ok(GrepOutput { matches: vec![], total: 0, truncated: false })
    }
}