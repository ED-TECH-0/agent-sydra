//! Sydra Models — Provider-agnostic LLM interface with streaming.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Streaming chat response chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChatChunk {
    Text {
        delta: String,
    },
    ToolCall {
        id: String,
        name: String,
        args: serde_json::Value,
    },
    ToolCallDelta {
        id: String,
        args_delta: String,
    },
    Reasoning {
        delta: String,
    },
    Usage {
        prompt_tokens: u32,
        completion_tokens: u32,
    },
    Done {
        finish_reason: String,
    },
}

/// Model provider trait — implement for each backend.
#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn name(&self) -> &str;
    fn supports_tools(&self) -> bool;
    fn supports_reasoning(&self) -> bool;
    fn max_context(&self) -> u32;

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        tools: Option<Vec<ToolSchema>>,
        options: ChatOptions,
    ) -> Result<ChatStream, ModelError>;

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError>;
}

/// Chat message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub name: Option<String>,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub tool_call_id: Option<String>,
}

/// Tool call from model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Tool schema for function calling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Chat options.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatOptions {
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub top_p: Option<f32>,
    pub stop: Option<Vec<String>>,
    pub stream: bool,
}

/// Chat stream.
pub type ChatStream =
    std::pin::Pin<Box<dyn futures::Stream<Item = Result<ChatChunk, ModelError>> + Send>>;

/// Model info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_length: u32,
    pub supports_tools: bool,
}

/// Provider kind.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ProviderKind {
    OpenAICompatible,
    Ollama,
    Gemini,
}

/// Model configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub provider: ProviderKind,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}

/// Model errors.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("API error: {0}")]
    Api(String),
    #[error("authentication failed")]
    Auth,
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("stream error: {0}")]
    Stream(String),
    #[error("timeout")]
    Timeout,
    #[error("rate limited")]
    RateLimited,
    #[error("model not found: {0}")]
    NotFound(String),
}

/// Factory function to create a provider from config.
pub fn create_provider(config: ModelConfig) -> Result<Box<dyn ModelProvider>, ModelError> {
    match config.provider {
        ProviderKind::OpenAICompatible => {
            let api_key = config.api_key.ok_or(ModelError::Auth)?;
            Ok(Box::new(openai::OpenAICompatibleProvider::new(
                config.base_url,
                api_key,
                config.model,
            )?))
        }
        ProviderKind::Ollama => Ok(Box::new(ollama::OllamaProvider::new(
            config.base_url,
            config.model,
        )?)),
        ProviderKind::Gemini => {
            let api_key = config.api_key.ok_or(ModelError::Auth)?;
            Ok(Box::new(gemini::GeminiProvider::new(
                api_key,
                config.model,
            )?))
        }
    }
}

pub mod gemini;
pub mod ollama;
pub mod openai;
