mod arch_news;
mod autostart;
mod checks;
mod cleaner;
mod cli;
mod custom_checks;
mod i18n;
mod maintenance;
mod model;
mod monitor;
mod report_export;
mod runner;
mod services;
mod settings;
mod smart;
mod snapshot;
mod snapshots;
mod storage_analyzer;
mod sysinfo;
mod terminal;
mod tray;
mod ui;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use settings::AppSettings;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliAction {
    Gui(ui::ActiveTab),
    Help,
    Version,
    Tray,
    Smart { json: bool },
    ArchNews { json: bool },
    PreUpdate { json: bool },
    CleanerScan { json: bool },
    InitCustomChecks,
    EnableAutostart,
    DisableAutostart,
    ExportHtml(PathBuf),
    Check {
        json: bool,
        markdown: bool,
        notify: bool,
        category: Option<model::Category>,
        min_severity: Option<model::Severity>,
    },
}

fn print_usage() {
    println!("sysvet — Linux system health & maintenance desktop application");
    println!();
    println!("Usage:");
    println!("  sysvet                      Launch the desktop GUI");
    println!("  sysvet --tab <tab>          Launch GUI on a tab (overview, monitor, cleaner, storage, services, diagnostics, settings)");
    println!("  sysvet --tray               Run as a background system tray status icon");
    println!("  sysvet --smart [--json]     Run privileged NVMe/SATA SMART disk scan");
    println!("  sysvet --arch-news [--json] Check Arch Linux news for manual-intervention notices");
    println!("  sysvet --pre-update [--json] Check system readiness before updating");
    println!("  sysvet --cleaner-scan [--json]");
    println!("                              Scan reclaimable system/dev caches, orphans, and .pacnew files (read-only)");
    println!("  sysvet --init-custom-checks Create ~/.config/sysvet/custom_checks.json starter");
    println!("  sysvet --check              Run diagnostics and print a terminal summary");
    println!("  sysvet --check --category <cat>");
    println!("                              Filter diagnostics by category (kernel, drivers, performance, storage, security, hygiene, packages)");
    println!("  sysvet --check --min-severity <lvl>");
    println!("                              Filter diagnostics by minimum severity (pass, info, warn, fail)");
    println!("  sysvet --check --json       Run diagnostics and output JSON");
    println!("  sysvet --check --markdown   Run diagnostics and output a privacy-safe Markdown report");
    println!("  sysvet --check --notify     Run silently and send a desktop notification on issues");
    println!("  sysvet --export-html <file> Export a standalone HTML diagnostic report");
    println!("  sysvet --enable-autostart   Enable post-boot health check on login");
    println!("  sysvet --disable-autostart  Disable post-boot health check on login");
    println!("  sysvet -V, --version        Show version information");
    println!("  sysvet -h, --help           Show this help message");
}

fn parse_tab_name(name: &str) -> Option<ui::ActiveTab> {
    match name.trim().to_lowercase().as_str() {
        "overview" | "all" => Some(ui::ActiveTab::Overview),
        "monitor" | "sysinfo" | "system" | "info" => Some(ui::ActiveTab::Monitor),
        "cleaner" | "maintenance" | "cleanup" | "pre-update" => Some(ui::ActiveTab::Cleaner),
        "storage" | "disk" | "snapshots" | "smart" => Some(ui::ActiveTab::Storage),
        "services" | "systemd" | "startup" => Some(ui::ActiveTab::Services),
        "diagnostics" | "health" | "kernel" | "boot" | "drivers" | "performance" | "gaming"
        | "security" | "hygiene" | "packages" | "logs" | "history" => {
            Some(ui::ActiveTab::Diagnostics)
        }
        "settings" => Some(ui::ActiveTab::Settings),
        _ => None,
    }
}

fn parse_category_name(name: &str) -> Option<model::Category> {
    match name.trim().to_lowercase().as_str() {
        "kernel" | "boot" | "boot_and_kernel" | "boot-and-kernel" => {
            Some(model::Category::BootAndKernel)
        }
        "drivers" | "hardware" | "drivers_and_hardware" | "drivers-and-hardware" => {
            Some(model::Category::DriversAndHardware)
        }
        "performance" | "gaming" => Some(model::Category::Performance),
        "storage" | "disk" => Some(model::Category::Storage),
        "security" => Some(model::Category::Security),
        "hygiene" | "system_hygiene" | "system-hygiene" => Some(model::Category::SystemHygiene),
        "packages" | "pacman" => Some(model::Category::Packages),
        _ => None,
    }
}

fn parse_severity_name(name: &str) -> Option<model::Severity> {
    match name.trim().to_lowercase().as_str() {
        "pass" | "ok" => Some(model::Severity::Pass),
        "info" => Some(model::Severity::Info),
        "warn" | "warning" => Some(model::Severity::Warn),
        "fail" | "error" => Some(model::Severity::Fail),
        _ => None,
    }
}

fn apply_check_filters(
    report: &mut model::DiagnosticReport,
    category: Option<model::Category>,
    min_severity: Option<model::Severity>,
) {
    if let Some(cat) = category {
        report.checks.retain(|c| c.category == cat);
    }
    if let Some(min) = min_severity {
        report.checks.retain(|c| c.severity >= min);
    }
}

fn parse_cli_args(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Ok(CliAction::Gui(ui::ActiveTab::Overview));
    }
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(CliAction::Help);
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        return Ok(CliAction::Version);
    }

    let mut tab: Option<ui::ActiveTab> = None;
    let mut tray = false;
    let mut smart = false;
    let mut arch_news = false;
    let mut pre_update = false;
    let mut cleaner_scan = false;
    let mut init_custom_checks = false;
    let mut enable_autostart = false;
    let mut disable_autostart = false;
    let mut export_html: Option<PathBuf> = None;
    let mut check = false;
    let mut json = false;
    let mut markdown = false;
    let mut notify = false;
    let mut category: Option<model::Category> = None;
    let mut min_severity: Option<model::Severity> = None;

    let mut idx = 0;
    while idx < args.len() {
        let arg = args[idx].as_str();
        match arg {
            "--tab" => {
                if tab.is_some() {
                    return Err("--tab cannot be specified multiple times".to_string());
                }
                let Some(next) = args.get(idx + 1) else {
                    return Err("Missing tab name after --tab".to_string());
                };
                tab = Some(parse_tab_name(next).ok_or_else(|| format!("Unknown tab '{next}'"))?);
                idx += 2;
            }
            "--export-html" => {
                if export_html.is_some() {
                    return Err("--export-html cannot be specified multiple times".to_string());
                }
                match args.get(idx + 1).map(|s| s.trim()) {
                    Some(next) if !next.is_empty() && !next.starts_with('-') => {
                        export_html = Some(PathBuf::from(next));
                        idx += 2;
                    }
                    _ => return Err("Missing output file path after --export-html".to_string()),
                }
            }
            "--tray" => {
                tray = true;
                idx += 1;
            }
            "--smart" => {
                smart = true;
                idx += 1;
            }
            "--arch-news" => {
                arch_news = true;
                idx += 1;
            }
            "--pre-update" => {
                pre_update = true;
                idx += 1;
            }
            "--cleaner-scan" => {
                cleaner_scan = true;
                idx += 1;
            }
            "--init-custom-checks" => {
                init_custom_checks = true;
                idx += 1;
            }
            "--enable-autostart" => {
                enable_autostart = true;
                idx += 1;
            }
            "--disable-autostart" => {
                disable_autostart = true;
                idx += 1;
            }
            "--check" => {
                check = true;
                idx += 1;
            }
            "--json" => {
                json = true;
                idx += 1;
            }
            "--markdown" => {
                markdown = true;
                idx += 1;
            }
            "--notify" => {
                notify = true;
                idx += 1;
            }
            "--category" => {
                if category.is_some() {
                    return Err("--category cannot be specified multiple times".to_string());
                }
                let Some(next) = args.get(idx + 1) else {
                    return Err("Missing category name after --category".to_string());
                };
                category = Some(parse_category_name(next).ok_or_else(|| {
                    format!(
                        "Unknown category '{next}' (expected: kernel, drivers, performance, storage, security, hygiene, packages)"
                    )
                })?);
                idx += 2;
            }
            _ if arg.starts_with("--category=") => {
                if category.is_some() {
                    return Err("--category cannot be specified multiple times".to_string());
                }
                let rest = arg.trim_start_matches("--category=");
                category = Some(parse_category_name(rest).ok_or_else(|| {
                    format!(
                        "Unknown category '{rest}' (expected: kernel, drivers, performance, storage, security, hygiene, packages)"
                    )
                })?);
                idx += 1;
            }
            "--min-severity" => {
                if min_severity.is_some() {
                    return Err("--min-severity cannot be specified multiple times".to_string());
                }
                let Some(next) = args.get(idx + 1) else {
                    return Err("Missing severity level after --min-severity".to_string());
                };
                min_severity = Some(parse_severity_name(next).ok_or_else(|| {
                    format!("Unknown severity '{next}' (expected: pass, info, warn, fail)")
                })?);
                idx += 2;
            }
            _ if arg.starts_with("--min-severity=") => {
                if min_severity.is_some() {
                    return Err("--min-severity cannot be specified multiple times".to_string());
                }
                let rest = arg.trim_start_matches("--min-severity=");
                min_severity = Some(parse_severity_name(rest).ok_or_else(|| {
                    format!("Unknown severity '{rest}' (expected: pass, info, warn, fail)")
                })?);
                idx += 1;
            }
            _ if arg.starts_with("--tab=") => {
                if tab.is_some() {
                    return Err("--tab cannot be specified multiple times".to_string());
                }
                let rest = arg.trim_start_matches("--tab=");
                tab = Some(parse_tab_name(rest).ok_or_else(|| format!("Unknown tab '{rest}'"))?);
                idx += 1;
            }
            _ if arg.starts_with("--export-html=") => {
                if export_html.is_some() {
                    return Err("--export-html cannot be specified multiple times".to_string());
                }
                let rest = arg.trim_start_matches("--export-html=").trim();
                if rest.is_empty() {
                    return Err("Missing output file path after --export-html=".to_string());
                }
                export_html = Some(PathBuf::from(rest));
                idx += 1;
            }
            other => {
                return Err(format!("Unknown argument '{other}'"));
            }
        }
    }

    let check_implied = check
        || markdown
        || notify
        || category.is_some()
        || min_severity.is_some()
        || (json && !pre_update && !smart && !arch_news && !cleaner_scan);
    let mode_count = usize::from(tab.is_some())
        + usize::from(tray)
        + usize::from(smart)
        + usize::from(arch_news)
        + usize::from(pre_update)
        + usize::from(cleaner_scan)
        + usize::from(init_custom_checks)
        + usize::from(enable_autostart)
        + usize::from(disable_autostart)
        + usize::from(export_html.is_some())
        + usize::from(check_implied);

    if mode_count > 1 {
        return Err("Conflicting CLI options specified".to_string());
    }
    if json && !pre_update && !smart && !arch_news && !cleaner_scan && !check_implied {
        return Err(
            "--json can only be used with --check, --pre-update, --cleaner-scan, --smart, or --arch-news"
                .to_string(),
        );
    }
    if (markdown || notify) && !check_implied {
        return Err("--markdown and --notify can only be used with --check".to_string());
    }
    if usize::from(json) + usize::from(markdown) + usize::from(notify) > 1 {
        return Err("--json, --markdown, and --notify are mutually exclusive".to_string());
    }

    if let Some(t) = tab {
        return Ok(CliAction::Gui(t));
    }
    if tray {
        return Ok(CliAction::Tray);
    }
    if smart {
        return Ok(CliAction::Smart { json });
    }
    if arch_news {
        return Ok(CliAction::ArchNews { json });
    }
    if pre_update {
        return Ok(CliAction::PreUpdate { json });
    }
    if cleaner_scan {
        return Ok(CliAction::CleanerScan { json });
    }
    if init_custom_checks {
        return Ok(CliAction::InitCustomChecks);
    }
    if enable_autostart {
        return Ok(CliAction::EnableAutostart);
    }
    if disable_autostart {
        return Ok(CliAction::DisableAutostart);
    }
    if let Some(path) = export_html {
        return Ok(CliAction::ExportHtml(path));
    }
    Ok(CliAction::Check {
        json,
        markdown,
        notify,
        category,
        min_severity,
    })
}

fn write_export_file(path: &Path, content: &str) -> std::io::Result<()> {
    settings::write_file_atomic(path, content)
}

fn exit_code_for_severity(severity: model::Severity) -> ExitCode {
    match severity {
        model::Severity::Fail => ExitCode::from(2),
        model::Severity::Warn => ExitCode::from(1),
        model::Severity::Pass | model::Severity::Info => ExitCode::SUCCESS,
    }
}

fn format_pre_update_json(gate: &maintenance::PreUpdateGate) -> Result<String, serde_json::Error> {
    let items: Vec<_> = gate
        .items
        .iter()
        .map(|(ok, msg)| {
            serde_json::json!({
                "ok": ok,
                "message": msg,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "ready": gate.ready,
        "items": items,
    }))
}

fn format_cleaner_snapshot(
    snap: &cleaner::CleanerSnapshot,
    json: bool,
) -> Result<String, serde_json::Error> {
    if json {
        return serde_json::to_string_pretty(snap);
    }
    let total_label = if snap.total_reclaimable_mb >= 1024 {
        format!("{:.2} GiB", snap.total_reclaimable_mb as f64 / 1024.0)
    } else {
        format!("{} MiB", snap.total_reclaimable_mb)
    };
    let mut lines = vec![format!(
        "Cleaner Scan — Reclaimable: {total_label} | {} system, {} dev, {} orphan(s), {} .pacnew/.pacsave",
        snap.system_items.len(),
        snap.dev_items.len(),
        snap.orphans.len(),
        snap.pacnew_files.len(),
    )];
    if !snap.system_items.is_empty() {
        lines.push(String::new());
        lines.push("System caches:".to_string());
        for item in &snap.system_items {
            let root = if item.requires_root { " [root]" } else { "" };
            lines.push(format!("  - {:<36} {:>9}{root}", item.title, item.size_label));
        }
    }
    if !snap.dev_items.is_empty() {
        lines.push(String::new());
        lines.push("Developer caches:".to_string());
        for item in &snap.dev_items {
            lines.push(format!("  - {:<36} {:>9}", item.title, item.size_label));
        }
    }
    if !snap.top_caches.is_empty() {
        lines.push(String::new());
        lines.push("Largest ~/.cache folders:".to_string());
        for entry in &snap.top_caches {
            lines.push(format!("  - {:<36} {:>5} MiB", entry.name, entry.size_mb));
        }
    }
    Ok(lines.join("\n"))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let action = match parse_cli_args(&args) {
        Ok(a) => a,
        Err(err) => {
            eprintln!("{err}");
            print_usage();
            return ExitCode::from(2);
        }
    };

    match action {
        CliAction::Gui(tab) => {
            ui::run_gui(tab);
            ExitCode::SUCCESS
        }
        CliAction::Help => {
            print_usage();
            ExitCode::SUCCESS
        }
        CliAction::Version => {
            println!("sysvet {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        CliAction::ExportHtml(path) => {
            let report = checks::run_all_checks();
            let cfg = AppSettings::load();
            let html = report_export::to_html(&report, &cfg.ignored_checks);
            if let Err(err) = write_export_file(&path, &html) {
                eprintln!("Failed to write HTML report to {}: {err}", path.display());
                return ExitCode::from(2);
            }
            println!("Saved HTML diagnostic report to {}", path.display());
            ExitCode::SUCCESS
        }
        CliAction::PreUpdate { json } => {
            let report = checks::run_all_checks();
            let gate = maintenance::evaluate_pre_update_gate(&report);
            if json {
                match format_pre_update_json(&gate) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("Failed to serialize pre-update result: {err}");
                        return ExitCode::from(2);
                    }
                }
            } else {
                println!(
                    "Pre-Update Check: {}",
                    if gate.ready {
                        "READY TO UPDATE"
                    } else {
                        "REVIEW BEFORE UPDATING"
                    }
                );
                for (ok, msg) in &gate.items {
                    println!("  [{}] {msg}", if *ok { "OK" } else { "!!" });
                }
            }
            if gate.ready {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        CliAction::CleanerScan { json } => {
            let sys = checks::collect_system_info();
            let snap = cleaner::collect_cleaner_snapshot(sys.is_arch_based);
            match format_cleaner_snapshot(&snap, json) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Failed to format cleaner scan output: {err}");
                    ExitCode::from(2)
                }
            }
        }
        CliAction::Tray => {
            tray::run_tray_mode();
            ExitCode::SUCCESS
        }
        CliAction::Smart { json } => {
            let smart_checks = smart::run_deep_smart_scan();
            let worst = smart_checks
                .iter()
                .map(|c| c.severity)
                .max()
                .unwrap_or(model::Severity::Pass);
            if json {
                match serde_json::to_string_pretty(&smart_checks) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("Failed to serialize SMART scan results: {err}");
                        return ExitCode::from(2);
                    }
                }
            } else {
                for c in smart_checks {
                    println!("[{:4}] {} — {}", c.severity.label(), c.title, c.summary);
                }
            }
            exit_code_for_severity(worst)
        }
        CliAction::ArchNews { json } => {
            let c = arch_news::check_arch_news();
            let sev = c.severity;
            if json {
                match serde_json::to_string_pretty(&c) {
                    Ok(text) => println!("{text}"),
                    Err(err) => {
                        eprintln!("Failed to serialize Arch news result: {err}");
                        return ExitCode::from(2);
                    }
                }
            } else {
                println!("[{:4}] {} — {}", c.severity.label(), c.title, c.summary);
                if let Some(d) = c.details {
                    println!("{d}");
                }
            }
            exit_code_for_severity(sev)
        }
        CliAction::InitCustomChecks => match custom_checks::init_template() {
            Ok(p) => {
                println!("Custom checks file ready at {}", p.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Failed to create custom checks template: {e}");
                ExitCode::from(2)
            }
        },
        CliAction::EnableAutostart => {
            let mut cfg = AppSettings::load();
            cfg.check_on_login = true;
            if let Err(err) = autostart::set_autostart_enabled(true).and_then(|()| cfg.save()) {
                eprintln!("Failed to enable autostart: {err}");
                return ExitCode::from(2);
            }
            println!("Enabled post-boot health check on login.");
            ExitCode::SUCCESS
        }
        CliAction::DisableAutostart => {
            let mut cfg = AppSettings::load();
            cfg.check_on_login = false;
            if let Err(err) = autostart::set_autostart_enabled(false).and_then(|()| cfg.save()) {
                eprintln!("Failed to disable autostart: {err}");
                return ExitCode::from(2);
            }
            println!("Disabled post-boot health check on login.");
            ExitCode::SUCCESS
        }
        CliAction::Check {
            json,
            markdown,
            notify,
            category,
            min_severity,
        } => {
            let mut report = checks::run_all_checks();
            apply_check_filters(&mut report, category, min_severity);
            let cfg = AppSettings::load();
            if notify {
                autostart::maybe_notify(&report, &cfg);
                return ExitCode::SUCCESS;
            }
            if markdown {
                println!("{}", report_export::to_markdown(&report, &cfg.ignored_checks));
                return exit_code_for_severity(report.overall_severity_filtered(&cfg.ignored_checks));
            }
            cli::print_report(&report, &cfg.ignored_checks, json)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parse_cli_args_validates_modes_flags_and_conflicts() {
        assert_eq!(parse_cli_args(&s(&[])), Ok(CliAction::Gui(ui::ActiveTab::Overview)));
        assert_eq!(
            parse_cli_args(&s(&["--tab", "cleaner"])),
            Ok(CliAction::Gui(ui::ActiveTab::Cleaner))
        );
        assert_eq!(
            parse_cli_args(&s(&["--tab=Storage"])),
            Ok(CliAction::Gui(ui::ActiveTab::Storage))
        );
        assert_eq!(
            parse_cli_args(&s(&["--check", "--json"])),
            Ok(CliAction::Check {
                json: true,
                markdown: false,
                notify: false,
                category: None,
                min_severity: None,
            })
        );
        assert_eq!(
            parse_cli_args(&s(&["--check", "--category", "security", "--json"])),
            Ok(CliAction::Check {
                json: true,
                markdown: false,
                notify: false,
                category: Some(model::Category::Security),
                min_severity: None,
            })
        );
        assert_eq!(
            parse_cli_args(&s(&["--category=Gaming"])),
            Ok(CliAction::Check {
                json: false,
                markdown: false,
                notify: false,
                category: Some(model::Category::Performance),
                min_severity: None,
            })
        );
        assert_eq!(
            parse_cli_args(&s(&[
                "--check",
                "--category",
                "storage",
                "--min-severity",
                "warn",
                "--json"
            ])),
            Ok(CliAction::Check {
                json: true,
                markdown: false,
                notify: false,
                category: Some(model::Category::Storage),
                min_severity: Some(model::Severity::Warn),
            })
        );
        assert_eq!(
            parse_cli_args(&s(&["--min-severity=ERROR"])),
            Ok(CliAction::Check {
                json: false,
                markdown: false,
                notify: false,
                category: None,
                min_severity: Some(model::Severity::Fail),
            })
        );
        assert!(parse_cli_args(&s(&["--min-severity"])).is_err());
        assert!(parse_cli_args(&s(&["--min-severity", "critical"])).is_err());
        assert!(parse_cli_args(&s(&["--min-severity", "warn", "--min-severity=fail"])).is_err());
        assert!(parse_cli_args(&s(&["--smart", "--min-severity", "warn"])).is_err());
        assert_eq!(parse_severity_name("ok"), Some(model::Severity::Pass));
        assert_eq!(parse_severity_name("info"), Some(model::Severity::Info));
        assert_eq!(parse_severity_name("warning"), Some(model::Severity::Warn));
        assert_eq!(parse_severity_name("fail"), Some(model::Severity::Fail));
        assert_eq!(parse_severity_name("invalid"), None);
        assert!(parse_cli_args(&s(&["--category"])).is_err());
        assert!(parse_cli_args(&s(&["--category", "bogus"])).is_err());
        assert!(parse_cli_args(&s(&["--smart", "--category", "storage"])).is_err());
        assert_eq!(parse_category_name("boot"), Some(model::Category::BootAndKernel));
        assert_eq!(
            parse_category_name("hardware"),
            Some(model::Category::DriversAndHardware)
        );
        assert_eq!(parse_category_name("hygiene"), Some(model::Category::SystemHygiene));
        assert_eq!(parse_category_name("pacman"), Some(model::Category::Packages));
        assert_eq!(parse_category_name("invalid"), None);
        assert_eq!(
            parse_cli_args(&s(&["--pre-update", "--json"])),
            Ok(CliAction::PreUpdate { json: true })
        );
        assert_eq!(
            parse_cli_args(&s(&["--cleaner-scan"])),
            Ok(CliAction::CleanerScan { json: false })
        );
        assert_eq!(
            parse_cli_args(&s(&["--cleaner-scan", "--json"])),
            Ok(CliAction::CleanerScan { json: true })
        );
        assert!(parse_cli_args(&s(&["--cleaner-scan", "--check"])).is_err());
        assert!(parse_cli_args(&s(&["--cleaner-scan", "--markdown"])).is_err());
        assert!(parse_cli_args(&s(&["--cleaner-scan", "--min-severity", "warn"])).is_err());
        assert_eq!(
            parse_cli_args(&s(&["--smart", "--json"])),
            Ok(CliAction::Smart { json: true })
        );
        assert_eq!(
            parse_cli_args(&s(&["--arch-news", "--json"])),
            Ok(CliAction::ArchNews { json: true })
        );
        assert_eq!(
            parse_cli_args(&s(&["--export-html=/tmp/out.html"])),
            Ok(CliAction::ExportHtml(PathBuf::from("/tmp/out.html")))
        );

        assert!(parse_cli_args(&s(&["--tab"])).is_err());
        assert!(parse_cli_args(&s(&["--tab", "nonexistent"])).is_err());
        assert!(parse_cli_args(&s(&["--tab=bogus"])).is_err());
        assert!(parse_cli_args(&s(&["--export-html"])).is_err());
        assert!(parse_cli_args(&s(&["--export-html="])).is_err());
        assert!(parse_cli_args(&s(&["--export-html", "--json"])).is_err());
        assert!(parse_cli_args(&s(&["--check", "--bogus"])).is_err());
        assert!(parse_cli_args(&s(&["--check", "--json", "--markdown"])).is_err());
        assert!(parse_cli_args(&s(&["--smart", "--markdown"])).is_err());
        assert!(parse_cli_args(&s(&["--tray", "--check"])).is_err());
        assert!(parse_cli_args(&s(&["--enable-autostart", "--disable-autostart"])).is_err());
        assert!(parse_cli_args(&s(&["--tab", "cleaner", "--tab", "storage"])).is_err());
        assert!(parse_cli_args(&s(&["--category", "security", "--category=storage"])).is_err());
        assert!(parse_cli_args(&s(&["--export-html", "a.html", "--export-html=b.html"])).is_err());
        assert_eq!(exit_code_for_severity(model::Severity::Pass), ExitCode::SUCCESS);
        assert_eq!(exit_code_for_severity(model::Severity::Warn), ExitCode::from(1));
        assert_eq!(exit_code_for_severity(model::Severity::Fail), ExitCode::from(2));
    }

    #[test]
    fn write_export_file_creates_missing_parent_dirs() {
        let base = std::env::temp_dir().join(format!("sysvet-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let nested = base.join("reports").join("health.html");
        write_export_file(&nested, "<html>ok</html>").unwrap();
        assert_eq!(std::fs::read_to_string(&nested).unwrap(), "<html>ok</html>");
        write_export_file(&nested, "<html>v2</html>").unwrap();
        assert_eq!(std::fs::read_to_string(&nested).unwrap(), "<html>v2</html>");
        assert_eq!(std::fs::read_dir(nested.parent().unwrap()).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn format_pre_update_json_serializes_ready_and_items() {
        let gate = maintenance::PreUpdateGate {
            ready: false,
            items: vec![
                (true, "DB unlocked".to_string()),
                (false, "/boot low space".to_string()),
            ],
        };
        let json = format_pre_update_json(&gate).unwrap();
        let val: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(val["ready"], false);
        assert_eq!(val["items"][0]["ok"], true);
        assert_eq!(val["items"][1]["message"], "/boot low space");
    }

    #[test]
    fn apply_check_filters_combines_category_and_min_severity() {
        let mut report = model::DiagnosticReport {
            timestamp: "2027-01-01T00:00:00Z".into(),
            system: model::SystemInfo {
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
                model::CheckResult::new(
                    "s.pass",
                    model::Category::Storage,
                    model::Severity::Pass,
                    "Pass",
                    "ok",
                ),
                model::CheckResult::new(
                    "s.warn",
                    model::Category::Storage,
                    model::Severity::Warn,
                    "Warn",
                    "warn",
                ),
                model::CheckResult::new(
                    "sec.fail",
                    model::Category::Security,
                    model::Severity::Fail,
                    "Fail",
                    "fail",
                ),
            ],
            slowest_boot_units: Vec::new(),
            boot_diff: None,
            duration_ms: 5,
        };

        apply_check_filters(
            &mut report,
            Some(model::Category::Storage),
            Some(model::Severity::Warn),
        );
        assert_eq!(report.checks.len(), 1);
        assert_eq!(report.checks[0].id, "s.warn");
    }

    #[test]
    fn format_cleaner_snapshot_renders_text_and_json() {
        let snap = cleaner::CleanerSnapshot {
            system_items: vec![cleaner::CleanupItem {
                id: "pacman_cache".into(),
                title: "Clean Pacman package cache".into(),
                description: "Keep 2 versions".into(),
                size_label: "1.50 GB".into(),
                reclaimable_mb: 1536,
                requires_root: true,
                safe_default: true,
                command: "paccache -rk2".into(),
            }],
            dev_items: vec![cleaner::CleanupItem {
                id: "cargo_cache".into(),
                title: "Cargo registry cache".into(),
                description: "Downloaded crates".into(),
                size_label: "256 MB".into(),
                reclaimable_mb: 256,
                requires_root: false,
                safe_default: false,
                command: "rm -rf ~/.cargo/registry/cache".into(),
            }],
            orphans: vec![cleaner::OrphanPackage {
                name: "unused-lib".into(),
                version: "1.0-1".into(),
                size_kib: 4096,
                description: "Orphan library".into(),
            }],
            pacnew_files: vec![cleaner::PacnewEntry {
                pacnew_path: "/etc/pacman.conf.pacnew".into(),
                target_path: "/etc/pacman.conf".into(),
                kind: "pacnew",
            }],
            top_caches: vec![cleaner::CacheDirEntry {
                name: "paru".into(),
                path: "/home/user/.cache/paru".into(),
                size_mb: 320,
            }],
            total_reclaimable_mb: 1792,
        };

        let text = format_cleaner_snapshot(&snap, false).unwrap();
        assert!(text.contains("Reclaimable: 1.75 GiB"));
        assert!(text.contains("1 system, 1 dev, 1 orphan(s), 1 .pacnew/.pacsave"));
        assert!(text.contains("Clean Pacman package cache"));
        assert!(text.contains("[root]"));
        assert!(text.contains("Cargo registry cache"));
        assert!(text.contains("paru"));

        let json_out = format_cleaner_snapshot(&snap, true).unwrap();
        let val: serde_json::Value = serde_json::from_str(&json_out).unwrap();
        assert_eq!(val["total_reclaimable_mb"], 1792);
        assert_eq!(val["system_items"][0]["id"], "pacman_cache");
        assert_eq!(val["orphans"][0]["name"], "unused-lib");
        assert_eq!(val["pacnew_files"][0]["kind"], "pacnew");
    }
}
