use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity, SystemInfo};

pub fn run_checks(system: &SystemInfo) -> Vec<CheckResult> {
    vec![
        check_kernel_reboot_pending(system),
        check_kernel_taint(),
        check_boot_journal_errors(),
        check_missing_firmware(),
    ]
}

fn check_kernel_reboot_pending(system: &SystemInfo) -> CheckResult {
    let running = &system.kernel_version;
    let modules_dir = Path::new("/usr/lib/modules").join(running);

    if modules_dir.exists() {
        CheckResult::new(
            "kernel.reboot_pending",
            Category::BootAndKernel,
            Severity::Pass,
            "Running kernel matches installed modules",
            format!("Kernel {running} has matching modules in /usr/lib/modules"),
        )
    } else {
        let installed: Vec<String> = fs::read_dir("/usr/lib/modules")
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();

        CheckResult::new(
            "kernel.reboot_pending",
            Category::BootAndKernel,
            Severity::Warn,
            "Kernel updated — reboot required",
            format!(
                "Running kernel {running} no longer exists in /usr/lib/modules (installed: {})",
                if installed.is_empty() {
                    "none found".to_string()
                } else {
                    installed.join(", ")
                }
            ),
        )
        .with_fix(
            "Reboot your system so newly installed kernel modules and drivers can load properly.",
            Some("systemctl reboot"),
        )
    }
}

fn check_kernel_taint() -> CheckResult {
    let raw = fs::read_to_string("/proc/sys/kernel/tainted").unwrap_or_default();
    let value: u64 = raw.trim().parse().unwrap_or(0);

    if value == 0 {
        return CheckResult::new(
            "kernel.taint",
            Category::BootAndKernel,
            Severity::Pass,
            "Kernel is clean (untainted)",
            "No kernel taint flags set (/proc/sys/kernel/tainted = 0)",
        );
    }

    let flags = decode_taint_flags(value);
    // Proprietary/out-of-tree/unsigned modules (bits 0, 12, 13) are normal on NVIDIA/DKMS setups.
    let benign_mask: u64 = (1 << 0) | (1 << 12) | (1 << 13);
    let severe_bits = value & !benign_mask;

    if severe_bits == 0 {
        CheckResult::new(
            "kernel.taint",
            Category::BootAndKernel,
            Severity::Info,
            "Kernel loaded external or proprietary modules",
            format!("Taint mask {value}: {}", flags.join(", ")),
        )
    } else {
        CheckResult::new(
            "kernel.taint",
            Category::BootAndKernel,
            Severity::Fail,
            "Kernel reported serious taint flags",
            format!("Taint mask {value}: {}", flags.join(", ")),
        )
        .with_fix(
            "Inspect kernel oops/warnings or hardware errors in the current boot log.",
            Some("journalctl -b -k -p warning"),
        )
    }
}

pub fn decode_taint_flags(mask: u64) -> Vec<&'static str> {
    const FLAGS: &[(u32, &str)] = &[
        (0, "proprietary module"),
        (1, "module force-loaded"),
        (2, "out-of-spec CPU/hardware"),
        (3, "module force-unloaded"),
        (4, "machine check exception"),
        (5, "bad page"),
        (6, "user-requested taint"),
        (7, "kernel died (oops/bug)"),
        (8, "ACPI table overridden"),
        (9, "kernel warning"),
        (10, "staging driver"),
        (11, "firmware bug workaround"),
        (12, "out-of-tree module"),
        (13, "unsigned module"),
        (14, "soft lockup"),
        (15, "live patched"),
    ];

    FLAGS
        .iter()
        .filter_map(|(bit, label)| {
            if (mask & (1u64 << bit)) != 0 {
                Some(*label)
            } else {
                None
            }
        })
        .collect()
}

fn check_boot_journal_errors() -> CheckResult {
    let Some(out) = run_cmd(
        "journalctl",
        &["-b", "-p", "0..3", "--no-pager", "-q", "-o", "short-monotonic"],
    ) else {
        return CheckResult::new(
            "kernel.journal_errors",
            Category::BootAndKernel,
            Severity::Info,
            "Journal error check unavailable",
            "journalctl could not be executed",
        );
    };

    let lines: Vec<&str> = out
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return CheckResult::new(
            "kernel.journal_errors",
            Category::BootAndKernel,
            Severity::Pass,
            "No critical or error logs in current boot",
            "journalctl -b -p 0..3 returned 0 entries",
        );
    }

    let grouped = group_journal_lines(&lines);
    let unique_count = grouped.len();
    let total_count = lines.len();

    let severity = if total_count >= 15 || unique_count >= 6 {
        Severity::Fail
    } else {
        Severity::Warn
    };

    let details = grouped
        .iter()
        .take(25)
        .map(|(msg, count)| {
            if *count > 1 {
                format!("(x{count}) {msg}")
            } else {
                msg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    CheckResult::new(
        "kernel.journal_errors",
        Category::BootAndKernel,
        severity,
        format!("{total_count} error log entries in current boot"),
        format!("{unique_count} distinct error signature(s) found in journalctl -b -p 0..3"),
    )
    .with_details(details)
    .with_fix(
        "Review the current boot errors to see if any driver or service failed after your last update.",
        Some("journalctl -b -p 0..3 --no-pager"),
    )
}

pub fn group_journal_lines(lines: &[&str]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for line in lines {
        let normalized = normalize_journal_line(line);
        *counts.entry(normalized).or_insert(0) += 1;
    }
    let mut items: Vec<(String, usize)> = counts.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
}

fn normalize_journal_line(line: &str) -> String {
    // Strip leading monotonic timestamp `[   12.345678] hostname ` when present.
    if let Some(rest) = line.strip_prefix('[')
        && let Some((_, after_bracket)) = rest.split_once(']')
    {
        let trimmed = after_bracket.trim();
        if let Some((_, after_host)) = trimmed.split_once(' ') {
            return after_host.trim().to_string();
        }
        return trimmed.to_string();
    }
    line.to_string()
}

fn check_missing_firmware() -> CheckResult {
    let Some(out) = run_cmd("journalctl", &["-b", "-k", "--no-pager", "-q"]) else {
        return CheckResult::new(
            "kernel.missing_firmware",
            Category::BootAndKernel,
            Severity::Info,
            "Firmware check unavailable",
            "Could not inspect kernel boot log",
        );
    };

    let hits: Vec<String> = out
        .stdout
        .lines()
        .filter(|l| {
            let low = l.to_lowercase();
            low.contains("direct firmware load")
                || low.contains("failed to load firmware")
                || low.contains("firmware: failed to load")
        })
        .map(|l| l.trim().to_string())
        .collect();

    if hits.is_empty() {
        CheckResult::new(
            "kernel.missing_firmware",
            Category::BootAndKernel,
            Severity::Pass,
            "No missing firmware reported",
            "Kernel loaded all requested device firmware cleanly",
        )
    } else {
        CheckResult::new(
            "kernel.missing_firmware",
            Category::BootAndKernel,
            Severity::Warn,
            format!("{} missing firmware warning(s)", hits.len()),
            "One or more devices failed to load firmware during boot",
        )
        .with_details(hits.into_iter().take(15).collect::<Vec<_>>().join("\n"))
        .with_fix(
            "Ensure linux-firmware (or device-specific firmware packages) are installed and up to date.",
            Some("journalctl -b -k | grep -i firmware"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_taint_bits() {
        let flags = decode_taint_flags((1 << 0) | (1 << 12));
        assert_eq!(flags, vec!["proprietary module", "out-of-tree module"]);
    }

    #[test]
    fn groups_duplicate_journal_errors() {
        let lines = vec![
            "[    1.100000] mypc kernel: amdgpu: ring timeout",
            "[    2.200000] mypc kernel: amdgpu: ring timeout",
            "[    3.300000] mypc bluetoothd[500]: Failed to set mode",
        ];
        let grouped = group_journal_lines(&lines);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0], ("kernel: amdgpu: ring timeout".to_string(), 2));
    }
}
