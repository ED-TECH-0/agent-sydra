//! Sydra i18n — Simple internationalization with placeholder support.

#![allow(clippy::all, missing_docs, unused, dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

/// Internationalization manager.
pub struct I18n {
    locales: HashMap<String, Arc<LocaleData>>,
    default_locale: String,
}

/// Locale data — parsed FTL file contents.
#[derive(Clone, Default)]
pub struct LocaleData {
    messages: HashMap<String, String>,
}

impl I18n {
    pub fn new() -> Self {
        let mut locales = HashMap::new();

        // Load English locale from embedded FTL content
        let mut messages = HashMap::new();
        for line in include_str!("locales/en.ftl").lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(pos) = line.find('=') {
                let key = line[..pos].trim().to_string();
                let value = line[pos + 1..].trim().to_string();
                messages.insert(key, value);
            }
        }

        locales.insert("en".to_string(), Arc::new(LocaleData { messages }));

        Self {
            locales,
            default_locale: "en".to_string(),
        }
    }

    /// Translate a message by ID with optional arguments for placeholder replacement.
    pub fn t(
        &self,
        id: &str,
        locale: Option<&str>,
        args: Option<&HashMap<String, String>>,
    ) -> String {
        let locale = locale.unwrap_or(&self.default_locale);
        let locale_data = self
            .locales
            .get(locale)
            .or_else(|| self.locales.get(&self.default_locale));

        if let Some(data) = locale_data {
            if let Some(message) = data.messages.get(id) {
                let mut result = message.clone();
                if let Some(args) = args {
                    for (key, value) in args {
                        result = result.replace(&format!("{{{}}}", key), value);
                    }
                }
                return result;
            }
        }

        // Fallback: return the ID itself
        id.to_string()
    }

    /// Get the default locale.
    pub fn default_locale(&self) -> &str {
        &self.default_locale
    }
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}
