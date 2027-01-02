use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::checks::run_cmd;
use crate::checks::storage::parse_journal_disk_mb;
use crate::runner::{
    CommandStep, TaskSpec, is_safe_user_delete_path, is_valid_pkg_name, shell_quote,
};

#[derive(Debug, Clone, Serialize)]
pub struct CleanupItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub size_label: String,
    pub reclaimable_mb: u64,
    pub requires_root: bool,
    pub safe_default: bool,
    pub command: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrphanPackage {
    pub name: String,
    pub version: String,
    pub size_kib: u64,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PacnewEntry {
    pub pacnew_path: String,
    pub target_path: String,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheDirEntry {
    pub name: String,
    pub path: String,
    pub size_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanerSnapshot {
    pub system_items: Vec<CleanupItem>,
    pub dev_items: Vec<CleanupItem>,
    pub orphans: Vec<OrphanPackage>,
    pub pacnew_files: Vec<PacnewEntry>,
    pub top_caches: Vec<CacheDirEntry>,
    pub total_reclaimable_mb: u64,
}

pub fn collect_cleaner_snapshot(is_arch_based: bool) -> CleanerSnapshot {
    let system_items = collect_system_items(is_arch_based);
    let dev_items = collect_dev_items();
    let orphans = if is_arch_based {
        collect_orphan_packages()
    } else {
        Vec::new()
    };
    let pacnew_files = if is_arch_based {
        collect_pacnew_files()
    } else {
        Vec::new()
    };
    let top_caches = collect_top_user_caches(8);

    let total_reclaimable_mb = system_items
        .iter()
        .chain(dev_items.iter())
        .map(|i| i.reclaimable_mb)
        .sum();

    CleanerSnapshot {
        system_items,
        dev_items,
        orphans,
        pacnew_files,
        top_caches,
        total_reclaimable_mb,
    }
}

fn collect_system_items(is_arch_based: bool) -> Vec<CleanupItem> {
    let mut items = Vec::new();
    let cache_dir = dirs::cache_dir();

    if is_arch_based {
        if let Some(mb) = dir_size_mb_flat(Path::new("/var/cache/pacman/pkg"))
            && mb >= 100
        {
            items.push(CleanupItem {
                id: "pacman_cache".into(),
                title: "Clean Pacman package cache".into(),
                description: "Keep last 2 package versions and prune uninstalled packages (paccache -rk2 && -ruk0).".into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                requires_root: true,
                safe_default: true,
                command: "paccache -rk2 && paccache -ruk0".into(),
            });
        }

        if let Some(ref cdir) = cache_dir {
            let aur_helpers: &[(&str, &str)] = &[
                ("paru", "paru -Sc --noconfirm"),
                ("yay", "yay -Sc --noconfirm"),
                ("pikaur", "rm -rf \"$HOME/.cache/pikaur/build/\"*"),
                ("trizen", "trizen -Sc --noconfirm"),
            ];
            for (helper, fallback_cmd) in aur_helpers {
                let helper_dir = cdir.join(helper);
                if let Some(mb) = du_size_mb(&helper_dir)
                    && mb >= 16
                {
                    let has_bin = run_cmd("which", &[helper]).is_some_and(|o| o.success);
                    let cmd = if has_bin {
                        (*fallback_cmd).to_string()
                    } else {
                        format!("rm -rf -- {}", shell_quote(&helper_dir.to_string_lossy()))
                    };
                    items.push(CleanupItem {
                        id: format!("aur_{helper}"),
                        title: format!("Clean {helper} AUR build cache"),
                        description: format!(
                            "Remove downloaded AUR build artifacts in ~/.cache/{helper}."
                        ),
                        size_label: format_mb(mb),
                        reclaimable_mb: mb,
                        requires_root: false,
                        safe_default: true,
                        command: cmd,
                    });
                }
            }
        }
    }

    if let Some(out) = run_cmd("journalctl", &["--disk-usage"])
        && let Some(mb) = parse_journal_disk_mb(&out.stdout)
        && mb >= 40
    {
        items.push(CleanupItem {
            id: "journal_logs".into(),
            title: "Vacuum systemd journal logs".into(),
            description: "Rotate logs and remove archived entries older than 2 weeks.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb.saturating_sub(20),
            requires_root: true,
            safe_default: true,
            command: "journalctl --rotate --vacuum-time=2weeks".into(),
        });
    }

    if let Some(mb) = dir_size_mb_flat(Path::new("/var/lib/systemd/coredump"))
        && mb >= 5
    {
        items.push(CleanupItem {
            id: "coredumps".into(),
            title: "Clear crash coredumps".into(),
            description: "Remove saved application crash dumps from /var/lib/systemd/coredump."
                .into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: true,
            safe_default: true,
            command: "rm -f /var/lib/systemd/coredump/*".into(),
        });
    }

    if let Some(ref cdir) = cache_dir {
        let thumbs = cdir.join("thumbnails");
        if let Some(mb) = du_size_mb(&thumbs)
            && mb >= 10
        {
            items.push(CleanupItem {
                id: "thumbnails".into(),
                title: "Prune old thumbnail cache".into(),
                description: "Delete cached thumbnails in ~/.cache/thumbnails older than 14 days."
                    .into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                requires_root: false,
                safe_default: true,
                command: format!(
                    "find {} -type f -mtime +14 -delete",
                    shell_quote(&thumbs.to_string_lossy())
                ),
            });
        }
    }

    if let Some(data_dir) = dirs::data_local_dir() {
        let trash_files = data_dir.join("Trash/files");
        let trash_info = data_dir.join("Trash/info");
        if let Some(mb) = du_size_mb(&trash_files)
            && mb >= 5
        {
            items.push(CleanupItem {
                id: "user_trash".into(),
                title: "Empty user Trash".into(),
                description: "Permanently remove files inside ~/.local/share/Trash.".into(),
                size_label: format_mb(mb),
                reclaimable_mb: mb,
                requires_root: false,
                safe_default: false,
                command: format!(
                    "rm -rf -- {}/* {}/*",
                    shell_quote(&trash_files.to_string_lossy()),
                    shell_quote(&trash_info.to_string_lossy())
                ),
            });
        }
    }

    if run_cmd("which", &["flatpak"]).is_some_and(|o| o.success) {
        items.push(CleanupItem {
            id: "flatpak_unused".into(),
            title: "Remove unused Flatpak runtimes".into(),
            description: "Clean up old Flatpak SDKs and runtimes no longer needed by apps.".into(),
            size_label: "Flatpak".into(),
            reclaimable_mb: 0,
            requires_root: false,
            safe_default: true,
            command: "flatpak uninstall --unused -y".into(),
        });
    }

    items
}

fn collect_dev_items() -> Vec<CleanupItem> {
    let mut items = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return items;
    };
    let cache_dir = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));

    let cargo_cache = home.join(".cargo/registry/cache");
    if let Some(mb) = du_size_mb(&cargo_cache)
        && mb >= 32
    {
        items.push(CleanupItem {
            id: "cargo_cache".into(),
            title: "Clean Rust Cargo registry cache".into(),
            description: "Remove downloaded crate archives in ~/.cargo/registry/cache.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: false,
            safe_default: true,
            command: format!(
                "rm -rf -- {}/*",
                shell_quote(&cargo_cache.to_string_lossy())
            ),
        });
    }

    let go_cache = cache_dir.join("go-build");
    if let Some(mb) = du_size_mb(&go_cache)
        && mb >= 32
    {
        let has_go = run_cmd("which", &["go"]).is_some_and(|o| o.success);
        items.push(CleanupItem {
            id: "go_cache".into(),
            title: "Clean Go build cache".into(),
            description: "Clear Go compiler build artifacts in ~/.cache/go-build.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: false,
            safe_default: true,
            command: if has_go {
                "go clean -cache".into()
            } else {
                format!("rm -rf -- {}", shell_quote(&go_cache.to_string_lossy()))
            },
        });
    }

    let npm_cache = home.join(".npm");
    if let Some(mb) = du_size_mb(&npm_cache)
        && mb >= 32
    {
        let has_npm = run_cmd("which", &["npm"]).is_some_and(|o| o.success);
        items.push(CleanupItem {
            id: "npm_cache".into(),
            title: "Clean npm cache".into(),
            description: "Clear cached npm tarballs in ~/.npm.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: false,
            safe_default: true,
            command: if has_npm {
                "npm cache clean --force".into()
            } else {
                format!("rm -rf -- {}", shell_quote(&npm_cache.to_string_lossy()))
            },
        });
    }

    let pip_cache = cache_dir.join("pip");
    if let Some(mb) = du_size_mb(&pip_cache)
        && mb >= 32
    {
        let has_pip = run_cmd("which", &["pip"]).is_some_and(|o| o.success);
        items.push(CleanupItem {
            id: "pip_cache".into(),
            title: "Clean Python pip cache".into(),
            description: "Purge cached wheel and source downloads in ~/.cache/pip.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: false,
            safe_default: true,
            command: if has_pip {
                "pip cache purge".into()
            } else {
                format!("rm -rf -- {}", shell_quote(&pip_cache.to_string_lossy()))
            },
        });
    }

    let gradle_cache = home.join(".gradle/caches");
    if let Some(mb) = du_size_mb(&gradle_cache)
        && mb >= 64
    {
        items.push(CleanupItem {
            id: "gradle_cache".into(),
            title: "Clean Gradle caches".into(),
            description: "Remove cached Gradle build dependencies in ~/.gradle/caches.".into(),
            size_label: format_mb(mb),
            reclaimable_mb: mb,
            requires_root: false,
            safe_default: true,
            command: format!(
                "rm -rf -- {}/*",
                shell_quote(&gradle_cache.to_string_lossy())
            ),
        });
    }

    if run_cmd("which", &["docker"]).is_some_and(|o| o.success)
        && run_cmd("systemctl", &["is-active", "docker.service"])
            .is_some_and(|o| o.stdout.trim() == "active")
    {
        items.push(CleanupItem {
            id: "docker_prune".into(),
            title: "Prune unused Docker data".into(),
            description: "Remove stopped containers, dangling images, and unused build cache."
                .into(),
            size_label: "Docker".into(),
            reclaimable_mb: 0,
            requires_root: false,
            safe_default: false,
            command: "docker system prune -f".into(),
        });
    }

    items
}

fn collect_orphan_packages() -> Vec<OrphanPackage> {
    let Some(out) = run_cmd("pacman", &["-Qdtq"]) else {
        return Vec::new();
    };
    let names: Vec<String> = out
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && is_valid_pkg_name(l))
        .map(str::to_string)
        .collect();
    if names.is_empty() {
        return Vec::new();
    }

    let mut args = vec!["-Qi"];
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    args.extend(name_refs);

    let Some(info_out) = run_cmd("pacman", &args) else {
        return names
            .into_iter()
            .map(|name| OrphanPackage {
                name,
                version: String::new(),
                size_kib: 0,
                description: String::new(),
            })
            .collect();
    };

    let mut orphans = parse_pacman_qi_orphans(&info_out.stdout);
    orphans.sort_by_key(|o| std::cmp::Reverse(o.size_kib));
    orphans
}

pub fn parse_pacman_qi_orphans(output: &str) -> Vec<OrphanPackage> {
    let mut pkgs = Vec::new();
    let mut name = String::new();
    let mut version = String::new();
    let mut size_kib: u64 = 0;
    let mut description = String::new();

    let flush = |pkgs: &mut Vec<OrphanPackage>,
                 name: &mut String,
                 version: &mut String,
                 size_kib: &mut u64,
                 description: &mut String| {
        if !name.is_empty() {
            pkgs.push(OrphanPackage {
                name: std::mem::take(name),
                version: std::mem::take(version),
                size_kib: *size_kib,
                description: std::mem::take(description),
            });
            *size_kib = 0;
        }
    };

    for line in output.lines() {
        if line.trim().is_empty() {
            flush(&mut pkgs, &mut name, &mut version, &mut size_kib, &mut description);
            continue;
        }
        if let Some((key, val)) = line.split_once(':') {
            let k = key.trim();
            let v = val.trim();
            match k {
                "Name" => {
                    if !name.is_empty() {
                        flush(
                            &mut pkgs,
                            &mut name,
                            &mut version,
                            &mut size_kib,
                            &mut description,
                        );
                    }
                    name = v.to_string();
                }
                "Version" => version = v.to_string(),
                "Description" => description = v.to_string(),
                "Installed Size" => size_kib = parse_pacman_size_kib(v),
                _ => {}
            }
        }
    }
    flush(&mut pkgs, &mut name, &mut version, &mut size_kib, &mut description);
    pkgs
}

fn parse_pacman_size_kib(val: &str) -> u64 {
    let mut parts = val.split_whitespace();
    let Some(num_str) = parts.next() else {
        return 0;
    };
    let num: f64 = num_str.replace(',', ".").parse().unwrap_or(0.0);
    let unit = parts.next().unwrap_or("B");
    match unit {
        "GiB" | "GB" => (num * 1024.0 * 1024.0) as u64,
        "MiB" | "MB" => (num * 1024.0) as u64,
        "KiB" | "KB" => num as u64,
        _ => (num / 1024.0) as u64,
    }
}

fn collect_pacnew_files() -> Vec<PacnewEntry> {
    let mut paths = Vec::new();
    scan_pacnew_dir(Path::new("/etc"), 0, &mut paths);
    paths.sort();

    paths
        .into_iter()
        .filter_map(|p| {
            let (target, kind) = if let Some(t) = p.strip_suffix(".pacnew") {
                (t.to_string(), ".pacnew")
            } else {
                let t = p.strip_suffix(".pacsave")?;
                (t.to_string(), ".pacsave")
            };
            Some(PacnewEntry {
                pacnew_path: p,
                target_path: target,
                kind,
            })
        })
        .collect()
}

fn scan_pacnew_dir(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 4 || out.len() >= 60 {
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

pub fn compute_pacnew_diff(entry: &PacnewEntry) -> String {
    let Some(out) = run_cmd("diff", &["-u", &entry.target_path, &entry.pacnew_path]) else {
        return "diff command is unavailable.".to_string();
    };
    let text = if !out.stdout.trim().is_empty() {
        out.stdout
    } else if !out.stderr.trim().is_empty() {
        out.stderr
    } else {
        "Files are identical.".to_string()
    };
    let mut lines: Vec<&str> = text.lines().take(200).collect();
    if text.lines().count() > 200 {
        lines.push("... (diff truncated at 200 lines)");
    }
    lines.join("\n")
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
            let line = line.trim();
            let (mb_str, path) = line.split_once('\t').or_else(|| line.split_once(' '))?;
            let mb = mb_str.trim().parse::<u64>().ok()?;
            let path = path.trim();
            if path == path_str {
                return None;
            }
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            (mb > 0).then_some(CacheDirEntry {
                name,
                path: path.to_string(),
                size_mb: mb,
            })
        })
        .collect();

    entries.sort_by_key(|a| std::cmp::Reverse(a.size_mb));
    entries.truncate(limit);
    entries
}

pub fn build_cleanup_task(items: &[&CleanupItem]) -> TaskSpec {
    let steps = items
        .iter()
        .map(|item| CommandStep {
            label: item.title.clone(),
            command: item.command.clone(),
            requires_root: item.requires_root,
        })
        .collect();
    TaskSpec {
        title: format!("System Cleanup ({} task(s))", items.len()),
        steps,
    }
}

pub fn build_remove_orphans_task(pkgs: &[String]) -> Option<TaskSpec> {
    let valid: Vec<String> = pkgs
        .iter()
        .filter(|p| is_valid_pkg_name(p))
        .map(|p| shell_quote(p))
        .collect();
    if valid.is_empty() {
        return None;
    }
    Some(TaskSpec {
        title: format!("Remove {} orphan package(s)", valid.len()),
        steps: vec![CommandStep {
            label: format!("Removing {} orphan package(s)", valid.len()),
            command: format!("pacman -Rns --noconfirm {}", valid.join(" ")),
            requires_root: true,
        }],
    })
}

pub fn build_remove_pacnew_task(path: &str) -> Option<TaskSpec> {
    if !path.starts_with("/etc/")
        || (!path.ends_with(".pacnew") && !path.ends_with(".pacsave"))
        || path.contains("..")
    {
        return None;
    }
    Some(TaskSpec {
        title: format!("Remove {path}"),
        steps: vec![CommandStep {
            label: format!("Removing {path}"),
            command: format!("rm -f -- {}", shell_quote(path)),
            requires_root: true,
        }],
    })
}

pub fn build_clean_cache_dir_task(path: &Path, home: &Path) -> Option<TaskSpec> {
    let cache_root = home.join(".cache");
    if !is_safe_user_delete_path(path, home) {
        return None;
    }
    let Ok(canon_cache) = cache_root.canonicalize() else {
        return None;
    };
    let Ok(canon_target) = path.canonicalize() else {
        return None;
    };
    if !canon_target.starts_with(&canon_cache) || canon_target == canon_cache {
        return None;
    }
    let name = canon_target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "cache".to_string());
    Some(TaskSpec {
        title: format!("Clean ~/.cache/{name}"),
        steps: vec![CommandStep {
            label: format!("Removing ~/.cache/{name}"),
            command: format!("rm -rf -- {}", shell_quote(&canon_target.to_string_lossy())),
            requires_root: false,
        }],
    })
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

pub fn format_kib(kib: u64) -> String {
    if kib >= 1024 * 1024 {
        format!("{:.2} GiB", kib as f64 / (1024.0 * 1024.0))
    } else if kib >= 1024 {
        format!("{:.1} MiB", kib as f64 / 1024.0)
    } else {
        format!("{kib} KiB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_qi_orphans_output() {
        let sample = "\
Name            : eigen
Version         : 5.0.1-2.1
Description     : Lightweight C++ template library
Installed Size  : 14.50 MiB

Name            : go
Version         : 2:1.27.5-1
Description     : Core compiler tools for the Go programming language
Installed Size  : 234.10 MiB

Name            : tiny-lib
Version         : 1.0-1
Description     : Small helper
Installed Size  : 512.00 KiB
";
        let orphans = parse_pacman_qi_orphans(sample);
        assert_eq!(orphans.len(), 3);
        assert_eq!(orphans[0].name, "eigen");
        assert_eq!(orphans[0].version, "5.0.1-2.1");
        assert_eq!(orphans[0].size_kib, (14.5 * 1024.0) as u64);
        assert_eq!(orphans[1].name, "go");
        assert_eq!(orphans[1].size_kib, (234.1 * 1024.0) as u64);
        assert_eq!(orphans[2].size_kib, 512);
    }

    #[test]
    fn validates_pacnew_removal_paths() {
        assert!(build_remove_pacnew_task("/etc/pacman.conf.pacnew").is_some());
        assert!(build_remove_pacnew_task("/etc/foo/bar.pacsave").is_some());
        assert!(build_remove_pacnew_task("/etc/pacman.conf").is_none());
        assert!(build_remove_pacnew_task("/etc/../home/test.pacnew").is_none());
        assert!(build_remove_pacnew_task("/tmp/foo.pacnew").is_none());
    }
}
