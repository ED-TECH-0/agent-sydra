//! Sydra Models — Provider-agnostic LLM interface with streaming.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatOptions {
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub thinking: Option<ThinkingEffort>,
    pub stop: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThinkingEffort {
    Low,
    Medium,
    High,
    Max,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub max_context: u32,
    pub supports_tools: bool,
    pub supports_reasoning: bool,
    pub thinking_variants: Vec<ThinkingEffort>,
}

pub type ChatStream =
    std::pin::Pin<Box<dyn futures::Stream<Item = Result<ChatChunk, ModelError>> + Send>>;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("API error: {0}")]
    Api(String),
    #[error("authentication failed")]
    Auth,
    #[error("rate limited: retry after {secs}s")]
    RateLimited { secs: u64 },
    #[error("context length exceeded: {have} > {limit}")]
    ContextLength { have: u32, limit: u32 },
    #[error("stream error: {0}")]
    Stream(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("not implemented")]
    NotImplemented,
}

/// Provider configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub provider: ProviderKind,
    pub model: String,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub thinking: Option<ThinkingEffort>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    OpenAICompatible,
    Ollama,
    LlamaCpp,
    Candle,
    Gemini,
}

/// Factory function to create a provider from config.
pub fn create_provider(config: ModelConfig) -> Result<Box<dyn ModelProvider>, ModelError> {
    match config.provider {
        ProviderKind::OpenAICompatible => {
            let api_key = config.api_key.ok_or(ModelError::Auth)?;
            Ok(Box::new(openai::OpenAICompatibleProvider::new(config.base_url, api_key, config.model)))
        }
        ProviderKind::Ollama => {
            Ok(Box::new(ollama::OllamaProvider::new(config.base_url, config.model)))
        }
        ProviderKind::Gemini => {
            let api_key = config.api_key.ok_or(ModelError::Auth)?;
            Ok(Box::new(gemini::GeminiProvider::new(api_key, config.model)))
        }
        #[cfg(feature = "local-inference")]
        ProviderKind::LlamaCpp => {
            let path = config.base_url.ok_or(ModelError::InvalidResponse("llama.cpp requires base_url as model path".into()))?;
            Ok(Box::new(llama_cpp::LlamaCppProvider::new(&path, config.model)?))
        }
        #[cfg(feature = "local-inference")]
        ProviderKind::Candle => {
            Ok(Box::new(candle::CandleProvider::new(config.model)?))
        }
        #[cfg(not(feature = "local-inference"))]
        ProviderKind::LlamaCpp | ProviderKind::Candle => {
            Err(ModelError::InvalidResponse("local-inference feature not enabled".into()))
        }
    }
}

pub mod openai;
pub mod ollama;
pub mod gemini;
#[cfg(feature = "local-inference")]
pub mod llama_cpp;
#[cfg(feature = "local-inference")]
pub mod candle;
