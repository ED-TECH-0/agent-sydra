//! Sydra Core — Agent loop, planner, mode engine, permission engine, checkpoint/undo, budget manager.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use sydra_agents::SubagentPool;
use sydra_i18n::I18n;
use sydra_memory::MemoryStore;
use sydra_models::ModelProvider;
use sydra_sandbox::Sandbox;
use sydra_skills::SkillLoader;
use sydra_tools::ToolRegistry;

/// Top-level Sydra agent orchestrating all subsystems.
#[derive(Clone)]
pub struct Agent {
    pub planner: Planner,
    pub mode_engine: ModeEngine,
    pub permission_engine: PermissionEngine,
    pub checkpoint_mgr: CheckpointManager,
    pub budget_mgr: BudgetManager,
    pub tool_registry: Arc<ToolRegistry>,
    pub sandbox: Arc<dyn Sandbox>,
    pub model_provider: Arc<dyn ModelProvider>,
    pub memory: Arc<MemoryStore>,
    pub skill_loader: Arc<SkillLoader>,
    pub subagent_pool: Arc<SubagentPool>,
    pub i18n: Arc<I18n>,
}

impl Agent {
    pub async fn run(&mut self, prompt: String, mode: Mode) -> anyhow::Result<AgentResult> {
        // 1. Plan
        let plan = self.planner.plan(&prompt, &self.skill_loader).await?;

        // 2. Mode-specific execution
        match mode {
            Mode::Code => self.run_code_mode(plan).await,
            Mode::SelfEvolve => self.run_self_evolve_mode(plan).await,
            Mode::Instinct(cfg) => self.run_instinct_mode(plan, cfg).await,
        }
    }

    async fn run_code_mode(&mut self, plan: Plan) -> anyhow::Result<AgentResult> {
        // Show plan, ask permission per tool, execute with checkpoints
        todo!("Code mode implementation")
    }

    async fn run_self_evolve_mode(&mut self, plan: Plan) -> anyhow::Result<AgentResult> {
        // Execute, then review → propose skill → test → save
        todo!("Self-Evolve mode implementation")
    }

    async fn run_instinct_mode(
        &mut self,
        plan: Plan,
        cfg: InstinctConfig,
    ) -> anyhow::Result<AgentResult> {
        // Silent plan, auto-execute, retry, parallel subagents, checkpoints
        todo!("Instinct mode implementation")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Code,
    SelfEvolve,
    Instinct(InstinctConfig),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InstinctConfig {
    pub expiry: std::time::Duration,
    pub token_budget: u64,
    pub time_budget: std::time::Duration,
    pub disk_budget: u64,
    pub network_budget: u64,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    pub estimated_tokens: u64,
    pub estimated_time: std::time::Duration,
}

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub tool: String,
    pub args: serde_json::Value,
    pub description: String,
    pub estimated_tokens: u64,
}

#[derive(Debug, Clone)]
pub struct AgentResult {
    pub success: bool,
    pub output: String,
    pub checkpoints: Vec<CheckpointId>,
    pub skills_created: Vec<String>,
}

pub mod agent {
    use super::*;
}

pub use planner::Planner;
pub use mode::ModeEngine;
pub use permission::PermissionEngine;
pub use checkpoint::{CheckpointId, CheckpointManager};
pub use budget::{BudgetManager, BudgetExceeded};

pub mod planner {
    use super::*;

    #[derive(Clone)]
    pub struct Planner;

    impl Planner {
        pub async fn plan(&self, prompt: &str, skills: &SkillLoader) -> anyhow::Result<Plan> {
            todo!("Planner::plan")
        }
    }
}

pub mod mode {
    use super::*;

    #[derive(Clone)]
    pub struct ModeEngine;

    impl ModeEngine {
        pub fn can_switch(&self, from: Mode, to: Mode, user_action: &UserAction) -> bool {
            matches!(
                (&from, &to),
                (_, Mode::Instinct(_)) if matches!(user_action, UserAction::EnableInstinct { .. })
            ) || !matches!(to, Mode::Instinct(_))
        }
    }
}

pub mod permission {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Effect {
        Allow,
        Ask,
        Deny,
    }

    #[derive(Debug, Clone)]
    pub struct Rule {
        pub action: String,
        pub resource: String,
        pub effect: Effect,
    }

    #[derive(Debug, Clone, Default)]
    pub struct RuleSet(pub Vec<Rule>);

    #[derive(Clone)]
    pub struct PermissionEngine {
        saved_rules: HashMap<String, RuleSet>,
    }

    impl PermissionEngine {
        pub fn assert(&self, _tool: &str, _resources: &[String]) -> anyhow::Result<Effect> {
            todo!("PermissionEngine::assert")
        }
    }
}

pub mod checkpoint {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct CheckpointId(pub u64);

    #[derive(Clone)]
    pub struct CheckpointManager;

    impl CheckpointManager {
        pub fn before_tool(&self, _tool: &str) -> CheckpointId {
            todo!("git commit or fs snapshot")
        }

        pub fn undo_to(&self, _id: CheckpointId) -> anyhow::Result<()> {
            todo!("revert to checkpoint")
        }
    }
}

pub mod budget {
    use super::*;

    #[derive(Debug, Clone)]
    pub struct Limits {
        pub tokens: u64,
        pub time: std::time::Duration,
        pub disk: u64,
        pub network: u64,
    }

    #[derive(Clone)]
    pub struct BudgetManager {
        limits: Limits,
        consumed_tokens: std::sync::Arc<std::sync::atomic::AtomicU64>,
    }

    impl BudgetManager {
        pub fn new(limits: Limits) -> Self {
            Self {
                limits,
                consumed_tokens: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            }
        }

        pub fn consume(&self, _tokens: u64) -> Result<(), BudgetExceeded> {
            Err(BudgetExceeded {
                limit: self.limits.tokens,
                used: 0,
            })
        }
    }

    #[derive(Debug, thiserror::Error)]
    #[error("budget exceeded: limit={limit}, used={used}")]
    pub struct BudgetExceeded {
        pub limit: u64,
        pub used: u64,
    }
}

pub mod session {
    use super::*;
    // Session persistence, fork, revert, compaction
}

#[derive(Debug, Clone)]
pub enum UserAction {
    EnableInstinct {
        expiry: std::time::Duration,
        budget: InstinctConfig,
    },
    Allow {
        tool: String,
        resources: Vec<String>,
        scope: AllowScope,
    },
    Deny {
        tool: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowScope {
    Once,
    AlwaysForFolder,
}
