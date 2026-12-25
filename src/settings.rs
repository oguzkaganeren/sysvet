use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Tr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotifyLevel {
    #[default]
    RegressionsOnly,
    WarningsAndErrors,
    ErrorsOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppSettings {
    pub language: Language,
    pub theme: ThemePreference,
    pub check_on_login: bool,
    pub notify_level: NotifyLevel,
    pub ignored_checks: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: ThemePreference::Dark,
            check_on_login: false,
            notify_level: NotifyLevel::RegressionsOnly,
            ignored_checks: Vec::new(),
        }
    }
}

impl AppSettings {
    pub fn config_path() -> Option<PathBuf> {
        let base = dirs::config_dir()?;
        Some(base.join("sysvet").join("config.json"))
    }

    pub fn load() -> Self {
        Self::config_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)?;
        fs::write(path, data)
    }

    pub fn is_ignored(&self, check_id: &str) -> bool {
        self.ignored_checks.iter().any(|id| id == check_id)
    }

    pub fn toggle_ignored(&mut self, check_id: &str) {
        if let Some(pos) = self.ignored_checks.iter().position(|id| id == check_id) {
            self.ignored_checks.remove(pos);
        } else {
            self.ignored_checks.push(check_id.to_string());
            self.ignored_checks.sort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_settings_to_disk() {
        let path = std::env::temp_dir().join("sysvet-test-settings.json");
        let settings = AppSettings {
            language: Language::Tr,
            theme: ThemePreference::Light,
            check_on_login: true,
            notify_level: NotifyLevel::WarningsAndErrors,
            ignored_checks: vec!["hygiene.firewall".into()],
        };
        settings.save_to(&path).unwrap();
        let loaded = AppSettings::load_from(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(loaded, settings);
        assert!(loaded.is_ignored("hygiene.firewall"));
    }
}
