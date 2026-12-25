pub mod arch;
pub mod distro;
pub mod drivers;
pub mod gaming;
pub mod hygiene;
pub mod kernel;
pub mod security;
pub mod storage;
pub mod systemd;

use std::fs;
use std::process::Command;
use std::time::Instant;

use chrono::Utc;

use crate::model::{DiagnosticReport, SystemInfo};

pub struct CmdOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn run_cmd(program: &str, args: &[&str]) -> Option<CmdOutput> {
    let output = Command::new(program).args(args).output().ok()?;
    Some(CmdOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

pub fn collect_system_info() -> SystemInfo {
    let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let (distro_name, distro_id, distro_id_like) = parse_os_release(&os_release);

    let kernel_version = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let hostname = fs::read_to_string("/etc/hostname")
        .or_else(|_| fs::read_to_string("/proc/sys/kernel/hostname"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "localhost".to_string());

    let uptime_secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v as u64)
        .unwrap_or(0);

    let id_lower = distro_id.to_lowercase();
    let like_lower = distro_id_like.to_lowercase();
    let is_cachyos = id_lower == "cachyos" || distro_name.to_lowercase().contains("cachyos");
    let is_arch_based = is_cachyos
        || id_lower == "arch"
        || id_lower == "endeavouros"
        || id_lower == "manjaro"
        || like_lower.split_whitespace().any(|tok| tok == "arch");

    SystemInfo {
        distro_name,
        distro_id,
        distro_id_like,
        kernel_version,
        boot_id,
        hostname,
        uptime_secs,
        is_arch_based,
        is_cachyos,
    }
}

pub fn parse_os_release(content: &str) -> (String, String, String) {
    let mut pretty = String::new();
    let mut name = String::new();
    let mut id = String::new();
    let mut id_like = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let clean = v.trim().trim_matches('"').trim_matches('\'').to_string();
            match k {
                "PRETTY_NAME" => pretty = clean,
                "NAME" => name = clean,
                "ID" => id = clean,
                "ID_LIKE" => id_like = clean,
                _ => {}
            }
        }
    }

    let display = if !pretty.is_empty() {
        pretty
    } else if !name.is_empty() {
        name
    } else {
        "Linux".to_string()
    };

    (display, id, id_like)
}

pub fn run_all_checks() -> DiagnosticReport {
    let started = Instant::now();
    let system = collect_system_info();

    let (mut checks, slowest_boot_units) = std::thread::scope(|s| {
        let h_kernel = s.spawn(|| kernel::run_checks(&system));
        let h_systemd = s.spawn(systemd::run_checks);
        let h_blame = s.spawn(|| systemd::collect_slowest_boot_units(8));
        let h_drivers = s.spawn(drivers::run_checks);
        let h_gaming = s.spawn(gaming::run_checks);
        let h_storage = s.spawn(storage::run_checks);
        let h_security = s.spawn(security::run_checks);
        let h_hygiene = s.spawn(|| hygiene::run_checks(&system));
        let h_arch = s.spawn(|| {
            if system.is_arch_based {
                arch::run_checks(&system)
            } else {
                Vec::new()
            }
        });
        let h_distro = s.spawn(|| distro::run_checks(&system));
        let h_custom = s.spawn(crate::custom_checks::run_custom_checks);

        let mut all = Vec::new();
        for handle in [
            h_kernel, h_systemd, h_drivers, h_gaming, h_storage, h_security, h_hygiene, h_arch,
            h_distro, h_custom,
        ] {
            if let Ok(mut part) = handle.join() {
                all.append(&mut part);
            }
        }
        let blame = h_blame.join().unwrap_or_default();
        (all, blame)
    });

    // Sort so failures and warnings appear first, while keeping stable grouping by ID.
    checks.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut report = DiagnosticReport {
        timestamp: Utc::now().to_rfc3339(),
        system,
        checks,
        slowest_boot_units,
        boot_diff: None,
        duration_ms: started.elapsed().as_millis() as u64,
    };
    report.boot_diff = crate::snapshot::record_and_diff(&report);
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cachyos_os_release() {
        let sample = r#"
NAME="CachyOS Linux"
PRETTY_NAME="CachyOS"
ID=cachyos
ID_LIKE="arch"
"#;
        let (display, id, like) = parse_os_release(sample);
        assert_eq!(display, "CachyOS");
        assert_eq!(id, "cachyos");
        assert_eq!(like, "arch");
    }
}
