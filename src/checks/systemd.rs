use crate::checks::run_cmd;
use crate::model::{BootUnitTiming, Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    vec![
        check_failed_system_units(),
        check_failed_user_units(),
        check_boot_time(),
    ]
}

fn check_failed_system_units() -> CheckResult {
    let Some(out) = run_cmd("systemctl", &["--failed", "--no-legend", "--plain"]) else {
        return CheckResult::new(
            "systemd.failed_system",
            Category::BootAndKernel,
            Severity::Info,
            "Systemd check unavailable",
            "systemctl command not found",
        );
    };

    let units = parse_failed_units(&out.stdout);
    if units.is_empty() {
        CheckResult::new(
            "systemd.failed_system",
            Category::BootAndKernel,
            Severity::Pass,
            "All system services healthy",
            "No failed systemd system units",
        )
    } else {
        let first = units[0].clone();
        CheckResult::new(
            "systemd.failed_system",
            Category::BootAndKernel,
            Severity::Fail,
            format!("{} failed system service(s)", units.len()),
            units.join(", "),
        )
        .with_details(out.stdout.trim())
        .with_fix(
            "Inspect the failed service logs to see why it did not start after boot.",
            Some(format!("systemctl status {first}")),
        )
    }
}

fn check_failed_user_units() -> CheckResult {
    let Some(out) = run_cmd("systemctl", &["--user", "--failed", "--no-legend", "--plain"]) else {
        return CheckResult::new(
            "systemd.failed_user",
            Category::BootAndKernel,
            Severity::Info,
            "User systemd check unavailable",
            "Could not query user systemd session",
        );
    };

    let units = parse_failed_units(&out.stdout);
    if units.is_empty() {
        CheckResult::new(
            "systemd.failed_user",
            Category::BootAndKernel,
            Severity::Pass,
            "All user services healthy",
            "No failed systemd user units",
        )
    } else {
        let first = units[0].clone();
        CheckResult::new(
            "systemd.failed_user",
            Category::BootAndKernel,
            Severity::Warn,
            format!("{} failed user service(s)", units.len()),
            units.join(", "),
        )
        .with_details(out.stdout.trim())
        .with_fix(
            "Check the failed user unit status to diagnose desktop session issues.",
            Some(format!("systemctl --user status {first}")),
        )
    }
}

fn check_boot_time() -> CheckResult {
    let Some(out) = run_cmd("systemd-analyze", &["time"]) else {
        return CheckResult::new(
            "systemd.boot_time",
            Category::BootAndKernel,
            Severity::Info,
            "Boot time analysis unavailable",
            "systemd-analyze not available",
        );
    };

    let first_line = out.stdout.lines().next().unwrap_or("").trim();
    if first_line.is_empty() || !out.success {
        return CheckResult::new(
            "systemd.boot_time",
            Category::BootAndKernel,
            Severity::Info,
            "Boot still finishing or timing unavailable",
            out.stderr.trim().to_string(),
        );
    }

    let total_secs = parse_boot_total_seconds(first_line);
    let blame = run_cmd("systemd-analyze", &["blame"])
        .map(|b| b.stdout.lines().take(8).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default();

    let severity = match total_secs {
        Some(secs) if secs >= 60.0 => Severity::Warn,
        _ => Severity::Pass,
    };

    let mut res = CheckResult::new(
        "systemd.boot_time",
        Category::BootAndKernel,
        severity,
        match total_secs {
            Some(secs) => format!("Boot completed in {secs:.1}s"),
            None => "Boot timing recorded".to_string(),
        },
        first_line,
    )
    .with_details(blame);

    if severity == Severity::Warn {
        res = res.with_fix(
            "Boot took over 60 seconds. Check which services slowed down startup.",
            Some("systemd-analyze critical-chain"),
        );
    }

    res
}

pub fn parse_failed_units(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let name = trimmed.split_whitespace().next()?;
            Some(name.to_string())
        })
        .collect()
}

pub fn parse_boot_total_seconds(line: &str) -> Option<f64> {
    // Example: "Startup finished in 4.123s (firmware) + 1.2s (loader) + 2.1s (kernel) + 8.4s (userspace) = 15.823s"
    let rhs = line.rsplit('=').next()?.trim();
    parse_systemd_duration(rhs)
}

fn parse_systemd_duration(token: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut found = false;
    for part in token.split_whitespace() {
        if let Some(mins) = part.strip_suffix("min") {
            if let Ok(v) = mins.parse::<f64>() {
                total += v * 60.0;
                found = true;
            }
        } else if let Some(ms) = part.strip_suffix("ms") {
            if let Ok(v) = ms.parse::<f64>() {
                total += v / 1000.0;
                found = true;
            }
        } else if let Some(secs) = part.strip_suffix('s')
            && let Ok(v) = secs.parse::<f64>()
        {
            total += v;
            found = true;
        }
    }
    found.then_some(total)
}

pub fn collect_slowest_boot_units(limit: usize) -> Vec<BootUnitTiming> {
    let Some(out) = run_cmd("systemd-analyze", &["blame", "--no-pager"]) else {
        return Vec::new();
    };
    if !out.success {
        return Vec::new();
    }
    parse_systemd_blame(&out.stdout, limit)
}

pub fn parse_systemd_blame(output: &str, limit: usize) -> Vec<BootUnitTiming> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Format: "4.123s NetworkManager-wait-online.service" or "1min 5.2s foo.service"
        let Some((dur_part, unit)) = trimmed.rsplit_once(' ') else {
            continue;
        };
        let unit_name = unit.trim();
        // Skip noisy `.device` udev symlink units so real services & mounts stand out.
        if unit_name.ends_with(".device") {
            continue;
        }
        if let Some(secs) = parse_systemd_duration(dur_part.trim()) {
            let ms = (secs * 1000.0).round() as u64;
            if ms > 0 {
                items.push(BootUnitTiming {
                    unit: unit_name.to_string(),
                    duration_ms: ms,
                });
            }
        }
        if items.len() >= limit {
            break;
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_failed_unit_names() {
        let sample = "bluetooth.service loaded failed failed Bluetooth service\n";
        assert_eq!(parse_failed_units(sample), vec!["bluetooth.service"]);
    }

    #[test]
    fn parses_boot_total_duration() {
        let line = "Startup finished in 2.5s (kernel) + 1min 5.25s (userspace) = 1min 7.75s";
        let secs = parse_boot_total_seconds(line).unwrap();
        assert!((secs - 67.75).abs() < 0.01);
    }

    #[test]
    fn parses_systemd_analyze_blame_bars() {
        let sample = "\
  5.120s NetworkManager-wait-online.service
  1min 1.500s heavy-backup.service
  420ms systemd-udev-trigger.service
";
        let units = parse_systemd_blame(sample, 8);
        assert_eq!(units.len(), 3);
        assert_eq!(units[0].unit, "NetworkManager-wait-online.service");
        assert_eq!(units[0].duration_ms, 5120);
        assert_eq!(units[1].duration_ms, 61500);
        assert_eq!(units[2].duration_ms, 420);
    }
}
