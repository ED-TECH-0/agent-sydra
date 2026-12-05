//! Candle in-process provider (feature: local-inference)

#[cfg(feature = "local-inference")]
use crate::{ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider, ToolSchema};
#[cfg(feature = "local-inference")]
use candle_core::{Device, Tensor};
#[cfg(feature = "local-inference")]
use candle_transformers::generation::LogitsProcessor;
#[cfg(feature = "local-inference")]
use futures::StreamExt;
#[cfg(feature = "local-inference")]
use std::pin::Pin;

#[cfg(feature = "local-inference")]
pub struct CandleProvider {
    model_name: String,
    // Actual model would be loaded here
}

#[cfg(feature = "local-inference")]
impl CandleProvider {
    pub fn new(model_name: String) -> Result<Self, ModelError> {
        Ok(Self { model_name })
    }
}

#[cfg(feature = "local-inference")]
#[async_trait::async_trait]
impl ModelProvider for CandleProvider {
    fn name(&self) -> &str { "candle" }
    fn supports_tools(&self) -> bool { false }
    fn supports_reasoning(&self) -> bool { false }
    fn max_context(&self) -> u32 { 4096 }

    async fn chat(
        &self,
        _messages: Vec<ChatMessage>,
        _tools: Option<Vec<ToolSchema>>,
        _options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        // Placeholder - would need actual model loading
        Err(ModelError::NotImplemented)
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ModelError> {
        Ok(vec![ModelInfo {
            id: self.model_name.clone(),
            name: self.model_name.clone(),
            provider: self.name().to_string(),
            max_context: self.max_context(),
            supports_tools: false,
            supports_reasoning: false,
            thinking_variants: vec![],
        }])
    }
}