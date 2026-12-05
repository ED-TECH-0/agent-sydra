//! WebFetch tool — fetch web content

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use reqwest::Client;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WebFetchInput {
    /// URL to fetch
    pub url: String,
    /// Timeout in seconds
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    /// Custom headers
    #[serde(default)]
    pub headers: std::collections::HashMap<String, String>,
    /// Max response size (bytes)
    #[serde(default = "default_max_size")]
    pub max_size: usize,
}

fn default_timeout() -> u64 { 30 }
fn default_max_size() -> usize { 1024 * 1024 } // 1MB

impl ToolInput for WebFetchInput {
    const NAME: &'static str = "webfetch";
    const DESCRIPTION: &'static str = "Fetch content from a URL";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WebFetchOutput {
    pub url: String,
    pub status: u16,
    pub content: String,
    pub content_type: Option<String>,
    pub size: usize,
}

pub struct WebFetchTool;

#[async_trait]
impl Tool for WebFetchTool {
    type Input = WebFetchInput;
    type Output = WebFetchOutput;

    async fn execute(&self, input: Self::Input, _ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(input.timeout))
            .build()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let mut request = client.get(&input.url);
        for (k, v) in input.headers {
            request = request.header(k, v);
        }
        
        let response = request.send().await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let status = response.status().as_u16();
        let content_type = response.headers().get("content-type").and_then(|v| v.to_str().ok()).map(String::from);
        
        let bytes = response.bytes().await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        if bytes.len() > input.max_size {
            return Err(ToolError::ExecutionFailed("response too large".into()));
        }
        
        let content = String::from_utf8_lossy(&bytes).to_string();
        
        Ok(WebFetchOutput {
            url: input.url,
            status,
            content,
            content_type,
            size: bytes.len(),
        })
    }
}