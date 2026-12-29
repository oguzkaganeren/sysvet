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
use std::process::ExitCode;

use settings::AppSettings;

fn print_usage() {
    println!("sysvet — Linux system health & maintenance desktop application");
    println!();
    println!("Usage:");
    println!("  sysvet                      Launch the desktop GUI");
    println!("  sysvet --tab <tab>          Launch GUI on a tab (overview, monitor, cleaner, storage, services, diagnostics, settings)");
    println!("  sysvet --tray               Run as a background system tray status icon");
    println!("  sysvet --smart              Run privileged NVMe/SATA SMART disk scan");
    println!("  sysvet --arch-news          Check Arch Linux news for manual-intervention notices");
    println!("  sysvet --pre-update [--json] Check system readiness before updating");
    println!("  sysvet --init-custom-checks Create ~/.config/sysvet/custom_checks.json starter");
    println!("  sysvet --check              Run diagnostics and print a terminal summary");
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

fn parse_tab_arg(args: &[String]) -> Result<Option<ui::ActiveTab>, String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(rest) = arg.strip_prefix("--tab=") {
            return parse_tab_name(rest)
                .map(Some)
                .ok_or_else(|| format!("Unknown tab '{rest}'"));
        }
        if arg == "--tab" {
            let Some(next) = iter.next() else {
                return Err("Missing tab name after --tab".to_string());
            };
            return parse_tab_name(next)
                .map(Some)
                .ok_or_else(|| format!("Unknown tab '{next}'"));
        }
    }
    Ok(None)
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

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() {
        ui::run_gui(ui::ActiveTab::Overview);
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("sysvet {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    match parse_tab_arg(&args) {
        Ok(Some(tab)) => {
            ui::run_gui(tab);
            return ExitCode::SUCCESS;
        }
        Ok(None) => {}
        Err(err) => {
            eprintln!("{err}");
            print_usage();
            return ExitCode::from(2);
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--export-html") {
        let Some(path) = args.get(pos + 1) else {
            eprintln!("Usage: sysvet --export-html <output.html>");
            return ExitCode::from(2);
        };
        let report = checks::run_all_checks();
        let cfg = AppSettings::load();
        let html = report_export::to_html(&report, &cfg.ignored_checks);
        if let Err(err) = std::fs::write(path, html) {
            eprintln!("Failed to write HTML report to {path}: {err}");
            return ExitCode::from(2);
        }
        println!("Saved HTML diagnostic report to {path}");
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--pre-update") {
        let report = checks::run_all_checks();
        let gate = maintenance::evaluate_pre_update_gate(&report);
        if args.iter().any(|a| a == "--json") {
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
        return if gate.ready {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if args.iter().any(|a| a == "--tray") {
        tray::run_tray_mode();
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--smart") {
        let smart_checks = smart::run_deep_smart_scan();
        for c in smart_checks {
            println!("[{:4}] {} — {}", c.severity.label(), c.title, c.summary);
        }
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--arch-news") {
        let c = arch_news::check_arch_news();
        println!("[{:4}] {} — {}", c.severity.label(), c.title, c.summary);
        if let Some(d) = c.details {
            println!("{d}");
        }
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--init-custom-checks") {
        match custom_checks::init_template() {
            Ok(p) => {
                println!("Custom checks file ready at {}", p.display());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("Failed to create custom checks template: {e}");
                return ExitCode::from(2);
            }
        }
    }

    if args.iter().any(|a| a == "--enable-autostart") {
        let mut cfg = AppSettings::load();
        cfg.check_on_login = true;
        if let Err(err) = autostart::set_autostart_enabled(true).and_then(|()| cfg.save()) {
            eprintln!("Failed to enable autostart: {err}");
            return ExitCode::from(2);
        }
        println!("Enabled post-boot health check on login.");
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--disable-autostart") {
        let mut cfg = AppSettings::load();
        cfg.check_on_login = false;
        if let Err(err) = autostart::set_autostart_enabled(false).and_then(|()| cfg.save()) {
            eprintln!("Failed to disable autostart: {err}");
            return ExitCode::from(2);
        }
        println!("Disabled post-boot health check on login.");
        return ExitCode::SUCCESS;
    }

    let json = args.iter().any(|a| a == "--json");
    let markdown = args.iter().any(|a| a == "--markdown");
    let notify = args.iter().any(|a| a == "--notify");
    let check_mode = args.iter().any(|a| a == "--check") || json || markdown || notify;

    if check_mode {
        let report = checks::run_all_checks();
        let cfg = AppSettings::load();
        if notify {
            autostart::maybe_notify(&report, &cfg);
            return ExitCode::SUCCESS;
        }
        if markdown {
            println!("{}", report_export::to_markdown(&report, &cfg.ignored_checks));
            return ExitCode::SUCCESS;
        }
        return cli::print_report(&report, json);
    }

    eprintln!("Unknown arguments: {}", args.join(" "));
    print_usage();
    ExitCode::from(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parse_tab_arg_validates_known_and_invalid_tabs() {
        assert_eq!(parse_tab_arg(&s(&["--tab", "cleaner"])), Ok(Some(ui::ActiveTab::Cleaner)));
        assert_eq!(parse_tab_arg(&s(&["--tab=Storage"])), Ok(Some(ui::ActiveTab::Storage)));
        assert_eq!(parse_tab_arg(&s(&["--check"])), Ok(None));
        assert!(parse_tab_arg(&s(&["--tab"])).is_err());
        assert!(parse_tab_arg(&s(&["--tab", "nonexistent"])).is_err());
        assert!(parse_tab_arg(&s(&["--tab=bogus"])).is_err());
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
}
