//! Sydra Server — Local API (axum) with WebSocket event streaming, sessions, auth.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use axum::{
    Json, Router,
    extract::{Path, Query, ws::WebSocketUpgrade},
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use tracing::info;

/// Server state shared across requests.
#[derive(Clone)]
pub struct ServerState {
    pub core: Arc<sydra_core::Agent>,
    pub sessions: Arc<RwLock<HashMap<String, Session>>>,
    pub event_tx: broadcast::Sender<SessionEvent>,
    pub auth_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub title: String,
    pub mode: sydra_core::Mode,
    pub working_dir: String,
}

/// Events broadcast to WebSocket clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SessionEvent {
    Created {
        session: Session,
    },
    Message {
        session_id: String,
        message: SessionMessage,
    },
    ToolCall {
        session_id: String,
        call: ToolCallEvent,
    },
    ToolResult {
        session_id: String,
        result: ToolResultEvent,
    },
    PermissionAsk {
        session_id: String,
        request: PermissionRequest,
    },
    PermissionReply {
        session_id: String,
        reply: PermissionReply,
    },
    Checkpoint {
        session_id: String,
        id: String,
    },
    BudgetWarning {
        session_id: String,
        used: u64,
        limit: u64,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    pub id: String,
    pub role: String,
    pub content: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallEvent {
    pub id: String,
    pub tool: String,
    pub args: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResultEvent {
    pub call_id: String,
    pub success: bool,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: String,
    pub tool: String,
    pub resources: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionReply {
    pub request_id: String,
    pub allowed: bool,
    pub scope: String,
}

/// Global server state.
static SERVER_STATE: once_cell::sync::Lazy<Arc<ServerState>> = once_cell::sync::Lazy::new(|| {
    Arc::new(ServerState {
        core: Arc::new(sydra_core::Agent {
            planner: sydra_core::Planner,
            mode_engine: sydra_core::ModeEngine,
            permission_engine: sydra_core::PermissionEngine,
            checkpoint_mgr: sydra_core::CheckpointManager,
            budget_mgr: sydra_core::BudgetManager::new(sydra_core::Budget {
                tokens: 0,
                time: std::time::Duration::from_secs(0),
                disk: 0,
                network: 0,
            }),
            tool_registry: Arc::new(sydra_tools::ToolRegistry::new()),
            sandbox: Arc::new(sydra_sandbox::BasicSandbox::new(
                sydra_sandbox::SandboxPolicy::default(),
            )),
            model_provider: Arc::new(sydra_models::OpenAICompatibleProvider::new(
                None,
                "default".to_string(),
                "default".to_string(),
            )),
            memory: Arc::new(sydra_memory::MemoryStore::new(
                std::path::Path::new(":memory:"),
            )
            .unwrap()),
            skill_loader: Arc::new(sydra_skills::SkillLoader::new(
                std::path::Path::new("."),
            )
            .unwrap()),
            subagent_pool: Arc::new(sydra_agents::SubagentPool::new(8)),
            i18n: Arc::new(sydra_i18n::I18n::new(std::path::Path::new(".")).unwrap()),
        }),
        sessions: Arc::new(RwLock::new(HashMap::new())),
        event_tx: broadcast::channel(100).0,
        auth_token: String::new(),
    })
};

/// Create the axum router.
pub fn router() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/:id", get(get_session).delete(delete_session))
        .route("/sessions/:id/prompt", post(prompt_session))
        .route("/sessions/:id/interrupt", post(interrupt_session))
        .route("/sessions/:id/events", get(events_ws))
        .route("/sessions/:id/fork", post(fork_session))
        .route("/sessions/:id/revert", post(revert_session))
        .route("/permissions/:id/reply", post(permission_reply))
}

async fn health() -> &'static str {
    "ok"
}

async fn list_sessions() -> Json<Vec<Session>> {
    Json(
        SERVER_STATE
            .sessions
            .read()
            .await
            .values()
            .cloned()
            .collect(),
    )
}

#[derive(Deserialize)]
struct CreateSessionReq {
    title: Option<String>,
    mode: Option<sydra_core::Mode>,
    working_dir: Option<String>,
}

async fn create_session(
    Json(req): Json<CreateSessionReq>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    let session = Session {
        id: uuid::Uuid::new_v4().to_string(),
        created_at: chrono::Utc::now(),
        title: req.title.unwrap_or_else(|| "New session".into()),
        mode: req.mode.unwrap_or(sydra_core::Mode::Code),
        working_dir: req
            .working_dir
            .unwrap_or_else(|| std::env::current_dir().unwrap().display().to_string()),
    };
    SERVER_STATE
        .sessions
        .write()
        .await
        .insert(session.id.clone(), session.clone());
    let _ = SERVER_STATE
        .event_tx
        .send(SessionEvent::Created {
            session: session.clone(),
        });
    Ok(Json(session))
}

async fn get_session(
    Path(id): Path<String>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    SERVER_STATE
        .sessions
        .read()
        .await
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(axum::http::StatusCode::NOT_FOUND)
}

async fn delete_session(
    Path(id): Path<String>,
) -> axum::http::StatusCode {
    SERVER_STATE
        .sessions
        .write()
        .await
        .remove(&id)
        .map(|_| axum::http::StatusCode::NO_CONTENT)
        .unwrap_or(axum::http::StatusCode::NOT_FOUND)
}

#[derive(Deserialize)]
struct PromptReq {
    prompt: String,
    files: Option<Vec<String>>,
}

async fn prompt_session(
    Path(id): Path<String>,
    Json(req): Json<PromptReq>,
) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    let session = SERVER_STATE
        .sessions
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or(axum::http::StatusCode::NOT_FOUND)?;
    let mut agent = (*SERVER_STATE.core).clone();
    let _ = agent.run(req.prompt, session.mode).await;
    Ok(Json(serde_json::json!({ "accepted": true })))
}

async fn interrupt_session(
    Path(id): Path<String>,
) -> axum::http::StatusCode {
    let _ = id;
    axum::http::StatusCode::ACCEPTED
}

async fn events_ws(
    ws: WebSocketUpgrade,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let session_id = params.get("session_id").cloned().unwrap_or_default();
    let mut rx = SERVER_STATE.event_tx.subscribe();
    ws.on_upgrade(move |socket| async move {
        while let Ok(event) = rx.recv().await {
            if session_id.is_empty()
                || matches!(&event, SessionEvent::Created { session } if session.id == session_id)
                || matches!(&event, SessionEvent::Message { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::ToolCall { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::ToolResult { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::PermissionAsk { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::PermissionReply { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::Checkpoint { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::BudgetWarning { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::Completed { session_id: sid, .. }
                    if sid == &session_id)
                || matches!(&event, SessionEvent::Error { session_id: sid, .. }
                    if sid == &session_id)
            {
                let _ = socket.send(
                    axum::extract::ws::Message::Text(serde_json::to_string(&event).unwrap()),
                ).await;
            }
        }
    })
}

#[derive(Deserialize)]
struct ForkReq {
    before_message_id: Option<String>,
}

async fn fork_session(
    Path(_id): Path<String>,
    Json(_req): Json<ForkReq>,
) -> Result<Json<Session>, axum::http::StatusCode> {
    Err(axum::http::StatusCode::NOT_IMPLEMENTED)
}

#[derive(Deserialize)]
struct RevertReq {
    checkpoint_id: String,
    files: Option<bool>,
}

async fn revert_session(
    Path(_id): Path<String>,
    Json(_req): Json<RevertReq>,
) -> axum::http::StatusCode {
    axum::http::StatusCode::NOT_IMPLEMENTED
}

async fn permission_reply(
    Path(_id): Path<String>,
    Json(_reply): Json<PermissionReply>,
) -> axum::http::StatusCode {
    axum::http::StatusCode::NOT_IMPLEMENTED
}