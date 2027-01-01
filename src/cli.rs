use std::process::ExitCode;

use crate::model::{DiagnosticReport, Severity};

pub fn format_report_json(
    report: &DiagnosticReport,
    ignored_ids: &[String],
) -> Result<String, serde_json::Error> {
    let mut filtered = report.clone();
    filtered
        .checks
        .retain(|c| !ignored_ids.iter().any(|id| id == &c.id));
    serde_json::to_string_pretty(&filtered)
}

pub fn print_report(report: &DiagnosticReport, ignored_ids: &[String], json: bool) -> ExitCode {
    if json {
        match format_report_json(report, ignored_ids) {
            Ok(text) => println!("{text}"),
            Err(err) => {
                eprintln!("Failed to serialize diagnostic report: {err}");
                return ExitCode::from(2);
            }
        }
    } else {
        print_human_report(report, ignored_ids);
    }

    match report.overall_severity_filtered(ignored_ids) {
        Severity::Fail => ExitCode::from(2),
        Severity::Warn => ExitCode::from(1),
        Severity::Pass | Severity::Info => ExitCode::SUCCESS,
    }
}

fn print_human_report(report: &DiagnosticReport, ignored_ids: &[String]) {
    let counts = report.counts_filtered(ignored_ids);
    let status = match report.overall_severity_filtered(ignored_ids) {
        Severity::Pass | Severity::Info => "HEALTHY",
        Severity::Warn => "NEEDS ATTENTION",
        Severity::Fail => "ISSUES FOUND",
    };

    println!(
        "sysvet — {} | {} (kernel {}) | {}ms",
        status, report.system.distro_name, report.system.kernel_version, report.duration_ms
    );
    println!(
        "Summary: {} fail, {} warn, {} info, {} pass",
        counts.fail, counts.warn, counts.info, counts.pass
    );

    if let Some(diff) = &report.boot_diff
        && diff.has_any_changes()
    {
        let lines = diff.summary_lines();
        if !lines.is_empty() {
            println!();
            println!("Changes since previous boot:");
            for line in lines {
                println!("  * {line}");
            }
        }
    }
    println!();

    for check in &report.checks {
        if ignored_ids.iter().any(|id| id == &check.id) {
            continue;
        }
        println!(
            "[{:4}] [{}] {} — {}",
            check.severity.label(),
            check.category.label(),
            check.title,
            check.summary
        );
        if check.severity >= Severity::Warn {
            if let Some(hint) = &check.fix_hint {
                println!("       Hint: {hint}");
            }
            if let Some(cmd) = &check.fix_command {
                println!("       Cmd : {cmd}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, CheckResult, SystemInfo};

    #[test]
    fn format_report_json_excludes_ignored_checks() {
        let report = DiagnosticReport {
            timestamp: "2027-01-01T00:00:00Z".into(),
            system: SystemInfo {
                distro_name: "Arch Linux".into(),
                distro_id: "arch".into(),
                distro_id_like: "arch".into(),
                kernel_version: "6.18.0".into(),
                boot_id: "boot-1".into(),
                hostname: "host".into(),
                uptime_secs: 60,
                is_arch_based: true,
                is_cachyos: false,
            },
            checks: vec![
                CheckResult::new("a", Category::BootAndKernel, Severity::Pass, "A", "ok"),
                CheckResult::new("b", Category::Security, Severity::Fail, "B", "fail"),
                CheckResult::new("c", Category::Storage, Severity::Warn, "C", "warn"),
            ],
            slowest_boot_units: Vec::new(),
            boot_diff: None,
            duration_ms: 12,
        };

        let json = format_report_json(&report, &["b".to_string()]).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let checks = parsed["checks"].as_array().unwrap();
        assert_eq!(checks.len(), 2);
        assert!(checks.iter().all(|c| c["id"] != "b"));
        assert!(checks.iter().any(|c| c["id"] == "a"));
        assert!(checks.iter().any(|c| c["id"] == "c"));
    }
}
