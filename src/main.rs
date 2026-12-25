mod checks;
mod cli;
mod model;

use std::env;
use std::process::ExitCode;

fn print_usage() {
    println!("sysvet — Linux system health & post-update diagnostics");
    println!();
    println!("Usage:");
    println!("  sysvet --check           Run diagnostics and print a terminal summary");
    println!("  sysvet --check --json    Run diagnostics and output JSON");
    println!("  sysvet --help            Show this help message");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let json = args.iter().any(|a| a == "--json");
    let check_mode = args.iter().any(|a| a == "--check") || args.is_empty();

    if check_mode {
        let report = checks::run_all_checks();
        return cli::print_report(&report, json);
    }

    eprintln!("Unknown arguments: {}", args.join(" "));
    print_usage();
    ExitCode::from(2)
}
