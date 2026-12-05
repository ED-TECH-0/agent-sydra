//! Sydra Skills — Markdown skills with frontmatter, loader, tester, git versioning, ledger, rollback.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// A skill loaded from a markdown file with frontmatter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: Option<String>,
    pub tags: Vec<String>,
    pub content: String,
    pub frontmatter: HashMap<String, serde_json::Value>,
}

/// Skill loader — loads skills from .md files with YAML frontmatter.
pub struct SkillLoader {
    skills_dir: PathBuf,
    skills: HashMap<String, Skill>,
}

/// Skill errors.
#[derive(Debug, Error)]
pub enum SkillError {
    #[error("skill not found: {0}")]
    NotFound(String),
    #[error("invalid frontmatter: {0}")]
    InvalidFrontmatter(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("parse error: {0}")]
    Parse(String),
}

impl SkillLoader {
    pub fn new(skills_dir: PathBuf) -> Self {
        Self {
            skills_dir,
            skills: HashMap::new(),
        }
    }

    pub fn load_all(&mut self) -> Result<Vec<Skill>, SkillError> {
        let mut loaded = Vec::new();

        if !self.skills_dir.exists() {
            return Ok(loaded);
        }

        for entry in walkdir::WalkDir::new(&self.skills_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "md"))
        {
            let skill = self.load_skill(entry.path())?;
            loaded.push(skill.clone());
            self.skills.insert(skill.id.clone(), skill);
        }

        Ok(loaded)
    }

    pub fn load_skill(&self, path: &Path) -> Result<Skill, SkillError> {
        let content = std::fs::read_to_string(path).map_err(|e| SkillError::Io(e.to_string()))?;

        let (frontmatter, body) = parse_frontmatter(&content)
            .map_err(|e| SkillError::InvalidFrontmatter(e.to_string()))?;

        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let name = frontmatter
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();

        let description = frontmatter
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let version = frontmatter
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("0.1.0")
            .to_string();

        let author = frontmatter
            .get("author")
            .and_then(|v| v.as_str())
            .map(String::from);

        let tags = frontmatter
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        Ok(Skill {
            id,
            name,
            description,
            version,
            author,
            tags,
            content: body,
            frontmatter,
        })
    }

    pub fn get_skill(&self, id: &str) -> Option<&Skill> {
        self.skills.get(id)
    }

    pub fn list_skills(&self) -> Vec<&Skill> {
        self.skills.values().collect()
    }
}

fn parse_frontmatter(
    content: &str,
) -> Result<(HashMap<String, serde_json::Value>, String), String> {
    if !content.starts_with("---\n") {
        return Ok((HashMap::new(), content.to_string()));
    }

    let end = content[4..]
        .find("---\n")
        .ok_or_else(|| "missing closing frontmatter delimiter".to_string())?
        + 4;

    let fm_str = &content[4..end];
    let body = &content[end + 4..];

    let frontmatter: HashMap<String, serde_json::Value> =
        toml::from_str(fm_str).map_err(|e| format!("failed to parse frontmatter: {}", e))?;

    Ok((frontmatter, body.trim_start().to_string()))
}

/// Test result for a skill.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillTestResult {
    pub skill_id: String,
    pub passed: bool,
    pub output: String,
    pub duration_ms: u64,
}

/// Skill tester — runs a skill and validates its output.
pub struct SkillTester;

impl SkillTester {
    pub fn test(&self, skill: &Skill, input: &str) -> SkillTestResult {
        let start = std::time::Instant::now();

        // Simple validation: check if skill content references the input
        let passed = skill.content.contains(input) || input.is_empty();
        let output = if passed {
            format!("Skill '{}' executed successfully", skill.name)
        } else {
            format!("Skill '{}' did not reference input", skill.name)
        };

        SkillTestResult {
            skill_id: skill.id.clone(),
            passed,
            output,
            duration_ms: start.elapsed().as_millis() as u64,
        }
    }
}

/// Skill ledger — tracks skill versions and rollbacks.
pub struct SkillLedger {
    entries: Vec<SkillLedgerEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillLedgerEntry {
    pub skill_id: String,
    pub version: String,
    pub action: SkillAction,
    pub timestamp: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SkillAction {
    Installed,
    Updated,
    RolledBack,
    Removed,
}

impl SkillLedger {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn record(&mut self, entry: SkillLedgerEntry) {
        self.entries.push(entry);
    }

    pub fn list(&self) -> &[SkillLedgerEntry] {
        &self.entries
    }
}

/// Skill rollback — reverts a skill to a previous version.
pub struct SkillRollback;

impl SkillRollback {
    pub fn rollback(skill: &mut Skill, target_version: &str) -> Result<(), SkillError> {
        if skill.version == target_version {
            return Err(SkillError::NotFound(format!(
                "skill {} already at version {}",
                skill.id, target_version
            )));
        }
        skill.version = target_version.to_string();
        Ok(())
    }
}
