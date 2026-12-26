use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::checks::run_cmd;
use crate::runner::{CommandStep, TaskSpec, is_valid_unit_name, shell_quote};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitScope {
    System,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
    Enable,
    Disable,
}

impl ServiceAction {
    fn as_str(self) -> &'static str {
        match self {
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
            ServiceAction::Enable => "enable",
            ServiceAction::Disable => "disable",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ServiceUnit {
    pub name: String,
    pub active_state: String,
    pub sub_state: String,
    pub enabled_state: String,
    pub description: String,
}

impl ServiceUnit {
    pub fn is_active(&self) -> bool {
        self.active_state == "active"
    }

    pub fn is_failed(&self) -> bool {
        self.active_state == "failed"
    }

    pub fn is_enabled(&self) -> bool {
        matches!(
            self.enabled_state.as_str(),
            "enabled" | "enabled-runtime"
        )
    }

    pub fn can_toggle_enable(&self) -> bool {
        matches!(
            self.enabled_state.as_str(),
            "enabled" | "disabled" | "enabled-runtime"
        )
    }
}

pub fn list_services(scope: UnitScope) -> Result<Vec<ServiceUnit>, String> {
    let mut unit_args = vec![
        "list-units",
        "--type=service",
        "--all",
        "--no-pager",
        "--no-legend",
        "--plain",
    ];
    let mut file_args = vec![
        "list-unit-files",
        "--type=service",
        "--no-pager",
        "--no-legend",
        "--plain",
    ];
    if scope == UnitScope::User {
        unit_args.insert(0, "--user");
        file_args.insert(0, "--user");
    }

    let units_out = run_cmd("systemctl", &unit_args)
        .ok_or_else(|| "systemctl command could not be executed.".to_string())?;
    if !units_out.success && units_out.stdout.trim().is_empty() {
        return Err(units_out.stderr.trim().to_string());
    }

    let mut map: BTreeMap<String, ServiceUnit> = BTreeMap::new();
    for u in parse_systemctl_units(&units_out.stdout) {
        map.insert(u.name.clone(), u);
    }

    if let Some(files_out) = run_cmd("systemctl", &file_args)
        && files_out.success
    {
        for (name, enabled_state) in parse_unit_files(&files_out.stdout) {
            map.entry(name.clone())
                .and_modify(|u| u.enabled_state = enabled_state.clone())
                .or_insert(ServiceUnit {
                    name,
                    active_state: "inactive".to_string(),
                    sub_state: "dead".to_string(),
                    enabled_state,
                    description: String::new(),
                });
        }
    }

    let mut list: Vec<ServiceUnit> = map.into_values().collect();
    list.sort_by(|a, b| {
        let rank = |u: &ServiceUnit| {
            if u.is_failed() {
                0
            } else if u.is_active() {
                1
            } else if u.is_enabled() {
                2
            } else {
                3
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
    });
    Ok(list)
}

pub fn parse_systemctl_units(output: &str) -> Vec<ServiceUnit> {
    let mut result = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(_load) = parts.next() else {
            continue;
        };
        let Some(active) = parts.next() else {
            continue;
        };
        let Some(sub) = parts.next() else {
            continue;
        };
        let desc = parts.collect::<Vec<_>>().join(" ");
        result.push(ServiceUnit {
            name: name.to_string(),
            active_state: active.to_string(),
            sub_state: sub.to_string(),
            enabled_state: "unknown".to_string(),
            description: desc,
        });
    }
    result
}

pub fn parse_unit_files(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?;
            let state = parts.next()?;
            if name.ends_with("@.service") {
                return None;
            }
            Some((name.to_string(), state.to_string()))
        })
        .collect()
}

pub fn build_service_action_task(
    scope: UnitScope,
    unit: &str,
    action: ServiceAction,
) -> Option<TaskSpec> {
    if !is_valid_unit_name(unit) {
        return None;
    }
    let verb = action.as_str();
    let (cmd, requires_root) = match scope {
        UnitScope::User => (
            format!("systemctl --user {verb} -- {}", shell_quote(unit)),
            false,
        ),
        UnitScope::System => (
            format!("systemctl {verb} -- {}", shell_quote(unit)),
            true,
        ),
    };
    let scope_label = match scope {
        UnitScope::User => "user",
        UnitScope::System => "system",
    };
    Some(TaskSpec {
        title: format!("{verb} {unit} ({scope_label})"),
        steps: vec![CommandStep {
            label: format!("Running systemctl {verb} on {unit}"),
            command: cmd,
            requires_root,
        }],
    })
}

pub fn fetch_service_logs(scope: UnitScope, unit: &str, lines: usize) -> String {
    if !is_valid_unit_name(unit) {
        return "Invalid unit name.".to_string();
    }
    let n = lines.to_string();
    let mut args = vec!["-u", unit, "-n", &n, "--no-pager", "-o", "short-iso"];
    if scope == UnitScope::User {
        args.insert(0, "--user");
    }
    match run_cmd("journalctl", &args) {
        Some(out) if !out.stdout.trim().is_empty() => out.stdout.trim().to_string(),
        Some(out) if !out.stderr.trim().is_empty() => out.stderr.trim().to_string(),
        _ => "No recent journal entries found for this unit.".to_string(),
    }
}

#[derive(Debug, Clone)]
pub struct StartupApp {
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub enabled: bool,
    pub is_system: bool,
    pub user_path: PathBuf,
    pub system_path: Option<PathBuf>,
}

pub fn list_startup_apps() -> Vec<StartupApp> {
    let mut map: BTreeMap<String, StartupApp> = BTreeMap::new();
    let user_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("autostart");

    let sys_dir = Path::new("/etc/xdg/autostart");
    if let Ok(entries) = fs::read_dir(sys_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(filename) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let parsed = parse_desktop_autostart(&content);
            map.insert(
                filename.clone(),
                StartupApp {
                    name: parsed.name.unwrap_or_else(|| filename.clone()),
                    comment: parsed.comment,
                    exec: parsed.exec,
                    enabled: parsed.enabled,
                    is_system: true,
                    user_path: user_dir.join(&filename),
                    system_path: Some(path),
                },
            );
        }
    }

    if let Ok(entries) = fs::read_dir(&user_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(filename) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let parsed = parse_desktop_autostart(&content);
            if let Some(existing) = map.get_mut(&filename) {
                existing.enabled = parsed.enabled;
                if let Some(n) = parsed.name {
                    existing.name = n;
                }
                if !parsed.comment.is_empty() {
                    existing.comment = parsed.comment;
                }
                if !parsed.exec.is_empty() {
                    existing.exec = parsed.exec;
                }
            } else {
                map.insert(
                    filename.clone(),
                    StartupApp {
                        name: parsed.name.unwrap_or_else(|| filename.clone()),
                        comment: parsed.comment,
                        exec: parsed.exec,
                        enabled: parsed.enabled,
                        is_system: false,
                        user_path: path,
                        system_path: None,
                    },
                );
            }
        }
    }

    let mut list: Vec<StartupApp> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

struct ParsedDesktop {
    name: Option<String>,
    comment: String,
    exec: String,
    enabled: bool,
}

fn parse_desktop_autostart(content: &str) -> ParsedDesktop {
    let mut in_entry = false;
    let mut name = None;
    let mut comment = String::new();
    let mut exec = String::new();
    let mut hidden = false;
    let mut gnome_enabled = true;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Name" if name.is_none() => name = Some(val.to_string()),
            "Comment" if comment.is_empty() => comment = val.to_string(),
            "Exec" => exec = val.to_string(),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-enabled" => gnome_enabled = !val.eq_ignore_ascii_case("false"),
            _ => {}
        }
    }

    ParsedDesktop {
        name,
        comment,
        exec,
        enabled: !hidden && gnome_enabled,
    }
}

pub fn set_startup_app_enabled(app: &StartupApp, enabled: bool) -> Result<(), String> {
    let Some(parent) = app.user_path.parent() else {
        return Err("Invalid autostart file path.".to_string());
    };
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create autostart directory: {e}"))?;

    let source_content = if app.user_path.exists() {
        fs::read_to_string(&app.user_path)
    } else if let Some(ref sys_path) = app.system_path {
        fs::read_to_string(sys_path)
    } else {
        return Err("Source desktop entry not found.".to_string());
    }
    .map_err(|e| format!("Failed to read desktop entry: {e}"))?;

    let updated = update_desktop_autostart_enabled(&source_content, enabled);
    fs::write(&app.user_path, updated)
        .map_err(|e| format!("Failed to write {}: {e}", app.user_path.display()))
}

pub fn update_desktop_autostart_enabled(content: &str, enabled: bool) -> String {
    let hidden_val = if enabled { "false" } else { "true" };
    let gnome_val = if enabled { "true" } else { "false" };

    let mut out = Vec::new();
    let mut in_entry = false;
    let mut wrote_hidden = false;
    let mut wrote_gnome = false;
    let mut saw_entry = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_entry {
                if !wrote_hidden {
                    out.push(format!("Hidden={hidden_val}"));
                    wrote_hidden = true;
                }
                if !wrote_gnome {
                    out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
                    wrote_gnome = true;
                }
            }
            in_entry = trimmed == "[Desktop Entry]";
            if in_entry {
                saw_entry = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_entry && let Some((k, _)) = trimmed.split_once('=') {
            let key = k.trim();
            if key == "Hidden" {
                out.push(format!("Hidden={hidden_val}"));
                wrote_hidden = true;
                continue;
            }
            if key == "X-GNOME-Autostart-enabled" {
                out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
                wrote_gnome = true;
                continue;
            }
        }
        out.push(line.to_string());
    }

    if !saw_entry {
        out.push("[Desktop Entry]".to_string());
        out.push(format!("Hidden={hidden_val}"));
        out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
    } else if in_entry {
        if !wrote_hidden {
            out.push(format!("Hidden={hidden_val}"));
        }
        if !wrote_gnome {
            out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
        }
    }

    let mut joined = out.join("\n");
    joined.push('\n');
    joined
}

pub fn remove_user_startup_app(app: &StartupApp) -> Result<(), String> {
    if app.is_system {
        return Err("System autostart apps cannot be deleted; disable them instead.".to_string());
    }
    fs::remove_file(&app.user_path)
        .map_err(|e| format!("Failed to remove {}: {e}", app.user_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_systemctl_units_and_files() {
        let sample = "\
NetworkManager.service loaded active running Network Manager
bluetooth.service      loaded failed failed  Bluetooth service
";
        let units = parse_systemctl_units(sample);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].name, "NetworkManager.service");
        assert!(units[0].is_active());
        assert!(units[1].is_failed());

        let files = "NetworkManager.service enabled enabled\ngetty@.service static -\n";
        let parsed = parse_unit_files(files);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0], ("NetworkManager.service".into(), "enabled".into()));
    }

    #[test]
    fn parses_and_updates_desktop_autostart_entry() {
        let sample = "\
[Desktop Entry]
Name=My App
Exec=/usr/bin/myapp
Comment=Starts with session
";
        let parsed = parse_desktop_autostart(sample);
        assert_eq!(parsed.name.as_deref(), Some("My App"));
        assert!(parsed.enabled);

        let disabled = update_desktop_autostart_enabled(sample, false);
        let reparsed = parse_desktop_autostart(&disabled);
        assert!(!reparsed.enabled);

        let reenabled = update_desktop_autostart_enabled(&disabled, true);
        let reparsed2 = parse_desktop_autostart(&reenabled);
        assert!(reparsed2.enabled);
    }
}
