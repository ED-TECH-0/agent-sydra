//! Sydra Agents — Subagent spawning, isolated context, message passing, parallel execution.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, Semaphore};

/// Subagent handle for managing a spawned subagent.
#[derive(Debug, Clone)]
pub struct SubagentHandle {
    pub id: String,
    pub tx: tokio::sync::mpsc::Sender<SubagentMessage>,
    pub result_rx: Arc<tokio::sync::Mutex<tokio::sync::oneshot::Receiver<SubagentResult>>>,
}

/// Subagent state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubagentState {
    Pending,
    Starting,
    Running,
    Succeeded,
    Failed,
    Interrupted,
    CancelRequested,
    Cancelled,
}

/// Message sent to a subagent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SubagentMessage {
    Run {
        goal: String,
        context: Option<String>,
    },
    Cancel,
    Status,
}

/// Result returned by a subagent.
#[derive(Debug, Clone)]
pub struct SubagentResult {
    pub handle: SubagentHandle,
    pub state: SubagentState,
    pub summary: Option<String>,
    pub structured_payload: Option<serde_json::Value>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub error: Option<String>,
    pub usage: UsageMetadata,
    pub tool_summary: HashMap<String, u32>,
    pub result_hash: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageMetadata {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    pub cost_usd: f64,
}

/// Subagent launch request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubagentLaunchRequest {
    pub goal: String,
    pub context: Option<String>,
    pub role: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub allowed_toolsets: Option<Vec<String>>,
    pub blocked_tools: Vec<String>,
    pub working_directory: Option<String>,
    pub parent_session_id: Option<String>,
    pub correlation_id: Option<String>,
    pub metadata: HashMap<String, serde_json::Value>,
    pub timeout: Option<std::time::Duration>,
}

/// Subagent pool for managing multiple concurrent subagents.
pub struct SubagentPool {
    max_workers: usize,
    active: Arc<tokio::sync::Mutex<HashMap<String, SubagentHandle>>>,
    semaphore: Arc<Semaphore>,
}

impl SubagentPool {
    pub fn new(max_workers: usize) -> Self {
        Self {
            max_workers,
            active: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            semaphore: Arc::new(Semaphore::new(max_workers)),
        }
    }

    pub async fn launch(
        &self,
        request: SubagentLaunchRequest,
    ) -> Result<SubagentHandle, AgentError> {
        let permit = self.semaphore.clone().acquire_owned().await
            .map_err(|_| AgentError::LaunchFailed("semaphore acquire failed".into()))?;
        let id = uuid::Uuid::new_v4().to_string();
        let (tx, mut rx) = tokio::sync::mpsc::channel(32);
        let (result_tx, result_rx) = tokio::sync::oneshot::channel();

        let handle = SubagentHandle {
            id: id.clone(),
            tx,
            result_rx: Arc::new(tokio::sync::Mutex::new(result_rx)),
        };
        self.active.lock().await.insert(id.clone(), handle.clone());

        // Spawn subagent task
        let permit = permit; // Keep permit alive
        tokio::spawn(async move {
            let result = run_subagent(request, rx).await;
            let _ = result_tx.send(result);
            drop(permit); // Release permit when done
        });

        Ok(handle)
    }

    pub async fn wait(&self, handle: SubagentHandle) -> Result<SubagentResult, AgentError> {
        // Take the receiver out of the mutex to avoid holding the lock during await
        let mut rx = handle.result_rx.lock().await;
        let rx_owned = std::mem::replace(&mut *rx, tokio::sync::oneshot::channel().1);
        drop(rx);
        rx_owned.await.map_err(|_| AgentError::SubagentPanicked)
    }

    pub async fn cancel(&self, id: &str) -> Result<(), AgentError> {
        let active = self.active.lock().await;
        if let Some(handle) = active.get(id) {
            handle.tx.send(SubagentMessage::Cancel).await
                .map_err(|e| AgentError::LaunchFailed(e.to_string()))?;
        }
        Ok(())
    }
}

async fn run_subagent(
    _request: SubagentLaunchRequest,
    mut _rx: tokio::sync::mpsc::Receiver<SubagentMessage>,
) -> SubagentResult {
    // Isolated context: separate MemoryStore, ToolRegistry, PermissionEngine
    // Run agent loop with request.goal
    todo!("subagent execution loop")
}

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("subagent panicked")]
    SubagentPanicked,
    #[error("subagent not found: {0}")]
    NotFound(String),
    #[error("launch failed: {0}")]
    LaunchFailed(String),
    #[error("timeout")]
    Timeout,
}