use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    vec![
        check_gaming_readiness(),
        check_gpu_pcie_link(),
        check_vulkan_icds(),
        check_oom_and_swappiness(),
    ]
}

fn check_gaming_readiness() -> CheckResult {
    let max_map_count = fs::read_to_string("/proc/sys/vm/max_map_count")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);

    let has_ntsync = Path::new("/dev/ntsync").exists();
    let has_gamemode = run_cmd("which", &["gamemoderun"]).is_some_and(|o| o.success);
    let has_mangohud = run_cmd("which", &["mangohud"]).is_some_and(|o| o.success);

    let hard_nofile = read_hard_nofile_limit().unwrap_or(0);

    let mut notes = vec![format!("vm.max_map_count={max_map_count}")];
    if hard_nofile > 0 {
        notes.push(format!("nofile={hard_nofile}"));
    }
    if has_ntsync {
        notes.push("ntsync: ready".to_string());
    }
    if has_gamemode {
        notes.push("gamemode: installed".to_string());
    }
    if has_mangohud {
        notes.push("mangohud: installed".to_string());
    }

    let mut issues = Vec::new();
    if max_map_count > 0 && max_map_count < 524_288 {
        issues.push(format!(
            "vm.max_map_count is low ({max_map_count}, recommended >= 1048576 for modern games/Proton)"
        ));
    }
    if hard_nofile > 0 && hard_nofile < 524_288 {
        issues.push(format!(
            "hard open-file limit is low ({hard_nofile}, recommended >= 524288 for esync/Proton)"
        ));
    }

    if issues.is_empty() {
        CheckResult::new(
            "perf.gaming_ready",
            Category::Performance,
            Severity::Pass,
            "Gaming & Proton kernel limits optimal",
            notes.join(" | "),
        )
    } else {
        CheckResult::new(
            "perf.gaming_ready",
            Category::Performance,
            Severity::Warn,
            "Suboptimal kernel limits for Steam/Proton gaming",
            issues.join("; "),
        )
        .with_details(notes.join("\n"))
        .with_fix(
            "Increase vm.max_map_count via sysctl to prevent crashes in memory-heavy games.",
            Some("echo 'vm.max_map_count=1048576' | sudo tee /etc/sysctl.d/99-gaming.conf && sudo sysctl --system"),
        )
    }
}

fn read_hard_nofile_limit() -> Option<u64> {
    let limits = fs::read_to_string("/proc/self/limits").ok()?;
    for line in limits.lines() {
        if line.starts_with("Max open files") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            // "Max" "open" "files" <soft> <hard> "files"
            if parts.len() >= 5 {
                if parts[4] == "unlimited" {
                    return Some(u64::MAX);
                }
                return parts[4].parse::<u64>().ok();
            }
        }
    }
    None
}

fn check_gpu_pcie_link() -> CheckResult {
    let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") else {
        return CheckResult::new(
            "perf.gpu_pcie",
            Category::Performance,
            Severity::Info,
            "PCIe link check unavailable",
            "Could not read /sys/bus/pci/devices",
        );
    };

    let mut gpu_links = Vec::new();
    let mut bottlenecked = Vec::new();

    for entry in entries.flatten() {
        let dir = entry.path();
        let class = fs::read_to_string(dir.join("class"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        // PCI class 0x03xxxx = Display controller (VGA / 3D)
        if !class.starts_with("0x03") {
            continue;
        }
        let cur_w = fs::read_to_string(dir.join("current_link_width"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let max_w = fs::read_to_string(dir.join("max_link_width"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let cur_s = fs::read_to_string(dir.join("current_link_speed"))
            .ok()
            .map(|s| s.trim().to_string());
        let max_s = fs::read_to_string(dir.join("max_link_speed"))
            .ok()
            .map(|s| s.trim().to_string());

        if let (Some(cw), Some(mw)) = (cur_w, max_w)
            && (4..=32).contains(&mw)
            && (1..=32).contains(&cw)
        {
            let addr = entry.file_name().to_string_lossy().into_owned();
            let speed_note = match (cur_s, max_s) {
                (Some(cs), Some(ms)) => format!("{cs} (max {ms})"),
                _ => String::new(),
            };
            let desc = format!("{addr}: PCIe x{cw}/x{mw} {speed_note}").trim().to_string();
            gpu_links.push(desc.clone());
            // Width downgrade (e.g. x16 card stuck at x4 or x1) is a real hardware/slot bottleneck.
            // Speed alone often downclocks at idle (ASPM/power saving), so only flag width mismatch.
            if cw < mw && cw <= 4 {
                bottlenecked.push(desc);
            }
        }
    }

    if gpu_links.is_empty() {
        CheckResult::new(
            "perf.gpu_pcie",
            Category::Performance,
            Severity::Info,
            "No discrete PCIe GPU link detected",
            "Integrated graphics or virtualized GPU in use",
        )
    } else if bottlenecked.is_empty() {
        CheckResult::new(
            "perf.gpu_pcie",
            Category::Performance,
            Severity::Pass,
            "Discrete GPU PCIe lane width optimal",
            gpu_links.join(" | "),
        )
    } else {
        CheckResult::new(
            "perf.gpu_pcie",
            Category::Performance,
            Severity::Warn,
            "GPU running at reduced PCIe lane width",
            bottlenecked.join(" | "),
        )
        .with_details(gpu_links.join("\n"))
        .with_fix(
            "Reseat the GPU, check BIOS PCIe slot settings, or ensure it is installed in the primary x16 slot.",
            Some("lspci -vv | grep -A20 -E 'VGA|3D' | grep -E 'LnkCap|LnkSta'"),
        )
    }
}

fn check_vulkan_icds() -> CheckResult {
    let dir = Path::new("/usr/share/vulkan/icd.d");
    let Ok(entries) = fs::read_dir(dir) else {
        return CheckResult::new(
            "perf.vulkan_icd",
            Category::Performance,
            Severity::Info,
            "No Vulkan ICD manifests found",
            "/usr/share/vulkan/icd.d is missing or empty",
        );
    };

    let mut icds: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    icds.sort();

    let has_radv = icds.iter().any(|n| n.contains("radeon_icd"));
    let has_amdvlk = icds.iter().any(|n| n.contains("amd_icd"));

    if has_radv && has_amdvlk {
        CheckResult::new(
            "perf.vulkan_icd",
            Category::Performance,
            Severity::Warn,
            "Conflicting AMD Vulkan drivers installed (RADV + AMDVLK)",
            "Having both amdvlk and vulkan-radeon (RADV) often causes games to pick the slower driver",
        )
        .with_details(icds.join("\n"))
        .with_fix(
            "Remove amdvlk unless you specifically need it so games consistently use Mesa RADV.",
            Some("sudo pacman -Rns amdvlk lib32-amdvlk"),
        )
    } else if icds.is_empty() {
        CheckResult::new(
            "perf.vulkan_icd",
            Category::Performance,
            Severity::Warn,
            "No Vulkan ICD driver installed",
            "Vulkan games and DXVK/VKD3D will not work without a Vulkan driver",
        )
        .with_fix(
            "Install the Vulkan driver for your GPU (vulkan-radeon, vulkan-intel, or nvidia-utils).",
            Some("ls /usr/share/vulkan/icd.d"),
        )
    } else {
        CheckResult::new(
            "perf.vulkan_icd",
            Category::Performance,
            Severity::Pass,
            format!("{} Vulkan ICD driver(s) configured cleanly", icds.len()),
            icds.join(", "),
        )
    }
}

fn check_oom_and_swappiness() -> CheckResult {
    let swappiness = fs::read_to_string("/proc/sys/vm/swappiness")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(60);

    let swaps = fs::read_to_string("/proc/swaps").unwrap_or_default();
    let has_zram = swaps.contains("zram");

    let oom_daemon = ["systemd-oomd.service", "earlyoom.service", "ananicy-cpp.service"]
        .into_iter()
        .find(|svc| {
            run_cmd("systemctl", &["is-active", svc])
                .is_some_and(|o| o.stdout.trim() == "active")
        });

    let mut notes = vec![format!("vm.swappiness={swappiness}")];
    if has_zram {
        notes.push("zram active".to_string());
    }
    if let Some(svc) = oom_daemon {
        notes.push(format!("{svc}: active"));
    }

    if has_zram && swappiness < 60 {
        CheckResult::new(
            "perf.memory_tuning",
            Category::Performance,
            Severity::Info,
            format!("Low vm.swappiness ({swappiness}) with zram active"),
            "With zram, higher swappiness (100–180) allows faster compressed memory reclamation",
        )
        .with_details(notes.join(" | "))
    } else {
        CheckResult::new(
            "perf.memory_tuning",
            Category::Performance,
            Severity::Pass,
            "Memory & OOM tuning healthy",
            notes.join(" | "),
        )
    }
}
