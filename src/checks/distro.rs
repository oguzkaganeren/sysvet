use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity, SystemInfo};

pub fn run_checks(system: &SystemInfo) -> Vec<CheckResult> {
    let mut results = Vec::new();
    let id = system.distro_id.to_lowercase();
    let like = system.distro_id_like.to_lowercase();

    let is_debian = id == "debian"
        || id == "ubuntu"
        || id == "pop"
        || id == "linuxmint"
        || like.split_whitespace().any(|t| t == "debian" || t == "ubuntu");

    let is_fedora = id == "fedora"
        || id == "rhel"
        || id == "centos"
        || id == "rocky"
        || id == "almalinux"
        || like.split_whitespace().any(|t| t == "fedora" || t == "rhel");

    if is_debian {
        results.push(check_debian_reboot_required());
        results.push(check_dpkg_audit());
    }
    if is_fedora {
        results.push(check_rpmnew_files());
    }
    if let Some(fp) = check_flatpak_health() {
        results.push(fp);
    }

    results
}

fn check_debian_reboot_required() -> CheckResult {
    if Path::new("/var/run/reboot-required").exists() {
        let pkgs = fs::read_to_string("/var/run/reboot-required.pkgs").unwrap_or_default();
        CheckResult::new(
            "distro.reboot_required",
            Category::Packages,
            Severity::Warn,
            "System restart required after package updates",
            "/var/run/reboot-required is present",
        )
        .with_details(pkgs.trim())
        .with_fix("Reboot to finish applying system updates.", Some("systemctl reboot"))
    } else {
        CheckResult::new(
            "distro.reboot_required",
            Category::Packages,
            Severity::Pass,
            "No pending system reboot required",
            "/var/run/reboot-required is absent",
        )
    }
}

fn check_dpkg_audit() -> CheckResult {
    let Some(out) = run_cmd("dpkg", &["--audit"]) else {
        return CheckResult::new(
            "distro.dpkg_audit",
            Category::Packages,
            Severity::Info,
            "dpkg audit unavailable",
            "dpkg command not found",
        );
    };

    if out.stdout.trim().is_empty() {
        CheckResult::new(
            "distro.dpkg_audit",
            Category::Packages,
            Severity::Pass,
            "dpkg package database healthy",
            "No half-configured or broken packages found",
        )
    } else {
        CheckResult::new(
            "distro.dpkg_audit",
            Category::Packages,
            Severity::Fail,
            "Broken or half-configured dpkg packages detected",
            "An interrupted apt/dpkg operation left packages unconfigured",
        )
        .with_details(out.stdout.trim())
        .with_fix(
            "Finish configuring pending packages.",
            Some("sudo dpkg --configure -a && sudo apt --fix-broken install"),
        )
    }
}

fn check_rpmnew_files() -> CheckResult {
    let mut found = Vec::new();
    scan_rpm_configs(Path::new("/etc"), 0, &mut found);
    found.sort();

    if found.is_empty() {
        CheckResult::new(
            "distro.rpmnew",
            Category::Packages,
            Severity::Pass,
            "No unmerged .rpmnew or .rpmsave files",
            "/etc has no pending RPM config merges",
        )
    } else {
        CheckResult::new(
            "distro.rpmnew",
            Category::Packages,
            Severity::Warn,
            format!("{} unmerged .rpmnew/.rpmsave file(s)", found.len()),
            "Package updates left new default configs in /etc",
        )
        .with_details(found.join("\n"))
        .with_fix(
            "Review pending RPM configuration files with rpmconf.",
            Some("sudo rpmconf -a"),
        )
    }
}

fn scan_rpm_configs(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 4 || out.len() >= 50 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            scan_rpm_configs(&path, depth + 1, out);
        } else if ft.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && (name.ends_with(".rpmnew") || name.ends_with(".rpmsave"))
        {
            out.push(path.display().to_string());
        }
    }
}

fn check_flatpak_health() -> Option<CheckResult> {
    let out = run_cmd("flatpak", &["list", "--app", "--columns=application"])?;
    if !out.success {
        return None;
    }
    let count = out.stdout.lines().filter(|l| !l.trim().is_empty()).count();
    Some(CheckResult::new(
        "distro.flatpak",
        Category::Packages,
        Severity::Pass,
        format!("Flatpak active ({count} installed app(s))"),
        "Use Maintenance to clean unused Flatpak runtimes periodically",
    ))
}
