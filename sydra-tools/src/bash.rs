//! Bash tool — execute shell commands

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BashInput {
    /// Command to execute
    pub command: String,
    /// Working directory (relative to sandbox working dir)
    #[serde(default)]
    pub cwd: Option<std::path::PathBuf>,
    /// Timeout in seconds
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    /// Environment variables
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
}

fn default_timeout() -> u64 { 30 }

impl ToolInput for BashInput {
    const NAME: &'static str = "bash";
    const DESCRIPTION: &'static str = "Execute a shell command";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BashOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub timed_out: bool,
}

pub struct BashTool;

#[async_trait]
impl Tool for BashTool {
    type Input = BashInput;
    type Output = BashOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let cwd = if let Some(cwd) = input.cwd {
            ctx.sandbox.canonicalize(&cwd).await?
        } else {
            ctx.sandbox.working_dir()
        };
        
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(&input.command);
        cmd.current_dir(&cwd);
        for (k, v) in input.env {
            cmd.env(k, v);
        }
        
        let mut child = cmd.spawn()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut stdout = String::new();
        let mut stderr = String::new();
        
        let mut line = String::new();
        let timeout = Duration::from_secs(input.timeout);
        let start = std::time::Instant::now();
        
        loop {
            if start.elapsed() > timeout {
                let _ = child.kill().await;
                return Ok(BashOutput {
                    stdout,
                    stderr,
                    exit_code: -1,
                    timed_out: true,
                });
            }
            
            match reader.read_line(&mut line).await {
                Ok(0) => break, // EOF
                Ok(_) => {
                    stdout.push_str(&line);
                    line.clear();
                }
                Err(e) => {
                    stderr.push_str(&e.to_string());
                    break;
                }
            }
        }
        
        let exit_status = child.wait().await.map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        let exit_code = exit_status.code().unwrap_or(-1);
        
        Ok(BashOutput { stdout, stderr, exit_code, timed_out: false })
    }
}