use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity, SystemInfo};

pub fn run_checks(_system: &SystemInfo) -> Vec<CheckResult> {
    vec![
        check_pacman_lock(),
        check_pacnew_files(),
        check_orphan_packages(),
        check_pacman_cache(),
    ]
}

fn check_pacman_lock() -> CheckResult {
    let lock = Path::new("/var/lib/pacman/db.lck");
    if !lock.exists() {
        return CheckResult::new(
            "arch.pacman_lock",
            Category::Packages,
            Severity::Pass,
            "Pacman database unlocked",
            "No stale /var/lib/pacman/db.lck lock file present",
        );
    }

    let pacman_running = run_cmd("pgrep", &["-x", "pacman"]).is_some_and(|o| o.success);
    if pacman_running {
        CheckResult::new(
            "arch.pacman_lock",
            Category::Packages,
            Severity::Info,
            "Pacman is currently running",
            "Database lock is held by an active pacman process",
        )
    } else {
        CheckResult::new(
            "arch.pacman_lock",
            Category::Packages,
            Severity::Fail,
            "Stale pacman database lock detected",
            "/var/lib/pacman/db.lck exists while no pacman process is running (interrupted update?)",
        )
        .with_fix(
            "Verify no package manager is running, remove the stale lock, and finish pending updates.",
            Some("sudo rm /var/lib/pacman/db.lck && sudo pacman -Syu"),
        )
    }
}

fn check_pacnew_files() -> CheckResult {
    let mut found = Vec::new();
    scan_pacnew_dir(Path::new("/etc"), 0, &mut found);
    found.sort();

    if found.is_empty() {
        CheckResult::new(
            "arch.pacnew",
            Category::Packages,
            Severity::Pass,
            "No unmerged .pacnew or .pacsave files",
            "/etc has no pending configuration merges",
        )
    } else {
        CheckResult::new(
            "arch.pacnew",
            Category::Packages,
            Severity::Warn,
            format!("{} unmerged .pacnew/.pacsave file(s)", found.len()),
            "Package updates left new default configs in /etc that should be reviewed",
        )
        .with_details(found.join("\n"))
        .with_fix(
            "Review and merge pending configuration changes with pacdiff.",
            Some("sudo DIFFPROG='diff -u' pacdiff"),
        )
    }
}

fn scan_pacnew_dir(dir: &Path, depth: usize, out: &mut Vec<String>) {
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
            scan_pacnew_dir(&path, depth + 1, out);
        } else if ft.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && (name.ends_with(".pacnew") || name.ends_with(".pacsave"))
        {
            out.push(path.display().to_string());
        }
    }
}

fn check_orphan_packages() -> CheckResult {
    let Some(out) = run_cmd("pacman", &["-Qdtq"]) else {
        return CheckResult::new(
            "arch.orphans",
            Category::Packages,
            Severity::Info,
            "Orphan package check unavailable",
            "pacman could not be executed",
        );
    };

    let orphans: Vec<&str> = out
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if orphans.is_empty() {
        CheckResult::new(
            "arch.orphans",
            Category::Packages,
            Severity::Pass,
            "No orphan packages",
            "All installed dependencies are required by other packages",
        )
    } else if orphans.len() < 15 {
        CheckResult::new(
            "arch.orphans",
            Category::Packages,
            Severity::Info,
            format!("{} orphan package(s) installed", orphans.len()),
            "Unused dependency packages can be safely reviewed and removed",
        )
        .with_details(orphans.join("\n"))
        .with_fix(
            "Review and remove unneeded orphan packages.",
            Some("pacman -Qdtq"),
        )
    } else {
        CheckResult::new(
            "arch.orphans",
            Category::Packages,
            Severity::Warn,
            format!("{} orphan packages accumulated", orphans.len()),
            "Many unused dependency packages are taking up disk space",
        )
        .with_details(orphans.join("\n"))
        .with_fix(
            "Review the list and remove unneeded orphan packages.",
            Some("sudo pacman -Rns $(pacman -Qdtq)"),
        )
    }
}

fn check_pacman_cache() -> CheckResult {
    let cache_dir = Path::new("/var/cache/pacman/pkg");
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return CheckResult::new(
            "arch.pacman_cache",
            Category::Packages,
            Severity::Info,
            "Pacman cache check unavailable",
            "Could not inspect /var/cache/pacman/pkg",
        );
    };

    let mut total_bytes: u64 = 0;
    let mut file_count: usize = 0;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            total_bytes += meta.len();
            file_count += 1;
        }
    }

    let gib = total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gib >= 8.0 {
        CheckResult::new(
            "arch.pacman_cache",
            Category::Packages,
            Severity::Warn,
            format!("Pacman cache is large ({gib:.1} GiB)"),
            format!("{file_count} cached package files in /var/cache/pacman/pkg"),
        )
        .with_fix(
            "Keep only the last 2 versions of cached packages with paccache.",
            Some("sudo paccache -rk2"),
        )
    } else {
        CheckResult::new(
            "arch.pacman_cache",
            Category::Packages,
            Severity::Pass,
            format!("Pacman cache size healthy ({gib:.1} GiB)"),
            format!("{file_count} cached package files"),
        )
    }
}
