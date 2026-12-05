//! llama.cpp in-process provider (feature: local-inference)

#[cfg(feature = "local-inference")]
use crate::{ChatChunk, ChatMessage, ChatOptions, ChatStream, ModelError, ModelInfo, ModelProvider, ToolSchema};
#[cfg(feature = "local-inference")]
use futures::StreamExt;
#[cfg(feature = "local-inference")]
use llama_cpp_2::{Llama, session::Session, token::LlamaToken};
#[cfg(feature = "local-inference")]
use std::pin::Pin;
#[cfg(feature = "local-inference")]
use std::sync::Arc;

#[cfg(feature = "local-inference")]
pub struct LlamaCppProvider {
    model: Arc<Llama>,
    model_name: String,
}

#[cfg(feature = "local-inference")]
impl LlamaCppProvider {
    pub fn new(model_path: &str, model_name: String) -> Result<Self, ModelError> {
        let model = Llama::load_from_file(model_path, Default::default())
            .map_err(|e| ModelError::Api(e.to_string()))?;
        Ok(Self { model: Arc::new(model), model_name })
    }
}

#[cfg(feature = "local-inference")]
#[async_trait::async_trait]
impl ModelProvider for LlamaCppProvider {
    fn name(&self) -> &str { "llama.cpp" }
    fn supports_tools(&self) -> bool { false }
    fn supports_reasoning(&self) -> bool { false }
    fn max_context(&self) -> u32 { 4096 }

    async fn chat(
        &self,
        messages: Vec<ChatMessage>,
        _tools: Option<Vec<ToolSchema>>,
        options: ChatOptions,
    ) -> Result<ChatStream, ModelError> {
        let model = self.model.clone();
        let prompt = messages
            .into_iter()
            .map(|m| format!("{}: {}", m.role, m.content))
            .collect::<Vec<_>>()
            .join("\n");

        let (tx, rx) = tokio::sync::mpsc::channel(32);

        tokio::task::spawn_blocking(move || {
            let mut session = Session::new(&model);
            let tokens = model.tokenize(prompt.as_bytes(), true, false).unwrap();
            
            let _ = session.eval(&tokens, 0).unwrap();
            
            let mut buffer = Vec::new();
            loop {
                let token = session.sample_token_greedy().unwrap();
                if token == LlamaToken(2) { break; } // EOS
                buffer.push(token);
                
                if let Ok(text) = model.detokenize(&buffer) {
                    let _ = tx.blocking_send(Ok(ChatChunk::Text { delta: text }));
                }
                
                if options.max_tokens.map(|m| buffer.len() >= m as usize).unwrap_or(false) {
                    break;
                }
            }
            let _ = tx.blocking_send(Ok(ChatChunk::Done { finish_reason: "stop".to_string() }));
        });

        let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
        Ok(Box::pin(stream))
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