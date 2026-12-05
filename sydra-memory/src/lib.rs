//! Sydra Memory — Session + long-term memory with SQLite, FTS5, optional vector search.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use sqlx::SqlitePool;
use std::path::Path;
use thiserror::Error;

/// Memory entry stored in the database.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MemoryEntry {
    pub id: i64,
    pub scope: MemoryScope,
    pub scope_id: String,
    pub content: String,
    pub embedding: Option<Vec<f32>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "memory_scope", rename_all = "lowercase")]
pub enum MemoryScope {
    Session,
    Project,
    User,
}

/// Recall query for retrieving relevant memories.
#[derive(Debug, Clone)]
pub struct RecallQuery {
    pub query: String,
    pub scope: Option<MemoryScope>,
    pub scope_id: Option<String>,
    pub limit: usize,
    pub min_score: f32,
}

/// Memory store interface.
pub struct MemoryStore {
    pool: SqlitePool,
}

impl MemoryStore {
    pub async fn new(db_path: &Path) -> Result<Self, MemoryError> {
        let pool = SqlitePool::connect(&format!("sqlite://{}?mode=rwc", db_path.display())).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn add(&self, entry: MemoryEntry) -> Result<i64, MemoryError> {
        let result = sqlx::query(
            r#"INSERT INTO memories (scope, scope_id, content, embedding, created_at, updated_at)
               VALUES (?, ?, ?, ?, ?, ?)"#,
        )
        .bind(entry.scope as i32)
        .bind(entry.scope_id)
        .bind(entry.content)
        .bind(entry.embedding.as_ref().map(|e| serde_json::to_string(e).unwrap()))
        .bind(entry.created_at)
        .bind(entry.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(result.last_insert_rowid())
    }

    pub async fn recall(&self, query: RecallQuery) -> Result<Vec<MemoryEntry>, MemoryError> {
        // FTS5 full-text search + optional vector similarity
        todo!("FTS5 + vector search")
    }

    pub async fn sync_turn(
        &self,
        session_id: &str,
        user_msg: &str,
        assistant_msg: &str,
        tool_calls: &[serde_json::Value],
    ) -> Result<(), MemoryError> {
        // Extract facts, update memory
        todo!("per-turn memory sync")
    }
}

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}
