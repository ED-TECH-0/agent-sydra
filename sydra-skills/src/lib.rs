//! Sydra Skills — Markdown skills with frontmatter, loader, tester, git versioning, changelog, rollback.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use chrono::{DateTime, Utc};
use notify::{Event, RecommendedWatcher, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;
use sydra_tools::PermissionLevel;

/// Skill frontmatter (YAML).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillFrontmatter {
    pub name: String,
    pub description: String,
    pub category: String,
    pub version: String,
    pub author: String,
    pub created_by: CreatedBy,
    pub related_skills: Vec<String>,
    pub cron: bool,
    pub pinned: bool,
    pub permission_level: Option<crate::PermissionLevel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreatedBy {
    User,
    Agent,
    Learn,
}

/// Full skill with frontmatter and body.
#[derive(Debug, Clone)]
pub struct Skill {
    pub frontmatter: SkillFrontmatter,
    pub body: String,
    pub path: PathBuf,
    pub references: HashMap<String, String>, // name -> content
    pub templates: HashMap<String, String>,
    pub scripts: HashMap<String, String>,
}

/// Skill loader — discovers, parses, watches skills directory.
pub struct SkillLoader {
    skills_dir: PathBuf,
    skills: HashMap<String, Skill>,
    watcher: Option<RecommendedWatcher>,
}

impl SkillLoader {
    pub fn new(skills_dir: PathBuf) -> Result<Self, SkillError> {
        std::fs::create_dir_all(&skills_dir)?;
        let mut loader = Self {
            skills_dir,
            skills: HashMap::new(),
            watcher: None,
        };
        loader.scan()?;
        loader.start_watcher()?;
        Ok(loader)
    }

    fn scan(&mut self) -> Result<(), SkillError> {
        for entry in std::fs::read_dir(&self.skills_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                if let Some(skill) = Self::load_skill(&path)? {
                    self.skills.insert(skill.frontmatter.name.clone(), skill);
                }
            }
        }
        Ok(())
    }

    fn load_skill(dir: &Path) -> Result<Option<Skill>, SkillError> {
        let skill_md = dir.join("SKILL.md");
        if !skill_md.exists() {
            return Ok(None);
        }

        let content = std::fs::read_to_string(&skill_md)?;
        let (frontmatter, body) = Self::parse_frontmatter(&content)?;
        let mut skill = Skill {
            frontmatter,
            body,
            path: dir.to_path_buf(),
            references: HashMap::new(),
            templates: HashMap::new(),
            scripts: HashMap::new(),
        };

        // Load references/, templates/, scripts/
        for subdir in ["references", "templates", "scripts"] {
            let sub = dir.join(subdir);
            if sub.exists() {
                for entry in std::fs::read_dir(sub)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().to_string();
                    let content = std::fs::read_to_string(entry.path())?;
                    match subdir {
                        "references" => skill.references.insert(name, content),
                        "templates" => skill.templates.insert(name, content),
                        "scripts" => skill.scripts.insert(name, content),
                        _ => None,
                    };
                }
            }
        }
        Ok(Some(skill))
    }

    fn parse_frontmatter(content: &str) -> Result<(SkillFrontmatter, String), SkillError> {
        let (fm, body) = content
            .split_once("\n---\n")
            .ok_or(SkillError::InvalidFrontmatter)?;
        let frontmatter: SkillFrontmatter = serde_yaml::from_str(fm.trim_start_matches("---\n"))?;
        Ok((frontmatter, body.to_string()))
    }

    fn start_watcher(&mut self) -> Result<(), SkillError> {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watcher = notify::recommended_watcher(tx)?;
        watcher.watch(&self.skills_dir, notify::RecursiveMode::Recursive)?;
        self.watcher = Some(watcher);
        // Spawn handler
        std::thread::spawn(move || {
            for res in rx {
                if let Ok(event) = res {
                    match event {
                        Event { .. } => { /* rescan */ }
                    }
                }
            }
        });
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.get(name)
    }
    pub fn list(&self) -> Vec<&Skill> {
        self.skills.values().collect()
    }
}

/// Skill tester — runs skill's example prompts against mock.
pub struct SkillTester;

impl SkillTester {
    pub async fn test(&self, skill: &Skill) -> Result<TestResult, SkillError> {
        todo!("run skill examples, verify outputs")
    }
}

#[derive(Debug, Clone)]
pub struct TestResult {
    pub passed: bool,
    pub details: Vec<String>,
}

/// Skill ledger — append-only changelog with rollback.
pub struct SkillLedger {
    path: PathBuf,
}

impl SkillLedger {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn record(&self, entry: LedgerEntry) -> Result<(), SkillError> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        use std::io::Write;
        writeln!(file, "{}", serde_json::to_string(&entry)?)?;
        Ok(())
    }

    pub fn rollback(&self, skill_name: &str, steps: usize) -> Result<(), SkillError> {
        todo!("revert skill files from ledger")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub actor: LedgerActor,
    pub skill: String,
    pub action: LedgerAction,
    pub diff: Option<String>,
    pub previous_hash: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LedgerActor {
    User,
    Agent,
    Curator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LedgerAction {
    Create,
    Patch,
    Archive,
    Restore,
    Delete,
}

/// Skill bundles — groups of skills loaded together.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillBundle {
    pub name: String,
    pub skills: Vec<String>,
    pub description: String,
}

#[derive(Debug, Error)]
pub enum SkillError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML parse error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("git error: {0}")]
    Git(#[from] gix::Error),
    #[error("notify error: {0}")]
    Notify(#[from] notify::Error),
    #[error("invalid frontmatter")]
    InvalidFrontmatter,
    #[error("skill not found: {0}")]
    NotFound(String),
}
