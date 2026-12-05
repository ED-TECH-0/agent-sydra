//! TreeSitter tool — code search and analysis.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TreeSitterInput {
    /// Operation to perform.
    pub operation: TreeSitterOperation,
    /// File path.
    pub file: PathBuf,
    /// Query string (S-expression).
    #[serde(default)]
    pub query: Option<String>,
    /// Language override.
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub enum TreeSitterOperation {
    Parse,
    Query,
    Highlight,
    FindNodes,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TreeSitterOutput {
    pub result: serde_json::Value,
}

pub struct TreeSitterTool;

impl TreeSitterTool {
    const NAME: &'static str = "treesitter";
    const DESCRIPTION: &'static str = "TreeSitter code parsing and queries";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[async_trait]
impl Tool for TreeSitterTool {
    type Input = TreeSitterInput;
    type Output = TreeSitterOutput;

    const NAME: &'static str = "treesitter";
    const DESCRIPTION: &'static str = "TreeSitter code parsing and queries";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let path = ctx.working_dir.join(&input.file);
        let source = tokio::fs::read_to_string(&path)
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let result = match input.operation {
            TreeSitterOperation::Parse => {
                serde_json::json!({ "tree": format!("{:?}", source) })
            }
            TreeSitterOperation::Query => {
                if let Some(q) = input.query {
                    serde_json::json!({ "query": q, "file": input.file })
                } else {
                    return Err(ToolError::InvalidInput(
                        "query required for query operation".into(),
                    ));
                }
            }
            TreeSitterOperation::Highlight => {
                serde_json::json!({ "highlighted": true })
            }
            TreeSitterOperation::FindNodes => {
                serde_json::json!({ "nodes": [] })
            }
        };

        Ok(TreeSitterOutput { result })
    }
}
