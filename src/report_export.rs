use std::fmt::Write as _;

use crate::model::{DiagnosticReport, Severity};

/// Generates a clean, privacy-safe Markdown support report (omits hostname/usernames).
pub fn to_markdown(report: &DiagnosticReport, ignored_ids: &[String]) -> String {
    let score = report.health_score(ignored_ids);
    let counts = report.counts();

    let mut out = String::new();
    let _ = writeln!(out, "## sysvet Diagnostic Report");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "- **Distro:** {}",
        report.system.distro_name
    );
    let _ = writeln!(
        out,
        "- **Kernel:** `{}`",
        report.system.kernel_version
    );
    let _ = writeln!(
        out,
        "- **Health Score:** `{score}/100` ({} fail, {} warn, {} info, {} pass)",
        counts.fail, counts.warn, counts.info, counts.pass
    );

    if let Some(diff) = &report.boot_diff
        && diff.has_any_changes()
    {
        let _ = writeln!(out);
        let _ = writeln!(out, "### Changes Since Previous Boot");
        for line in diff.summary_lines() {
            let _ = writeln!(out, "- {line}");
        }
    }

    let issues: Vec<_> = report
        .checks
        .iter()
        .filter(|c| c.severity >= Severity::Warn && !ignored_ids.iter().any(|id| id == &c.id))
        .collect();

    let _ = writeln!(out);
    if issues.is_empty() {
        let _ = writeln!(out, "### Findings");
        let _ = writeln!(out, "No active warnings or failures.");
    } else {
        let _ = writeln!(out, "### Warnings & Failures ({})", issues.len());
        for check in issues {
            let _ = writeln!(
                out,
                "- **[{}] ({}) {}** — {}",
                check.severity.label(),
                check.category.label(),
                check.title,
                check.summary
            );
            if let Some(details) = &check.details {
                let preview: Vec<&str> = details.lines().take(6).collect();
                if !preview.is_empty() {
                    let _ = writeln!(out, "  ```text");
                    for line in preview {
                        let _ = writeln!(out, "  {line}");
                    }
                    let _ = writeln!(out, "  ```");
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, CheckResult, SystemInfo};

    #[test]
    fn exports_privacy_safe_markdown_report() {
        let report = DiagnosticReport {
            timestamp: "2026-12-25T22:00:00Z".into(),
            system: SystemInfo {
                distro_name: "CachyOS".into(),
                distro_id: "cachyos".into(),
                distro_id_like: "arch".into(),
                kernel_version: "7.4.0-3-cachyos".into(),
                boot_id: "boot-1".into(),
                hostname: "secret-private-host".into(),
                uptime_secs: 600,
                is_arch_based: true,
                is_cachyos: true,
            },
            checks: vec![
                CheckResult::new("a", Category::BootAndKernel, Severity::Pass, "OK", "fine"),
                CheckResult::new(
                    "b",
                    Category::Packages,
                    Severity::Warn,
                    "7 unmerged .pacnew files",
                    "Pending config merges",
                ),
            ],
            slowest_boot_units: Vec::new(),
            boot_diff: None,
            duration_ms: 120,
        };

        let md = to_markdown(&report, &[]);
        assert!(md.contains("CachyOS"));
        assert!(md.contains("7.4.0-3-cachyos"));
        assert!(md.contains("94/100"));
        assert!(md.contains("7 unmerged .pacnew files"));
        assert!(!md.contains("secret-private-host"));
    }
}
