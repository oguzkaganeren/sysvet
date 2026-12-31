use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn ensure_parent_dir(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

pub fn write_file_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    ensure_parent_dir(path)?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sysvet");
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));
    if let Err(err) = fs::write(&tmp_path, data) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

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
        serde_json::from_str::<Self>(&raw)
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn sanitized(mut self) -> Self {
        self.ignored_checks = self
            .ignored_checks
            .into_iter()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty())
            .collect();
        self.ignored_checks.sort();
        self.ignored_checks.dedup();
        self
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        let data = serde_json::to_string_pretty(self)?;
        write_file_atomic(path, &data)
    }

    pub fn is_ignored(&self, check_id: &str) -> bool {
        let needle = check_id.trim();
        self.ignored_checks.iter().any(|id| id == needle)
    }

    pub fn toggle_ignored(&mut self, check_id: &str) {
        let trimmed = check_id.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(pos) = self.ignored_checks.iter().position(|id| id == trimmed) {
            self.ignored_checks.remove(pos);
        } else {
            self.ignored_checks.push(trimmed.to_string());
            self.ignored_checks.sort();
            self.ignored_checks.dedup();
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

    #[test]
    fn load_sanitizes_ignored_checks_and_save_leaves_no_temp_files() {
        assert!(ensure_parent_dir(Path::new("bare.json")).is_ok());

        let dir = std::env::temp_dir().join(format!("sysvet-settings-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"ignored_checks":["  hygiene.firewall ","","arch.news","hygiene.firewall","   "]}"#,
        )
        .unwrap();

        let mut loaded = AppSettings::load_from(&path);
        assert_eq!(
            loaded.ignored_checks,
            vec!["arch.news".to_string(), "hygiene.firewall".to_string()]
        );

        loaded.toggle_ignored("   ");
        loaded.toggle_ignored(" arch.news ");
        assert_eq!(loaded.ignored_checks, vec!["hygiene.firewall".to_string()]);

        loaded.save_to(&path).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
