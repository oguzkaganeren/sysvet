use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    vec![
        check_listening_ports(),
        check_ssh_hardening(),
        check_secure_boot_and_luks(),
    ]
}

fn check_listening_ports() -> CheckResult {
    let Some(out) = run_cmd("ss", &["-tulnH"]) else {
        return CheckResult::new(
            "security.ports",
            Category::Security,
            Severity::Info,
            "Listening port audit unavailable",
            "ss command not found",
        );
    };

    let exposed = parse_exposed_ports(&out.stdout);
    if exposed.is_empty() {
        CheckResult::new(
            "security.ports",
            Category::Security,
            Severity::Pass,
            "No externally exposed listening ports",
            "All listening sockets are bound to localhost only",
        )
    } else {
        CheckResult::new(
            "security.ports",
            Category::Security,
            Severity::Info,
            format!("{} externally listening port(s) detected", exposed.len()),
            exposed.iter().take(6).cloned().collect::<Vec<_>>().join(", "),
        )
        .with_details(exposed.join("\n"))
        .with_fix(
            "Review listening services and ensure only intentional ports are reachable over your LAN.",
            Some("ss -tulnp"),
        )
    }
}

pub fn parse_exposed_ports(ss_output: &str) -> Vec<String> {
    let mut ports = Vec::new();
    for line in ss_output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let proto = cols[0];
        let local = cols[4];
        if local.starts_with("127.")
            || local.starts_with("[::1]")
            || local.starts_with("::1:")
        {
            continue;
        }
        let entry = format!("{proto} {local}");
        if !ports.contains(&entry) {
            ports.push(entry);
        }
    }
    ports.sort();
    ports
}

fn check_ssh_hardening() -> CheckResult {
    let mut warnings = Vec::new();

    if let Some(home) = dirs::home_dir() {
        let ssh_dir = home.join(".ssh");
        if let Ok(meta) = fs::metadata(&ssh_dir) {
            let mode = meta.permissions().mode() & 0o777;
            if mode & 0o077 != 0 {
                warnings.push(format!(
                    "~/.ssh permissions are too open ({mode:o}, should be 700)"
                ));
            }
        }
    }

    let sshd_active = run_cmd("systemctl", &["is-active", "sshd.service"])
        .or_else(|| run_cmd("systemctl", &["is-active", "ssh.service"]))
        .is_some_and(|o| o.stdout.trim() == "active");

    if sshd_active
        && let Ok(cfg) = fs::read_to_string("/etc/ssh/sshd_config")
    {
        for line in cfg.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }
            let low = trimmed.to_lowercase();
            if low == "permitrootlogin yes" {
                warnings.push("sshd allows direct root login (PermitRootLogin yes)".to_string());
            }
        }
    }

    if !warnings.is_empty() {
        CheckResult::new(
            "security.ssh",
            Category::Security,
            Severity::Warn,
            "SSH security configuration needs attention",
            warnings.join(" | "),
        )
        .with_fix(
            "Tighten ~/.ssh permissions (chmod 700 ~/.ssh) and disable root SSH login if sshd is running.",
            Some("chmod 700 ~/.ssh"),
        )
    } else if sshd_active {
        CheckResult::new(
            "security.ssh",
            Category::Security,
            Severity::Pass,
            "SSH server active with safe defaults",
            "sshd is running without PermitRootLogin yes",
        )
    } else {
        CheckResult::new(
            "security.ssh",
            Category::Security,
            Severity::Pass,
            "SSH server inactive & ~/.ssh permissions clean",
            "No remote SSH daemon exposed",
        )
    }
}

fn check_secure_boot_and_luks() -> CheckResult {
    let secure_boot = read_secure_boot_enabled();
    let has_luks = run_cmd("lsblk", &["-no", "TYPE"])
        .is_some_and(|o| o.stdout.lines().any(|l| l.trim() == "crypt"));

    let sb_label = match secure_boot {
        Some(true) => "Secure Boot: enabled",
        Some(false) => "Secure Boot: disabled",
        None => "Secure Boot: unknown/legacy",
    };
    let luks_label = if has_luks {
        "Disk encryption (LUKS): active"
    } else {
        "Disk encryption (LUKS): not detected"
    };

    let severity = if secure_boot == Some(true) || has_luks {
        Severity::Pass
    } else {
        Severity::Info
    };

    CheckResult::new(
        "security.boot_encryption",
        Category::Security,
        severity,
        "Boot security & disk encryption status",
        format!("{sb_label} | {luks_label}"),
    )
}

fn read_secure_boot_enabled() -> Option<bool> {
    if let Ok(entries) = fs::read_dir(Path::new("/sys/firmware/efi/efivars")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("SecureBoot-")
                && let Ok(bytes) = fs::read(entry.path())
                && let Some(&last) = bytes.last()
            {
                return Some(last == 1);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_loopback_from_exposed_ports() {
        let sample = "\
tcp LISTEN 0 128 127.0.0.1:631 0.0.0.0:*
tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:*
udp UNCONN 0 0 [::1]:5353 [::]:*
udp UNCONN 0 0 *:5353 *:*
";
        let ports = parse_exposed_ports(sample);
        assert_eq!(ports, vec!["tcp 0.0.0.0:22", "udp *:5353"]);
    }
}
