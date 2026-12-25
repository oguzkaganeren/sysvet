use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity, SystemInfo};

pub fn run_checks(system: &SystemInfo) -> Vec<CheckResult> {
    let mut results = vec![
        check_kernel_reboot_pending(system),
        check_kernel_taint(),
        check_boot_journal_errors(),
        check_missing_firmware(),
        check_boot_coredumps(),
        check_usb_errors(),
    ];
    if let Some(diff_check) = check_previous_boot_log_diff() {
        results.push(diff_check);
    }
    results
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
            "No actionable boot errors",
            "journalctl -b -p 0..3 returned 0 entries",
        );
    }

    let triage = triage_journal_lines(&lines);

    if triage.critical.is_empty() && triage.minor.is_empty() {
        let summary = if triage.benign_count > 0 {
            format!(
                "0 actionable errors ({} known harmless boot message(s) filtered)",
                triage.benign_count
            )
        } else {
            "journalctl -b -p 0..3 returned 0 actionable entries".to_string()
        };
        return CheckResult::new(
            "kernel.journal_errors",
            Category::BootAndKernel,
            Severity::Pass,
            "No actionable boot errors",
            summary,
        );
    }

    let mut detail_lines = Vec::new();
    for (msg, count) in triage.critical.iter().take(15) {
        if *count > 1 {
            detail_lines.push(format!("[CRITICAL] (x{count}) {msg}"));
        } else {
            detail_lines.push(format!("[CRITICAL] {msg}"));
        }
    }
    for (msg, count) in triage.minor.iter().take(15) {
        if *count > 1 {
            detail_lines.push(format!("(x{count}) {msg}"));
        } else {
            detail_lines.push(msg.clone());
        }
    }

    let benign_note = if triage.benign_count > 0 {
        format!(" • {} known harmless message(s) filtered", triage.benign_count)
    } else {
        String::new()
    };

    if !triage.critical.is_empty() {
        let crit_total: usize = triage.critical.iter().map(|(_, c)| *c).sum();
        let minor_total: usize = triage.minor.iter().map(|(_, c)| *c).sum();
        CheckResult::new(
            "kernel.journal_errors",
            Category::BootAndKernel,
            Severity::Fail,
            format!("{crit_total} critical boot error(s) detected"),
            format!(
                "{} critical, {} minor signature(s) in current boot{benign_note}",
                triage.critical.len(),
                minor_total
            ),
        )
        .with_details(detail_lines.join("\n"))
        .with_fix(
            "Inspect the critical boot errors below to identify failing hardware, filesystems, or drivers.",
            Some("journalctl -b -p 0..3 --no-pager"),
        )
    } else {
        let minor_total: usize = triage.minor.iter().map(|(_, c)| *c).sum();
        CheckResult::new(
            "kernel.journal_errors",
            Category::BootAndKernel,
            Severity::Warn,
            format!("{minor_total} non-critical error log(s) in current boot"),
            format!(
                "{} minor signature(s) — no critical kernel/hardware failures{benign_note}",
                triage.minor.len()
            ),
        )
        .with_details(detail_lines.join("\n"))
        .with_fix(
            "These are non-critical service or subsystem errors (not hardware/kernel crashes). Review if something feels off.",
            Some("journalctl -b -p 0..3 --no-pager"),
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct BootLogEntry {
    pub level: &'static str,
    pub message: String,
    pub count: usize,
    pub is_benign: bool,
}

pub fn collect_boot_log_entries() -> Vec<BootLogEntry> {
    let Some(out) = run_cmd(
        "journalctl",
        &["-b", "-p", "0..3", "--no-pager", "-q", "-o", "short-monotonic"],
    ) else {
        return Vec::new();
    };

    let lines: Vec<&str> = out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut crit: BTreeMap<String, usize> = BTreeMap::new();
    let mut minor: BTreeMap<String, usize> = BTreeMap::new();
    let mut benign: BTreeMap<String, usize> = BTreeMap::new();

    for line in lines {
        let norm = normalize_journal_line(line);
        if is_empty_kernel_line(&norm) {
            continue;
        }
        if is_benign_journal_noise(&norm) {
            *benign.entry(norm).or_insert(0) += 1;
        } else if is_critical_journal_error(&norm) {
            *crit.entry(norm).or_insert(0) += 1;
        } else {
            *minor.entry(norm).or_insert(0) += 1;
        }
    }

    let mut entries = Vec::new();
    for (message, count) in crit {
        entries.push(BootLogEntry {
            level: "CRITICAL",
            message,
            count,
            is_benign: false,
        });
    }
    for (message, count) in minor {
        entries.push(BootLogEntry {
            level: "ERROR",
            message,
            count,
            is_benign: false,
        });
    }
    for (message, count) in benign {
        entries.push(BootLogEntry {
            level: "FILTERED",
            message,
            count,
            is_benign: true,
        });
    }
    entries
}

#[derive(Debug, Default)]
pub struct JournalTriage {
    pub critical: Vec<(String, usize)>,
    pub minor: Vec<(String, usize)>,
    pub benign_count: usize,
}

pub fn triage_journal_lines(lines: &[&str]) -> JournalTriage {
    let mut crit_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut minor_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut benign_count = 0usize;

    for line in lines {
        let normalized = normalize_journal_line(line);
        if is_empty_kernel_line(&normalized) || is_benign_journal_noise(&normalized) {
            benign_count += 1;
            continue;
        }
        if is_critical_journal_error(&normalized) {
            *crit_counts.entry(normalized).or_insert(0) += 1;
        } else {
            *minor_counts.entry(normalized).or_insert(0) += 1;
        }
    }

    let mut critical: Vec<(String, usize)> = crit_counts.into_iter().collect();
    critical.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut minor: Vec<(String, usize)> = minor_counts.into_iter().collect();
    minor.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    JournalTriage {
        critical,
        minor,
        benign_count,
    }
}

fn is_empty_kernel_line(msg: &str) -> bool {
    let trimmed = msg.trim();
    trimmed.is_empty() || trimmed == "kernel:"
}

pub fn is_benign_journal_noise(msg: &str) -> bool {
    let low = msg.to_lowercase();
    const BENIGN_PATTERNS: &[&str] = &[
        "nvrm: loading nvidia unix",
        "virt/tdx: tdx not supported",
        "sgx disabled by bios",
        "kvm: disabled by bios",
        "ignoring duplicate name 'org.freedesktop.filemanager1'",
        "acpi bios error",
        "acpi error: ae_not_found",
        "acpi error: aborting method",
        "hub doesn't have any ports",
        "malformed msft vendor event",
        "ucsi_acpi",
    ];
    BENIGN_PATTERNS.iter().any(|p| low.contains(p))
}

pub fn is_critical_journal_error(msg: &str) -> bool {
    let low = msg.to_lowercase();
    const CRITICAL_PATTERNS: &[&str] = &[
        "kernel panic",
        "bug:",
        "oops:",
        "call trace:",
        "soft lockup",
        "hard lockup",
        "i/o error",
        "blk_update_request",
        "ext4-fs error",
        "btrfs error",
        "btrfs critical",
        "remounting filesystem read-only",
        "machine check",
        "hardware error",
        "gpu hang",
        "ring timeout",
        "xid ",
        "out of memory",
        "oom-killer",
        "segfault",
        "core dumped",
        "failed to start ",
        "dependency failed",
    ];
    CRITICAL_PATTERNS.iter().any(|p| low.contains(p))
}

fn normalize_journal_line(line: &str) -> String {
    // Strip leading monotonic timestamp `[   12.345678] hostname ` when present.
    let stripped = if let Some(rest) = line.strip_prefix('[')
        && let Some((_, after_bracket)) = rest.split_once(']')
    {
        let trimmed = after_bracket.trim();
        if let Some((_, after_host)) = trimmed.split_once(' ') {
            after_host.trim()
        } else {
            trimmed
        }
    } else {
        line.trim()
    };

    // Normalize PIDs in `service[1234]: message` -> `service: message` for clean deduplication.
    if let Some((prefix, rest)) = stripped.split_once("]:")
        && let Some((unit, pid)) = prefix.rsplit_once('[')
        && !pid.is_empty()
        && pid.chars().all(|c| c.is_ascii_digit())
    {
        return format!("{unit}:{rest}");
    }

    stripped.to_string()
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

fn check_boot_coredumps() -> CheckResult {
    let Some(out) = run_cmd("coredumpctl", &["list", "--since=today", "--no-legend", "--no-pager"]) else {
        return CheckResult::new(
            "kernel.coredumps",
            Category::BootAndKernel,
            Severity::Info,
            "Crash dump check unavailable",
            "coredumpctl is not installed or unavailable",
        );
    };

    let crashes = parse_coredump_list(&out.stdout);
    if crashes.is_empty() {
        CheckResult::new(
            "kernel.coredumps",
            Category::BootAndKernel,
            Severity::Pass,
            "No application crashes recorded today",
            "coredumpctl reported 0 crashes since today",
        )
    } else {
        let severity = if crashes.len() >= 5 {
            Severity::Fail
        } else {
            Severity::Warn
        };
        let preview = crashes
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        CheckResult::new(
            "kernel.coredumps",
            Category::BootAndKernel,
            severity,
            format!("{} application crash(es) recorded today", crashes.len()),
            preview,
        )
        .with_details(out.stdout.trim())
        .with_fix(
            "Inspect recent coredumps to see which application or library crashed.",
            Some("coredumpctl list --since=today"),
        )
    }
}

pub fn parse_coredump_list(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("No coredumps found") {
                return None;
            }
            // Prefer the token starting with '/' (EXE column), since newer systemd appends a SIZE column.
            let exe = trimmed
                .split_whitespace()
                .rev()
                .find(|tok| tok.starts_with('/'))
                .or_else(|| trimmed.split_whitespace().last())?;
            let name = exe.rsplit('/').next().unwrap_or(exe);
            Some(name.to_string())
        })
        .collect()
}

fn check_previous_boot_log_diff() -> Option<CheckResult> {
    let prev = run_cmd(
        "journalctl",
        &["-b", "-1", "-p", "0..3", "--no-pager", "-q", "-o", "short-monotonic"],
    )?;
    if !prev.success {
        return None;
    }
    let curr = run_cmd(
        "journalctl",
        &["-b", "0", "-p", "0..3", "--no-pager", "-q", "-o", "short-monotonic"],
    )?;
    if !curr.success {
        return None;
    }

    let prev_lines: Vec<&str> = prev.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let curr_lines: Vec<&str> = curr.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).collect();

    let prev_triage = triage_journal_lines(&prev_lines);
    let curr_triage = triage_journal_lines(&curr_lines);

    let prev_sigs: std::collections::HashSet<&str> = prev_triage
        .critical
        .iter()
        .chain(prev_triage.minor.iter())
        .map(|(m, _)| m.as_str())
        .collect();

    let new_crit: Vec<String> = curr_triage
        .critical
        .iter()
        .filter(|(m, _)| !prev_sigs.contains(m.as_str()))
        .map(|(m, c)| format!("[NEW CRITICAL] (x{c}) {m}"))
        .collect();

    let new_minor: Vec<String> = curr_triage
        .minor
        .iter()
        .filter(|(m, _)| !prev_sigs.contains(m.as_str()))
        .map(|(m, c)| format!("[NEW] (x{c}) {m}"))
        .collect();

    if new_crit.is_empty() && new_minor.is_empty() {
        Some(CheckResult::new(
            "kernel.boot_log_diff",
            Category::BootAndKernel,
            Severity::Pass,
            "No new boot errors compared to previous boot",
            "journalctl -b 0 introduced 0 new error signatures vs -b -1",
        ))
    } else if !new_crit.is_empty() {
        let mut details = new_crit.clone();
        details.extend(new_minor.iter().take(10).cloned());
        Some(
            CheckResult::new(
                "kernel.boot_log_diff",
                Category::BootAndKernel,
                Severity::Fail,
                format!("{} brand-new critical error(s) appeared this boot", new_crit.len()),
                "These critical errors were not present in your previous boot (-b -1)",
            )
            .with_details(details.join("\n"))
            .with_fix(
                "A recent kernel or driver update likely introduced these errors. Compare logs across boots.",
                Some("journalctl -b 0 -p 0..3 --no-pager"),
            ),
        )
    } else {
        Some(
            CheckResult::new(
                "kernel.boot_log_diff",
                Category::BootAndKernel,
                Severity::Info,
                format!("{} new non-critical log signature(s) since previous boot", new_minor.len()),
                "No new critical kernel/hardware errors compared to -b -1",
            )
            .with_details(new_minor.into_iter().take(15).collect::<Vec<_>>().join("\n")),
        )
    }
}

fn check_usb_errors() -> CheckResult {
    let Some(out) = run_cmd("journalctl", &["-b", "-k", "--no-pager", "-q"]) else {
        return CheckResult::new(
            "kernel.usb_errors",
            Category::DriversAndHardware,
            Severity::Info,
            "USB error check unavailable",
            "Could not inspect kernel boot log",
        );
    };

    let hits: Vec<String> = out
        .stdout
        .lines()
        .filter(|l| {
            let low = l.to_lowercase();
            low.contains("over-current")
                || low.contains("overcurrent")
                || low.contains("device descriptor read/64, error")
                || low.contains("unable to enumerate usb device")
        })
        .map(|l| l.trim().to_string())
        .collect();

    if hits.is_empty() {
        CheckResult::new(
            "kernel.usb_errors",
            Category::DriversAndHardware,
            Severity::Pass,
            "No USB over-current or enumeration errors",
            "All USB ports and hubs enumerated cleanly",
        )
    } else {
        CheckResult::new(
            "kernel.usb_errors",
            Category::DriversAndHardware,
            Severity::Warn,
            format!("{} USB port/enumeration error(s) in boot log", hits.len()),
            "A USB cable, hub, or peripheral may be drawing too much power or failing to enumerate",
        )
        .with_details(hits.into_iter().take(12).collect::<Vec<_>>().join("\n"))
        .with_fix(
            "Try unplugging suspect USB hubs/cables or moving high-power devices to rear motherboard ports.",
            Some("journalctl -b -k | grep -i usb"),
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
    fn triages_benign_minor_and_critical_journal_entries() {
        let lines = vec![
            "[    1.100000] mypc kernel: NVRM: loading NVIDIA UNIX Open Kernel Module for x86_64 620.85.02",
            "[    1.200000] mypc kernel: virt/tdx: TDX not supported by the host platform",
            "[    1.300000] mypc kernel:",
            "[    1.400000] mypc dbus-broker-launch[1211]: Ignoring duplicate name 'org.freedesktop.FileManager1' in service file",
            "[    1.500000] mypc bpftune[1047]: BPF load for tuner 'sysctl': failed: 'Invalid argument'",
            "[    1.600000] mypc bpftune[1049]: BPF load for tuner 'sysctl': failed: 'Invalid argument'",
            "[    2.200000] mypc kernel: amdgpu: ring timeout",
        ];
        let triage = triage_journal_lines(&lines);
        assert_eq!(triage.benign_count, 4);
        assert_eq!(triage.critical.len(), 1);
        assert_eq!(
            triage.critical[0],
            ("kernel: amdgpu: ring timeout".to_string(), 1)
        );
        assert_eq!(triage.minor.len(), 1);
        assert_eq!(
            triage.minor[0],
            (
                "bpftune: BPF load for tuner 'sysctl': failed: 'Invalid argument'".to_string(),
                2
            )
        );
    }

    #[test]
    fn parses_coredump_executable_names() {
        let sample = "Fri 2026-12-25 19:00:00 +03 1234 1000 1000 SIGSEGV present /usr/bin/plasmashell 52.6M\n";
        assert_eq!(parse_coredump_list(sample), vec!["plasmashell"]);
    }
}
