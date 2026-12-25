use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::model::{DiagnosticReport, Severity};
use crate::settings::{AppSettings, NotifyLevel};

const DESKTOP_FILENAME: &str = "sysvet-check.desktop";

pub fn autostart_path() -> Option<PathBuf> {
    let base = dirs::config_dir()?;
    Some(base.join("autostart").join(DESKTOP_FILENAME))
}

pub fn set_autostart_enabled(enabled: bool) -> std::io::Result<()> {
    let Some(path) = autostart_path() else {
        return Ok(());
    };

    if !enabled {
        if path.exists() {
            fs::remove_file(&path)?;
        }
        return Ok(());
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let exec_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(str::to_string))
        .unwrap_or_else(|| "sysvet".to_string());

    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=sysvet Post-Boot Health Check\n\
         Comment=Checks Linux system health after boot and notifies on regressions\n\
         Exec={exec_path} --check --notify\n\
         Icon=sysvet\n\
         Terminal=false\n\
         Categories=System;Utility;\n\
         X-GNOME-Autostart-enabled=true\n\
         X-GNOME-Autostart-Delay=15\n"
    );

    fs::write(&path, content)
}

pub fn maybe_notify(report: &DiagnosticReport, settings: &AppSettings) {
    let active_checks: Vec<_> = report
        .checks
        .iter()
        .filter(|c| !settings.is_ignored(&c.id))
        .collect();

    let fail_count = active_checks
        .iter()
        .filter(|c| c.severity == Severity::Fail)
        .count();
    let warn_count = active_checks
        .iter()
        .filter(|c| c.severity == Severity::Warn)
        .count();

    let has_regression = report
        .boot_diff
        .as_ref()
        .is_some_and(|d| d.has_regressions());

    let should_send = match settings.notify_level {
        NotifyLevel::RegressionsOnly => has_regression || fail_count > 0,
        NotifyLevel::WarningsAndErrors => fail_count > 0 || warn_count > 0 || has_regression,
        NotifyLevel::ErrorsOnly => fail_count > 0,
    };

    if !should_send {
        return;
    }

    let urgent = fail_count > 0;
    let title = if urgent {
        format!("sysvet: {fail_count} system issue(s) found")
    } else if has_regression {
        "sysvet: changes detected since last boot".to_string()
    } else {
        format!("sysvet: {warn_count} warning(s) need attention")
    };

    let mut body_parts = Vec::new();
    if let Some(diff) = &report.boot_diff {
        for line in diff.summary_lines().into_iter().take(2) {
            body_parts.push(line);
        }
    }
    for check in active_checks
        .iter()
        .filter(|c| c.severity >= Severity::Warn)
        .take(3)
    {
        body_parts.push(format!("[{}] {}", check.severity.label(), check.title));
    }

    let body = if body_parts.is_empty() {
        "Open sysvet to inspect the diagnostic report.".to_string()
    } else {
        body_parts.join("\n")
    };

    send_desktop_notification(&title, &body, urgent);
}

fn send_desktop_notification(title: &str, body: &str, urgent: bool) {
    let urgency = if urgent { "critical" } else { "normal" };
    let _ = Command::new("notify-send")
        .args([
            "--app-name=sysvet",
            "--icon=dialog-warning",
            "--urgency",
            urgency,
            title,
            body,
        ])
        .status();
}
