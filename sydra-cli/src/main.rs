//! Sydra CLI — Headless binary entry point.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use sydra_core::{Agent, InstinctConfig, Mode};
use sydra_i18n::I18n;
use sydra_models::ModelConfig;
use sydra_server::run_server;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Parser)]
#[command(
    name = "sydra",
    version,
    about = "Sydra — Local-first AI coding agent workspace"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(long, global = true, help = "Working directory")]
    cwd: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        help = "Log level (trace, debug, info, warn, error)"
    )]
    log_level: Option<String>,

    #[arg(long, global = true, help = "Language (en-US, etc.)")]
    lang: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a task with the agent
    Run {
        /// Task description
        prompt: String,

        /// Mode: code, self-evolve, instinct
        #[arg(long, default_value = "code")]
        mode: String,

        /// Instinct mode expiry (e.g. 30m, 1h)
        #[arg(long)]
        expiry: Option<String>,

        /// Instinct token budget
        #[arg(long)]
        tokens: Option<u64>,

        /// Attach files to the prompt
        #[arg(long)]
        files: Vec<PathBuf>,
    },

    /// Start the local API server
    Serve {
        #[arg(long, default_value = "127.0.0.1:3000")]
        addr: String,
    },

    /// Attach to an existing session
    Attach { session_id: String },

    /// Manage skills
    Skills {
        #[command(subcommand)]
        action: SkillsAction,
    },

    /// Curator commands
    Curator {
        #[command(subcommand)]
        action: CuratorAction,
    },

    /// Initialize a new Sydra project
    Init {
        #[arg(long, default_value = ".")]
        path: PathBuf,
    },
}

#[derive(Subcommand)]
enum SkillsAction {
    /// List all skills
    List,
    /// View a skill
    View { name: String },
    /// Create a new skill
    Create { name: String, category: String },
    /// Edit a skill
    Edit { name: String },
    /// Remove a skill
    Remove { name: String },
    /// Test a skill
    Test { name: String },
}

#[derive(Subcommand)]
enum CuratorAction {
    /// Run curator (dry-run by default)
    Run {
        #[arg(long)]
        dry_run: bool,
    },
    /// Show curator status
    Status,
    /// Pause/resume curator
    Pause {
        #[arg(long)]
        resume: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Set working directory
    if let Some(cwd) = cli.cwd {
        std::env::set_current_dir(cwd)?;
    }

    // Initialize logging
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(cli.log_level.unwrap_or_else(|| "info".into())))?;
    fmt().with_env_filter(filter).init();

    // Load i18n
    let locales_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sydra")
        .join("locales");
    let mut i18n = I18n::new(&locales_dir)?;
    if let Some(lang) = cli.lang {
        let lang_id: unic_langid::LanguageIdentifier = lang.parse()?;
        i18n.set_language(lang_id);
    }

    // Load model config from environment or config file
    let model_config = load_model_config()?;

    match cli.command {
        Commands::Run {
            prompt,
            mode,
            expiry,
            tokens,
            files,
        } => {
            let mode = parse_mode(&mode, expiry, tokens)?;
            let agent = Agent::new(model_config, i18n).await?;
            let result = agent.run(prompt, mode).await?;
            println!("{}", result.output);
            if !result.success {
                std::process::exit(1);
            }
        }
        Commands::Serve { addr } => {
            let agent = Agent::new(model_config, i18n).await?;
            let state = sydra_server::ServerState::new(agent);
            run_server(&addr, state).await?;
        }
        Commands::Attach { session_id } => {
            println!("Attaching to session {session_id} (not yet implemented)");
        }
        Commands::Skills { action } => handle_skills(action).await?,
        Commands::Curator { action } => handle_curator(action).await?,
        Commands::Init { path } => handle_init(path).await?,
    }

    Ok(())
}

fn parse_mode(mode_str: &str, expiry: Option<String>, tokens: Option<u64>) -> anyhow::Result<Mode> {
    match mode_str {
        "code" => Ok(Mode::Code),
        "self-evolve" => Ok(Mode::SelfEvolve),
        "instinct" => {
            let expiry = expiry.unwrap_or_else(|| "1h".into());
            let expiry_dur = parse_duration(&expiry)?;
            let tokens = tokens.unwrap_or(50000);
            Ok(Mode::Instinct(InstinctConfig {
                expiry: expiry_dur,
                token_budget: tokens,
                time_budget: expiry_dur,
                disk_budget: 1024 * 1024 * 1024,
                network_budget: 100 * 1024 * 1024,
            }))
        }
        _ => anyhow::bail!("unknown mode: {mode_str}"),
    }
}

fn parse_duration(s: &str) -> anyhow::Result<std::time::Duration> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.len() - 1);
    let num: u64 = num.parse()?;
    match unit {
        "s" => Ok(std::time::Duration::from_secs(num)),
        "m" => Ok(std::time::Duration::from_secs(num * 60)),
        "h" => Ok(std::time::Duration::from_secs(num * 3600)),
        _ => anyhow::bail!("invalid duration: {s}"),
    }
}

fn load_model_config() -> anyhow::Result<sydra_models::ModelConfig> {
    // Priority: env vars > config file > defaults
    if let Ok(api_key) = std::env::var("SYDRA_API_KEY") {
        return Ok(sydra_models::ModelConfig {
            provider: sydra_models::ProviderKind::OpenAICompatible,
            model: std::env::var("SYDRA_MODEL").unwrap_or_else(|_| "gpt-4".into()),
            api_key: Some(api_key),
            base_url: std::env::var("SYDRA_BASE_URL").ok(),
            thinking: None,
        });
    }
    // Try config file
    let config_path = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sydra")
        .join("config.toml");
    if config_path.exists() {
        let content = std::fs::read_to_string(config_path)?;
        return Ok(toml::from_str(&content)?);
    }
    // Default: Ollama if available, else require API key
    anyhow::bail!("No model configured. Set SYDRA_API_KEY or create ~/.config/sydra/config.toml")
}

async fn handle_skills(action: SkillsAction) -> anyhow::Result<()> {
    match action {
        SkillsAction::List => println!("Skills list (not yet implemented)"),
        SkillsAction::View { name } => println!("View skill: {name}"),
        SkillsAction::Create { name, category } => println!("Create skill: {name} in {category}"),
        SkillsAction::Edit { name } => println!("Edit skill: {name}"),
        SkillsAction::Remove { name } => println!("Remove skill: {name}"),
        SkillsAction::Test { name } => println!("Test skill: {name}"),
    }
    Ok(())
}

async fn handle_curator(action: CuratorAction) -> anyhow::Result<()> {
    match action {
        CuratorAction::Run { dry_run } => println!("Curator run (dry_run={dry_run})"),
        CuratorAction::Status => println!("Curator status"),
        CuratorAction::Pause { resume } => println!("Curator pause (resume={resume})"),
    }
    Ok(())
}

async fn handle_init(path: PathBuf) -> anyhow::Result<()> {
    std::fs::create_dir_all(&path)?;
    std::fs::create_dir_all(path.join(".sydra").join("skills"))?;
    std::fs::create_dir_all(path.join(".sydra").join("memory"))?;
    std::fs::write(
        path.join(".sydra").join("config.toml"),
        include_str!("../../config/default.toml"),
    )?;
    println!("Initialized Sydra project at {}", path.display());
    Ok(())
}
