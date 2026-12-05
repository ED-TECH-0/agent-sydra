//! Sydra UI — Spatial glassmorphism desktop (Slint).

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

slint::include_modules!();

use slint::{ComponentHandle, Model, VecModel};
use std::sync::Arc;
use sydra_core::{Agent, InstinctConfig, Mode};
use sydra_i18n::I18n;

/// Main UI application state.
pub struct App {
    pub ui: ui::App,
    pub agent: Arc<tokio::sync::Mutex<Agent>>,
    pub i18n: Arc<I18n>,
    pub current_mode: Mode,
    pub instinct_config: Option<InstinctConfig>,
}

impl App {
    pub fn new(agent: Agent, i18n: I18n) -> Result<Self, slint::PlatformError> {
        let ui = ui::App::new()?;
        let app = Self {
            ui,
            agent: Arc::new(tokio::sync::Mutex::new(agent)),
            i18n: Arc::new(i18n),
            current_mode: Mode::Code,
            instinct_config: None,
        };
        app.setup_callbacks();
        Ok(app)
    }

    fn setup_callbacks(&self) {
        let ui = self.ui.as_weak();
        let agent = self.agent.clone();
        let i18n = self.i18n.clone();

        // Prompt submission
        self.ui.on_prompt_submitted(move |prompt, mode_str| {
            let ui = ui.clone();
            let agent = agent.clone();
            let i18n = i18n.clone();
            let mode = match mode_str.as_str() {
                "code" => Mode::Code,
                "self-evolve" => Mode::SelfEvolve,
                "instinct" => Mode::Instinct(InstinctConfig {
                    expiry: std::time::Duration::from_secs(3600),
                    token_budget: 50000,
                    time_budget: std::time::Duration::from_secs(3600),
                    disk_budget: 1024 * 1024 * 1024,
                    network_budget: 100 * 1024 * 1024,
                }),
                _ => Mode::Code,
            };

            slint::spawn_local(async move {
                let mut agent = agent.lock().await;
                if let Ok(result) = agent.run(prompt.to_string(), mode).await {
                    if let Some(ui) = ui.upgrade() {
                        ui.set_result(result.output.into());
                    }
                }
            });
        });

        // Mode switch
        self.ui.on_mode_changed(move |mode_str| {
            if let Some(ui) = ui.upgrade() {
                // Update mode indicator styling
                ui.set_mode_indicator(mode_str.into());
            }
        });

        // Instinct mode activation
        self.ui.on_instinct_activate(move |config_json| {
            if let Ok(config) = serde_json::from_str::<InstinctConfig>(&config_json) {
                // Validate and apply
            }
        });

        // Kill switch
        self.ui.on_kill_switch(move || {
            // Broadcast cancellation to all tasks
        });

        // Panel layout persistence
        self.ui.on_save_layout(move |layout_json| {
            std::fs::write("layout.workspace.ron", layout_json).ok();
        });

        self.ui
            .on_load_layout(move || std::fs::read_to_string("layout.workspace.ron").ok());
    }

    pub fn run(self) -> Result<(), slint::PlatformError> {
        self.ui.run()
    }
}

/// Glass panel theme tokens.
pub mod theme {
    use slint::Color;

    pub const CANVAS_DARK: Color = Color::from_rgb(0x0F, 0x10, 0x14);
    pub const CANVAS_LIGHT: Color = Color::from_rgb(0xFA, 0xFA, 0xFA);

    pub const GLASS_DARK: Color = Color::from_rgba_premultiplied(22, 23, 27, 0.72);
    pub const GLASS_LIGHT: Color = Color::from_rgba_premultiplied(250, 250, 250, 0.78);

    pub const GLASS_BORDER_DARK: Color = Color::from_rgba_premultiplied(52, 52, 54, 0.35);
    pub const GLASS_BORDER_LIGHT: Color = Color::from_rgba_premultiplied(200, 200, 200, 0.45);

    pub const TEXT_DARK: Color = Color::from_rgb(0xEA, 0xEA, 0xEA);
    pub const TEXT_LIGHT: Color = Color::from_rgb(0x1A, 0x1A, 0x1A);

    pub const ACCENT: Color = Color::from_rgb(0x2D, 0x81, 0xFF);
    pub const ACCENT_INK: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);

    pub const SUCCESS: Color = Color::from_rgb(0x3F, 0xB2, 0x7F);
    pub const DANGER: Color = Color::from_rgb(0xE0, 0x52, 0x52);

    pub fn glass_panel_dark() -> slint::Brush {
        slint::Brush::Solid(GLASS_DARK)
    }

    pub fn glass_panel_light() -> slint::Brush {
        slint::Brush::Solid(GLASS_LIGHT)
    }
}

/// Panel types in the spatial canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Chat,
    Editor,
    Terminal,
    Timeline,
    Files,
    Skills,
    Memory,
    ModeBudget,
}

impl PanelKind {
    pub fn title(&self) -> &'static str {
        match self {
            PanelKind::Chat => "Chat",
            PanelKind::Editor => "Editor",
            PanelKind::Terminal => "Terminal",
            PanelKind::Timeline => "Timeline",
            PanelKind::Files => "Files",
            PanelKind::Skills => "Skills",
            PanelKind::Memory => "Memory",
            PanelKind::ModeBudget => "Mode & Budget",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            PanelKind::Chat => "💬",
            PanelKind::Editor => "📝",
            PanelKind::Terminal => "🐚",
            PanelKind::Timeline => "⚡",
            PanelKind::Files => "📁",
            PanelKind::Skills => "🧠",
            PanelKind::Memory => "📊",
            PanelKind::ModeBudget => "⚙️",
        }
    }
}
