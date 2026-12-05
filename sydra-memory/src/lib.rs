//! Sydra Memory — SQLite + FTS5 session/long-term memory.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

/// Memory store backed by SQLite with FTS5 full-text search.
pub struct MemoryStore {
    conn: std::sync::Mutex<Connection>,
}

/// A session record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub mode: String,
    pub working_dir: String,
    pub created_at: String,
    pub updated_at: String,
}

/// A message record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Option<i64>,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub timestamp: String,
}

/// A checkpoint record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: String,
    pub session_id: String,
    pub files: Vec<String>,
    pub created_at: String,
}

/// Memory errors.
#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("database error: {0}")]
    Database(String),
    #[error("session not found: {0}")]
    SessionNotFound(String),
    #[error("message not found: {0}")]
    MessageNotFound(i64),
}

impl MemoryStore {
    pub fn new(path: PathBuf) -> Result<Self, MemoryError> {
        let conn = Connection::open(&path).map_err(|e| MemoryError::Database(e.to_string()))?;

        // Enable WAL mode for concurrent reads
        conn.pragma_update(None, "journal_mode", &"WAL")
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        // Create tables
        conn.execute_batch(include_str!("schema.sql"))
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        Ok(Self {
            conn: std::sync::Mutex::new(conn),
        })
    }

    pub fn create_session(&self, session: &Session) -> Result<(), MemoryError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sessions (id, title, mode, working_dir, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                session.id,
                session.title,
                session.mode,
                session.working_dir,
                session.created_at,
                session.updated_at
            ],
        ).map_err(|e| MemoryError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_session(&self, id: &str) -> Result<Option<Session>, MemoryError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, mode, working_dir, created_at, updated_at FROM sessions WHERE id = ?1"
        ).map_err(|e| MemoryError::Database(e.to_string()))?;

        let row = stmt.query_row(rusqlite::params![id], |row| {
            Ok(Session {
                id: row.get(0)?,
                title: row.get(1)?,
                mode: row.get(2)?,
                working_dir: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        });

        match row {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(MemoryError::Database(e.to_string())),
        }
    }

    pub fn list_sessions(&self) -> Result<Vec<Session>, MemoryError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, title, mode, working_dir, created_at, updated_at FROM sessions ORDER BY updated_at DESC"
        ).map_err(|e| MemoryError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Session {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    mode: row.get(2)?,
                    working_dir: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row.map_err(|e| MemoryError::Database(e.to_string()))?);
        }
        Ok(sessions)
    }

    pub fn insert_message(&self, message: &Message) -> Result<i64, MemoryError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO messages (session_id, role, content, timestamp) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                message.session_id,
                message.role,
                message.content,
                message.timestamp
            ],
        )
        .map_err(|e| MemoryError::Database(e.to_string()))?;

        Ok(conn.last_insert_rowid())
    }

    pub fn get_messages(&self, session_id: &str) -> Result<Vec<Message>, MemoryError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, role, content, timestamp FROM messages WHERE session_id = ?1 ORDER BY timestamp ASC"
        ).map_err(|e| MemoryError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![session_id], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    timestamp: row.get(4)?,
                })
            })
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        let mut messages = Vec::new();
        for row in rows {
            messages.push(row.map_err(|e| MemoryError::Database(e.to_string()))?);
        }
        Ok(messages)
    }

    pub fn search_messages(
        &self,
        query: &str,
        limit: Option<usize>,
    ) -> Result<Vec<Message>, MemoryError> {
        let conn = self.conn.lock().unwrap();
        let limit = limit.unwrap_or(50);

        let mut stmt = conn.prepare(
            "SELECT id, session_id, role, content, timestamp FROM messages_fts WHERE messages_fts MATCH ?1 ORDER BY rank LIMIT ?2"
        ).map_err(|e| MemoryError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![query, limit], |row| {
                Ok(Message {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    timestamp: row.get(4)?,
                })
            })
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        let mut messages = Vec::new();
        for row in rows {
            messages.push(row.map_err(|e| MemoryError::Database(e.to_string()))?);
        }
        Ok(messages)
    }

    pub fn create_checkpoint(&self, checkpoint: &Checkpoint) -> Result<(), MemoryError> {
        let conn = self.conn.lock().unwrap();
        let files_json = serde_json::to_string(&checkpoint.files)
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        conn.execute(
            "INSERT INTO checkpoints (id, session_id, files, created_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                checkpoint.id,
                checkpoint.session_id,
                files_json,
                checkpoint.created_at
            ],
        )
        .map_err(|e| MemoryError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_checkpoints(&self, session_id: &str) -> Result<Vec<Checkpoint>, MemoryError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, files, created_at FROM checkpoints WHERE session_id = ?1 ORDER BY created_at DESC"
        ).map_err(|e| MemoryError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(rusqlite::params![session_id], |row| {
                let files_json: String = row.get(2)?;
                let files: Vec<String> = serde_json::from_str(&files_json).unwrap_or_default();
                Ok(Checkpoint {
                    id: row.get(0)?,
                    session_id: row.get(1)?,
                    files,
                    created_at: row.get(3)?,
                })
            })
            .map_err(|e| MemoryError::Database(e.to_string()))?;

        let mut checkpoints = Vec::new();
        for row in rows {
            checkpoints.push(row.map_err(|e| MemoryError::Database(e.to_string()))?);
        }
        Ok(checkpoints)
    }
}
