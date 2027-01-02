use std::fmt::Write as _;

use crate::model::{DiagnosticReport, Severity};

/// Generates a clean, privacy-safe Markdown support report (omits hostname/usernames).
pub fn to_markdown(report: &DiagnosticReport, ignored_ids: &[String]) -> String {
    let score = report.health_score(ignored_ids);
    let counts = report.counts_filtered(ignored_ids);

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

/// Generates a standalone, privacy-safe HTML diagnostic report.
pub fn to_html(report: &DiagnosticReport, ignored_ids: &[String]) -> String {
    let score = report.health_score(ignored_ids);
    let counts = report.counts_filtered(ignored_ids);
    let mut rows = String::new();
    for c in &report.checks {
        if ignored_ids.iter().any(|id| id == &c.id) {
            continue;
        }
        let cls = match c.severity {
            Severity::Fail => "fail",
            Severity::Warn => "warn",
            Severity::Info => "info",
            Severity::Pass => "pass",
        };
        let mut extra = String::new();
        if c.severity >= Severity::Warn {
            if let Some(hint) = &c.fix_hint {
                let _ = write!(
                    extra,
                    "<div class=\"hint\">Hint: {}</div>",
                    escape_html(hint)
                );
            }
            if let Some(cmd) = &c.fix_command {
                let _ = write!(
                    extra,
                    "<div class=\"cmd\"><code>{}</code></div>",
                    escape_html(cmd)
                );
            }
        }
        let _ = writeln!(
            rows,
            "<div class=\"card {cls}\"><span class=\"badge {cls}\">{}</span> <strong>{}</strong><div class=\"summary\">{}</div>{extra}</div>",
            c.severity.label(),
            escape_html(&c.title),
            escape_html(&c.summary),
        );
    }

    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sysvet Report</title>\
         <style>body{{font-family:system-ui,sans-serif;background:#09090b;color:#fafafa;max-width:920px;margin:32px auto;padding:0 16px}}\
         .meta{{color:#a1a1aa;margin-bottom:20px}}.card{{background:#141418;border:1px solid #23232a;border-left:3px solid #22c55e;border-radius:8px;padding:12px 14px;margin-bottom:8px}}\
         .card.warn{{border-left-color:#f59e0b}}.card.fail{{border-left-color:#f43f5e}}.card.info{{border-left-color:#60a5fa}}\
         .badge{{font-size:11px;font-weight:700;padding:2px 6px;border-radius:4px;margin-right:8px}}\
         .badge.pass{{background:#22c55e22;color:#22c55e}}.badge.warn{{background:#f59e0b22;color:#f59e0b}}.badge.fail{{background:#f43f5e22;color:#f43f5e}}.badge.info{{background:#60a5fa22;color:#60a5fa}}\
         .summary{{color:#a1a1aa;font-size:13px;margin-top:4px}}.hint{{color:#d4d4d8;font-size:12px;margin-top:6px}}\
         .cmd{{margin-top:4px}}.cmd code{{background:#09090b;border:1px solid #27272a;border-radius:4px;padding:2px 6px;font-size:12px;color:#e4e4e7}}</style></head><body>\
         <h1>sysvet Diagnostic Report</h1>\
         <div class=\"meta\">{} · kernel {} · Health Score: <strong>{score}/100</strong> ({} fail, {} warn, {} info, {} pass)</div>\
         {rows}</body></html>",
        escape_html(&report.system.distro_name),
        escape_html(&report.system.kernel_version),
        counts.fail,
        counts.warn,
        counts.info,
        counts.pass,
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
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
                )
                .with_fix("Merge with <pacdiff>", Some("sudo pacdiff & echo ok")),
                CheckResult::new("c", Category::SystemHygiene, Severity::Info, "Info", "note"),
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

        // Ignored warning must be excluded from both score and header counts
        let md_ignored = to_markdown(&report, &["b".into()]);
        assert!(md_ignored.contains("`100/100` (0 fail, 0 warn, 1 info, 1 pass)"));
        assert!(md_ignored.contains("No active warnings or failures."));

        let html_all = to_html(&report, &[]);
        assert!(html_all.contains("0 fail, 1 warn, 1 info, 1 pass"));
        assert!(html_all.contains("Hint: Merge with &lt;pacdiff&gt;"));
        assert!(html_all.contains("<code>sudo pacdiff &amp; echo ok</code>"));

        let html = to_html(&report, &["b".into()]);
        assert!(html.contains("100/100"));
        assert!(html.contains("0 fail, 0 warn, 1 info, 1 pass"));
        assert!(!html.contains("7 unmerged .pacnew files"));
        assert_eq!(escape_html("a'b\"c<d>&"), "a&#39;b&quot;c&lt;d&gt;&amp;");
    }
}
