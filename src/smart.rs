use std::fs;

use serde_json::Value;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

/// Runs an on-demand privileged SMART health scan via `pkexec smartctl`.
pub fn run_deep_smart_scan() -> Vec<CheckResult> {
    let devices = discover_physical_disks();
    if devices.is_empty() {
        return vec![CheckResult::new(
            "storage.smart",
            Category::Storage,
            Severity::Info,
            "No physical disks found for SMART scan",
            "Could not discover /dev/nvme* or /dev/sd* block devices",
        )];
    }

    if run_cmd("which", &["smartctl"]).is_none_or(|o| !o.success) {
        return vec![
            CheckResult::new(
                "storage.smart",
                Category::Storage,
                Severity::Info,
                "smartmontools not installed",
                "Install smartmontools to run deep NVMe/SATA SMART health checks",
            )
            .with_fix("Install smartmontools.", Some("sudo pacman -S smartmontools")),
        ];
    }

    let mut results = Vec::new();
    for dev in devices {
        let out = run_cmd("pkexec", &["smartctl", "--json=c", "-H", "-A", &dev]);
        match out {
            Some(output) if !output.stdout.trim().is_empty() => {
                results.push(parse_smartctl_json(&dev, &output.stdout));
            }
            _ => {
                results.push(CheckResult::new(
                    format!("storage.smart.{dev}"),
                    Category::Storage,
                    Severity::Info,
                    format!("SMART scan cancelled or unavailable for {dev}"),
                    "Authentication was cancelled or the drive does not expose SMART data",
                ));
            }
        }
    }
    results
}

fn discover_physical_disks() -> Vec<String> {
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return Vec::new();
    };
    let mut disks = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if (name.starts_with("nvme") && name.ends_with("n1")) || name.starts_with("sd") {
            disks.push(format!("/dev/{name}"));
        }
    }
    disks.sort();
    disks
}

pub fn parse_smartctl_json(device: &str, json_str: &str) -> CheckResult {
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return CheckResult::new(
            format!("storage.smart.{device}"),
            Category::Storage,
            Severity::Info,
            format!("Could not parse SMART data for {device}"),
            "smartctl returned non-JSON output",
        );
    };

    let model = val
        .get("model_name")
        .and_then(Value::as_str)
        .unwrap_or(device);
    let passed = val
        .pointer("/smart_status/passed")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let temp = val
        .pointer("/temperature/current")
        .and_then(Value::as_i64);
    let pct_used = val
        .pointer("/nvme_smart_health_information_log/percentage_used")
        .and_then(Value::as_u64);
    let media_errors = val
        .pointer("/nvme_smart_health_information_log/media_errors")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let mut notes = vec![device.to_string()];
    if let Some(u) = pct_used {
        notes.push(format!("{u}% lifetime wear used"));
    }
    if let Some(t) = temp {
        notes.push(format!("{t}°C"));
    }
    if media_errors > 0 {
        notes.push(format!("{media_errors} hardware error(s)"));
    } else {
        notes.push("0 hardware errors".to_string());
    }

    if !passed || media_errors > 0 {
        CheckResult::new(
            format!("storage.smart.{device}"),
            Category::Storage,
            Severity::Fail,
            format!("Disk hardware fault detected on {model}"),
            notes.join(" • "),
        )
        .with_fix(
            "Back up important data immediately and inspect full disk health diagnostics.",
            Some(format!("sudo smartctl -a {device}")),
        )
    } else if pct_used.is_some_and(|u| u >= 85) {
        CheckResult::new(
            format!("storage.smart.{device}"),
            Category::Storage,
            Severity::Warn,
            format!("High SSD lifetime wear on {model}"),
            notes.join(" • "),
        )
        .with_fix(
            "Your SSD has used most of its rated write lifespan. Keep regular backups.",
            Some(format!("sudo smartctl -a {device}")),
        )
    } else {
        CheckResult::new(
            format!("storage.smart.{device}"),
            Category::Storage,
            Severity::Pass,
            format!("Disk hardware healthy: {model}"),
            notes.join(" • "),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvme_smart_json_health() {
        let sample = r#"{
            "model_name": "Samsung SSD 990 PRO",
            "smart_status": { "passed": true },
            "temperature": { "current": 41 },
            "nvme_smart_health_information_log": {
                "percentage_used": 4,
                "media_errors": 0
            }
        }"#;
        let res = parse_smartctl_json("/dev/nvme0n1", sample);
        assert_eq!(res.severity, Severity::Pass);
        assert!(res.title.contains("Samsung SSD 990 PRO"));
        assert!(res.summary.contains("4% lifetime wear used"));
    }
}
