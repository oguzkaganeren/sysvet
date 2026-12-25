use std::fs;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    let mut results = vec![
        check_disk_usage(),
        check_boot_partition_space(),
        check_readonly_mounts(),
        check_ssd_trim(),
        check_snapshot_readiness(),
        check_system_cleanup(),
    ];
    if let Some(btrfs) = check_btrfs_device_stats() {
        results.push(btrfs);
    }
    results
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

fn check_boot_partition_space() -> CheckResult {
    let Some(out) = run_cmd("df", &["-P", "-h", "/boot", "/boot/efi", "/efi"]) else {
        return CheckResult::new(
            "storage.boot_space",
            Category::Storage,
            Severity::Info,
            "Boot partition check unavailable",
            "Could not query /boot disk usage",
        );
    };

    let mut seen = std::collections::HashSet::new();
    let mut max_pct: u32 = 0;
    let mut entries = Vec::new();

    for line in out.stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 6 {
            continue;
        }
        let mount = cols[5];
        if !seen.insert(mount.to_string()) {
            continue;
        }
        let avail = cols[3];
        let pct_str = cols[4].trim_end_matches('%');
        if let Ok(pct) = pct_str.parse::<u32>() {
            max_pct = max_pct.max(pct);
            entries.push(format!("{mount}: {pct}% used ({avail} free)"));
        }
    }

    if entries.is_empty() {
        return CheckResult::new(
            "storage.boot_space",
            Category::Storage,
            Severity::Info,
            "No separate boot partition detected",
            "/boot is part of the root filesystem",
        );
    }

    if max_pct >= 92 {
        CheckResult::new(
            "storage.boot_space",
            Category::Storage,
            Severity::Fail,
            format!("Boot partition critically full ({max_pct}%)"),
            entries.join(" | "),
        )
        .with_fix(
            "A full /boot or /efi partition will break kernel and initramfs updates. Remove old kernels or unused fallback images.",
            Some("ls -lh /boot"),
        )
    } else if max_pct >= 80 {
        CheckResult::new(
            "storage.boot_space",
            Category::Storage,
            Severity::Warn,
            format!("Boot partition running low on space ({max_pct}%)"),
            entries.join(" | "),
        )
        .with_fix(
            "Free space in /boot before installing additional kernels.",
            Some("ls -lh /boot"),
        )
    } else {
        CheckResult::new(
            "storage.boot_space",
            Category::Storage,
            Severity::Pass,
            format!("Boot partition space healthy ({max_pct}%)"),
            entries.join(" | "),
        )
    }
}

fn check_btrfs_device_stats() -> Option<CheckResult> {
    let mounts = fs::read_to_string("/proc/mounts").ok()?;
    let btrfs_mount = mounts.lines().find_map(|line| {
        let cols: Vec<&str> = line.split_whitespace().collect();
        (cols.len() >= 3 && cols[2] == "btrfs").then(|| cols[1].to_string())
    })?;

    let out = run_cmd("btrfs", &["device", "stats", &btrfs_mount])?;
    if !out.success {
        return None;
    }

    let errors = parse_btrfs_device_errors(&out.stdout);
    if errors.is_empty() {
        Some(CheckResult::new(
            "storage.btrfs_stats",
            Category::Storage,
            Severity::Pass,
            "Btrfs device error counters clean",
            format!("Zero read/write/flush/corruption errors reported on {btrfs_mount}"),
        ))
    } else {
        Some(
            CheckResult::new(
                "storage.btrfs_stats",
                Category::Storage,
                Severity::Fail,
                format!("Btrfs reported {} non-zero error counter(s)", errors.len()),
                errors.join(" | "),
            )
            .with_details(out.stdout.trim())
            .with_fix(
                "Non-zero Btrfs device errors indicate disk I/O or silent data corruption. Run a scrub and check SMART health.",
                Some(format!("sudo btrfs scrub start -B {btrfs_mount}")),
            ),
        )
    }
}

pub fn parse_btrfs_device_errors(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let count = trimmed.split_whitespace().last()?.parse::<u64>().ok()?;
            if count > 0 {
                Some(trimmed.to_string())
            } else {
                None
            }
        })
        .collect()
}

fn check_snapshot_readiness() -> CheckResult {
    let has_snapper = run_cmd("which", &["snapper"]).is_some_and(|o| o.success);
    let has_timeshift = run_cmd("which", &["timeshift"]).is_some_and(|o| o.success);
    let has_limine_snapper = std::path::Path::new("/etc/limine-snapper-sync.conf").exists()
        || run_cmd("systemctl", &["is-enabled", "limine-snapper-sync.service"])
            .is_some_and(|o| o.stdout.trim() == "enabled");

    let mut tools = Vec::new();
    if has_snapper {
        tools.push("snapper");
    }
    if has_timeshift {
        tools.push("timeshift");
    }
    if has_limine_snapper {
        tools.push("limine-snapper-sync");
    }

    if tools.is_empty() {
        CheckResult::new(
            "storage.snapshots",
            Category::Storage,
            Severity::Info,
            "No system snapshot tool detected",
            "Snapper or Timeshift makes rolling back a broken update effortless",
        )
        .with_fix(
            "Consider configuring Snapper (on Btrfs) or Timeshift before major kernel upgrades.",
            Some("sudo pacman -S snapper"),
        )
    } else {
        CheckResult::new(
            "storage.snapshots",
            Category::Storage,
            Severity::Pass,
            format!("Rollback snapshot tool available ({})", tools.join(", ")),
            "System snapshot tooling is installed for safe update rollbacks",
        )
    }
}

fn check_system_cleanup() -> CheckResult {
    let mut items = Vec::new();
    let mut bloat_mb: u64 = 0;

    if let Some(out) = run_cmd("journalctl", &["--disk-usage"])
        && let Some(mb) = parse_journal_disk_mb(&out.stdout)
    {
        items.push(format!("systemd journal: {mb} MiB"));
        if mb >= 1024 {
            bloat_mb += mb;
        }
    }

    if let Some(coredump_mb) = dir_size_mb(std::path::Path::new("/var/lib/systemd/coredump"))
        && coredump_mb > 0
    {
        items.push(format!("coredumps: {coredump_mb} MiB"));
        if coredump_mb >= 256 {
            bloat_mb += coredump_mb;
        }
    }

    if let Some(cache_dir) = dirs::cache_dir()
        && let Some(cache_mb) = shallow_dir_size_mb(&cache_dir)
    {
        items.push(format!("~/.cache: ~{cache_mb} MiB"));
        if cache_mb >= 4096 {
            bloat_mb += cache_mb;
        }
    }

    if bloat_mb >= 2048 {
        CheckResult::new(
            "storage.cleanup",
            Category::Storage,
            Severity::Warn,
            format!("Significant reclaimable cache/log space (~{:.1} GiB)", bloat_mb as f64 / 1024.0),
            items.join(" | "),
        )
        .with_fix(
            "Vacuum old systemd journal logs to keep disk usage lean.",
            Some("sudo journalctl --vacuum-size=250M"),
        )
    } else {
        CheckResult::new(
            "storage.cleanup",
            Category::Storage,
            Severity::Pass,
            "System logs and caches are lean",
            if items.is_empty() {
                "No excessive log or cache growth detected".to_string()
            } else {
                items.join(" | ")
            },
        )
    }
}

pub fn parse_journal_disk_mb(output: &str) -> Option<u64> {
    // Example: "Archived and active journals take up 412.5M in the file system."
    for tok in output.split_whitespace() {
        let clean = tok.trim_end_matches('.');
        if let Some(g) = clean.strip_suffix('G')
            && let Ok(v) = g.parse::<f64>()
        {
            return Some((v * 1024.0) as u64);
        }
        if let Some(m) = clean.strip_suffix('M')
            && let Ok(v) = m.parse::<f64>()
        {
            return Some(v as u64);
        }
    }
    None
}

fn dir_size_mb(path: &std::path::Path) -> Option<u64> {
    let entries = fs::read_dir(path).ok()?;
    let bytes: u64 = entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum();
    Some(bytes / (1024 * 1024))
}

fn shallow_dir_size_mb(path: &std::path::Path) -> Option<u64> {
    let out = run_cmd("du", &["-sm", path.to_str()?])?;
    out.stdout.split_whitespace().next()?.parse::<u64>().ok()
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

    #[test]
    fn parses_nonzero_btrfs_errors() {
        let sample = "\
[/dev/nvme0n1p2].write_io_errs    0
[/dev/nvme0n1p2].read_io_errs     2
[/dev/nvme0n1p2].corruption_errs  0
";
        assert_eq!(
            parse_btrfs_device_errors(sample),
            vec!["[/dev/nvme0n1p2].read_io_errs     2"]
        );
    }
}
