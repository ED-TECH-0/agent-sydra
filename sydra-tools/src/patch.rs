//! Patch tool — apply unified diff (Code Mode tool)

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use similar::{Algorithm, ChangeTag, TextDiff};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PatchInput {
    /// Path to the file to patch
    pub path: std::path::PathBuf,
    /// Unified diff to apply
    pub diff: String,
    /// Verify before applying
    #[serde(default = "default_true")]
    pub verify: bool,
}

fn default_true() -> bool { true }

impl ToolInput for PatchInput {
    const NAME: &'static str = "patch";
    const DESCRIPTION: &'static str = "Apply a unified diff to a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PatchOutput {
    pub path: std::path::PathBuf,
    pub applied: bool,
    pub hunks_applied: usize,
    pub hunks_failed: usize,
    pub result: Option<String>,
}

pub struct PatchTool;

#[async_trait]
impl Tool for PatchTool {
    type Input = PatchInput;
    type Output = PatchOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let path: std::path::PathBuf = ctx.sandbox.canonicalize(&input.path).await?;
        
        let original = tokio::fs::read_to_string(&path).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let diff = &input.diff;
        let mut result = original.clone();
        let mut hunks_applied = 0;
        let mut hunks_failed = 0;
        
        // Parse unified diff and apply
        for hunk in parse_unified_diff(diff) {
            let lines: Vec<&str> = result.lines().collect();
            let start = hunk.old_start.saturating_sub(1);
            let end = start + hunk.old_len;
            
            if start <= lines.len() && end <= lines.len() {
                let mut new_lines = lines[..start].to_vec();
                new_lines.extend(hunk.new_lines.iter().map(|s| s.as_str()));
                new_lines.extend(&lines[end..]);
                result = new_lines.join("\n");
                hunks_applied += 1;
            } else {
                hunks_failed += 1;
            }
        }
        
        let applied = hunks_failed == 0;
        if applied {
            tokio::fs::write(&path, &result).await
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        }
        
        Ok(PatchOutput {
            path,
            applied,
            hunks_applied,
            hunks_failed,
            result: if applied { Some(result) } else { None },
        })
    }
}

#[derive(Debug, Clone)]
struct Hunk {
    old_start: usize,
    old_len: usize,
    new_start: usize,
    new_len: usize,
    new_lines: Vec<String>,
}

fn parse_unified_diff(diff: &str) -> Vec<Hunk> {
    let mut hunks = Vec::new();
    let mut lines = diff.lines().peekable();
    
    while let Some(line) = lines.next() {
        if line.starts_with("@@") {
            // Parse hunk header: @@ -old_start,old_len +new_start,new_len @@
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let old_range = parts[1].trim_start_matches('-');
                let new_range = parts[2].trim_start_matches('+');
                
                let old_parts: Vec<&str> = old_range.split(',').collect();
                let new_parts: Vec<&str> = new_range.split(',').collect();
                
                let old_start = old_parts[0].parse().unwrap_or(1);
                let old_len = old_parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                let new_start = new_parts[0].parse().unwrap_or(1);
                let new_len = new_parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                
                let mut new_lines = Vec::new();
                while let Some(line) = lines.peek() {
                    if line.starts_with("@@") || line.starts_with("---") || line.starts_with("+++") {
                        break;
                    }
                    let line = lines.next().unwrap();
                    if line.starts_with('+') {
                        new_lines.push(line[1..].to_string());
                    } else if line.starts_with(' ') {
                        new_lines.push(line[1..].to_string());
                    } else if line.starts_with('-') {
                        // deletion, skip
                    }
                }
                
                hunks.push(Hunk { old_start, old_len, new_start, new_len, new_lines });
            }
        }
    }
    
    hunks
}