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
    let sample = vec![CustomCheckSpec {
        id: "custom.home_exists".into(),
        title: "Home directory accessible".into(),
        kind: CustomCheckKind::PathExists {
            path: "/home".into(),
        },
        fail_severity: Severity::Warn,
        fix_hint: Some("Verify /home is mounted.".into()),
        fix_command: Some("ls -la /home".into()),
    }];
    let data = serde_json::to_string_pretty(&sample).map_err(|e| e.to_string())?;
    crate::settings::write_file_atomic(&path, &data).map_err(|e| e.to_string())?;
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

fn unescape_proc_mount_path(raw: &str) -> String {
    raw.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn normalize_mount_path(path: &str) -> &str {
    let trimmed = path.trim();
    if trimmed == "/" {
        return "/";
    }
    let stripped = trimmed.trim_end_matches('/');
    if stripped.is_empty() && trimmed.starts_with('/') {
        "/"
    } else {
        stripped
    }
}

fn is_mount_present_in(mounts_content: &str, target: &str) -> bool {
    let normalized_target = normalize_mount_path(target);
    if normalized_target.is_empty() {
        return false;
    }
    mounts_content.lines().any(|line| {
        line.split_whitespace()
            .nth(1)
            .is_some_and(|mp| normalize_mount_path(&unescape_proc_mount_path(mp)) == normalized_target)
    })
}

fn evaluate_spec(spec: CustomCheckSpec) -> CheckResult {
    let (ok, ok_msg, fail_msg) = match &spec.kind {
        CustomCheckKind::ServiceActive { unit, user } => {
            let trimmed = unit.trim();
            if trimmed.is_empty() || trimmed.starts_with('-') {
                (
                    false,
                    String::new(),
                    format!("Invalid service unit name '{unit}'"),
                )
            } else {
                let args: Vec<&str> = if *user {
                    vec!["--user", "is-active", "--", trimmed]
                } else {
                    vec!["is-active", "--", trimmed]
                };
                let active = run_cmd("systemctl", &args)
                    .is_some_and(|o| o.stdout.trim() == "active");
                (
                    active,
                    format!("Service {trimmed} is active"),
                    format!("Service {trimmed} is not active"),
                )
            }
        }
        CustomCheckKind::PathExists { path } => {
            let trimmed = path.trim();
            let exists = !trimmed.is_empty() && Path::new(trimmed).exists();
            (
                exists,
                format!("Path {trimmed} exists"),
                format!("Path {trimmed} was not found"),
            )
        }
        CustomCheckKind::MountPresent { mount_point } => {
            let mounted = fs::read_to_string("/proc/mounts")
                .map(|m| is_mount_present_in(&m, mount_point))
                .unwrap_or(false);
            (
                mounted,
                format!("Mount {mount_point} is mounted"),
                format!("Mount {mount_point} is not mounted"),
            )
        }
        CustomCheckKind::CommandSucceeds { command } => {
            let trimmed = command.trim();
            if trimmed.is_empty() {
                (
                    false,
                    String::new(),
                    "Empty command in custom check".to_string(),
                )
            } else {
                let passed = run_cmd("bash", &["-c", trimmed]).is_some_and(|o| o.success);
                (
                    passed,
                    format!("Command succeeded: {trimmed}"),
                    format!("Command failed: {trimmed}"),
                )
            }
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
        res.fix_hint = spec
            .fix_hint
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty());
        res.fix_command = spec
            .fix_command
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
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

    #[test]
    fn mount_matcher_unescapes_spaces_and_rejects_invalid_service_unit() {
        let mounts = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /mnt/My\\040Backup\\040Drive btrfs rw 0 0\n";
        assert!(is_mount_present_in(mounts, "/"));
        assert!(is_mount_present_in(mounts, "///"));
        assert!(is_mount_present_in(mounts, "/mnt/My Backup Drive"));
        assert!(is_mount_present_in(mounts, "/mnt/My Backup Drive/"));
        assert!(!is_mount_present_in(mounts, "/mnt/Missing"));
        assert!(!is_mount_present_in(mounts, "   "));

        let bad_unit = evaluate_spec(CustomCheckSpec {
            id: "custom.bad_unit".into(),
            title: "Bad unit".into(),
            kind: CustomCheckKind::ServiceActive {
                unit: "--help".into(),
                user: false,
            },
            fail_severity: Severity::Fail,
            fix_hint: None,
            fix_command: None,
        });
        assert_eq!(bad_unit.severity, Severity::Fail);
        assert!(bad_unit.summary.contains("Invalid service unit"));

        let empty_cmd = evaluate_spec(CustomCheckSpec {
            id: "custom.empty_cmd".into(),
            title: "Empty cmd".into(),
            kind: CustomCheckKind::CommandSucceeds {
                command: "   ".into(),
            },
            fail_severity: Severity::Warn,
            fix_hint: Some("   ".into()),
            fix_command: Some("  systemctl restart foo  ".into()),
        });
        assert_eq!(empty_cmd.severity, Severity::Warn);
        assert!(empty_cmd.summary.contains("Empty command"));
        assert_eq!(empty_cmd.fix_hint, None);
        assert_eq!(
            empty_cmd.fix_command.as_deref(),
            Some("systemctl restart foo")
        );
    }
}
