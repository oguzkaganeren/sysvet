use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::checks::{collect_system_info, run_cmd};

#[derive(Debug, Clone)]
pub struct DetailedSystemInfo {
    pub os: OsDetails,
    pub cpu: CpuDetails,
    pub memory: MemoryDetails,
    pub graphics: GraphicsDetails,
    pub board: BoardDetails,
    pub storage: StorageDetails,
    pub network: NetworkDetails,
    pub audio_sensors: AudioSensorsDetails,
}

#[derive(Debug, Clone)]
pub struct OsDetails {
    pub distro_name: String,
    pub kernel_version: String,
    pub kernel_cmdline: String,
    pub arch: String,
    pub hostname: String,
    pub boot_id: String,
    pub uptime_secs: u64,
    pub load_avg: String,
    pub desktop_env: String,
    pub session_type: String,
    pub shell: String,
    pub init_system: String,
    pub packages: Vec<(String, usize)>,
}

#[derive(Debug, Clone)]
pub struct CpuDetails {
    pub model: String,
    pub vendor: String,
    pub physical_cores: usize,
    pub logical_threads: usize,
    pub freq_current_mhz: Option<u32>,
    pub freq_min_mhz: Option<u32>,
    pub freq_max_mhz: Option<u32>,
    pub cache_size: Option<String>,
    pub governor: Option<String>,
    pub scaling_driver: Option<String>,
    pub microcode: Option<String>,
    pub virtualization: Option<String>,
    pub temp_celsius: Option<f32>,
    pub features: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SwapDevice {
    pub name: String,
    pub kind: String,
    pub size_kib: u64,
    pub used_kib: u64,
}

#[derive(Debug, Clone)]
pub struct MemoryDetails {
    pub total_kib: u64,
    pub available_kib: u64,
    pub used_kib: u64,
    pub buffers_kib: u64,
    pub cached_kib: u64,
    pub swap_total_kib: u64,
    pub swap_used_kib: u64,
    pub swap_devices: Vec<SwapDevice>,
}

#[derive(Debug, Clone)]
pub struct GpuDevice {
    pub name: String,
    pub driver: Option<String>,
    pub pci_slot: Option<String>,
    pub vram_mib: Option<u64>,
    pub pcie_link: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DisplayInfo {
    pub connector: String,
    pub resolution: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct GraphicsDetails {
    pub gpus: Vec<GpuDevice>,
    pub displays: Vec<DisplayInfo>,
}

#[derive(Debug, Clone)]
pub struct BoardDetails {
    pub sys_vendor: Option<String>,
    pub product_name: Option<String>,
    pub board_vendor: Option<String>,
    pub board_name: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub boot_mode: String,
    pub secure_boot: String,
}

#[derive(Debug, Clone)]
pub struct DiskDevice {
    pub name: String,
    pub model: String,
    pub size_bytes: u64,
    pub kind: String,
    pub scheduler: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MountInfo {
    pub mountpoint: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct StorageDetails {
    pub disks: Vec<DiskDevice>,
    pub mounts: Vec<MountInfo>,
}

#[derive(Debug, Clone)]
pub struct NetInterface {
    pub name: String,
    pub kind: String,
    pub state: String,
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub speed_mbps: Option<u32>,
    pub driver: Option<String>,
    pub mac: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NetworkDetails {
    pub interfaces: Vec<NetInterface>,
}

#[derive(Debug, Clone)]
pub struct BatteryInfo {
    pub name: String,
    pub status: String,
    pub capacity_pct: Option<u8>,
    pub health_pct: Option<u8>,
    pub cycles: Option<u32>,
    pub model: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ThermalSensor {
    pub label: String,
    pub temp_celsius: f32,
}

#[derive(Debug, Clone)]
pub struct AudioSensorsDetails {
    pub audio_server: String,
    pub default_sink: Option<String>,
    pub batteries: Vec<BatteryInfo>,
    pub sensors: Vec<ThermalSensor>,
}

impl DetailedSystemInfo {
    pub fn total_packages(&self) -> usize {
        self.os.packages.iter().map(|(_, n)| *n).sum()
    }

    pub fn memory_used_pct(&self) -> u8 {
        if self.memory.total_kib == 0 {
            return 0;
        }
        ((self.memory.used_kib as f64 / self.memory.total_kib as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    }

    /// Privacy-safe plain-text system specification summary for clipboard sharing.
    pub fn to_summary_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "sysvet System Specifications");
        let _ = writeln!(out, "----------------------------");
        let _ = writeln!(out, "OS        : {} ({})", self.os.distro_name, self.os.arch);
        let _ = writeln!(out, "Kernel    : {}", self.os.kernel_version);
        let _ = writeln!(
            out,
            "Desktop   : {} ({})",
            self.os.desktop_env, self.os.session_type
        );
        let _ = writeln!(
            out,
            "CPU       : {} ({}C / {}T)",
            self.cpu.model, self.cpu.physical_cores, self.cpu.logical_threads
        );
        let _ = writeln!(
            out,
            "Memory    : {} / {} ({}%)",
            format_kib(self.memory.used_kib),
            format_kib(self.memory.total_kib),
            self.memory_used_pct()
        );
        if self.memory.swap_total_kib > 0 {
            let _ = writeln!(
                out,
                "Swap      : {} / {}",
                format_kib(self.memory.swap_used_kib),
                format_kib(self.memory.swap_total_kib)
            );
        }
        for (i, gpu) in self.graphics.gpus.iter().enumerate() {
            let driver = gpu.driver.as_deref().unwrap_or("unknown");
            let vram = gpu
                .vram_mib
                .map(|m| format!(", {}", format_mib(m)))
                .unwrap_or_default();
            let _ = writeln!(out, "GPU {}     : {} ({driver}{vram})", i + 1, gpu.name);
        }
        if let Some(board) = self.board.display_board() {
            let _ = writeln!(out, "Board     : {board} ({})", self.board.boot_mode);
        }
        if !self.storage.disks.is_empty() {
            let total: u64 = self.storage.disks.iter().map(|d| d.size_bytes).sum();
            let _ = writeln!(
                out,
                "Storage   : {} drive(s), {} total",
                self.storage.disks.len(),
                format_bytes(total)
            );
        }
        out
    }
}

impl BoardDetails {
    pub fn display_board(&self) -> Option<String> {
        let vendor = self.board_vendor.as_deref().or(self.sys_vendor.as_deref());
        let name = self.board_name.as_deref().or(self.product_name.as_deref());
        match (vendor, name) {
            (Some(v), Some(n)) if !n.to_lowercase().starts_with(&v.to_lowercase()) => {
                Some(format!("{v} {n}"))
            }
            (_, Some(n)) => Some(n.to_string()),
            (Some(v), None) => Some(v.to_string()),
            (None, None) => None,
        }
    }
}

pub fn collect_detailed_system_info() -> DetailedSystemInfo {
    std::thread::scope(|s| {
        let h_os = s.spawn(collect_os);
        let h_cpu = s.spawn(collect_cpu);
        let h_mem = s.spawn(collect_memory);
        let h_gpu = s.spawn(collect_graphics);
        let h_board = s.spawn(collect_board);
        let h_storage = s.spawn(collect_storage);
        let h_net = s.spawn(collect_network);
        let h_audio = s.spawn(collect_audio_sensors);

        let mut cpu = h_cpu.join().unwrap();
        let audio_sensors = h_audio.join().unwrap();
        if cpu.temp_celsius.is_none() {
            cpu.temp_celsius = audio_sensors
                .sensors
                .iter()
                .find(|s| {
                    let l = s.label.to_lowercase();
                    l.contains("tctl")
                        || l.contains("tdie")
                        || l.contains("package")
                        || l.contains("cpu")
                        || l.contains("coretemp")
                })
                .map(|s| s.temp_celsius);
        }

        DetailedSystemInfo {
            os: h_os.join().unwrap(),
            cpu,
            memory: h_mem.join().unwrap(),
            graphics: h_gpu.join().unwrap(),
            board: h_board.join().unwrap(),
            storage: h_storage.join().unwrap(),
            network: h_net.join().unwrap(),
            audio_sensors,
        }
    })
}

fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn collect_os() -> OsDetails {
    let base = collect_system_info();
    let arch = env::consts::ARCH.to_string();
    let kernel_cmdline = read_trimmed("/proc/cmdline").unwrap_or_default();

    let load_avg = read_trimmed("/proc/loadavg")
        .map(|s| {
            let parts: Vec<&str> = s.split_whitespace().take(3).collect();
            parts.join("  /  ")
        })
        .unwrap_or_else(|| "—".to_string());

    let desktop_env = env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| env::var("DESKTOP_SESSION"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Unknown".to_string());

    let session_type = env::var("XDG_SESSION_TYPE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| match s.to_lowercase().as_str() {
            "wayland" => "Wayland".to_string(),
            "x11" => "X11".to_string(),
            "tty" => "TTY".to_string(),
            _ => s,
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let shell = env::var("SHELL")
        .ok()
        .and_then(|s| Path::new(&s).file_name().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Unknown".to_string());

    let init_system = if Path::new("/run/systemd/system").exists() {
        "systemd".to_string()
    } else if let Some(comm) = read_trimmed("/proc/1/comm") {
        comm
    } else {
        "Unknown".to_string()
    };

    let packages = collect_package_counts();

    OsDetails {
        distro_name: base.distro_name,
        kernel_version: base.kernel_version,
        kernel_cmdline,
        arch,
        hostname: base.hostname,
        boot_id: base.boot_id,
        uptime_secs: base.uptime_secs,
        load_avg,
        desktop_env,
        session_type,
        shell,
        init_system,
        packages,
    }
}

fn collect_package_counts() -> Vec<(String, usize)> {
    let mut counts = Vec::new();
    if let Ok(entries) = fs::read_dir("/var/lib/pacman/local") {
        let n = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|ft| ft.is_dir()))
            .count();
        if n > 0 {
            counts.push(("pacman".to_string(), n));
        }
    } else if let Some(out) = run_cmd("dpkg-query", &["-f", ".\n", "-W"])
        && out.success
    {
        let n = out.stdout.lines().count();
        if n > 0 {
            counts.push(("dpkg".to_string(), n));
        }
    } else if let Some(out) = run_cmd("rpm", &["-qa"])
        && out.success
    {
        let n = out.stdout.lines().filter(|l| !l.trim().is_empty()).count();
        if n > 0 {
            counts.push(("rpm".to_string(), n));
        }
    }

    if let Some(out) = run_cmd("flatpak", &["list", "--app", "--columns=application"])
        && out.success
    {
        let n = out.stdout.lines().filter(|l| !l.trim().is_empty()).count();
        if n > 0 {
            counts.push(("flatpak".to_string(), n));
        }
    }
    counts
}

fn collect_cpu() -> CpuDetails {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let parsed = parse_cpuinfo(&cpuinfo);

    let freq_current_mhz = read_khz_to_mhz("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")
        .or(parsed.mhz_fallback);
    let freq_min_mhz = read_khz_to_mhz("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq");
    let freq_max_mhz = read_khz_to_mhz("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq");
    let governor = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor");
    let scaling_driver = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_driver");

    CpuDetails {
        model: parsed.model,
        vendor: parsed.vendor,
        physical_cores: parsed.physical_cores,
        logical_threads: parsed.logical_threads,
        freq_current_mhz,
        freq_min_mhz,
        freq_max_mhz,
        cache_size: parsed.cache_size,
        governor,
        scaling_driver,
        microcode: parsed.microcode,
        virtualization: parsed.virtualization,
        temp_celsius: None,
        features: parsed.features,
    }
}

fn read_khz_to_mhz(path: &str) -> Option<u32> {
    let khz: u64 = read_trimmed(path)?.parse().ok()?;
    Some((khz / 1000) as u32)
}

struct ParsedCpuInfo {
    model: String,
    vendor: String,
    physical_cores: usize,
    logical_threads: usize,
    mhz_fallback: Option<u32>,
    cache_size: Option<String>,
    microcode: Option<String>,
    virtualization: Option<String>,
    features: Vec<String>,
}

fn parse_cpuinfo(content: &str) -> ParsedCpuInfo {
    let mut model = String::new();
    let mut vendor = String::new();
    let mut cache_size = None;
    let mut microcode = None;
    let mut mhz_fallback = None;
    let mut logical_threads = 0usize;
    let mut cores_seen: HashSet<(String, String)> = HashSet::new();
    let mut current_phys = String::new();
    let mut current_core = String::new();
    let mut cpu_cores_field: Option<usize> = None;
    let mut flags_line = String::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !current_core.is_empty() {
                cores_seen.insert((current_phys.clone(), current_core.clone()));
                current_phys.clear();
                current_core.clear();
            }
            continue;
        }
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "processor" => logical_threads += 1,
            "model name" | "Hardware" if model.is_empty() => model = val.to_string(),
            "vendor_id" if vendor.is_empty() => vendor = val.to_string(),
            "cache size" if cache_size.is_none() => cache_size = Some(val.to_string()),
            "microcode" if microcode.is_none() => microcode = Some(val.to_string()),
            "cpu MHz" if mhz_fallback.is_none() => {
                mhz_fallback = val.parse::<f64>().ok().map(|f| f.round() as u32);
            }
            "physical id" => current_phys = val.to_string(),
            "core id" => current_core = val.to_string(),
            "cpu cores" if cpu_cores_field.is_none() => {
                cpu_cores_field = val.parse::<usize>().ok();
            }
            "flags" | "Features" if flags_line.is_empty() => flags_line = val.to_string(),
            _ => {}
        }
    }
    if !current_core.is_empty() {
        cores_seen.insert((current_phys, current_core));
    }

    let flag_set: HashSet<&str> = flags_line.split_whitespace().collect();
    let virtualization = if flag_set.contains("vmx") {
        Some("Intel VT-x".to_string())
    } else if flag_set.contains("svm") {
        Some("AMD-V".to_string())
    } else {
        None
    };

    let notable = [
        ("avx512f", "AVX-512"),
        ("avx2", "AVX2"),
        ("avx", "AVX"),
        ("aes", "AES-NI"),
        ("sha_ni", "SHA"),
        ("sse4_2", "SSE4.2"),
        ("fma", "FMA"),
        ("bmi2", "BMI2"),
    ];
    let features = notable
        .iter()
        .filter(|(flag, _)| flag_set.contains(*flag))
        .map(|(_, label)| (*label).to_string())
        .collect();

    let physical_cores = if !cores_seen.is_empty() {
        cores_seen.len()
    } else {
        cpu_cores_field.unwrap_or(logical_threads.max(1))
    };

    ParsedCpuInfo {
        model: if model.is_empty() {
            "Unknown CPU".to_string()
        } else {
            model
        },
        vendor: if vendor.is_empty() {
            "Unknown".to_string()
        } else {
            vendor
        },
        physical_cores,
        logical_threads: logical_threads.max(1),
        mhz_fallback,
        cache_size,
        microcode,
        virtualization,
        features,
    }
}

fn collect_memory() -> MemoryDetails {
    let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let swaps = fs::read_to_string("/proc/swaps").unwrap_or_default();
    parse_memory(&meminfo, &swaps)
}

pub fn parse_memory(meminfo: &str, swaps: &str) -> MemoryDetails {
    let mut vals: BTreeMap<&str, u64> = BTreeMap::new();
    for line in meminfo.lines() {
        if let Some((k, rest)) = line.split_once(':')
            && let Some(num) = rest.split_whitespace().next().and_then(|s| s.parse().ok())
        {
            vals.insert(k.trim(), num);
        }
    }

    let total_kib = *vals.get("MemTotal").unwrap_or(&0);
    let available_kib = *vals
        .get("MemAvailable")
        .or_else(|| vals.get("MemFree"))
        .unwrap_or(&0);
    let used_kib = total_kib.saturating_sub(available_kib);
    let buffers_kib = *vals.get("Buffers").unwrap_or(&0);
    let cached_kib = vals.get("Cached").copied().unwrap_or(0)
        + vals.get("SReclaimable").copied().unwrap_or(0);
    let swap_total_kib = *vals.get("SwapTotal").unwrap_or(&0);
    let swap_free_kib = *vals.get("SwapFree").unwrap_or(&0);
    let swap_used_kib = swap_total_kib.saturating_sub(swap_free_kib);

    let mut swap_devices = Vec::new();
    for line in swaps.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            let name = parts[0].to_string();
            let kind = if name.contains("zram") {
                "zram".to_string()
            } else {
                parts[1].to_string()
            };
            let size_kib = parts[2].parse().unwrap_or(0);
            let used_kib = parts[3].parse().unwrap_or(0);
            swap_devices.push(SwapDevice {
                name,
                kind,
                size_kib,
                used_kib,
            });
        }
    }

    MemoryDetails {
        total_kib,
        available_kib,
        used_kib,
        buffers_kib,
        cached_kib,
        swap_total_kib,
        swap_used_kib,
        swap_devices,
    }
}

fn collect_graphics() -> GraphicsDetails {
    let mut gpus = Vec::new();
    let mut pci_names: BTreeMap<String, String> = BTreeMap::new();

    if let Some(out) = run_cmd("lspci", &["-D", "-nn"])
        && out.success
    {
        for line in out.stdout.lines() {
            if (line.contains("VGA compatible controller")
                || line.contains("3D controller")
                || line.contains("Display controller"))
                && let Some((slot, rest)) = line.split_once(' ')
            {
                let name = rest
                    .split_once(": ")
                    .map(|(_, n)| clean_pci_name(n))
                    .unwrap_or_else(|| rest.trim().to_string());
                pci_names.insert(slot.trim().to_string(), name);
            }
        }
    }

    let mut seen_slots = HashSet::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        let mut cards: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("card") && !name.contains('-') {
                    Some((name, e.path()))
                } else {
                    None
                }
            })
            .collect();
        cards.sort_by(|a, b| a.0.cmp(&b.0));

        for (_, card_path) in cards {
            let dev_path = card_path.join("device");
            let slot = fs::read_link(&dev_path)
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

            if let Some(ref s) = slot
                && !seen_slots.insert(s.clone())
            {
                continue;
            }

            let driver = fs::read_link(dev_path.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

            let vram_mib = read_trimmed(dev_path.join("mem_info_vram_total"))
                .and_then(|v| v.parse::<u64>().ok())
                .map(|bytes| bytes / (1024 * 1024));

            let pcie_link = match (
                read_trimmed(dev_path.join("current_link_speed")),
                read_trimmed(dev_path.join("current_link_width")),
            ) {
                (Some(spd), Some(w)) => Some(format!("PCIe x{w} @ {spd}")),
                _ => None,
            };

            let name = slot
                .as_ref()
                .and_then(|s| pci_names.get(s).cloned())
                .unwrap_or_else(|| {
                    driver
                        .as_deref()
                        .map(|d| format!("GPU ({d})"))
                        .unwrap_or_else(|| "Graphics Adapter".to_string())
                });

            gpus.push(GpuDevice {
                name,
                driver,
                pci_slot: slot,
                vram_mib,
                pcie_link,
            });
        }
    }

    // Fallback: include any lspci GPU not matched via /sys/class/drm
    for (slot, name) in pci_names {
        if !seen_slots.contains(&slot) {
            gpus.push(GpuDevice {
                name,
                driver: None,
                pci_slot: Some(slot),
                vram_mib: None,
                pcie_link: None,
            });
        }
    }

    // Enrich NVIDIA VRAM if sysfs didn't expose it
    if gpus.iter().any(|g| g.vram_mib.is_none() && g.driver.as_deref() == Some("nvidia"))
        && let Some(out) = run_cmd(
            "nvidia-smi",
            &["--query-gpu=memory.total", "--format=csv,noheader,nounits"],
        )
        && out.success
    {
        let mut nv_vrams = out
            .stdout
            .lines()
            .filter_map(|l| l.trim().parse::<u64>().ok());
        for gpu in &mut gpus {
            if gpu.driver.as_deref() == Some("nvidia") && gpu.vram_mib.is_none() {
                gpu.vram_mib = nv_vrams.next();
            }
        }
    }

    let mut displays = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        let mut connectors: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with("card") && name.contains('-') {
                    Some((name, e.path()))
                } else {
                    None
                }
            })
            .collect();
        connectors.sort_by(|a, b| a.0.cmp(&b.0));

        for (name, path) in connectors {
            let status = read_trimmed(path.join("status")).unwrap_or_default();
            if status != "connected" {
                continue;
            }
            let connector = name
                .split_once('-')
                .map(|(_, rest)| rest.to_string())
                .unwrap_or(name);
            let resolution = fs::read_to_string(path.join("modes"))
                .ok()
                .and_then(|m| m.lines().next().map(|l| l.trim().to_string()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Unknown".to_string());
            displays.push(DisplayInfo {
                connector,
                resolution,
                status,
            });
        }
    }

    GraphicsDetails { gpus, displays }
}

fn clean_pci_name(raw: &str) -> String {
    // Strip trailing PCI ID like [10de:2684] (rev a1)
    let without_rev = raw.split(" (rev ").next().unwrap_or(raw).trim();
    if let Some(idx) = without_rev.rfind(" [") {
        let tail = &without_rev[idx..];
        if tail.contains(':') && tail.ends_with(']') {
            return without_rev[..idx].trim().to_string();
        }
    }
    without_rev.to_string()
}

fn collect_board() -> BoardDetails {
    let dmi = Path::new("/sys/devices/virtual/dmi/id");
    let clean_dmi = |file: &str| {
        read_trimmed(dmi.join(file)).filter(|v| {
            let low = v.to_lowercase();
            !low.contains("to be filled")
                && !low.contains("default string")
                && low != "none"
                && low != "unknown"
        })
    };

    let is_uefi = Path::new("/sys/firmware/efi").exists();
    let boot_mode = if is_uefi {
        "UEFI".to_string()
    } else {
        "Legacy BIOS".to_string()
    };

    let secure_boot = if !is_uefi {
        "Not applicable".to_string()
    } else {
        detect_secure_boot().unwrap_or_else(|| "Unknown".to_string())
    };

    BoardDetails {
        sys_vendor: clean_dmi("sys_vendor"),
        product_name: clean_dmi("product_name"),
        board_vendor: clean_dmi("board_vendor"),
        board_name: clean_dmi("board_name"),
        bios_vendor: clean_dmi("bios_vendor"),
        bios_version: clean_dmi("bios_version"),
        bios_date: clean_dmi("bios_date"),
        boot_mode,
        secure_boot,
    }
}

fn detect_secure_boot() -> Option<String> {
    let entries = fs::read_dir("/sys/firmware/efi/efivars").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("SecureBoot-")
            && let Ok(bytes) = fs::read(entry.path())
            && bytes.len() >= 5
        {
            return Some(if bytes[4] == 1 {
                "Enabled".to_string()
            } else {
                "Disabled".to_string()
            });
        }
    }
    None
}

fn collect_storage() -> StorageDetails {
    let mut disks = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/block") {
        let mut names: Vec<_> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                !n.starts_with("loop")
                    && !n.starts_with("ram")
                    && !n.starts_with("zram")
                    && !n.starts_with("dm-")
                    && !n.starts_with("sr")
            })
            .collect();
        names.sort();

        for name in names {
            let base = Path::new("/sys/block").join(&name);
            let sectors: u64 = read_trimmed(base.join("size"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if sectors == 0 {
                continue;
            }
            let size_bytes = sectors.saturating_mul(512);
            let model = read_trimmed(base.join("device/model"))
                .unwrap_or_else(|| name.clone());
            let rotational = read_trimmed(base.join("queue/rotational")).as_deref() == Some("1");
            let kind = if name.starts_with("nvme") {
                "NVMe SSD".to_string()
            } else if rotational {
                "HDD".to_string()
            } else {
                "SSD".to_string()
            };
            let scheduler = read_trimmed(base.join("queue/scheduler")).and_then(|s| {
                s.split_whitespace()
                    .find(|t| t.starts_with('[') && t.ends_with(']'))
                    .map(|t| t.trim_matches(|c| c == '[' || c == ']').to_string())
            });

            disks.push(DiskDevice {
                name,
                model,
                size_bytes,
                kind,
                scheduler,
            });
        }
    }

    let mut mounts = Vec::new();
    if let Some(out) = run_cmd("df", &["-B1", "--output=source,fstype,size,used,target"])
        && out.success
    {
        let mut seen_mounts = HashSet::new();
        for line in out.stdout.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 5 {
                continue;
            }
            let device = parts[0];
            let fs_type = parts[1];
            let total_bytes: u64 = parts[2].parse().unwrap_or(0);
            let used_bytes: u64 = parts[3].parse().unwrap_or(0);
            let mountpoint = parts[4..].join(" ");

            if total_bytes == 0
                || !device.starts_with("/dev/")
                || matches!(fs_type, "squashfs" | "tmpfs" | "devtmpfs" | "overlay")
                || mountpoint.starts_with("/var/lib/docker")
                || mountpoint.starts_with("/run/credentials")
            {
                continue;
            }
            if !seen_mounts.insert(mountpoint.clone()) {
                continue;
            }

            mounts.push(MountInfo {
                mountpoint,
                device: device.to_string(),
                fs_type: fs_type.to_string(),
                total_bytes,
                used_bytes,
            });
        }
    }
    mounts.sort_by(|a, b| a.mountpoint.cmp(&b.mountpoint));

    StorageDetails { disks, mounts }
}

fn collect_network() -> NetworkDetails {
    let mut ipv4_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ipv6_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

    if let Some(out) = run_cmd("ip", &["-o", "addr", "show"])
        && out.success
    {
        for line in out.stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 4 {
                continue;
            }
            let iface = parts[1].to_string();
            let family = parts[2];
            let addr = parts[3].split('/').next().unwrap_or(parts[3]).to_string();
            match family {
                "inet" => ipv4_map.entry(iface).or_default().push(addr),
                "inet6" if !addr.starts_with("fe80:") => {
                    ipv6_map.entry(iface).or_default().push(addr)
                }
                _ => {}
            }
        }
    }

    let mut interfaces = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        let mut names: Vec<_> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != "lo")
            .collect();
        names.sort();

        for name in names {
            let base = Path::new("/sys/class/net").join(&name);
            let state = read_trimmed(base.join("operstate")).unwrap_or_else(|| "unknown".into());
            let is_wireless = base.join("wireless").exists();
            let kind = if is_wireless {
                "Wi-Fi".to_string()
            } else if name.starts_with("wg")
                || name.starts_with("tun")
                || name.starts_with("tailscale")
            {
                "VPN".to_string()
            } else if name.starts_with("docker")
                || name.starts_with("br-")
                || name.starts_with("virbr")
                || name.starts_with("veth")
            {
                "Virtual".to_string()
            } else {
                "Ethernet".to_string()
            };

            // Hide transient veth interfaces to keep the list clean
            if name.starts_with("veth") {
                continue;
            }

            let speed_mbps = read_trimmed(base.join("speed"))
                .and_then(|s| s.parse::<i32>().ok())
                .filter(|&v| v > 0)
                .map(|v| v as u32);

            let driver = fs::read_link(base.join("device/driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

            let mac = read_trimmed(base.join("address"))
                .filter(|m| m != "00:00:00:00:00:00");

            let ipv4 = ipv4_map.remove(&name).unwrap_or_default();
            let ipv6 = ipv6_map.remove(&name).unwrap_or_default();

            interfaces.push(NetInterface {
                name,
                kind,
                state,
                ipv4,
                ipv6,
                speed_mbps,
                driver,
                mac,
            });
        }
    }

    // Active interfaces first
    interfaces.sort_by(|a, b| {
        let a_up = a.state == "up" || !a.ipv4.is_empty();
        let b_up = b.state == "up" || !b.ipv4.is_empty();
        b_up.cmp(&a_up).then_with(|| a.name.cmp(&b.name))
    });

    NetworkDetails { interfaces }
}

fn collect_audio_sensors() -> AudioSensorsDetails {
    let mut audio_server = "Unknown".to_string();
    let mut default_sink = None;

    if let Some(out) = run_cmd("pactl", &["info"])
        && out.success
    {
        for line in out.stdout.lines() {
            if let Some(val) = line.strip_prefix("Server Name:") {
                audio_server = val.trim().to_string();
            } else if let Some(val) = line.strip_prefix("Default Sink:") {
                let v = val.trim();
                if !v.is_empty() {
                    default_sink = Some(v.to_string());
                }
            }
        }
    }

    let mut batteries = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let path = entry.path();
            if read_trimmed(path.join("type")).as_deref() != Some("Battery") {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let status = read_trimmed(path.join("status")).unwrap_or_else(|| "Unknown".into());
            let capacity_pct = read_trimmed(path.join("capacity")).and_then(|s| s.parse().ok());
            let cycles = read_trimmed(path.join("cycle_count"))
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|&c| c > 0);
            let model = read_trimmed(path.join("model_name"));

            let energy_full = read_trimmed(path.join("energy_full"))
                .or_else(|| read_trimmed(path.join("charge_full")))
                .and_then(|s| s.parse::<f64>().ok());
            let energy_design = read_trimmed(path.join("energy_full_design"))
                .or_else(|| read_trimmed(path.join("charge_full_design")))
                .and_then(|s| s.parse::<f64>().ok());
            let health_pct = match (energy_full, energy_design) {
                (Some(f), Some(d)) if d > 0.0 => {
                    Some(((f / d) * 100.0).round().clamp(0.0, 100.0) as u8)
                }
                _ => None,
            };

            batteries.push(BatteryInfo {
                name,
                status,
                capacity_pct,
                health_pct,
                cycles,
                model,
            });
        }
    }

    let mut sensors = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        let mut hwmons: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        hwmons.sort();

        for hw in hwmons {
            let chip = read_trimmed(hw.join("name")).unwrap_or_else(|| "sensor".to_string());
            let Ok(files) = fs::read_dir(&hw) else {
                continue;
            };
            let mut inputs: Vec<_> = files
                .flatten()
                .filter_map(|f| {
                    let n = f.file_name().to_string_lossy().into_owned();
                    if n.starts_with("temp") && n.ends_with("_input") {
                        Some((n, f.path()))
                    } else {
                        None
                    }
                })
                .collect();
            inputs.sort_by(|a, b| a.0.cmp(&b.0));

            for (fname, fpath) in inputs.into_iter().take(4) {
                let Some(milli) = read_trimmed(&fpath).and_then(|s| s.parse::<i64>().ok()) else {
                    continue;
                };
                if milli <= 0 || milli > 150_000 {
                    continue;
                }
                let prefix = fname.trim_end_matches("_input");
                let sub_label = read_trimmed(hw.join(format!("{prefix}_label")));
                let label = match sub_label {
                    Some(l) => format!("{chip} · {l}"),
                    None => chip.clone(),
                };
                sensors.push(ThermalSensor {
                    label,
                    temp_celsius: (milli as f32) / 1000.0,
                });
            }
        }
    }

    AudioSensorsDetails {
        audio_server,
        default_sink,
        batteries,
        sensors,
    }
}

pub fn format_kib(kib: u64) -> String {
    format_bytes(kib.saturating_mul(1024))
}

pub fn format_mib(mib: u64) -> String {
    if mib >= 1024 {
        format!("{:.1} GiB", mib as f64 / 1024.0)
    } else {
        format!("{mib} MiB")
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes as f64;
    if b >= TIB {
        format!("{:.2} TiB", b / TIB)
    } else if b >= GIB {
        format!("{:.1} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.0} MiB", b / MIB)
    } else {
        format!("{:.0} KiB", b / KIB)
    }
}

pub fn format_freq_mhz(mhz: u32) -> String {
    if mhz >= 1000 {
        format!("{:.2} GHz", mhz as f64 / 1000.0)
    } else {
        format!("{mhz} MHz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpuinfo_cores_threads_and_flags() {
        let sample = "\
processor\t: 0
vendor_id\t: AuthenticAMD
model name\t: AMD Ryzen 7 7800X3D 8-Core Processor
cpu MHz\t\t: 4200.5
cache size\t: 1024 KB
physical id\t: 0
core id\t\t: 0
cpu cores\t: 8
microcode\t: 0xa601206
flags\t\t: fpu vme svm aes avx avx2 avx512f fma

processor\t: 1
vendor_id\t: AuthenticAMD
model name\t: AMD Ryzen 7 7800X3D 8-Core Processor
cpu MHz\t\t: 4200.5
physical id\t: 0
core id\t\t: 0
";
        let parsed = parse_cpuinfo(sample);
        assert_eq!(parsed.model, "AMD Ryzen 7 7800X3D 8-Core Processor");
        assert_eq!(parsed.physical_cores, 1);
        assert_eq!(parsed.logical_threads, 2);
        assert_eq!(parsed.virtualization.as_deref(), Some("AMD-V"));
        assert!(parsed.features.contains(&"AVX2".to_string()));
        assert!(parsed.features.contains(&"AVX-512".to_string()));
    }

    #[test]
    fn parses_meminfo_and_swaps() {
        let meminfo = "\
MemTotal:       32864000 kB
MemFree:        10000000 kB
MemAvailable:   24000000 kB
Buffers:          500000 kB
Cached:          8000000 kB
SReclaimable:    1000000 kB
SwapTotal:      16777216 kB
SwapFree:       16000000 kB
";
        let swaps = "\
Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority
/dev/zram0                              partition\t16777216\t777216\t\t100
";
        let mem = parse_memory(meminfo, swaps);
        assert_eq!(mem.total_kib, 32_864_000);
        assert_eq!(mem.used_kib, 8_864_000);
        assert_eq!(mem.cached_kib, 9_000_000);
        assert_eq!(mem.swap_used_kib, 777_216);
        assert_eq!(mem.swap_devices.len(), 1);
        assert_eq!(mem.swap_devices[0].kind, "zram");
    }

    #[test]
    fn cleans_pci_device_names() {
        assert_eq!(
            clean_pci_name("NVIDIA Corporation AD103 [GeForce RTX 4080] [10de:2704] (rev a1)"),
            "NVIDIA Corporation AD103 [GeForce RTX 4080]"
        );
    }
}
