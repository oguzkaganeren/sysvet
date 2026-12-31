use std::process::ExitCode;

use crate::model::{DiagnosticReport, Severity};

pub fn print_report(report: &DiagnosticReport, ignored_ids: &[String], json: bool) -> ExitCode {
    if json {
        match serde_json::to_string_pretty(report) {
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
