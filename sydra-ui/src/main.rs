//! Sydra native desktop UI entry point.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use slint::{Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;

    let sessions = Rc::new(VecModel::from(vec![SharedString::from("Welcome session")]));
    ui.set_sessions_model(ModelRc::from(sessions));

    let messages = Rc::new(VecModel::<SharedString>::from(Vec::new()));
    messages.push(SharedString::from(
        "Sydra is running natively. The agent loop arrives in Milestone 1.",
    ));
    ui.set_messages_model(ModelRc::from(messages.clone()));

    let weak = ui.as_weak();
    let messages_handle = messages.clone();
    ui.on_send(move |text: SharedString| {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        messages_handle.push(SharedString::from(format!("You: {text}")));
        messages_handle.push(SharedString::from(
            "Sydra: agent loop not wired yet (Milestone 1).",
        ));
        if let Some(ui) = weak.upgrade() {
            ui.set_input_text(SharedString::default());
            ui.set_status_text(SharedString::from(format!(
                "{} messages",
                messages_handle.row_count()
            )));
        }
    });

    ui.run()
}
