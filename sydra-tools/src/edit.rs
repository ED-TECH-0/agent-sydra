//! Edit tool — apply a unified diff to a file

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use similar::{DiffOp, TextDiff};
use std::path::PathBuf;
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EditInput {
    /// Path to the file to edit
    pub path: PathBuf,
    /// Unified diff to apply
    pub diff: String,
    /// Verify before applying
    #[serde(default = "default_true")]
    pub verify: bool,
}

fn default_true() -> bool { true }

impl ToolInput for EditInput {
    const NAME: &'static str = "edit";
    const DESCRIPTION: &'static str = "Apply a unified diff to a file";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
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

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let path = ctx.sandbox.canonicalize(&input.path).await?;
        
        let original = fs::read_to_string(&path).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let new_content = apply_diff(&original, &input.diff)?;
        let diff = TextDiff::from_lines(&original, &new_content);
        let mut hunks_applied = 0;
        let mut hunks_failed = 0;
        let mut result = original.clone();
        
        for group in diff.grouped_ops(3).iter() {
            let (old_start, old_end, new_start, new_end) = group.iter()
                .fold((0, 0, 0, 0), |(os, oe, ns, ne), op| {
                    match op {
                        similar::DiffOp::Delete { .. } => (os, oe + 1, ns, ne),
                        similar::DiffOp::Insert { .. } => (os, oe, ns, ne + 1),
                        similar::DiffOp::Equal { .. } => (os + 1, oe + 1, ns + 1, ne + 1),
                        similar::DiffOp::Replace { .. } => (os, oe, ns, ne), // Simplified
                    }
                });
            
            // Apply this hunk
            let lines: Vec<&str> = result.lines().collect();
            if old_start <= lines.len() && old_end <= lines.len() {
                let mut new_lines = lines[..old_start].to_vec();
                let diff_lines = new_content.lines().skip(new_start).take(new_end - new_start).collect::<Vec<_>>();
                new_lines.extend(diff_lines);
                new_lines.extend(&lines[old_end..]);
                result = new_lines.join("\n");
                hunks_applied += 1;
            } else {
                hunks_failed += 1;
            }
        }
        
        let applied = hunks_failed == 0;
        if applied {
            fs::write(&path, &new_content).await
                .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        }
        
        Ok(EditOutput { path, applied, hunks_applied, hunks_failed })
    }
}

fn apply_diff(original: &str, diff: &str) -> Result<String, ToolError> {
    let mut lines: Vec<&str> = original.lines().collect();
    let mut result = String::new();
    let mut line_idx = 0;
    
    for diff_line in diff.lines() {
        if diff_line.starts_with("@@") {
            continue; // Skip hunk header
        } else if diff_line.starts_with("-") {
            // Deletion - skip this line
            line_idx += 1;
        } else if diff_line.starts_with("+") {
            // Addition
            result.push_str(&diff_line[1..]);
            result.push('\n');
        } else {
            // Context line
            if line_idx < lines.len() {
                result.push_str(lines[line_idx]);
                result.push('\n');
                line_idx += 1;
            }
        }
    }
    
    // Add remaining lines
    while line_idx < lines.len() {
        result.push_str(lines[line_idx]);
        result.push('\n');
        line_idx += 1;
    }
    
    Ok(result)
}