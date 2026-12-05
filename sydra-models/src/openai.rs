//! OpenAI-compatible provider (NVIDIA, Grok, OpenAI, Together, etc.)

use crate::{
    ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider,
    ToolSchema,
};
use async_trait::async_trait;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::info;

#[derive(Clone)]
pub struct OpenAICompatibleProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAICompatibleProvider {
    pub fn new(
        base_url: Option<String>,
        api_key: String,
        model: String,
    ) -> Result<Self, ModelError> {
        let base_url = base_url.unwrap_or_else(|| "https://api.openai.com/v1".to_string());
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|e| ModelError::Api(e.to_string()))?;

        Ok(Self {
            client,
            base_url,
            api_key,
            model,
        })
    }
}

#[async_trait]
impl ModelProvider for OpenAICompatibleProvider {
    fn name(&self) -> &str {
        "OpenAICompatible"
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn supports_reasoning(&self) -> bool {
        true
    }

    fn max_context(&self) -> u32 {
        128_000
    }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<ToolSchema>>,
        options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        info!(
            "chatting with OpenAI-compatible provider: {} messages",
            messages.len()
        );

        let mut request = serde_json::json!({
            "model": self.model,
            "messages": messages.iter().map(|m| serde_json::json!({
                "role": m.role,
                "content": m.content
            })).collect::<Vec<_>>(),
            "temperature": options.temperature.unwrap_or(0.7),
            "stream": options.stream,
        });

        if let Some(max_tokens) = options.max_tokens {
            request["max_tokens"] = serde_json::json!(max_tokens);
        }

        if let Some(tools) = tools {
            if !tools.is_empty() {
                request["tools"] = serde_json::json!(
                    tools
                        .iter()
                        .map(|t| serde_json::json!({
                            "type": "function",
                            "function": {
                                "name": t.name,
                                "description": t.description,
                                "parameters": t.parameters
                            }
                        }))
                        .collect::<Vec<_>>()
                );
            }
        }

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&request)
            .send()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(ModelError::Api(format!("{}: {}", status, text)));
        }

        if options.stream {
            let stream = response.bytes_stream().map(|result| {
                result
                    .map_err(|e| ModelError::Stream(e.to_string()))
                    .and_then(|bytes| {
                        let text = String::from_utf8_lossy(&bytes);
                        if text.starts_with("data: ") {
                            let payload = &text[6..];
                            if payload.trim() == "[DONE]" {
                                Ok(ChatChunk::Done {
                                    finish_reason: "stop".into(),
                                })
                            } else {
                                serde_json::from_str::<ChatChunk>(payload)
                                    .map_err(|e| ModelError::Stream(e.to_string()))
                            }
                        } else {
                            Ok(ChatChunk::Text {
                                delta: text.to_string(),
                            })
                        }
                    })
            });
            Ok(Box::pin(stream))
        } else {
            let value: serde_json::Value = response
                .json()
                .await
                .map_err(|e| ModelError::Api(e.to_string()))?;
            let content = value
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string();

            let stream =
                futures::stream::once(async move { Ok(ChatChunk::Text { delta: content }) });
            Ok(Box::pin(stream))
        }
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError> {
        let response = self
            .client
            .get(format!("{}/models", self.base_url))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let models = value
            .get("data")
            .and_then(|d| d.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        m.get("id").and_then(|id| id.as_str()).map(|id| ModelInfo {
                            id: id.to_string(),
                            name: id.to_string(),
                            context_length: m
                                .get("context_length")
                                .and_then(|c| c.as_u64())
                                .unwrap_or(4096) as u32,
                            supports_tools: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}
