use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::checks::systemd::parse_boot_total_seconds;
use crate::model::{DiagnosticReport, Severity};

const MAX_SNAPSHOTS: usize = 10;

fn default_score() -> u8 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootSnapshot {
    pub boot_id: String,
    pub timestamp: String,
    pub kernel_version: String,
    #[serde(default = "default_score")]
    pub health_score: u8,
    pub boot_seconds: Option<f64>,
    pub failing_checks: Vec<String>,
    pub warning_checks: Vec<String>,
    pub loaded_modules: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BootDiff {
    pub previous_boot_id: String,
    pub previous_timestamp: String,
    pub kernel_changed: Option<(String, String)>,
    pub newly_failing_checks: Vec<String>,
    pub newly_warning_checks: Vec<String>,
    pub resolved_checks: Vec<String>,
    pub boot_time_delta_secs: Option<f64>,
    pub missing_modules: Vec<String>,
}

impl BootDiff {
    pub fn has_regressions(&self) -> bool {
        !self.newly_failing_checks.is_empty()
            || !self.newly_warning_checks.is_empty()
            || self.boot_time_delta_secs.is_some_and(|d| d >= 10.0)
    }

    pub fn has_any_changes(&self) -> bool {
        self.kernel_changed.is_some()
            || !self.newly_failing_checks.is_empty()
            || !self.newly_warning_checks.is_empty()
            || !self.resolved_checks.is_empty()
            || self.boot_time_delta_secs.is_some_and(|d| d.abs() >= 3.0)
            || !self.missing_modules.is_empty()
    }

    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some((old_k, new_k)) = &self.kernel_changed {
            lines.push(format!("Kernel updated: {old_k} -> {new_k}"));
        }
        if !self.newly_failing_checks.is_empty() {
            lines.push(format!(
                "New failures since last boot: {}",
                self.newly_failing_checks.join(", ")
            ));
        }
        if !self.newly_warning_checks.is_empty() {
            lines.push(format!(
                "New warnings since last boot: {}",
                self.newly_warning_checks.join(", ")
            ));
        }
        if !self.resolved_checks.is_empty() {
            lines.push(format!(
                "Resolved since last boot: {}",
                self.resolved_checks.join(", ")
            ));
        }
        if let Some(delta) = self.boot_time_delta_secs
            && delta.abs() >= 3.0
        {
            if delta > 0.0 {
                lines.push(format!("Boot time slower by +{delta:.1}s"));
            } else {
                lines.push(format!("Boot time faster by {:.1}s", delta.abs()));
            }
        }
        if !self.missing_modules.is_empty() {
            let preview: Vec<&str> = self
                .missing_modules
                .iter()
                .take(8)
                .map(String::as_str)
                .collect();
            let extra = self.missing_modules.len().saturating_sub(preview.len());
            if extra > 0 {
                lines.push(format!(
                    "Modules no longer loaded: {} (+{extra} more)",
                    preview.join(", ")
                ));
            } else {
                lines.push(format!("Modules no longer loaded: {}", preview.join(", ")));
            }
        }
        lines
    }
}

pub fn snapshots_path() -> Option<PathBuf> {
    let base = dirs::data_local_dir()?;
    Some(base.join("sysvet").join("snapshots.json"))
}

pub fn capture_snapshot(report: &DiagnosticReport) -> BootSnapshot {
    let boot_seconds = report
        .checks
        .iter()
        .find(|c| c.id == "systemd.boot_time")
        .and_then(|c| parse_boot_total_seconds(&c.summary));

    let failing_checks = report
        .checks
        .iter()
        .filter(|c| c.severity == Severity::Fail)
        .map(|c| c.id.clone())
        .collect();

    let warning_checks = report
        .checks
        .iter()
        .filter(|c| c.severity == Severity::Warn)
        .map(|c| c.id.clone())
        .collect();

    BootSnapshot {
        boot_id: report.system.boot_id.clone(),
        timestamp: report.timestamp.clone(),
        kernel_version: report.system.kernel_version.clone(),
        health_score: report.health_score(&[]),
        boot_seconds,
        failing_checks,
        warning_checks,
        loaded_modules: read_loaded_modules(),
    }
}

pub fn load_history() -> Vec<BootSnapshot> {
    let Some(path) = snapshots_path() else {
        return Vec::new();
    };
    let mut list = load_snapshots(&path);
    list.reverse();
    list
}

fn read_loaded_modules() -> Vec<String> {
    let Ok(content) = fs::read_to_string("/proc/modules") else {
        return Vec::new();
    };
    let mut mods: Vec<String> = content
        .lines()
        .filter_map(|line| line.split_whitespace().next().map(str::to_string))
        .collect();
    mods.sort();
    mods.dedup();
    mods
}

pub fn compute_diff(previous: &BootSnapshot, current: &BootSnapshot) -> BootDiff {
    let kernel_changed = if previous.kernel_version != current.kernel_version {
        Some((
            previous.kernel_version.clone(),
            current.kernel_version.clone(),
        ))
    } else {
        None
    };

    let prev_fail: HashSet<&str> = previous.failing_checks.iter().map(String::as_str).collect();
    let prev_warn: HashSet<&str> = previous.warning_checks.iter().map(String::as_str).collect();
    let curr_fail: HashSet<&str> = current.failing_checks.iter().map(String::as_str).collect();
    let curr_warn: HashSet<&str> = current.warning_checks.iter().map(String::as_str).collect();

    let mut newly_failing_checks: Vec<String> = curr_fail
        .iter()
        .filter(|id| !prev_fail.contains(**id))
        .map(|id| (*id).to_string())
        .collect();
    newly_failing_checks.sort();

    let mut newly_warning_checks: Vec<String> = curr_warn
        .iter()
        .filter(|id| !prev_warn.contains(**id) && !prev_fail.contains(**id))
        .map(|id| (*id).to_string())
        .collect();
    newly_warning_checks.sort();

    let mut resolved_checks: Vec<String> = prev_fail
        .union(&prev_warn)
        .filter(|id| !curr_fail.contains(**id) && !curr_warn.contains(**id))
        .map(|id| (*id).to_string())
        .collect();
    resolved_checks.sort();

    let boot_time_delta_secs = match (previous.boot_seconds, current.boot_seconds) {
        (Some(prev), Some(curr)) => Some(curr - prev),
        _ => None,
    };

    let curr_mods: HashSet<&str> = current.loaded_modules.iter().map(String::as_str).collect();
    let mut missing_modules: Vec<String> = previous
        .loaded_modules
        .iter()
        .filter(|m| !curr_mods.contains(m.as_str()))
        .cloned()
        .collect();
    missing_modules.sort();
    missing_modules.truncate(20);

    BootDiff {
        previous_boot_id: previous.boot_id.clone(),
        previous_timestamp: previous.timestamp.clone(),
        kernel_changed,
        newly_failing_checks,
        newly_warning_checks,
        resolved_checks,
        boot_time_delta_secs,
        missing_modules,
    }
}

pub fn record_and_diff(report: &DiagnosticReport) -> Option<BootDiff> {
    let path = snapshots_path()?;
    record_and_diff_at(&path, report)
}

pub fn record_and_diff_at(path: &Path, report: &DiagnosticReport) -> Option<BootDiff> {
    let current = capture_snapshot(report);
    let mut history = load_snapshots(path);

    let previous = history
        .iter()
        .rev()
        .find(|s| s.boot_id != current.boot_id)
        .cloned();

    let diff = previous.as_ref().map(|prev| compute_diff(prev, &current));

    if let Some(existing) = history.iter_mut().find(|s| s.boot_id == current.boot_id) {
        *existing = current;
    } else {
        history.push(current);
        if history.len() > MAX_SNAPSHOTS {
            let drop_count = history.len() - MAX_SNAPSHOTS;
            history.drain(0..drop_count);
        }
    }

    let _ = save_snapshots(path, &history);
    diff
}

fn load_snapshots(path: &Path) -> Vec<BootSnapshot> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_snapshots(path: &Path, snapshots: &[BootSnapshot]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_string_pretty(snapshots)?;
    fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_kernel_regression_and_resolution_diff() {
        let prev = BootSnapshot {
            boot_id: "boot-1".into(),
            timestamp: "2026-12-24T10:00:00Z".into(),
            kernel_version: "7.3.9-cachyos".into(),
            health_score: 72,
            boot_seconds: Some(12.0),
            failing_checks: vec!["arch.pacman_lock".into()],
            warning_checks: vec!["hygiene.firewall".into()],
            loaded_modules: vec!["amdgpu".into(), "iwlwifi".into(), "btusb".into()],
        };
        let curr = BootSnapshot {
            boot_id: "boot-2".into(),
            timestamp: "2026-12-25T10:00:00Z".into(),
            kernel_version: "7.4.0-cachyos".into(),
            health_score: 66,
            boot_seconds: Some(25.5),
            failing_checks: vec!["drivers.dkms".into()],
            warning_checks: vec!["hygiene.firewall".into(), "arch.pacnew".into()],
            loaded_modules: vec!["amdgpu".into(), "iwlwifi".into()],
        };

        let diff = compute_diff(&prev, &curr);
        assert_eq!(
            diff.kernel_changed,
            Some(("7.3.9-cachyos".into(), "7.4.0-cachyos".into()))
        );
        assert_eq!(diff.newly_failing_checks, vec!["drivers.dkms"]);
        assert_eq!(diff.newly_warning_checks, vec!["arch.pacnew"]);
        assert_eq!(diff.resolved_checks, vec!["arch.pacman_lock"]);
        assert_eq!(diff.missing_modules, vec!["btusb"]);
        assert!(diff.has_regressions());
        assert!((diff.boot_time_delta_secs.unwrap() - 13.5).abs() < 0.01);
    }
}
