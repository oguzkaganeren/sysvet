use std::fs;

use crate::checks::run_cmd;

#[derive(Debug, Clone)]
pub struct GpuEntry {
    pub name: String,
    pub driver: String,
}

#[derive(Debug, Clone)]
pub struct MountEntry {
    pub mount_point: String,
    pub fs_type: String,
    pub used_pct: u32,
    pub avail: String,
    pub total: String,
}

#[derive(Debug, Clone)]
pub struct ThermalReading {
    pub label: String,
    pub temp_c: f64,
}

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub cpu_model: String,
    pub cpu_threads: usize,
    pub cpu_freq_mhz: Option<u32>,
    pub cpu_governor: String,
    pub microcode: String,
    pub scheduler: String,
    pub mem_total_mb: u64,
    pub mem_used_mb: u64,
    pub swap_total_mb: u64,
    pub swap_used_mb: u64,
    pub gpus: Vec<GpuEntry>,
    pub mounts: Vec<MountEntry>,
    pub sensors: Vec<ThermalReading>,
}

pub fn collect_hardware_snapshot() -> HardwareSnapshot {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let cpu_model = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("model name"))
        .and_then(|r| r.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let cpu_threads = cpuinfo
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count()
        .max(1);

    let microcode = cpuinfo
        .lines()
        .find_map(|l| l.strip_prefix("microcode"))
        .and_then(|r| r.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_else(|| "—".to_string());

    let cpu_freq_mhz = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);

    let cpu_governor = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let scheduler = match fs::read_to_string("/sys/kernel/sched_ext/state")
        .map(|s| s.trim().to_string())
        .as_deref()
    {
        Ok("enabled") => fs::read_to_string("/sys/kernel/sched_ext/root/ops")
            .map(|s| format!("sched_ext ({})", s.trim()))
            .unwrap_or_else(|_| "sched_ext".to_string()),
        _ => "EEVDF (default)".to_string(),
    };

    let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let (mem_total_mb, mem_used_mb, swap_total_mb, swap_used_mb) = parse_meminfo(&meminfo);

    let gpus = collect_gpus();
    let mounts = collect_mounts();
    let sensors = collect_thermals();

    HardwareSnapshot {
        cpu_model,
        cpu_threads,
        cpu_freq_mhz,
        cpu_governor,
        microcode,
        scheduler,
        mem_total_mb,
        mem_used_mb,
        swap_total_mb,
        swap_used_mb,
        gpus,
        mounts,
        sensors,
    }
}

pub fn parse_meminfo(content: &str) -> (u64, u64, u64, u64) {
    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    let mut swap_total = 0u64;
    let mut swap_free = 0u64;

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => mem_total = val / 1024,
            "MemAvailable:" => mem_avail = val / 1024,
            "SwapTotal:" => swap_total = val / 1024,
            "SwapFree:" => swap_free = val / 1024,
            _ => {}
        }
    }

    let mem_used = mem_total.saturating_sub(mem_avail);
    let swap_used = swap_total.saturating_sub(swap_free);
    (mem_total, mem_used, swap_total, swap_used)
}

fn collect_gpus() -> Vec<GpuEntry> {
    let Some(out) = run_cmd("lspci", &["-k"]) else {
        return Vec::new();
    };
    let lines: Vec<&str> = out.stdout.lines().collect();
    let mut gpus = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.contains("VGA compatible controller")
            || line.contains("3D controller")
            || line.contains("Display controller")
        {
            let name = line
                .split_once(": ")
                .map(|(_, d)| d)
                .unwrap_or(line)
                .trim()
                .to_string();
            let driver = lines
                .iter()
                .skip(i + 1)
                .take(4)
                .find_map(|l| l.trim().strip_prefix("Kernel driver in use:"))
                .map(|d| d.trim().to_string())
                .unwrap_or_else(|| "none".to_string());
            gpus.push(GpuEntry { name, driver });
        }
    }
    gpus
}

fn collect_mounts() -> Vec<MountEntry> {
    let Some(out) = run_cmd("df", &["-P", "-T", "-h"]) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut mounts = Vec::new();
    for line in out.stdout.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 7 {
            continue;
        }
        let fs_type = cols[1];
        if matches!(
            fs_type,
            "tmpfs" | "devtmpfs" | "squashfs" | "overlay" | "efivarfs" | "ramfs" | "proc" | "sysfs"
        ) {
            continue;
        }
        let mount_point = cols[6];
        if !seen.insert(mount_point.to_string()) {
            continue;
        }
        let used_pct = cols[5].trim_end_matches('%').parse::<u32>().unwrap_or(0);
        mounts.push(MountEntry {
            mount_point: mount_point.to_string(),
            fs_type: fs_type.to_string(),
            used_pct,
            avail: cols[4].to_string(),
            total: cols[2].to_string(),
        });
    }
    mounts
}

fn collect_thermals() -> Vec<ThermalReading> {
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return Vec::new();
    };
    let mut readings = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        let chip = fs::read_to_string(dir.join("name"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "sensor".to_string());
        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten() {
            let fname = file.file_name().to_string_lossy().into_owned();
            if fname.starts_with("temp")
                && fname.ends_with("_input")
                && let Ok(raw) = fs::read_to_string(file.path())
                && let Ok(millic) = raw.trim().parse::<i64>()
            {
                let c = millic as f64 / 1000.0;
                if (5.0..=125.0).contains(&c) {
                    let label_file = fname.replace("_input", "_label");
                    let label = fs::read_to_string(dir.join(label_file))
                        .map(|s| format!("{chip} · {}", s.trim()))
                        .unwrap_or_else(|_| chip.clone());
                    readings.push(ThermalReading { label, temp_c: c });
                }
            }
        }
    }
    readings.sort_by(|a, b| b.temp_c.total_cmp(&a.temp_c));
    readings.truncate(10);
    readings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_meminfo_values() {
        let sample = "\
MemTotal:       32768000 kB
MemFree:        10000000 kB
MemAvailable:   20480000 kB
SwapTotal:      16384000 kB
SwapFree:       12288000 kB
";
        let (mt, mu, st, su) = parse_meminfo(sample);
        assert_eq!(mt, 32000);
        assert_eq!(mu, 12000);
        assert_eq!(st, 16000);
        assert_eq!(su, 4000);
    }
}
