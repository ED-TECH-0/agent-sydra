//! LSP tool — Language Server Protocol integration.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LSPInput {
    /// Operation to perform.
    pub operation: LSP,
    /// File path.
    pub file: PathBuf,
    /// Optional parameters.
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub enum LSP {
    Initialize,
    Hover,
    GotoDefinition,
    Completion,
    Diagnostics,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LSPOutput {
    pub result: serde_json::Value,
}

pub struct LSPTool;

impl LSPTool {
    const NAME: &'static str = "lsp";
    const DESCRIPTION: &'static str = "Language Server Protocol operations";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[async_trait]
impl Tool for LSPTool {
    type Input = LSPInput;
    type Output = LSPOutput;

    const NAME: &'static str = "lsp";
    const DESCRIPTION: &'static str = "Language Server Protocol operations";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;

    async fn execute(
        &self,
        input: Self::Input,
        _ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        Ok(LSPOutput {
            result: serde_json::json!({ "tool": format!("{:?}", input.operation), "file": input.file }),
        })
    }
}
