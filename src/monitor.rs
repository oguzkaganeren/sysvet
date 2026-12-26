use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::Path;

use crate::checks::run_cmd;

const HISTORY_LEN: usize = 30;
const PAGE_SIZE_KIB: f64 = 4.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct CpuTick {
    pub total: u64,
    pub idle: u64,
}

impl CpuTick {
    fn delta_pct(prev: Self, curr: Self) -> f32 {
        let total_d = curr.total.saturating_sub(prev.total);
        let idle_d = curr.idle.saturating_sub(prev.idle);
        if total_d == 0 {
            return 0.0;
        }
        let busy = total_d.saturating_sub(idle_d) as f32;
        ((busy / total_d as f32) * 100.0).clamp(0.0, 100.0)
    }
}

#[derive(Debug, Clone)]
pub struct GpuLiveStats {
    pub name: String,
    pub util_pct: Option<u8>,
    pub vram_used_mib: Option<u64>,
    pub vram_total_mib: Option<u64>,
    pub temp_c: Option<f32>,
    pub fan_rpm: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorKind {
    Temp,
    Fan,
}

#[derive(Debug, Clone)]
pub struct SensorReading {
    pub label: String,
    pub chip: String,
    pub value: f32,
    pub unit: &'static str,
    pub kind: SensorKind,
}

#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub mem_mib: f64,
    pub cmdline: String,
}

#[derive(Debug, Clone)]
pub struct MonitorSample {
    pub cpu_total_pct: f32,
    pub per_core_pct: Vec<f32>,
    pub load_avg: [f32; 3],
    pub mem_used_kib: u64,
    pub mem_total_kib: u64,
    pub mem_cached_kib: u64,
    pub swap_used_kib: u64,
    pub swap_total_kib: u64,
    pub gpus: Vec<GpuLiveStats>,
    pub sensors: Vec<SensorReading>,
    pub processes: Vec<ProcessEntry>,
    pub cpu_history: Vec<f32>,
    pub mem_history: Vec<f32>,
}

impl MonitorSample {
    pub fn mem_pct(&self) -> f32 {
        if self.mem_total_kib == 0 {
            return 0.0;
        }
        ((self.mem_used_kib as f32 / self.mem_total_kib as f32) * 100.0).clamp(0.0, 100.0)
    }

    pub fn swap_pct(&self) -> f32 {
        if self.swap_total_kib == 0 {
            return 0.0;
        }
        ((self.swap_used_kib as f32 / self.swap_total_kib as f32) * 100.0).clamp(0.0, 100.0)
    }

    pub fn primary_temp_c(&self) -> Option<f32> {
        self.sensors
            .iter()
            .filter(|s| s.kind == SensorKind::Temp)
            .find(|s| {
                let l = s.chip.to_lowercase();
                l.contains("coretemp") || l.contains("k10temp") || l.contains("zenpower")
            })
            .or_else(|| self.sensors.iter().find(|s| s.kind == SensorKind::Temp))
            .map(|s| s.value)
    }
}

pub struct MonitorTracker {
    prev_total: Option<CpuTick>,
    prev_cores: Vec<CpuTick>,
    prev_proc_ticks: HashMap<u32, u64>,
    cpu_history: VecDeque<f32>,
    mem_history: VecDeque<f32>,
}

impl Default for MonitorTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl MonitorTracker {
    pub fn new() -> Self {
        Self {
            prev_total: None,
            prev_cores: Vec::new(),
            prev_proc_ticks: HashMap::new(),
            cpu_history: VecDeque::with_capacity(HISTORY_LEN),
            mem_history: VecDeque::with_capacity(HISTORY_LEN),
        }
    }

    pub fn sample(&mut self) -> MonitorSample {
        let stat_text = fs::read_to_string("/proc/stat").unwrap_or_default();
        let (curr_total, curr_cores) = parse_proc_stat(&stat_text);

        let cpu_total_pct = match (self.prev_total, curr_total) {
            (Some(p), Some(c)) => CpuTick::delta_pct(p, c),
            _ => 0.0,
        };
        let total_delta = match (self.prev_total, curr_total) {
            (Some(p), Some(c)) => c.total.saturating_sub(p.total),
            _ => 0,
        };

        let mut per_core_pct = Vec::with_capacity(curr_cores.len());
        for (i, c) in curr_cores.iter().enumerate() {
            let pct = self
                .prev_cores
                .get(i)
                .map(|p| CpuTick::delta_pct(*p, *c))
                .unwrap_or(0.0);
            per_core_pct.push(pct);
        }

        let num_cores = curr_cores.len().max(1) as f32;
        self.prev_total = curr_total;
        self.prev_cores = curr_cores;

        let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let (mem_total_kib, mem_used_kib, mem_cached_kib, swap_total_kib, swap_used_kib) =
            parse_proc_meminfo(&meminfo);

        let load_avg = parse_load_avg(&fs::read_to_string("/proc/loadavg").unwrap_or_default());

        let mem_pct = if mem_total_kib > 0 {
            ((mem_used_kib as f32 / mem_total_kib as f32) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        push_history(&mut self.cpu_history, cpu_total_pct);
        push_history(&mut self.mem_history, mem_pct);

        let (processes, next_proc_ticks) =
            collect_processes(total_delta, num_cores, &self.prev_proc_ticks);
        self.prev_proc_ticks = next_proc_ticks;

        let gpus = collect_gpus();
        let sensors = collect_hwmon_sensors();

        MonitorSample {
            cpu_total_pct,
            per_core_pct,
            load_avg,
            mem_used_kib,
            mem_total_kib,
            mem_cached_kib,
            swap_used_kib,
            swap_total_kib,
            gpus,
            sensors,
            processes,
            cpu_history: self.cpu_history.iter().copied().collect(),
            mem_history: self.mem_history.iter().copied().collect(),
        }
    }
}

fn push_history(buf: &mut VecDeque<f32>, val: f32) {
    if buf.len() >= HISTORY_LEN {
        buf.pop_front();
    }
    buf.push_back(val);
}

pub fn parse_proc_stat(content: &str) -> (Option<CpuTick>, Vec<CpuTick>) {
    let mut total = None;
    let mut cores = Vec::new();
    for line in content.lines() {
        if !line.starts_with("cpu") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(label) = parts.next() else {
            continue;
        };
        let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
        if nums.len() < 4 {
            continue;
        }
        let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
        let sum: u64 = nums.iter().copied().sum();
        let tick = CpuTick { total: sum, idle };
        if label == "cpu" {
            total = Some(tick);
        } else if label.as_bytes().get(3).is_some_and(u8::is_ascii_digit) {
            cores.push(tick);
        }
    }
    (total, cores)
}

pub fn parse_proc_meminfo(content: &str) -> (u64, u64, u64, u64, u64) {
    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    let mut mem_free = 0u64;
    let mut cached = 0u64;
    let mut swap_total = 0u64;
    let mut swap_free = 0u64;

    for line in content.lines() {
        let Some((k, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(val) = rest
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };
        match k {
            "MemTotal" => mem_total = val,
            "MemAvailable" => mem_avail = val,
            "MemFree" => mem_free = val,
            "Cached" => cached = val,
            "SwapTotal" => swap_total = val,
            "SwapFree" => swap_free = val,
            _ => {}
        }
    }

    let avail = if mem_avail > 0 { mem_avail } else { mem_free };
    let mem_used = mem_total.saturating_sub(avail);
    let swap_used = swap_total.saturating_sub(swap_free);
    (mem_total, mem_used, cached, swap_total, swap_used)
}

fn parse_load_avg(content: &str) -> [f32; 3] {
    let mut vals = [0.0f32; 3];
    for (i, part) in content.split_whitespace().take(3).enumerate() {
        vals[i] = part.parse::<f32>().unwrap_or(0.0);
    }
    vals
}

pub fn parse_proc_pid_stat(content: &str) -> Option<(String, u64)> {
    let open = content.find('(')?;
    let close = content.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = content[open + 1..close].to_string();
    let after = content.get(close + 1..)?.trim();
    // Fields after ')': 0=state, 1=ppid, 2=pgrp, ..., 11=utime, 12=stime
    let fields: Vec<&str> = after.split_whitespace().collect();
    if fields.len() < 13 {
        return None;
    }
    let utime = fields[11].parse::<u64>().ok()?;
    let stime = fields[12].parse::<u64>().ok()?;
    Some((name, utime.saturating_add(stime)))
}

fn collect_processes(
    total_cpu_delta: u64,
    num_cores: f32,
    prev_ticks: &HashMap<u32, u64>,
) -> (Vec<ProcessEntry>, HashMap<u32, u64>) {
    let mut next_ticks = HashMap::new();
    let mut procs = Vec::new();

    let Ok(entries) = fs::read_dir("/proc") else {
        return (procs, next_ticks);
    };

    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(pid_str) = fname.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let proc_dir = entry.path();
        let Ok(stat_txt) = fs::read_to_string(proc_dir.join("stat")) else {
            continue;
        };
        let Some((name, ticks)) = parse_proc_pid_stat(&stat_txt) else {
            continue;
        };
        next_ticks.insert(pid, ticks);

        let cpu_pct = if total_cpu_delta > 0
            && let Some(prev) = prev_ticks.get(&pid)
        {
            let d = ticks.saturating_sub(*prev) as f32;
            ((d / total_cpu_delta as f32) * 100.0 * num_cores).clamp(0.0, 100.0 * num_cores)
        } else {
            0.0
        };

        let mem_mib = fs::read_to_string(proc_dir.join("statm"))
            .ok()
            .and_then(|s| s.split_whitespace().nth(1)?.parse::<f64>().ok())
            .map(|pages| (pages * PAGE_SIZE_KIB) / 1024.0)
            .unwrap_or(0.0);

        let cmdline = fs::read_to_string(proc_dir.join("cmdline"))
            .ok()
            .map(|raw| {
                let s = raw.replace('\0', " ").trim().to_string();
                if s.len() > 100 {
                    format!("{}...", &s[..97])
                } else {
                    s
                }
            })
            .unwrap_or_default();

        procs.push(ProcessEntry {
            pid,
            name,
            cpu_pct,
            mem_mib,
            cmdline,
        });
    }

    // Keep top processes by combined activity (CPU + RAM) so either sort mode has rich data.
    procs.sort_by(|a, b| {
        b.cpu_pct
            .partial_cmp(&a.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.mem_mib
                    .partial_cmp(&a.mem_mib)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    procs.truncate(80);
    (procs, next_ticks)
}

fn collect_gpus() -> Vec<GpuLiveStats> {
    let mut gpus = Vec::new();
    let mut has_nvidia = false;

    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        let mut cards: Vec<_> = entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.starts_with("card")
                    && !name.contains('-')
                    && name.len() > 4
                    && name[4..].bytes().all(|b| b.is_ascii_digit())
            })
            .collect();
        cards.sort_by_key(|e| e.file_name());

        for card in cards {
            let dev = card.path().join("device");
            let vendor = read_trimmed(&dev.join("vendor")).unwrap_or_default();
            if vendor == "0x10de" {
                has_nvidia = true;
                continue;
            }
            let name = match vendor.as_str() {
                "0x1002" => "AMD GPU".to_string(),
                "0x8086" => "Intel GPU".to_string(),
                _ => continue,
            };
            let util_pct = read_trimmed(&dev.join("gpu_busy_percent"))
                .and_then(|s| s.parse::<u8>().ok());
            let vram_used_mib = read_trimmed(&dev.join("mem_info_vram_used"))
                .and_then(|s| s.parse::<u64>().ok())
                .map(|b| b / (1024 * 1024));
            let vram_total_mib = read_trimmed(&dev.join("mem_info_vram_total"))
                .and_then(|s| s.parse::<u64>().ok())
                .map(|b| b / (1024 * 1024));
            let (temp_c, fan_rpm) = read_gpu_hwmon(&dev.join("hwmon"));

            gpus.push(GpuLiveStats {
                name,
                util_pct,
                vram_used_mib,
                vram_total_mib,
                temp_c,
                fan_rpm,
            });
        }
    }

    if has_nvidia && let Some(out) = run_cmd(
        "nvidia-smi",
        &[
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits",
        ],
    ) && out.success
    {
        for line in out.stdout.lines() {
            let cols: Vec<&str> = line.split(',').map(str::trim).collect();
            if cols.len() >= 5 {
                gpus.push(GpuLiveStats {
                    name: cols[0].to_string(),
                    util_pct: cols[1].parse::<u8>().ok(),
                    vram_used_mib: cols[2].parse::<u64>().ok(),
                    vram_total_mib: cols[3].parse::<u64>().ok(),
                    temp_c: cols[4].parse::<f32>().ok(),
                    fan_rpm: None,
                });
            }
        }
    }

    gpus
}

fn read_gpu_hwmon(hwmon_root: &Path) -> (Option<f32>, Option<u32>) {
    let Ok(entries) = fs::read_dir(hwmon_root) else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let temp_c = read_trimmed(&p.join("temp1_input"))
            .and_then(|s| s.parse::<f32>().ok())
            .map(|m| m / 1000.0)
            .filter(|t| *t > 0.0 && *t < 150.0);
        let fan_rpm = read_trimmed(&p.join("fan1_input"))
            .and_then(|s| s.parse::<u32>().ok());
        if temp_c.is_some() || fan_rpm.is_some() {
            return (temp_c, fan_rpm);
        }
    }
    (None, None)
}

fn collect_hwmon_sensors() -> Vec<SensorReading> {
    let mut readings = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return readings;
    };
    let mut dirs: Vec<_> = entries.flatten().collect();
    dirs.sort_by_key(|e| e.file_name());

    for entry in dirs {
        let path = entry.path();
        let chip = read_trimmed(&path.join("name")).unwrap_or_else(|| "sensor".to_string());
        let Ok(files) = fs::read_dir(&path) else {
            continue;
        };
        let mut names: Vec<String> = files
            .flatten()
            .filter_map(|f| f.file_name().into_string().ok())
            .collect();
        names.sort();

        for name in &names {
            if let Some(stem) = name.strip_suffix("_input") {
                if stem.starts_with("temp") {
                    if let Some(raw) = read_trimmed(&path.join(name))
                        && let Ok(mdeg) = raw.parse::<f32>()
                    {
                        let deg = mdeg / 1000.0;
                        if deg > 0.0 && deg < 150.0 {
                            let label = read_trimmed(&path.join(format!("{stem}_label")))
                                .unwrap_or_else(|| stem.to_string());
                            readings.push(SensorReading {
                                label,
                                chip: chip.clone(),
                                value: deg,
                                unit: "°C",
                                kind: SensorKind::Temp,
                            });
                        }
                    }
                } else if stem.starts_with("fan")
                    && let Some(raw) = read_trimmed(&path.join(name))
                    && let Ok(rpm) = raw.parse::<f32>()
                {
                    let label = read_trimmed(&path.join(format!("{stem}_label")))
                        .unwrap_or_else(|| stem.to_string());
                    readings.push(SensorReading {
                        label,
                        chip: chip.clone(),
                        value: rpm,
                        unit: "RPM",
                        kind: SensorKind::Fan,
                    });
                }
            }
        }
    }

    readings.truncate(24);
    readings
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

pub fn signal_process(pid: u32, force_kill: bool) -> Result<(), String> {
    if pid <= 1 {
        return Err("Refusing to signal system PID <= 1.".to_string());
    }
    if pid == std::process::id() {
        return Err("Refusing to terminate sysvet itself.".to_string());
    }
    let sig = if force_kill { "-KILL" } else { "-TERM" };
    let pid_str = pid.to_string();
    let out = run_cmd("kill", &[sig, &pid_str])
        .ok_or_else(|| "Failed to invoke kill command.".to_string())?;
    if out.success {
        Ok(())
    } else {
        let msg = out.stderr.trim();
        Err(if msg.is_empty() {
            format!("Failed to signal PID {pid}.")
        } else {
            msg.to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_total_and_cores() {
        let sample = "\
cpu  1000 100 300 4000 200 0 50 0 0 0
cpu0 500 50 150 2000 100 0 25 0 0 0
cpu1 500 50 150 2000 100 0 25 0 0 0
intr 12345
";
        let (total, cores) = parse_proc_stat(sample);
        let t = total.unwrap();
        assert_eq!(t.total, 5650);
        assert_eq!(t.idle, 4200);
        assert_eq!(cores.len(), 2);
    }

    #[test]
    fn parses_proc_pid_stat_with_parens_in_name() {
        let sample =
            "4242 (Web Content (1)) S 100 4242 4242 0 -1 4194304 10 0 0 0 120 35 0 0 20 0 4 0";
        let (name, ticks) = parse_proc_pid_stat(sample).unwrap();
        assert_eq!(name, "Web Content (1)");
        assert_eq!(ticks, 155);
    }

    #[test]
    fn parses_proc_meminfo_values() {
        let sample = "\
MemTotal:       32768000 kB
MemFree:         8000000 kB
MemAvailable:   20000000 kB
Cached:          9000000 kB
SwapTotal:       8192000 kB
SwapFree:        7192000 kB
";
        let (total, used, cached, swap_total, swap_used) = parse_proc_meminfo(sample);
        assert_eq!(total, 32768000);
        assert_eq!(used, 12768000);
        assert_eq!(cached, 9000000);
        assert_eq!(swap_total, 8192000);
        assert_eq!(swap_used, 1000000);
    }
}
