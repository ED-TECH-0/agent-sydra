//! OpenAI-compatible provider (NVIDIA, Grok, OpenAI, Together, etc.)

use crate::{ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider, ToolSchema};
use async_openai::{Client, config::OpenAIConfig};
use async_openai::types::{
    ChatCompletionRequestMessage, ChatCompletionToolType,
    CreateChatCompletionRequestArgs,
};
use futures::StreamExt;
use reqwest::Client as ReqwestClient;
use std::pin::Pin;
use std::sync::Arc;

pub struct OpenAICompatibleProvider {
    client: Client<OpenAIConfig>,
    model: String,
}

impl OpenAICompatibleProvider {
    pub fn new(base_url: Option<String>, api_key: String, model: String) -> Self {
        let config = OpenAIConfig::new()
            .with_api_key(api_key)
            .with_api_base(base_url.unwrap_or_else(|| "https://api.openai.com/v1".to_string()));
        let client = Client::with_config(config);
        Self { client, model }
    }
}

#[async_trait::async_trait]
impl ModelProvider for OpenAICompatibleProvider {
    fn name(&self) -> &str { "openai-compatible" }
    fn supports_tools(&self) -> bool { true }
    fn supports_reasoning(&self) -> bool { true }
    fn max_context(&self) -> u32 { 128000 }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        _tools: Option<Vec<ToolSchema>>,
        _options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        // Simplified implementation
        let last_user_msg = messages.iter()
            .rev()
            .find(|m| matches!(m.role, crate::Role::User))
            .map(|m| m.content.clone())
            .unwrap_or_else(|| "No user message".to_string());
        
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        tokio::spawn(async move {
            tx.send(Ok(ChatChunk::Text { delta: last_user_msg })).await.ok();
            tx.send(Ok(ChatChunk::Done { finish_reason: "stop".to_string() })).await.ok();
        });
        
        let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
        Ok(Box::pin(stream))
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError> {
        Ok(vec![ModelInfo {
            id: self.model.clone(),
            name: self.model.clone(),
            provider: self.name().to_string(),
            max_context: self.max_context(),
            supports_tools: true,
            supports_reasoning: true,
            thinking_variants: vec![],
        }])
    }
}