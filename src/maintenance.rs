use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::checks::storage::parse_journal_disk_mb;
use crate::model::{DiagnosticReport, Severity};

#[derive(Debug, Clone)]
pub struct PreUpdateGate {
    pub ready: bool,
    pub items: Vec<(bool, String)>,
    pub update_command: String,
}

#[derive(Debug, Clone)]
pub struct MaintenanceTask {
    pub title: String,
    pub description: String,
    pub size_label: String,
    pub command: String,
}

#[derive(Debug, Clone)]
pub struct CacheDirEntry {
    pub name: String,
    pub size_mb: u64,
}

#[derive(Debug, Clone)]
pub struct MaintenanceSnapshot {
    pub pre_update: PreUpdateGate,
    pub tasks: Vec<MaintenanceTask>,
    pub top_caches: Vec<CacheDirEntry>,
}

pub fn collect_maintenance(report: &DiagnosticReport) -> MaintenanceSnapshot {
    let pre_update = build_pre_update_gate(report);
    let tasks = collect_maintenance_tasks(report);
    let top_caches = collect_top_user_caches(5);
    MaintenanceSnapshot {
        pre_update,
        tasks,
        top_caches,
    }
}

fn build_pre_update_gate(report: &DiagnosticReport) -> PreUpdateGate {
    let mut items = Vec::new();

    let boot_ok = report
        .checks
        .iter()
        .find(|c| c.id == "storage.boot_space")
        .is_none_or(|c| c.severity < Severity::Warn);
    items.push((
        boot_ok,
        if boot_ok {
            "/boot & /efi have enough free space for kernel updates".to_string()
        } else {
            "/boot or /efi is running low on space — free space before updating".to_string()
        },
    ));

    let lock_ok = report
        .checks
        .iter()
        .find(|c| c.id == "arch.pacman_lock")
        .is_none_or(|c| c.severity < Severity::Fail);
    items.push((
        lock_ok,
        if lock_ok {
            "Package manager database is unlocked".to_string()
        } else {
            "Stale pacman database lock detected (/var/lib/pacman/db.lck)".to_string()
        },
    ));

    let snap_ok = report
        .checks
        .iter()
        .find(|c| c.id == "storage.snapshots")
        .is_some_and(|c| c.severity == Severity::Pass);
    items.push((
        snap_ok,
        if snap_ok {
            "System rollback snapshot tool is installed".to_string()
        } else {
            "No snapshot tool detected (optional, recommended before major updates)".to_string()
        },
    ));

    let news_ok = report
        .checks
        .iter()
        .find(|c| c.id == "arch.news")
        .is_none_or(|c| c.severity < Severity::Warn);
    if report.system.is_arch_based {
        items.push((
            news_ok,
            if news_ok {
                "No blocking Arch Linux update advisories flagged".to_string()
            } else {
                "Recent Arch News advisory may require manual intervention".to_string()
            },
        ));
    }

    let ready = boot_ok && lock_ok && news_ok;
    let update_command = if report.system.is_arch_based {
        "sudo pacman -Syu".to_string()
    } else if Path::new("/usr/bin/dnf").exists() {
        "sudo dnf upgrade".to_string()
    } else if Path::new("/usr/bin/apt").exists() {
        "sudo apt update && sudo apt upgrade".to_string()
    } else {
        "sudo pacman -Syu".to_string()
    };

    PreUpdateGate {
        ready,
        items,
        update_command,
    }
}

fn collect_maintenance_tasks(report: &DiagnosticReport) -> Vec<MaintenanceTask> {
    let mut tasks = Vec::new();

    if report.system.is_arch_based {
        if let Some(gib) = dir_bytes(Path::new("/var/cache/pacman/pkg"))
            .map(|b| b as f64 / (1024.0 * 1024.0 * 1024.0))
            && gib >= 0.5
        {
            tasks.push(MaintenanceTask {
                title: "Clean Pacman package cache".into(),
                description: "Keep only the last 2 versions of downloaded packages with paccache.".into(),
                size_label: format!("{gib:.1} GiB"),
                command: "sudo paccache -rk2".into(),
            });
        }

        if let Some(out) = run_cmd("pacman", &["-Qdtq"]) {
            let count = out.stdout.lines().filter(|l| !l.trim().is_empty()).count();
            if count > 0 {
                tasks.push(MaintenanceTask {
                    title: "Remove orphan packages".into(),
                    description: "Remove dependency packages that are no longer required by any installed app.".into(),
                    size_label: format!("{count} pkg(s)"),
                    command: "sudo pacman -Rns $(pacman -Qdtq)".into(),
                });
            }
        }
    }

    if let Some(out) = run_cmd("journalctl", &["--disk-usage"])
        && let Some(mb) = parse_journal_disk_mb(&out.stdout)
        && mb >= 50
    {
        tasks.push(MaintenanceTask {
            title: "Vacuum old systemd journal logs".into(),
            description: "Shrink archived system logs to a lean 250 MiB cap.".into(),
            size_label: format!("{mb} MiB"),
            command: "sudo journalctl --vacuum-size=250M".into(),
        });
    }

    if let Some(bytes) = dir_bytes(Path::new("/var/lib/systemd/coredump"))
        && bytes >= 10 * 1024 * 1024
    {
        let mb = bytes / (1024 * 1024);
        tasks.push(MaintenanceTask {
            title: "Clear old crash coredumps".into(),
            description: "Remove saved application crash dumps from /var/lib/systemd/coredump.".into(),
            size_label: format!("{mb} MiB"),
            command: "sudo rm -f /var/lib/systemd/coredump/*".into(),
        });
    }

    if run_cmd("which", &["flatpak"]).is_some_and(|o| o.success) {
        tasks.push(MaintenanceTask {
            title: "Remove unused Flatpak runtimes".into(),
            description: "Clean up old Flatpak SDKs and runtimes no longer needed by installed apps.".into(),
            size_label: "Flatpak".into(),
            command: "flatpak uninstall --unused".into(),
        });
    }

    tasks
}

fn dir_bytes(path: &Path) -> Option<u64> {
    let entries = fs::read_dir(path).ok()?;
    let bytes: u64 = entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum();
    Some(bytes)
}

fn collect_top_user_caches(limit: usize) -> Vec<CacheDirEntry> {
    let Some(cache_dir) = dirs::cache_dir() else {
        return Vec::new();
    };
    let Some(path_str) = cache_dir.to_str() else {
        return Vec::new();
    };
    let Some(out) = run_cmd("du", &["-sm", "--max-depth=1", path_str]) else {
        return Vec::new();
    };

    let mut entries: Vec<CacheDirEntry> = out
        .stdout
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let mb = parts.next()?.parse::<u64>().ok()?;
            let path = parts.next()?;
            if path == path_str {
                return None;
            }
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            (mb > 0).then_some(CacheDirEntry { name, size_mb: mb })
        })
        .collect();

    entries.sort_by_key(|a| std::cmp::Reverse(a.size_mb));
    entries.truncate(limit);
    entries
}
