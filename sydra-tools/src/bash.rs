//! Bash tool — execute shell commands.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::AsyncBufReadExt;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BashInput {
    /// Command to execute.
    pub command: String,
    /// Working directory (relative to sandbox working dir).
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// Timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BashOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

pub struct BashTool;

fn default_timeout() -> u64 {
    30
}

#[async_trait]
impl Tool for BashTool {
    type Input = BashInput;
    type Output = BashOutput;

    const NAME: &'static str = "bash";
    const DESCRIPTION: &'static str = "Execute a shell command";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;

    async fn execute(
        &self,
        input: Self::Input,
        ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let cwd = if let Some(cwd) = input.cwd {
            ctx.working_dir.join(cwd)
        } else {
            ctx.working_dir.clone()
        };

        let mut cmd = tokio::process::Command::new("sh");
        cmd.arg("-c").arg(&input.command);
        cmd.current_dir(&cwd);

        let mut child = cmd
            .spawn()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let stdout_reader = tokio::io::BufReader::new(child.stdout.take().unwrap());
        let stderr_reader = tokio::io::BufReader::new(child.stderr.take().unwrap());
        let mut stdout_lines = stdout_reader.lines();
        let mut stderr_lines = stderr_reader.lines();

        let mut stdout_str = String::new();
        let mut stderr_str = String::new();

        loop {
            let stdout_result = stdout_lines.next_line().await;
            match stdout_result {
                Ok(Some(line)) => {
                    stdout_str.push_str(&line);
                    stdout_str.push('\n');
                }
                Ok(None) => break,
                Err(e) => return Err(ToolError::ExecutionFailed(e.to_string())),
            }
        }
        loop {
            let stderr_result = stderr_lines.next_line().await;
            match stderr_result {
                Ok(Some(line)) => {
                    stderr_str.push_str(&line);
                    stderr_str.push('\n');
                }
                Ok(None) => break,
                Err(e) => return Err(ToolError::ExecutionFailed(e.to_string())),
            }
        }

        let exit_code = child
            .wait()
            .await
            .map(|s| s.code().unwrap_or(-1))
            .unwrap_or(-1);

        Ok(BashOutput {
            stdout: stdout_str,
            stderr: stderr_str,
            exit_code,
        })
    }
}
