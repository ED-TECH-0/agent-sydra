//! Sydra I18n — English via Fluent (fluent-bundle). Ready for additional languages.

#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use fluent_bundle::{FluentBundle, FluentResource, FluentError};
use fluent_syntax::parser::{parse, ParserError};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use unic_langid::LanguageIdentifier;

/// Internationalization service.
pub struct I18n {
    bundles: HashMap<LanguageIdentifier, Arc<Mutex<FluentBundle<FluentResource>>>>,
    default_lang: LanguageIdentifier,
}

impl I18n {
    pub fn new(locales_dir: &Path) -> Result<Self, I18nError> {
        let mut bundles = HashMap::new();
        let default_lang: LanguageIdentifier = "en-US".parse().unwrap();

        // Load English (bundled)
        let en_ftl = include_str!("../locales/en.ftl");
        let res = FluentResource::try_new(en_ftl.to_string())
            .map_err(|(_, e)| I18nError::Parse(format_fluent_errors(e)))?;
        let mut bundle = FluentBundle::new(vec![default_lang.clone()]);
        bundle
            .add_resource(res)
            .map_err(|e| I18nError::Bundle(format_fluent_errors(e)))?;
        bundles.insert(
            default_lang.clone(),
            Arc::new(Mutex::new(bundle)),
        );

        // Load additional languages from disk
        if locales_dir.exists() {
            for entry in std::fs::read_dir(locales_dir).map_err(I18nError::Io)? {
                let entry = entry.map_err(I18nError::Io)?;
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("ftl") {
                    let lang_code = path.file_stem().and_then(|s| s.to_str()).unwrap_or("en");
                    let lang: LanguageIdentifier =
                        lang_code.parse().unwrap_or(default_lang.clone());
                    let content = std::fs::read_to_string(&path).map_err(I18nError::Io)?;
                    let res = FluentResource::try_new(content)
                        .map_err(|(_, e)| I18nError::Parse(format_fluent_errors(e)))?;
                    let mut bundle = FluentBundle::new(vec![lang.clone()]);
                    bundle
                        .add_resource(res)
                        .map_err(|e| I18nError::Bundle(format_fluent_errors(e)))?;
                    bundles.insert(lang, Arc::new(Mutex::new(bundle)));
                }
            }
        }

        Ok(Self {
            bundles,
            default_lang,
        })
    }

    pub fn t(&self, key: &str, args: Option<&fluent_bundle::FluentArgs>) -> String {
        self.t_lang(&self.default_lang, key, args)
    }

    pub fn t_lang(
        &self,
        lang: &LanguageIdentifier,
        key: &str,
        args: Option<&fluent_bundle::FluentArgs>,
    ) -> String {
        let bundle = self
            .bundles
            .get(lang)
            .or_else(|| self.bundles.get(&self.default_lang));
        if let Some(bundle) = bundle {
            let bundle = bundle.lock().unwrap();
            if let Some(msg) = bundle.get_message(key) {
                if let Some(pattern) = msg.value() {
                    let mut errors = vec![];
                    let value = bundle.format_pattern(pattern, args, &mut errors);
                    return value.to_string();
                }
            }
        }
        key.to_string()
    }

    pub fn available_languages(&self) -> Vec<LanguageIdentifier> {
        self.bundles.keys().cloned().collect()
    }

    pub fn set_language(&mut self, lang: LanguageIdentifier) -> bool {
        if self.bundles.contains_key(&lang) {
            self.default_lang = lang;
            true
        } else {
            false
        }
    }
}

fn format_fluent_errors<E: std::fmt::Display>(errors: Vec<E>) -> String {
    errors
        .into_iter()
        .map(|e| e.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Fluent parse error: {0}")]
    Parse(String),
    #[error("Fluent bundle error: {0}")]
    Bundle(String),
}