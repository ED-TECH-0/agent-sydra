//! Task tool — spawn subagent for parallel work

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sydra_agents::{SubagentPool, SubagentLaunchRequest, SubagentHandle};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TaskInput {
    /// Goal for the subagent
    pub goal: String,
    /// Additional context
    #[serde(default)]
    pub context: Option<String>,
    /// Role
    #[serde(default = "default_role")]
    pub role: String,
    /// Model to use
    #[serde(default)]
    pub model: Option<String>,
    /// Provider to use
    #[serde(default)]
    pub provider: Option<String>,
    /// Allowed toolsets
    #[serde(default)]
    pub allowed_toolsets: Option<Vec<String>>,
    /// Blocked tools
    #[serde(default)]
    pub blocked_tools: Vec<String>,
    /// Working directory
    #[serde(default)]
    pub working_directory: Option<std::path::PathBuf>,
    /// Timeout in seconds
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

fn default_role() -> String { "leaf".to_string() }
fn default_timeout() -> u64 { 300 }

impl ToolInput for TaskInput {
    const NAME: &'static str = "task";
    const DESCRIPTION: &'static str = "Spawn a subagent for parallel work";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TaskOutput {
    pub subagent_id: String,
    pub state: String,
    pub summary: Option<String>,
    pub error: Option<String>,
}

pub struct TaskTool {
    pool: Arc<SubagentPool>,
}

impl TaskTool {
    pub fn new(pool: Arc<SubagentPool>) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl Tool for TaskTool {
    type Input = TaskInput;
    type Output = TaskOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let cwd = if let Some(cwd) = input.working_directory {
            ctx.sandbox.canonicalize(&cwd).await?
        } else {
            ctx.sandbox.working_dir()
        };
        
        let request = SubagentLaunchRequest {
            goal: input.goal,
            context: input.context,
            role: input.role,
            model: input.model,
            provider: input.provider,
            allowed_toolsets: input.allowed_toolsets,
            blocked_tools: input.blocked_tools,
            working_directory: Some(cwd.to_string_lossy().to_string()),
            parent_session_id: None,
            correlation_id: None,
            metadata: std::collections::HashMap::new(),
            timeout: Some(std::time::Duration::from_secs(input.timeout)),
        };
        
        let handle = self.pool.launch(request).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let result = self.pool.wait(handle).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        Ok(TaskOutput {
            subagent_id: result.handle.id,
            state: format!("{:?}", result.state),
            summary: result.summary,
            error: result.error,
        })
    }
}