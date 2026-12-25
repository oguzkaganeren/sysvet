use std::fs;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    vec![
        check_disk_usage(),
        check_readonly_mounts(),
        check_ssd_trim(),
    ]
}

fn check_disk_usage() -> CheckResult {
    let Some(out) = run_cmd("df", &["-P", "-T", "-h"]) else {
        return CheckResult::new(
            "storage.disk_usage",
            Category::Storage,
            Severity::Info,
            "Disk usage check unavailable",
            "df command could not be executed",
        );
    };

    let mut highest_pct: u32 = 0;
    let mut warnings = Vec::new();
    let mut all_mounts = Vec::new();

    for line in out.stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 7 {
            continue;
        }
        let fs_type = cols[1];
        if matches!(
            fs_type,
            "tmpfs" | "devtmpfs" | "squashfs" | "overlay" | "efivarfs" | "ramfs" | "proc" | "sysfs"
        ) {
            continue;
        }
        let size = cols[2];
        let avail = cols[4];
        let pct_str = cols[5].trim_end_matches('%');
        let mount = cols[6];

        if let Ok(pct) = pct_str.parse::<u32>() {
            highest_pct = highest_pct.max(pct);
            let entry = format!("{mount} ({fs_type}): {pct}% used ({avail} free of {size})");
            all_mounts.push(entry.clone());
            if pct >= 85 {
                warnings.push(entry);
            }
        }
    }

    if highest_pct >= 95 {
        CheckResult::new(
            "storage.disk_usage",
            Category::Storage,
            Severity::Fail,
            format!("Critical disk space usage ({highest_pct}%)"),
            warnings.join(" | "),
        )
        .with_details(all_mounts.join("\n"))
        .with_fix(
            "Free up disk space immediately to prevent update failures and system instability.",
            Some("df -hT"),
        )
    } else if highest_pct >= 85 {
        CheckResult::new(
            "storage.disk_usage",
            Category::Storage,
            Severity::Warn,
            format!("High disk space usage ({highest_pct}%)"),
            warnings.join(" | "),
        )
        .with_details(all_mounts.join("\n"))
        .with_fix(
            "Consider cleaning package caches, old journal logs, or unused snapshots.",
            Some("journalctl --disk-usage"),
        )
    } else {
        CheckResult::new(
            "storage.disk_usage",
            Category::Storage,
            Severity::Pass,
            "Disk space healthy",
            format!("Highest filesystem usage is {highest_pct}%"),
        )
        .with_details(all_mounts.join("\n"))
    }
}

fn check_readonly_mounts() -> CheckResult {
    let content = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let ro_mounts = find_readonly_real_mounts(&content);

    if ro_mounts.is_empty() {
        CheckResult::new(
            "storage.readonly_mounts",
            Category::Storage,
            Severity::Pass,
            "All writable filesystems mounted read-write",
            "No unexpected read-only mounts detected",
        )
    } else {
        CheckResult::new(
            "storage.readonly_mounts",
            Category::Storage,
            Severity::Fail,
            format!("{} filesystem(s) mounted read-only", ro_mounts.len()),
            ro_mounts.join(", "),
        )
        .with_fix(
            "A filesystem remounted read-only often indicates disk or filesystem corruption. Check dmesg and run fsck.",
            Some("dmesg -T | grep -iE 'remount|ext4|btrfs|i/o error'"),
        )
    }
}

pub fn find_readonly_real_mounts(proc_mounts: &str) -> Vec<String> {
    use std::collections::{HashMap, HashSet};

    let mut rw_devices: HashSet<&str> = HashSet::new();
    let mut ro_candidates: HashMap<&str, String> = HashMap::new();

    for line in proc_mounts.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let device = cols[0];
        let mount = cols[1];
        let fs_type = cols[2];
        let opts = cols[3];

        if !device.starts_with("/dev/") {
            continue;
        }
        if matches!(fs_type, "squashfs" | "iso9660" | "udf") {
            continue;
        }
        if mount.starts_with("/boot") || mount.starts_with("/efi") || mount.starts_with("/run/media") {
            continue;
        }

        let is_ro = opts.split(',').any(|o| o == "ro");
        if is_ro {
            ro_candidates
                .entry(device)
                .or_insert_with(|| format!("{mount} ({fs_type})"));
        } else {
            rw_devices.insert(device);
        }
    }

    let mut found: Vec<String> = ro_candidates
        .into_iter()
        .filter(|(dev, _)| !rw_devices.contains(dev))
        .map(|(_, label)| label)
        .collect();
    found.sort();
    found
}

fn check_ssd_trim() -> CheckResult {
    let has_ssd = fs::read_dir("/sys/block")
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("loop") || name.starts_with("zram") || name.starts_with("dm-") {
                return false;
            }
            let rot = entry.path().join("queue/rotational");
            fs::read_to_string(rot)
                .map(|v| v.trim() == "0")
                .unwrap_or(false)
        });

    if !has_ssd {
        return CheckResult::new(
            "storage.fstrim",
            Category::Storage,
            Severity::Info,
            "No non-rotational SSD detected",
            "Skipping periodic TRIM check",
        );
    }

    let enabled = run_cmd("systemctl", &["is-enabled", "fstrim.timer"])
        .is_some_and(|o| o.stdout.trim() == "enabled");

    if enabled {
        CheckResult::new(
            "storage.fstrim",
            Category::Storage,
            Severity::Pass,
            "Weekly SSD TRIM timer enabled",
            "fstrim.timer is enabled for SSD health and performance",
        )
    } else {
        CheckResult::new(
            "storage.fstrim",
            Category::Storage,
            Severity::Warn,
            "SSD detected but fstrim.timer is not enabled",
            "Periodic TRIM keeps SSD write performance and longevity optimal",
        )
        .with_fix(
            "Enable the weekly systemd TRIM timer.",
            Some("sudo systemctl enable --now fstrim.timer"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_unexpected_readonly_root() {
        let sample = "/dev/nvme0n1p2 / btrfs ro,relatime 0 0\n/dev/loop0 /snap squashfs ro 0 0\n";
        assert_eq!(find_readonly_real_mounts(sample), vec!["/ (btrfs)"]);
    }

    #[test]
    fn ignores_readonly_bind_mounts_of_rw_device() {
        let sample = "/dev/nvme0n1p2 / btrfs rw,relatime 0 0\n/dev/nvme0n1p2 /etc btrfs ro,relatime 0 0\n";
        assert!(find_readonly_real_mounts(sample).is_empty());
    }
}
