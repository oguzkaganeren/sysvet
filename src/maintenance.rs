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
    pub reclaimable_mb: u64,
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
    pub system_tasks: Vec<MaintenanceTask>,
    pub dev_tasks: Vec<MaintenanceTask>,
    pub top_caches: Vec<CacheDirEntry>,
    pub total_reclaimable_mb: u64,
}

pub fn collect_maintenance(report: &DiagnosticReport) -> MaintenanceSnapshot {
    let pre_update = build_pre_update_gate(report);
    let system_tasks = collect_system_tasks(report);
    let dev_tasks = collect_dev_tasks();
    let top_caches = collect_top_user_caches(5);
    let total_reclaimable_mb = system_tasks
        .iter()
        .chain(dev_tasks.iter())
        .map(|t| t.reclaimable_mb)
        .sum();

    MaintenanceSnapshot {
        pre_update,
        system_tasks,
        dev_tasks,
        top_caches,
        total_reclaimable_mb,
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

fn collect_system_tasks(report: &DiagnosticReport) -> Vec<MaintenanceTask> {
    let mut tasks = Vec::new();

    if report.system.is_arch_based {
        if let Some(mb) = dir_size_mb_flat(Path::new("/var/cache/pacman/pkg"))
            && mb >= 256
        {
            tasks.push(MaintenanceTask {
                title: "Clean Pacman package cache".into(),
                description: "Keep last 2 package versions and prune uninstalled packages (paccache -rk2 && -ruk0).".into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                command: "sudo paccache -rk2 && sudo paccache -ruk0".into(),
            });
        }

        // AUR helper caches (paru, yay, pikaur, trizen) inspired by maclean
        if let Some(cache_dir) = dirs::cache_dir() {
            for (helper, cmd) in [
                ("paru", "paru -Sc --noconfirm"),
                ("yay", "yay -Sc --noconfirm"),
                ("pikaur", "rm -rf ~/.cache/pikaur/build/*"),
                ("trizen", "trizen -Sc --noconfirm"),
            ] {
                let helper_dir = cache_dir.join(helper);
                if let Some(mb) = du_size_mb(&helper_dir)
                    && mb >= 32
                {
                    tasks.push(MaintenanceTask {
                        title: format!("Clean {helper} AUR build cache"),
                        description: format!("Remove old downloaded AUR build artifacts in ~/.cache/{helper}."),
                        size_label: format_mb(mb),
                        reclaimable_mb: mb,
                        command: cmd.to_string(),
                    });
                }
            }
        }

        if let Some(out) = run_cmd("pacman", &["-Qdtq"]) {
            let count = out.stdout.lines().filter(|l| !l.trim().is_empty()).count();
            if count > 0 {
                tasks.push(MaintenanceTask {
                    title: "Remove orphan packages".into(),
                    description: "Remove dependency packages that are no longer required by any installed app.".into(),
                    size_label: format!("{count} pkg(s)"),
                    reclaimable_mb: 0,
                    command: "sudo pacman -Rns $(pacman -Qdtq)".into(),
                });
            }
        }

        if let Some(pacnew_check) = report.checks.iter().find(|c| c.id == "arch.pacnew")
            && pacnew_check.severity >= Severity::Warn
        {
            tasks.push(MaintenanceTask {
                title: "Review & merge .pacnew configs".into(),
                description: "Inspect configuration files left behind by recent package updates.".into(),
                size_label: "pacdiff".into(),
                reclaimable_mb: 0,
                command: "sudo DIFFPROG='diff -u' pacdiff".into(),
            });
        }
    }

    if let Some(out) = run_cmd("journalctl", &["--disk-usage"])
        && let Some(mb) = parse_journal_disk_mb(&out.stdout)
        && mb >= 40
    {
        tasks.push(MaintenanceTask {
            title: "Rotate & vacuum systemd journal logs".into(),
            description: "Rotate logs and remove archived entries older than 2 weeks.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb.saturating_sub(20),
            command: "sudo journalctl --rotate --vacuum-time=2weeks".into(),
        });
    }

    if let Some(mb) = dir_size_mb_flat(Path::new("/var/lib/systemd/coredump"))
        && mb >= 10
    {
        tasks.push(MaintenanceTask {
            title: "Clear old crash coredumps".into(),
            description: "Remove saved application crash dumps from /var/lib/systemd/coredump.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "sudo rm -f /var/lib/systemd/coredump/*".into(),
        });
    }

    if let Some(cache_dir) = dirs::cache_dir() {
        let thumbs = cache_dir.join("thumbnails");
        if let Some(mb) = du_size_mb(&thumbs)
            && mb >= 25
        {
            tasks.push(MaintenanceTask {
                title: "Prune old thumbnail cache".into(),
                description: "Delete cached thumbnails in ~/.cache/thumbnails not modified in 14+ days.".into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                command: "find ~/.cache/thumbnails -type f -mtime +14 -delete".into(),
            });
        }
    }

    if let Some(data_dir) = dirs::data_local_dir() {
        let trash = data_dir.join("Trash/files");
        if let Some(mb) = du_size_mb(&trash)
            && mb >= 20
        {
            tasks.push(MaintenanceTask {
                title: "Empty user Trash".into(),
                description: "Permanently remove files sitting in ~/.local/share/Trash.".into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                command: "rm -rf ~/.local/share/Trash/files/* ~/.local/share/Trash/info/*".into(),
            });
        }
    }

    if run_cmd("which", &["flatpak"]).is_some_and(|o| o.success) {
        tasks.push(MaintenanceTask {
            title: "Remove unused Flatpak runtimes".into(),
            description: "Clean up old Flatpak SDKs and runtimes no longer needed by installed apps.".into(),
            size_label: "Flatpak".into(),
            reclaimable_mb: 0,
            command: "flatpak uninstall --unused".into(),
        });
    }

    tasks
}

fn collect_dev_tasks() -> Vec<MaintenanceTask> {
    let mut tasks = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return tasks;
    };
    let cache_dir = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));

    // Cargo registry cache
    let cargo_cache = home.join(".cargo/registry/cache");
    if let Some(mb) = du_size_mb(&cargo_cache)
        && mb >= 64
    {
        tasks.push(MaintenanceTask {
            title: "Clean Rust Cargo registry cache".into(),
            description: "Remove downloaded crate archives in ~/.cargo/registry/cache (re-downloaded on demand).".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "rm -rf ~/.cargo/registry/cache/*".into(),
        });
    }

    // Go build cache
    let go_cache = cache_dir.join("go-build");
    if let Some(mb) = du_size_mb(&go_cache)
        && mb >= 64
    {
        tasks.push(MaintenanceTask {
            title: "Clean Go build cache".into(),
            description: "Clear Go compiler build artifacts via go clean -cache.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "go clean -cache".into(),
        });
    }

    // npm cache
    let npm_cache = home.join(".npm");
    if let Some(mb) = du_size_mb(&npm_cache)
        && mb >= 64
    {
        tasks.push(MaintenanceTask {
            title: "Clean npm cache".into(),
            description: "Clear cached npm tarballs in ~/.npm.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "npm cache clean --force".into(),
        });
    }

    // pip cache
    let pip_cache = cache_dir.join("pip");
    if let Some(mb) = du_size_mb(&pip_cache)
        && mb >= 64
    {
        tasks.push(MaintenanceTask {
            title: "Clean Python pip cache".into(),
            description: "Purge cached wheel and source downloads in ~/.cache/pip.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "pip cache purge".into(),
        });
    }

    // Gradle cache
    let gradle_cache = home.join(".gradle/caches");
    if let Some(mb) = du_size_mb(&gradle_cache)
        && mb >= 128
    {
        tasks.push(MaintenanceTask {
            title: "Clean Gradle caches".into(),
            description: "Remove cached Gradle build dependencies in ~/.gradle/caches.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            command: "rm -rf ~/.gradle/caches/*".into(),
        });
    }

    // Docker
    if run_cmd("which", &["docker"]).is_some_and(|o| o.success)
        && run_cmd("systemctl", &["is-active", "docker.service"])
            .is_some_and(|o| o.stdout.trim() == "active")
    {
        tasks.push(MaintenanceTask {
            title: "Prune unused Docker data".into(),
            description: "Remove stopped containers, dangling images, and unused build cache.".into(),
            size_label: "Docker".into(),
            reclaimable_mb: 0,
            command: "docker system prune".into(),
        });
    }

    tasks
}

fn dir_size_mb_flat(path: &Path) -> Option<u64> {
    let entries = fs::read_dir(path).ok()?;
    let bytes: u64 = entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum();
    Some(bytes / (1024 * 1024))
}

fn du_size_mb(path: &Path) -> Option<u64> {
    if !path.exists() {
        return None;
    }
    let out = run_cmd("du", &["-sm", path.to_str()?])?;
    out.stdout.split_whitespace().next()?.parse::<u64>().ok()
}

pub fn format_mb(mb: u64) -> String {
    if mb >= 1024 {
        format!("{:.1} GiB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MiB")
    }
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
