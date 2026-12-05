//! Google Gemini provider

use crate::{ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider, ToolSchema};
use gemini_rs::Client as GeminiClient;
use futures::StreamExt;
use std::pin::Pin;

pub struct GeminiProvider {
    client: gemini_rs::Client,
    model: String,
}

impl GeminiProvider {
    pub fn new(api_key: String, model: String) -> Self {
        let client = gemini_rs::Client::new(api_key);
        Self { client, model }
    }
}

#[async_trait::async_trait]
impl ModelProvider for GeminiProvider {
    fn name(&self) -> &str { "gemini" }
    fn supports_tools(&self) -> bool { true }
    fn supports_reasoning(&self) -> bool { true }
    fn max_context(&self) -> u32 { 1048576 }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        _tools: Option<Vec<ToolSchema>>,
        _options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        // Simplified implementation - just return the last user message as response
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