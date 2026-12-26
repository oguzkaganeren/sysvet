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
    println!("  sysvet --pre-update         Check system readiness before updating");
    println!("  sysvet --init-custom-checks Create ~/.config/sysvet/custom_checks.json starter");
    println!("  sysvet --check              Run diagnostics and print a terminal summary");
    println!("  sysvet --check --json       Run diagnostics and output JSON");
    println!("  sysvet --check --markdown   Run diagnostics and output a privacy-safe Markdown report");
    println!("  sysvet --check --notify     Run silently and send a desktop notification on issues");
    println!("  sysvet --export-html <file> Export a standalone HTML diagnostic report");
    println!("  sysvet --enable-autostart   Enable post-boot health check on login");
    println!("  sysvet --disable-autostart  Disable post-boot health check on login");
    println!("  sysvet --help               Show this help message");
}

fn parse_tab_arg(args: &[String]) -> Option<ui::ActiveTab> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let val = if let Some(rest) = arg.strip_prefix("--tab=") {
            Some(rest)
        } else if arg == "--tab" {
            iter.next().map(String::as_str)
        } else {
            None
        };
        if let Some(name) = val {
            return match name.to_lowercase().as_str() {
                "overview" | "all" => Some(ui::ActiveTab::Overview),
                "monitor" | "sysinfo" | "system" | "info" => Some(ui::ActiveTab::Monitor),
                "cleaner" | "maintenance" | "cleanup" | "pre-update" => Some(ui::ActiveTab::Cleaner),
                "storage" | "disk" | "snapshots" | "smart" => Some(ui::ActiveTab::Storage),
                "services" | "systemd" | "startup" => Some(ui::ActiveTab::Services),
                "diagnostics" | "health" | "kernel" | "boot" | "drivers" | "performance"
                | "gaming" | "security" | "hygiene" | "packages" | "logs" | "history" => {
                    Some(ui::ActiveTab::Diagnostics)
                }
                "settings" => Some(ui::ActiveTab::Settings),
                _ => None,
            };
        }
    }
    None
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() {
        ui::run_gui(ui::ActiveTab::Overview);
        return ExitCode::SUCCESS;
    }

    if let Some(tab) = parse_tab_arg(&args) {
        ui::run_gui(tab);
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return ExitCode::SUCCESS;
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
