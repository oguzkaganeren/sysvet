use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity, SystemInfo};

pub fn run_checks(system: &SystemInfo) -> Vec<CheckResult> {
    let mut results = vec![
        check_cpu_microcode(),
        check_swap_or_zram(),
        check_time_sync(),
        check_firewall(),
        check_power_and_scheduler(system),
        check_hardware_temps(),
    ];
    if let Some(battery) = check_battery_health() {
        results.push(battery);
    }
    results.retain(|r| !r.id.is_empty());
    results
}

fn check_cpu_microcode() -> CheckResult {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let vendor = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("vendor_id"))
        .and_then(|rest| rest.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_default();

    let microcode_rev = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("microcode"))
        .and_then(|rest| rest.split_once(':'))
        .map(|(_, v)| v.trim().to_string());

    let boot_ucode_exists = Path::new("/boot/amd-ucode.img").exists()
        || Path::new("/boot/intel-ucode.img").exists()
        || Path::new("/usr/lib/firmware/amd-ucode").exists()
        || Path::new("/usr/lib/firmware/intel-ucode").exists();

    if boot_ucode_exists {
        let rev_note = microcode_rev
            .map(|r| format!(" (active rev {r})"))
            .unwrap_or_default();
        CheckResult::new(
            "hygiene.microcode",
            Category::SystemHygiene,
            Severity::Pass,
            "CPU microcode package installed",
            format!("CPU vendor: {vendor}{rev_note}"),
        )
    } else if vendor == "AuthenticAMD" || vendor == "GenuineIntel" {
        let pkg = if vendor == "AuthenticAMD" {
            "amd-ucode"
        } else {
            "intel-ucode"
        };
        CheckResult::new(
            "hygiene.microcode",
            Category::SystemHygiene,
            Severity::Warn,
            "CPU microcode updates may not be installed",
            format!("Could not find {pkg} image in /boot or /usr/lib/firmware"),
        )
        .with_fix(
            "Install CPU microcode updates for stability and security fixes.",
            Some(format!("sudo pacman -S {pkg}")),
        )
    } else {
        CheckResult::new(
            "hygiene.microcode",
            Category::SystemHygiene,
            Severity::Info,
            "CPU microcode check skipped",
            format!("Unrecognized or virtualized CPU vendor ({vendor})"),
        )
    }
}

fn check_swap_or_zram() -> CheckResult {
    let swaps = fs::read_to_string("/proc/swaps").unwrap_or_default();
    let active: Vec<String> = swaps
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let cols: Vec<&str> = l.split_whitespace().collect();
            if cols.len() >= 3 {
                let size_mb = cols[2].parse::<u64>().unwrap_or(0) / 1024;
                format!("{} ({} MiB)", cols[0], size_mb)
            } else {
                l.trim().to_string()
            }
        })
        .collect();

    if active.is_empty() {
        CheckResult::new(
            "hygiene.swap",
            Category::SystemHygiene,
            Severity::Warn,
            "No swap or zram configured",
            "Without swap or zram, high memory pressure can cause sudden OOM kills or freezes",
        )
        .with_fix(
            "Enable zram (zram-generator) or configure a swapfile.",
            Some("swapon --show"),
        )
    } else {
        CheckResult::new(
            "hygiene.swap",
            Category::SystemHygiene,
            Severity::Pass,
            "Swap / zram active",
            active.join(", "),
        )
    }
}

fn check_time_sync() -> CheckResult {
    let Some(out) = run_cmd("timedatectl", &["show", "-p", "NTPSynchronized", "-p", "NTP"]) else {
        return CheckResult::new(
            "hygiene.ntp",
            Category::SystemHygiene,
            Severity::Info,
            "Time sync check unavailable",
            "timedatectl could not be executed",
        );
    };

    let synced = out
        .stdout
        .lines()
        .any(|l| l.trim() == "NTPSynchronized=yes");
    let enabled = out.stdout.lines().any(|l| l.trim() == "NTP=yes");

    if synced {
        CheckResult::new(
            "hygiene.ntp",
            Category::SystemHygiene,
            Severity::Pass,
            "System clock synchronized via NTP",
            "Network time synchronization is active and synced",
        )
    } else if enabled {
        CheckResult::new(
            "hygiene.ntp",
            Category::SystemHygiene,
            Severity::Info,
            "NTP enabled (waiting for sync)",
            "System clock sync is enabled but not yet confirmed synchronized",
        )
    } else {
        CheckResult::new(
            "hygiene.ntp",
            Category::SystemHygiene,
            Severity::Warn,
            "Automatic NTP time sync is disabled",
            "Clock drift can break HTTPS certificates, pacman signatures, and 2FA",
        )
        .with_fix(
            "Enable automatic network time synchronization.",
            Some("sudo timedatectl set-ntp true"),
        )
    }
}

fn check_firewall() -> CheckResult {
    for (service, label) in [
        ("ufw.service", "UFW"),
        ("firewalld.service", "firewalld"),
        ("nftables.service", "nftables"),
    ] {
        if let Some(out) = run_cmd("systemctl", &["is-active", service])
            && out.stdout.trim() == "active"
        {
            return CheckResult::new(
                "hygiene.firewall",
                Category::SystemHygiene,
                Severity::Pass,
                format!("Firewall active ({label})"),
                format!("{service} is running"),
            );
        }
    }

    CheckResult::new(
        "hygiene.firewall",
        Category::SystemHygiene,
        Severity::Warn,
        "No active firewall detected",
        "Neither ufw, firewalld, nor nftables service is active",
    )
    .with_fix(
        "Enable a firewall (such as ufw or firewalld) especially on laptops or shared networks.",
        Some("sudo systemctl enable --now ufw"),
    )
}

fn check_power_and_scheduler(system: &SystemInfo) -> CheckResult {
    let governor = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .map(|s| s.trim().to_string())
        .ok();

    let scx_state = fs::read_to_string("/sys/kernel/sched_ext/state")
        .map(|s| s.trim().to_string())
        .ok();
    let scx_ops = fs::read_to_string("/sys/kernel/sched_ext/root/ops")
        .map(|s| s.trim().to_string())
        .ok();

    let mut parts = Vec::new();
    if let Some(gov) = governor {
        parts.push(format!("CPU governor: {gov}"));
    }
    if let Some(state) = scx_state {
        if state == "enabled" {
            let name = scx_ops.unwrap_or_else(|| "active".to_string());
            parts.push(format!("sched_ext: {name}"));
        } else if system.is_cachyos {
            parts.push("sched_ext: default EEVDF".to_string());
        }
    }

    if parts.is_empty() {
        CheckResult::new(
            "hygiene.power",
            Category::SystemHygiene,
            Severity::Info,
            "CPU frequency scaling info unavailable",
            "Could not read cpufreq scaling governor (normal inside some VMs)",
        )
    } else {
        CheckResult::new(
            "hygiene.power",
            Category::SystemHygiene,
            Severity::Pass,
            "Power & scheduler status",
            parts.join(" | "),
        )
    }
}

fn check_hardware_temps() -> CheckResult {
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return CheckResult::new(
            "hygiene.thermals",
            Category::SystemHygiene,
            Severity::Info,
            "Thermal sensors unavailable",
            "Could not read /sys/class/hwmon",
        );
    };

    let mut readings: Vec<(String, f64)> = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let chip = fs::read_to_string(dir.join("name"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "sensor".to_string());

        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten() {
            let fname = file.file_name().to_string_lossy().into_owned();
            if fname.starts_with("temp")
                && fname.ends_with("_input")
                && let Ok(raw) = fs::read_to_string(file.path())
                && let Ok(millic) = raw.trim().parse::<i64>()
            {
                let c = millic as f64 / 1000.0;
                if (5.0..=125.0).contains(&c) {
                    let label_name = fname.replace("_input", "_label");
                    let label = fs::read_to_string(dir.join(label_name))
                        .map(|s| format!("{chip}/{}", s.trim()))
                        .unwrap_or_else(|_| chip.clone());
                    readings.push((label, c));
                }
            }
        }
    }

    if readings.is_empty() {
        return CheckResult::new(
            "hygiene.thermals",
            Category::SystemHygiene,
            Severity::Info,
            "No hardware temperature sensors found",
            "Normal inside virtual machines or unsupported motherboards",
        );
    }

    readings.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (hottest_name, hottest_c) = readings[0].clone();
    let details = readings
        .iter()
        .take(12)
        .map(|(n, c)| format!("{n}: {c:.1}°C"))
        .collect::<Vec<_>>()
        .join("\n");

    if hottest_c >= 95.0 {
        CheckResult::new(
            "hygiene.thermals",
            Category::SystemHygiene,
            Severity::Fail,
            format!("Critical temperature detected ({hottest_c:.1}°C)"),
            format!("Hottest sensor: {hottest_name}"),
        )
        .with_details(details)
        .with_fix(
            "Check fan curves, cooling paste, or runaway processes causing thermal throttling.",
            Some("sensors"),
        )
    } else if hottest_c >= 85.0 {
        CheckResult::new(
            "hygiene.thermals",
            Category::SystemHygiene,
            Severity::Warn,
            format!("Elevated hardware temperature ({hottest_c:.1}°C)"),
            format!("Hottest sensor: {hottest_name}"),
        )
        .with_details(details)
        .with_fix(
            "Monitor cooling performance if the system is currently idle.",
            Some("sensors"),
        )
    } else {
        CheckResult::new(
            "hygiene.thermals",
            Category::SystemHygiene,
            Severity::Pass,
            format!("Hardware temperatures normal (peak {hottest_c:.1}°C)"),
            format!("Hottest sensor: {hottest_name}"),
        )
        .with_details(details)
    }
}

fn check_battery_health() -> Option<CheckResult> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut summaries = Vec::new();
    let mut lowest_health: Option<f64> = None;

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        let pair = read_u64_pair(&dir, "energy_full", "energy_full_design")
            .or_else(|| read_u64_pair(&dir, "charge_full", "charge_full_design"));
        if let Some((full, design)) = pair
            && design > 0
        {
            let pct = ((full as f64 / design as f64) * 100.0).clamp(0.0, 100.0);
            lowest_health = Some(lowest_health.map_or(pct, |cur| cur.min(pct)));
            summaries.push(format!("{name}: {pct:.0}% of design capacity"));
        }
    }

    let health = lowest_health?;
    if health < 60.0 {
        Some(
            CheckResult::new(
                "hygiene.battery",
                Category::SystemHygiene,
                Severity::Warn,
                format!("Battery wear is high ({health:.0}% health)"),
                summaries.join(" | "),
            )
            .with_fix(
                "Consider enabling a charge limit (e.g. 80%) or replacing a degraded battery.",
                Some("upower -i $(upower -e | grep BAT | head -n1)"),
            ),
        )
    } else {
        Some(CheckResult::new(
            "hygiene.battery",
            Category::SystemHygiene,
            Severity::Pass,
            format!("Battery health good ({health:.0}%)"),
            summaries.join(" | "),
        ))
    }
}

fn read_u64_pair(dir: &Path, a: &str, b: &str) -> Option<(u64, u64)> {
    let va = fs::read_to_string(dir.join(a)).ok()?.trim().parse::<u64>().ok()?;
    let vb = fs::read_to_string(dir.join(b)).ok()?.trim().parse::<u64>().ok()?;
    Some((va, vb))
}
