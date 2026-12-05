//! Sydra Core — Agent loop, planner, mode engine, permission engine, checkpoint/undo, budget manager.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;

/// Agent mode — controls autonomy level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Mode {
    /// Code mode: plan first, ask permission per tool.
    Code,
    /// Self-Evolve mode: review → propose skill → test → save.
    SelfEvolve,
    /// Instinct mode: silent plan, auto-execute with safety floor.
    Instinct,
}

/// Tool permission level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionLevel {
    Allow,
    Ask,
    Deny,
}

/// Tool execution result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    pub tool_name: String,
    pub success: bool,
    pub output: String,
    pub error: Option<String>,
}

/// Agent result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResult {
    pub success: bool,
    pub output: String,
    pub checkpoints: Vec<CheckpointId>,
    pub skills_created: Vec<String>,
}

/// Planner trait — creates plans from goals.
#[async_trait]
pub trait Planner: Send + Sync {
    async fn plan(&self, goal: &str, mode: Mode) -> anyhow::Result<Plan>;
}

/// Mode engine — dispatches to mode-specific execution.
#[async_trait]
pub trait ModeEngine: Send + Sync {
    async fn run(
        &mut self,
        agent_state: &mut AgentState,
        prompt: &str,
        mode: Mode,
    ) -> anyhow::Result<AgentResult>;
}

/// Permission engine — evaluates tool permissions.
#[async_trait]
pub trait PermissionEngine: Send + Sync {
    async fn assert(&self, tool: &str, resources: &[String]) -> anyhow::Result<PermissionLevel>;
}

/// Checkpoint engine — creates and reverts checkpoints.
pub trait CheckpointEngine: Send + Sync {
    fn before_tool(&mut self, tool: &str) -> CheckpointId;
    fn undo_to(&mut self, id: CheckpointId) -> anyhow::Result<()>;
}

/// Budget manager — tracks token/time/disk/network limits.
pub trait BudgetManager: Send + Sync {
    fn consume(&self, tokens: u64) -> Result<(), BudgetError>;
}

/// Plan produced by the planner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    pub estimated_tokens: u64,
    pub estimated_time: std::time::Duration,
}

/// A single plan step.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub tool: String,
    pub args: serde_json::Value,
    pub description: String,
    pub estimated_tokens: u64,
}

/// Checkpoint identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub struct CheckpointId(pub u64);

/// Budget limits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limits {
    pub tokens: u64,
    pub time: std::time::Duration,
    pub disk: u64,
    pub network: u64,
}

/// Budget manager errors.
#[derive(Debug, Error)]
pub enum BudgetError {
    #[error("budget exceeded: limit={limit}, used={used}")]
    Exceeded { limit: u64, used: u64 },
}

/// Budget manager implementation.
pub struct BudgetManagerImpl {
    limits: Limits,
    consumed: std::sync::atomic::AtomicU64,
}

impl BudgetManagerImpl {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            consumed: 0.into(),
        }
    }

    pub fn consume(&self, tokens: u64) -> Result<(), BudgetError> {
        let new = self
            .consumed
            .fetch_add(tokens, std::sync::atomic::Ordering::AcqRel)
            .checked_add(tokens)
            .ok_or_else(|| BudgetError::Exceeded {
                limit: self.limits.tokens,
                used: self.limits.tokens + 1,
            })?;
        if new > self.limits.tokens {
            return Err(BudgetError::Exceeded {
                limit: self.limits.tokens,
                used: new,
            });
        }
        Ok(())
    }
}

impl BudgetManager for BudgetManagerImpl {
    fn consume(&self, tokens: u64) -> Result<(), BudgetError> {
        self.consume(tokens)
    }
}

/// Agent state snapshot for checkpoints.
#[derive(Debug, Clone)]
pub struct AgentState {
    pub id: String,
    pub prompt: String,
    pub mode: Mode,
    pub checkpoint_id: CheckpointId,
    pub created_at: DateTime<Utc>,
}
