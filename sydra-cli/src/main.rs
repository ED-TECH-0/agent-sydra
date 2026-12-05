//! Sydra CLI — Command-line interface for the Sydra AI agent workspace.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::info;

/// Sydra — Local-first AI Agent Workspace
#[derive(Parser)]
#[command(name = "sydra")]
#[command(about = "Sydra - Local-first AI Agent Workspace", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a prompt in Code mode
    Run {
        /// The prompt to execute
        prompt: String,
        /// Mode to run in
        #[arg(short, long, default_value = "code")]
        mode: String,
    },
    /// Start the local API server
    Serve {
        /// Bind address
        #[arg(long, default_value = "127.0.0.1:3000")]
        bind: String,
    },
    /// Attach to an existing session
    Attach {
        /// Session ID
        session_id: String,
    },
    /// List available skills
    Skills,
    /// Run the skill curator
    Curator,
    /// Initialize a new project
    Init {
        /// Directory to initialize
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt::init();

    match cli.command {
        Commands::Run { prompt, mode } => {
            info!("Running prompt in {} mode: {}", mode, prompt);
            run_prompt(&prompt, &mode).await?;
        }
        Commands::Serve { bind } => {
            info!("Starting Sydra server on {}", bind);
            run_server(&bind).await?;
        }
        Commands::Attach { session_id } => {
            info!("Attaching to session: {}", session_id);
            attach_session(&session_id).await?;
        }
        Commands::Skills => {
            list_skills().await?;
        }
        Commands::Curator => {
            run_curator().await?;
        }
        Commands::Init { dir } => {
            info!("Initializing project in: {:?}", dir);
            init_project(&dir)?;
        }
    }

    Ok(())
}

async fn run_prompt(prompt: &str, mode: &str) -> Result<()> {
    let mode_enum = match mode {
        "code" => sydra_core::Mode::Code,
        "self-evolve" => sydra_core::Mode::SelfEvolve,
        "instinct" => sydra_core::Mode::Instinct,
        _ => sydra_core::Mode::Code,
    };

    info!("Prompt: {}", prompt);
    info!("Mode: {:?}", mode_enum);

    // Placeholder — full agent loop will be wired in later milestones
    println!("Sydra received prompt: {}", prompt);
    println!("Mode: {}", mode);
    println!("Agent loop coming in Milestone 1");

    Ok(())
}

async fn run_server(bind: &str) -> Result<()> {
    let state = sydra_server::ServerState {
        sessions: std::sync::Arc::new(tokio::sync::RwLock::new(std::collections::HashMap::new())),
        event_tx: tokio::sync::broadcast::channel(100).0,
        auth_token: None,
    };

    let addr: std::net::SocketAddr = bind.parse()?;
    sydra_server::run(state, addr).await?;

    Ok(())
}

async fn attach_session(session_id: &str) -> Result<()> {
    println!("Attaching to session: {}", session_id);
    Ok(())
}

async fn list_skills() -> Result<()> {
    println!("Available skills:");
    println!("  (none yet - skills will be loaded from skills/ directory)");
    Ok(())
}

async fn run_curator() -> Result<()> {
    println!("Skill curator coming in Milestone 2");
    Ok(())
}

fn init_project(dir: &PathBuf) -> Result<()> {
    std::fs::create_dir_all(dir.join("skills"))?;
    std::fs::create_dir_all(dir.join("checkpoints"))?;
    println!("Initialized Sydra project in {:?}", dir);
    Ok(())
}
