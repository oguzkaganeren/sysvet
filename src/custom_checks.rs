use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CustomCheckKind {
    ServiceActive { unit: String, #[serde(default)] user: bool },
    PathExists { path: String },
    MountPresent { mount_point: String },
    CommandSucceeds { command: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomCheckSpec {
    pub id: String,
    pub title: String,
    #[serde(flatten)]
    pub kind: CustomCheckKind,
    #[serde(default = "default_warn")]
    pub fail_severity: Severity,
    #[serde(default)]
    pub fix_hint: Option<String>,
    #[serde(default)]
    pub fix_command: Option<String>,
}

fn default_warn() -> Severity {
    Severity::Warn
}

pub fn custom_checks_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("sysvet").join("custom_checks.json"))
}

pub fn init_template() -> Result<PathBuf, String> {
    let path = custom_checks_path().ok_or_else(|| "Could not determine config dir".to_string())?;
    if path.exists() {
        return Ok(path);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let sample = vec![
        CustomCheckSpec {
            id: "custom.home_exists".into(),
            title: "Home directory accessible".into(),
            kind: CustomCheckKind::PathExists {
                path: "/home".into(),
            },
            fail_severity: Severity::Warn,
            fix_hint: Some("Verify /home is mounted.".into()),
            fix_command: Some("ls -la /home".into()),
        },
    ];
    let data = serde_json::to_string_pretty(&sample).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn run_custom_checks() -> Vec<CheckResult> {
    let Some(path) = custom_checks_path() else {
        return Vec::new();
    };
    run_custom_checks_from(&path)
}

pub fn run_custom_checks_from(path: &Path) -> Vec<CheckResult> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(specs) = serde_json::from_str::<Vec<CustomCheckSpec>>(&raw) else {
        return vec![CheckResult::new(
            "custom.parse_error",
            Category::SystemHygiene,
            Severity::Warn,
            "Invalid custom_checks.json format",
            format!("Could not parse {}", path.display()),
        )];
    };

    specs.into_iter().map(evaluate_spec).collect()
}

fn evaluate_spec(spec: CustomCheckSpec) -> CheckResult {
    let (ok, ok_msg, fail_msg) = match &spec.kind {
        CustomCheckKind::ServiceActive { unit, user } => {
            let args: Vec<&str> = if *user {
                vec!["--user", "is-active", unit.as_str()]
            } else {
                vec!["is-active", unit.as_str()]
            };
            let active = run_cmd("systemctl", &args)
                .is_some_and(|o| o.stdout.trim() == "active");
            (
                active,
                format!("Service {unit} is active"),
                format!("Service {unit} is not active"),
            )
        }
        CustomCheckKind::PathExists { path } => {
            let exists = Path::new(path).exists();
            (
                exists,
                format!("Path {path} exists"),
                format!("Path {path} was not found"),
            )
        }
        CustomCheckKind::MountPresent { mount_point } => {
            let mounted = fs::read_to_string("/proc/mounts")
                .map(|m| {
                    m.lines().any(|l| {
                        l.split_whitespace()
                            .nth(1)
                            .is_some_and(|mp| mp == mount_point)
                    })
                })
                .unwrap_or(false);
            (
                mounted,
                format!("Mount {mount_point} is mounted"),
                format!("Mount {mount_point} is not mounted"),
            )
        }
        CustomCheckKind::CommandSucceeds { command } => {
            let passed = run_cmd("bash", &["-c", command]).is_some_and(|o| o.success);
            (
                passed,
                format!("Command succeeded: {command}"),
                format!("Command failed: {command}"),
            )
        }
    };

    if ok {
        CheckResult::new(
            spec.id,
            Category::SystemHygiene,
            Severity::Pass,
            spec.title,
            ok_msg,
        )
    } else {
        let mut res = CheckResult::new(
            spec.id,
            Category::SystemHygiene,
            spec.fail_severity,
            spec.title,
            fail_msg,
        );
        if let Some(hint) = spec.fix_hint {
            res = res.with_fix(hint, spec.fix_command);
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_custom_path_check_from_json() {
        let path = std::env::temp_dir().join("sysvet-custom-checks-test.json");
        let json = r#"[
            {
                "id": "custom.root_exists",
                "title": "Root exists",
                "type": "path_exists",
                "path": "/"
            },
            {
                "id": "custom.missing_path",
                "title": "Missing test path",
                "type": "path_exists",
                "path": "/nonexistent-sysvet-test-path",
                "fail_severity": "fail"
            }
        ]"#;
        fs::write(&path, json).unwrap();
        let results = run_custom_checks_from(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].severity, Severity::Pass);
        assert_eq!(results[1].severity, Severity::Fail);
    }
}
