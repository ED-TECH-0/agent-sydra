//! Sydra Server — Local API (axum) with WebSocket event streaming, sessions, auth.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use tracing::{info, warn};
use uuid::Uuid;

/// Server state shared across requests.
#[derive(Clone)]
pub struct ServerState {
    pub sessions: Arc<RwLock<HashMap<String, Session>>>,
    pub event_tx: broadcast::Sender<ServerEvent>,
    pub auth_token: Option<String>,
}

/// Create the axum router.
pub fn router(state: ServerState) -> Router {
    let state = Arc::new(state);
    Router::new()
        .route("/health", get(health))
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/{id}", get(get_session).delete(delete_session))
        .route("/sessions/{id}/prompt", post(prompt_session))
        .route("/sessions/{id}/interrupt", post(interrupt_session))
        .route("/sessions/{id}/events", get(events_ws))
        .route("/sessions/{id}/fork", post(fork_session))
        .route("/sessions/{id}/revert", post(revert_session))
        .with_state(state)
}

/// Run the server.
pub async fn run(state: ServerState, addr: SocketAddr) -> anyhow::Result<()> {
    let app = router(state);
    info!("Sydra server listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// Health check.
async fn health() -> &'static str {
    "ok"
}

/// Session record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub working_dir: String,
    pub created_at: String,
}

/// Server events broadcast to WebSocket clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ServerEvent {
    Created {
        session: Session,
    },
    Message {
        session_id: String,
        role: String,
        content: String,
    },
    ToolCall {
        session_id: String,
        tool: String,
        args: serde_json::Value,
    },
    ToolResult {
        session_id: String,
        call_id: String,
        success: bool,
        output: String,
    },
    PermissionAsk {
        session_id: String,
        request: PermissionRequest,
    },
    PermissionReply {
        session_id: String,
        request_id: String,
        allowed: bool,
    },
    Checkpoint {
        session_id: String,
        id: String,
    },
    Completed {
        session_id: String,
        result: String,
    },
    Error {
        session_id: String,
        error: String,
    },
}

/// Permission request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: String,
    pub tool: String,
    pub resources: Vec<String>,
    pub message: String,
}

/// Session message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    pub id: String,
    pub role: String,
    pub content: String,
    pub timestamp: String,
}

/// Create session request.
#[derive(Deserialize)]
struct CreateSessionReq {
    title: Option<String>,
    mode: Option<String>,
    working_dir: Option<String>,
}

/// Prompt request.
#[derive(Deserialize)]
struct PromptReq {
    prompt: String,
    files: Option<Vec<String>>,
}

/// Fork session request.
#[derive(Deserialize)]
struct ForkReq {
    before_message_id: Option<String>,
}

/// Revert session request.
#[derive(Deserialize)]
struct RevertReq {
    checkpoint_id: String,
    files: Option<bool>,
}

/// List all sessions.
async fn list_sessions(State(state): State<Arc<ServerState>>) -> Json<Vec<Session>> {
    Json(state.sessions.read().await.values().cloned().collect())
}

/// Create a new session.
async fn create_session(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<CreateSessionReq>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    let session = Session {
        id: Uuid::new_v4().to_string(),
        title: req.title.unwrap_or_else(|| "New session".into()),
        mode: req.mode.unwrap_or_else(|| "code".into()),
        working_dir: req
            .working_dir
            .unwrap_or_else(|| std::env::current_dir().unwrap().display().to_string()),
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    state
        .sessions
        .write()
        .await
        .insert(session.id.clone(), session.clone());

    let _ = state.event_tx.send(ServerEvent::Created {
        session: session.clone(),
    });

    Ok(Json(session))
}

/// Get a session by ID.
async fn get_session(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    state
        .sessions
        .read()
        .await
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(axum::http::StatusCode::NOT_FOUND)
}

/// Delete a session.
async fn delete_session(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
) -> axum::http::StatusCode {
    state
        .sessions
        .write()
        .await
        .remove(&id)
        .map(|_| axum::http::StatusCode::NO_CONTENT)
        .unwrap_or(axum::http::StatusCode::NOT_FOUND)
}

/// Send a prompt to a session.
async fn prompt_session(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
    Json(req): Json<PromptReq>,
) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    let _ = state
        .sessions
        .read()
        .await
        .get(&id)
        .ok_or(axum::http::StatusCode::NOT_FOUND)?;

    let _ = state.event_tx.send(ServerEvent::Message {
        session_id: id,
        role: "user".into(),
        content: req.prompt,
    });

    Ok(Json(serde_json::json!({ "accepted": true })))
}

/// Interrupt a session.
async fn interrupt_session(
    State(_state): State<Arc<ServerState>>,
    Path(_id): Path<String>,
) -> axum::http::StatusCode {
    axum::http::StatusCode::ACCEPTED
}

/// WebSocket events endpoint.
async fn events_ws(
    ws: WebSocketUpgrade,
    State(state): State<Arc<ServerState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let session_id = params.get("session_id").cloned().unwrap_or_default();
    let mut rx = state.event_tx.subscribe();

    ws.on_upgrade(move |socket| async move { handle_socket(socket, rx, session_id).await })
}

/// Handle a WebSocket connection.
async fn handle_socket(
    mut socket: WebSocket,
    mut rx: broadcast::Receiver<ServerEvent>,
    session_id: String,
) {
    while let Ok(event) = rx.recv().await {
        let should_send = session_id.is_empty()
            || matches!(&event, ServerEvent::Created { session } if session.id == session_id)
            || matches!(&event, ServerEvent::Message { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::ToolCall { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::ToolResult { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::PermissionAsk { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::PermissionReply { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::Checkpoint { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::Completed { session_id: sid, .. } if sid == &session_id)
            || matches!(&event, ServerEvent::Error { session_id: sid, .. } if sid == &session_id);

        if should_send {
            if let Ok(text) = serde_json::to_string(&event) {
                let _ = socket.send(Message::Text(text.into())).await;
            }
        }
    }
}

/// Fork a session.
async fn fork_session(
    State(_state): State<Arc<ServerState>>,
    Path(_id): Path<String>,
    Json(_req): Json<ForkReq>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    Err(axum::http::StatusCode::NOT_IMPLEMENTED)
}

/// Revert a session to a checkpoint.
async fn revert_session(
    State(_state): State<Arc<ServerState>>,
    Path(_id): Path<String>,
    Json(_req): Json<RevertReq>,
) -> axum::http::StatusCode {
    axum::http::StatusCode::NOT_IMPLEMENTED
}
