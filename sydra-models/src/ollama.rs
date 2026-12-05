//! Ollama provider

use crate::{
    ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider,
    ToolSchema,
};
use async_trait::async_trait;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::info;

#[derive(Clone)]
pub struct OllamaProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
}

impl OllamaProvider {
    pub fn new(base_url: Option<String>, model: String) -> Result<Self, ModelError> {
        let base_url = base_url.unwrap_or_else(|| "http://localhost:11434".to_string());
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .map_err(|e| ModelError::Api(e.to_string()))?;

        Ok(Self {
            client,
            base_url,
            model,
        })
    }
}

#[async_trait]
impl ModelProvider for OllamaProvider {
    fn name(&self) -> &str {
        "Ollama"
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn supports_reasoning(&self) -> bool {
        false
    }

    fn max_context(&self) -> u32 {
        32_000
    }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<ToolSchema>>,
        options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        info!("chatting with Ollama provider: {} messages", messages.len());

        let request = serde_json::json!({
            "model": self.model,
            "messages": messages.iter().map(|m| serde_json::json!({
                "role": m.role,
                "content": m.content
            })).collect::<Vec<_>>(),
            "stream": options.stream,
            "options": {
                "temperature": options.temperature.unwrap_or(0.7),
                "num_predict": options.max_tokens,
            },
            "tools": tools.map(|t| t.into_iter().map(|t| serde_json::json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters
                }
            })).collect::<Vec<_>>())
        });

        let response = self
            .client
            .post(format!("{}/api/chat", self.base_url))
            .json(&request)
            .send()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(ModelError::Api(format!("{}: {}", status, text)));
        }

        let stream = response.bytes_stream().map(|result| {
            result
                .map_err(|e| ModelError::Stream(e.to_string()))
                .and_then(|bytes| {
                    let text = String::from_utf8_lossy(&bytes);
                    if text.trim().is_empty() {
                        return Ok(ChatChunk::Text {
                            delta: String::new(),
                        });
                    }
                    serde_json::from_str::<serde_json::Value>(&text)
                        .map(|v| {
                            if let Some(done) = v.get("done").and_then(|d| d.as_bool()) {
                                if done {
                                    return ChatChunk::Done {
                                        finish_reason: "stop".into(),
                                    };
                                }
                            }
                            let message = v.get("message").and_then(|m| m.as_object());
                            if let Some(msg) = message {
                                if let Some(content) = msg.get("content").and_then(|c| c.as_str()) {
                                    if !content.is_empty() {
                                        return ChatChunk::Text {
                                            delta: content.to_string(),
                                        };
                                    }
                                }
                                if let Some(tool_calls) =
                                    msg.get("tool_calls").and_then(|t| t.as_array())
                                {
                                    for tc in tool_calls {
                                        if let Some(function) =
                                            tc.get("function").and_then(|f| f.as_object())
                                        {
                                            if let Some(name) =
                                                function.get("name").and_then(|n| n.as_str())
                                            {
                                                if let Some(args) = function.get("arguments") {
                                                    return ChatChunk::ToolCall {
                                                        id: tc
                                                            .get("id")
                                                            .and_then(|i| i.as_str())
                                                            .unwrap_or("")
                                                            .to_string(),
                                                        name: name.to_string(),
                                                        args: args.clone(),
                                                    };
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            ChatChunk::Text {
                                delta: String::new(),
                            }
                        })
                        .map_err(|e| ModelError::Stream(e.to_string()))
                })
        });

        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError> {
        let response = self
            .client
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let models = value
            .get("models")
            .and_then(|d| d.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        m.get("name")
                            .and_then(|id| id.as_str())
                            .map(|id| ModelInfo {
                                id: id.to_string(),
                                name: id.to_string(),
                                context_length: m
                                    .get("context_length")
                                    .and_then(|c| c.as_u64())
                                    .unwrap_or(4096)
                                    as u32,
                                supports_tools: true,
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}
