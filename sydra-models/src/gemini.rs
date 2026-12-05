//! Google Gemini provider

use crate::{
    ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider,
    ToolSchema,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Clone)]
pub struct GeminiProvider {
    client: reqwest::Client,
    api_key: String,
    model: String,
}

impl GeminiProvider {
    pub fn new(api_key: String, model: String) -> Result<Self, ModelError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|e| ModelError::Api(e.to_string()))?;

        Ok(Self {
            client,
            api_key,
            model,
        })
    }
}

#[async_trait]
impl ModelProvider for GeminiProvider {
    fn name(&self) -> &str {
        "Gemini"
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn supports_reasoning(&self) -> bool {
        true
    }

    fn max_context(&self) -> u32 {
        2_000_000
    }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<ToolSchema>>,
        options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        info!("chatting with Gemini provider: {} messages", messages.len());

        let gemini_messages: Vec<serde_json::Value> = messages
            .into_iter()
            .map(|m| {
                let role = match m.role.as_str() {
                    "user" => "user",
                    "assistant" => "model",
                    _ => "user",
                };
                serde_json::json!({
                    "role": role,
                    "parts": [{"text": m.content}]
                })
            })
            .collect();

        let mut request = serde_json::json!({
            "contents": gemini_messages,
            "generationConfig": {
                "temperature": options.temperature.unwrap_or(0.7),
                "maxOutputTokens": options.max_tokens,
            }
        });

        if let Some(tools) = tools {
            if !tools.is_empty() {
                request["tools"] = serde_json::json!([{
                    "functionDeclarations": tools.iter().map(|t| serde_json::json!({
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters
                    })).collect::<Vec<_>>()
                }]);
            }
        }

        let response = self
            .client
            .post(&format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
                self.model, self.api_key
            ))
            .json(&request)
            .send()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(ModelError::Api(format!("{}: {}", status, text)));
        }

        let value: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ModelError::Api(e.to_string()))?;

        let content = value
            .get("candidates")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.get(0))
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();

        let stream = futures::stream::once(async move { Ok(ChatChunk::Text { delta: content }) });
        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError> {
        let response = self
            .client
            .get(&format!(
                "https://generativelanguage.googleapis.com/v1beta/models?key={}",
                self.api_key
            ))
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
                                    .get("input_token_limit")
                                    .and_then(|c| c.as_u64())
                                    .unwrap_or(30720)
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
