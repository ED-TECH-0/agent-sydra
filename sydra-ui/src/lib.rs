//! Sydra UI — Spatial glassmorphism UI skeleton.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;

/// UI state shared between UI and Rust backend.
#[derive(Clone)]
pub struct UiState {
    pub sessions: Arc<Mutex<Vec<String>>>,
    pub current_session: Arc<Mutex<Option<String>>>,
    pub mode: Arc<Mutex<String>>,
}

impl UiState {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(Vec::new())),
            current_session: Arc::new(Mutex::new(None)),
            mode: Arc::new(Mutex::new("code".to_string())),
        }
    }

    pub async fn add_session(&self, title: String) {
        self.sessions.lock().await.push(title);
    }

    pub async fn set_mode(&self, mode: &str) {
        *self.mode.lock().await = mode.to_string();
    }

    pub async fn get_sessions(&self) -> Vec<String> {
        self.sessions.lock().await.clone()
    }

    pub async fn get_mode(&self) -> String {
        self.mode.lock().await.clone()
    }

    pub async fn set_current_session(&self, title: String) {
        *self.current_session.lock().await = Some(title);
    }
}

/// Sydra UI component — placeholder for Slint integration.
pub struct SydraUi {
    state: UiState,
}

impl SydraUi {
    pub fn new(state: UiState) -> Self {
        Self { state }
    }

    /// Start the UI event loop.
    pub async fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        info!("Sydra UI initialized");
        info!("Mode: {}", self.state.get_mode().await);
        Ok(())
    }

    pub fn state(&self) -> &UiState {
        &self.state
    }
}

/// UI event types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UiEvent {
    SessionCreated { id: String, title: String },
    SessionSelected { id: String },
    ModeChanged { mode: String },
    MessageReceived { session_id: String, content: String },
    ToolCallStarted { session_id: String, tool: String },
    ToolCallFinished { session_id: String, success: bool },
}
