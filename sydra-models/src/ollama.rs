//! Ollama provider

use crate::{ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider, ToolSchema};
use ollama_rs::Ollama;
use std::pin::Pin;
use url::Url;

pub struct OllamaProvider {
    client: Ollama,
    model: String,
}

impl OllamaProvider {
    pub fn new(base_url: Option<String>, model: String) -> Self {
        let client = if let Some(url) = base_url {
            let url = url.parse::<Url>().expect("Invalid URL");
            Ollama::from_url(url)
        } else {
            Ollama::default()
        };
        Self { client, model }
    }
}

#[async_trait::async_trait]
impl ModelProvider for OllamaProvider {
    fn name(&self) -> &str { "ollama" }
    fn supports_tools(&self) -> bool { false }
    fn supports_reasoning(&self) -> bool { false }
    fn max_context(&self) -> u32 { 8192 }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        _tools: Option<Vec<ToolSchema>>,
        _options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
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
        self.client.list_local_models().await
            .map_err(|e| ModelError::Api(e.to_string()))
            .map(|models| models.into_iter().map(|m| ModelInfo {
                id: m.name.clone(),
                name: m.name,
                provider: self.name().to_string(),
                max_context: self.max_context(),
                supports_tools: false,
                supports_reasoning: false,
                thinking_variants: vec![],
            }).collect())
    }
}