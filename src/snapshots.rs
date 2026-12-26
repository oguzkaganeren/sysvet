use std::path::Path;

use crate::checks::run_cmd;
use crate::runner::{CommandStep, TaskSpec, is_valid_config_name, is_valid_snapshot_id, shell_quote};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotBackend {
    Snapper,
    Timeshift,
    None,
}

#[derive(Debug, Clone)]
pub struct SnapshotEntry {
    pub id: String,
    pub snap_type: String,
    pub date: String,
    pub description: String,
    pub cleanup: String,
    pub is_current: bool,
}

#[derive(Debug, Clone)]
pub struct SnapshotsState {
    pub backend: SnapshotBackend,
    pub configs: Vec<String>,
    pub active_config: String,
    pub snapshots: Vec<SnapshotEntry>,
    pub limine_sync_enabled: bool,
    pub needs_privilege: bool,
    pub error: Option<String>,
}

impl Default for SnapshotsState {
    fn default() -> Self {
        Self {
            backend: SnapshotBackend::None,
            configs: Vec::new(),
            active_config: "root".to_string(),
            snapshots: Vec::new(),
            limine_sync_enabled: false,
            needs_privilege: false,
            error: None,
        }
    }
}

pub fn detect_and_list_snapshots(config: Option<&str>, allow_pkexec: bool) -> SnapshotsState {
    let limine_sync_enabled = Path::new("/etc/limine-snapper-sync.conf").exists()
        || run_cmd("systemctl", &["is-enabled", "limine-snapper-sync.service"])
            .is_some_and(|o| o.stdout.trim() == "enabled");

    if run_cmd("which", &["snapper"]).is_some_and(|o| o.success) {
        return list_snapper(config, allow_pkexec, limine_sync_enabled);
    }

    if run_cmd("which", &["timeshift"]).is_some_and(|o| o.success) {
        return list_timeshift(allow_pkexec, limine_sync_enabled);
    }

    SnapshotsState {
        backend: SnapshotBackend::None,
        limine_sync_enabled,
        ..Default::default()
    }
}

fn list_snapper(
    requested_cfg: Option<&str>,
    allow_pkexec: bool,
    limine_sync_enabled: bool,
) -> SnapshotsState {
    let cfg = requested_cfg
        .filter(|c| is_valid_config_name(c))
        .unwrap_or("root");

    // Attempt unprivileged read first so users with ALLOW_USERS never see a prompt.
    let cfg_out = run_cmd("snapper", &["--csvout", "list-configs"]);
    let unpriv_ok = cfg_out
        .as_ref()
        .is_some_and(|o| o.success && !o.stdout.trim().is_empty());

    if unpriv_ok {
        let configs = parse_snapper_configs(&cfg_out.unwrap().stdout);
        let active_config = if configs.iter().any(|c| c == cfg) {
            cfg.to_string()
        } else {
            configs.first().cloned().unwrap_or_else(|| "root".to_string())
        };
        let list_out = run_cmd("snapper", &["--csvout", "-c", &active_config, "list"]);
        if let Some(o) = list_out
            && o.success
        {
            return SnapshotsState {
                backend: SnapshotBackend::Snapper,
                configs,
                active_config: active_config.clone(),
                snapshots: parse_snapper_csv(&o.stdout),
                limine_sync_enabled,
                needs_privilege: false,
                error: None,
            };
        }
    }

    if !allow_pkexec {
        return SnapshotsState {
            backend: SnapshotBackend::Snapper,
            configs: Vec::new(),
            active_config: cfg.to_string(),
            snapshots: Vec::new(),
            limine_sync_enabled,
            needs_privilege: true,
            error: None,
        };
    }

    let script = format!(
        "snapper --csvout list-configs; echo '---SYSVET-SNAP---'; snapper --csvout -c {} list",
        shell_quote(cfg)
    );
    let Some(out) = run_cmd("pkexec", &["sh", "-c", &script]) else {
        return SnapshotsState {
            backend: SnapshotBackend::Snapper,
            limine_sync_enabled,
            needs_privilege: true,
            error: Some("Failed to invoke pkexec.".to_string()),
            ..Default::default()
        };
    };

    if !out.success {
        return SnapshotsState {
            backend: SnapshotBackend::Snapper,
            active_config: cfg.to_string(),
            limine_sync_enabled,
            needs_privilege: true,
            error: Some("Administrator authorization was cancelled or snapper failed.".to_string()),
            ..Default::default()
        };
    }

    let (cfg_part, list_part) = out
        .stdout
        .split_once("---SYSVET-SNAP---")
        .unwrap_or((out.stdout.as_str(), ""));
    let configs = parse_snapper_configs(cfg_part);
    let active_config = if configs.iter().any(|c| c == cfg) {
        cfg.to_string()
    } else {
        configs.first().cloned().unwrap_or_else(|| "root".to_string())
    };
    let snapshots = parse_snapper_csv(list_part);

    SnapshotsState {
        backend: SnapshotBackend::Snapper,
        configs,
        active_config,
        snapshots,
        limine_sync_enabled,
        needs_privilege: false,
        error: None,
    }
}

fn list_timeshift(allow_pkexec: bool, limine_sync_enabled: bool) -> SnapshotsState {
    if !allow_pkexec {
        return SnapshotsState {
            backend: SnapshotBackend::Timeshift,
            active_config: "timeshift".to_string(),
            limine_sync_enabled,
            needs_privilege: true,
            ..Default::default()
        };
    }

    let Some(out) = run_cmd("pkexec", &["timeshift", "--list"]) else {
        return SnapshotsState {
            backend: SnapshotBackend::Timeshift,
            limine_sync_enabled,
            needs_privilege: true,
            error: Some("Failed to invoke pkexec.".to_string()),
            ..Default::default()
        };
    };

    if !out.success {
        return SnapshotsState {
            backend: SnapshotBackend::Timeshift,
            limine_sync_enabled,
            needs_privilege: true,
            error: Some("Administrator authorization was cancelled or timeshift failed.".to_string()),
            ..Default::default()
        };
    }

    SnapshotsState {
        backend: SnapshotBackend::Timeshift,
        configs: vec!["timeshift".to_string()],
        active_config: "timeshift".to_string(),
        snapshots: parse_timeshift_list(&out.stdout),
        limine_sync_enabled,
        needs_privilege: false,
        error: None,
    }
}

pub fn parse_snapper_configs(csv: &str) -> Vec<String> {
    csv.lines()
        .skip(1)
        .filter_map(|line| {
            let name = line.split(',').next()?.trim().trim_matches('"');
            (!name.is_empty() && is_valid_config_name(name)).then(|| name.to_string())
        })
        .collect()
}

pub fn parse_snapper_csv(csv: &str) -> Vec<SnapshotEntry> {
    let mut entries = Vec::new();
    let mut lines = csv.lines();
    let Some(header) = lines.next() else {
        return entries;
    };
    let cols: Vec<&str> = header.split(',').map(|c| c.trim()).collect();
    let idx_of = |name: &str| cols.iter().position(|c| *c == name);

    let i_num = idx_of("number").unwrap_or(0);
    let i_type = idx_of("type");
    let i_date = idx_of("date");
    let i_desc = idx_of("description");
    let i_cleanup = idx_of("cleanup");
    let i_default = idx_of("default");

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let fields: Vec<&str> = trimmed.split(',').collect();
        let Some(id_raw) = fields.get(i_num) else {
            continue;
        };
        let id = id_raw.trim().trim_matches('"').to_string();
        if id.is_empty() {
            continue;
        }
        let snap_type = i_type
            .and_then(|i| fields.get(i))
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let date = i_date
            .and_then(|i| fields.get(i))
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let description = i_desc
            .and_then(|i| fields.get(i))
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let cleanup = i_cleanup
            .and_then(|i| fields.get(i))
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let is_current = i_default
            .and_then(|i| fields.get(i))
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("yes"));

        entries.push(SnapshotEntry {
            id,
            snap_type,
            date,
            description,
            cleanup,
            is_current,
        });
    }
    entries.reverse();
    entries
}

pub fn parse_timeshift_list(output: &str) -> Vec<SnapshotEntry> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        // Format: "0  >  2026-12-25_18-00-00  O  Before kernel change"
        if cols.len() >= 4 && cols[1] == ">" && cols[0].bytes().all(|b| b.is_ascii_digit()) {
            let desc = if cols.len() > 4 {
                cols[4..].join(" ")
            } else {
                String::new()
            };
            entries.push(SnapshotEntry {
                id: cols[2].to_string(),
                snap_type: cols[3].to_string(),
                date: cols[2].replace('_', " "),
                description: desc,
                cleanup: String::new(),
                is_current: false,
            });
        }
    }
    entries.reverse();
    entries
}

pub fn build_create_snapshot_task(
    backend: SnapshotBackend,
    config: &str,
    description: &str,
) -> Option<TaskSpec> {
    let clean_desc = if description.trim().is_empty() {
        "Manual snapshot via sysvet"
    } else {
        description.trim()
    };

    match backend {
        SnapshotBackend::Snapper => {
            if !is_valid_config_name(config) {
                return None;
            }
            Some(TaskSpec {
                title: format!("Create Snapper snapshot ({config})"),
                steps: vec![CommandStep {
                    label: format!("Creating snapshot: {clean_desc}"),
                    command: format!(
                        "snapper -c {} create --description {}",
                        shell_quote(config),
                        shell_quote(clean_desc)
                    ),
                    requires_root: true,
                }],
            })
        }
        SnapshotBackend::Timeshift => Some(TaskSpec {
            title: "Create Timeshift snapshot".to_string(),
            steps: vec![CommandStep {
                label: format!("Creating Timeshift snapshot: {clean_desc}"),
                command: format!(
                    "timeshift --create --comments {}",
                    shell_quote(clean_desc)
                ),
                requires_root: true,
            }],
        }),
        SnapshotBackend::None => None,
    }
}

pub fn build_delete_snapshots_task(
    backend: SnapshotBackend,
    config: &str,
    ids: &[String],
) -> Option<TaskSpec> {
    match backend {
        SnapshotBackend::Snapper => {
            if !is_valid_config_name(config) {
                return None;
            }
            let valid: Vec<String> = ids
                .iter()
                .filter(|id| is_valid_snapshot_id(id) && *id != "0")
                .cloned()
                .collect();
            if valid.is_empty() {
                return None;
            }
            Some(TaskSpec {
                title: format!("Delete {} snapshot(s)", valid.len()),
                steps: vec![CommandStep {
                    label: format!("Deleting Snapper snapshot(s): {}", valid.join(", ")),
                    command: format!(
                        "snapper -c {} delete {}",
                        shell_quote(config),
                        valid.join(" ")
                    ),
                    requires_root: true,
                }],
            })
        }
        SnapshotBackend::Timeshift => {
            let valid: Vec<String> = ids
                .iter()
                .filter(|id| {
                    !id.is_empty()
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                })
                .cloned()
                .collect();
            if valid.is_empty() {
                return None;
            }
            let steps = valid
                .iter()
                .map(|id| CommandStep {
                    label: format!("Deleting Timeshift snapshot {id}"),
                    command: format!("timeshift --delete --snapshot {}", shell_quote(id)),
                    requires_root: true,
                })
                .collect();
            Some(TaskSpec {
                title: format!("Delete {} Timeshift snapshot(s)", valid.len()),
                steps,
            })
        }
        SnapshotBackend::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_snapper_configs_and_csv() {
        let cfgs = "config,subvolume\nroot,/\nhome,/home\n";
        assert_eq!(parse_snapper_configs(cfgs), vec!["root", "home"]);

        let csv = "\
config,subvolume,number,default,active,type,pre-number,date,user,cleanup,description,userdata
root,/,0,yes,yes,single,,2026-12-01 10:00:00,root,,current,
root,/,41,no,no,single,,2026-12-25 18:00:00,root,number,Before cleanup,
";
        let snaps = parse_snapper_csv(csv);
        assert_eq!(snaps.len(), 2);
        assert_eq!(snaps[0].id, "41");
        assert_eq!(snaps[0].description, "Before cleanup");
        assert_eq!(snaps[1].id, "0");
        assert!(snaps[1].is_current);
    }

    #[test]
    fn parses_timeshift_list_entries() {
        let sample = "\
Num     Name                 Tags  Description
------------------------------------------------------------------------------
0    >  2026-12-25_18-00-00  O     Manual backup
";
        let snaps = parse_timeshift_list(sample);
        assert_eq!(snaps.len(), 1);
        assert_eq!(snaps[0].id, "2026-12-25_18-00-00");
        assert_eq!(snaps[0].description, "Manual backup");
    }

    #[test]
    fn refuses_deleting_snapshot_zero_on_snapper() {
        assert!(
            build_delete_snapshots_task(SnapshotBackend::Snapper, "root", &["0".into()]).is_none()
        );
        assert!(
            build_delete_snapshots_task(SnapshotBackend::Snapper, "root", &["41".into()]).is_some()
        );
    }
}
