//! WebFetch tool — fetch web content.

use crate::{ExecutionContext, PermissionLevel, Tool, ToolError};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WebFetchInput {
    /// URL to fetch.
    pub url: String,
    /// Timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WebFetchOutput {
    pub url: String,
    pub status: u16,
    pub content: String,
    pub content_type: Option<String>,
}

pub struct WebFetchTool;

fn default_timeout() -> u64 {
    30
}

#[async_trait]
impl Tool for WebFetchTool {
    type Input = WebFetchInput;
    type Output = WebFetchOutput;

    const NAME: &'static str = "webfetch";
    const DESCRIPTION: &'static str = "Fetch content from a URL";
    const PERMISSION: PermissionLevel = PermissionLevel::Ask;

    async fn execute(
        &self,
        input: Self::Input,
        _ctx: &ExecutionContext,
    ) -> Result<Self::Output, ToolError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(input.timeout))
            .build()
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let response = client
            .get(&input.url)
            .send()
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let content = response
            .text()
            .await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;

        Ok(WebFetchOutput {
            url: input.url,
            status,
            content,
            content_type,
        })
    }
}
