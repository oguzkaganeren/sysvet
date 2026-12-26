use crate::model::{DiagnosticReport, Severity};

#[derive(Debug, Clone)]
pub struct PreUpdateGate {
    pub ready: bool,
    pub items: Vec<(bool, String)>,
}

/// Pure read-only readiness check kept for `sysvet --pre-update` CLI output.
pub fn evaluate_pre_update_gate(report: &DiagnosticReport) -> PreUpdateGate {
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
            "No snapshot tool detected (optional, recommended for safe rollbacks)".to_string()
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
                "No blocking Arch Linux advisories flagged".to_string()
            } else {
                "Recent Arch News advisory may require manual attention".to_string()
            },
        ));
    }

    let ready = boot_ok && lock_ok && news_ok;
    PreUpdateGate { ready, items }
}
