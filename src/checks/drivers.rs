use std::fs;
use std::path::Path;

use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

pub fn run_checks() -> Vec<CheckResult> {
    let mut results = vec![
        check_dkms_status(),
        check_gpu_and_graphics(),
        check_display_and_portals(),
        check_audio_stack(),
        check_network_stack(),
        check_dns_and_vpn(),
    ];
    if let Some(va) = check_video_acceleration() {
        results.push(va);
    }
    if let Some(bt) = check_bluetooth() {
        results.push(bt);
    }
    results
}

fn check_dkms_status() -> CheckResult {
    let Some(out) = run_cmd("dkms", &["status"]) else {
        return CheckResult::new(
            "drivers.dkms",
            Category::DriversAndHardware,
            Severity::Pass,
            "DKMS not in use",
            "No DKMS out-of-tree kernel modules configured",
        );
    };

    let lines: Vec<&str> = out
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return CheckResult::new(
            "drivers.dkms",
            Category::DriversAndHardware,
            Severity::Pass,
            "No DKMS modules registered",
            "dkms status returned no modules",
        );
    }

    let broken: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| {
            let low = l.to_lowercase();
            low.contains("broken") || low.contains("added") && !low.contains("installed")
        })
        .collect();

    if broken.is_empty() {
        CheckResult::new(
            "drivers.dkms",
            Category::DriversAndHardware,
            Severity::Pass,
            format!("All {} DKMS module(s) built and installed", lines.len()),
            lines.join(" | "),
        )
    } else {
        CheckResult::new(
            "drivers.dkms",
            Category::DriversAndHardware,
            Severity::Fail,
            format!("{} DKMS module(s) failed or not installed", broken.len()),
            broken.join("; "),
        )
        .with_details(lines.join("\n"))
        .with_fix(
            "Rebuild DKMS modules for the current kernel (ensure matching kernel headers are installed).",
            Some("sudo dkms autoinstall"),
        )
    }
}

fn check_gpu_and_graphics() -> CheckResult {
    let has_dri = Path::new("/dev/dri")
        .read_dir()
        .ok()
        .map(|mut d| {
            d.any(|e| {
                e.ok()
                    .and_then(|entry| entry.file_name().into_string().ok())
                    .is_some_and(|name| name.starts_with("renderD") || name.starts_with("card"))
            })
        })
        .unwrap_or(false);

    if !has_dri {
        return CheckResult::new(
            "drivers.gpu",
            Category::DriversAndHardware,
            Severity::Fail,
            "No GPU render device found in /dev/dri",
            "Hardware graphics acceleration may be broken (running in software fallback)",
        )
        .with_fix(
            "Check that your GPU kernel driver (amdgpu, i915, xe, nvidia) is loaded.",
            Some("lspci -nnk | grep -A3 -E 'VGA|3D|Display'"),
        );
    }

    let mut gpu_info = Vec::new();
    if let Some(lspci) = run_cmd("lspci", &["-k"]) {
        let lines: Vec<&str> = lspci.stdout.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.contains("VGA compatible controller")
                || line.contains("3D controller")
                || line.contains("Display controller")
            {
                let device = line.split_once(": ").map(|(_, d)| d).unwrap_or(line).trim();
                let driver = lines
                    .iter()
                    .skip(i + 1)
                    .take(4)
                    .find_map(|l| l.trim().strip_prefix("Kernel driver in use:"))
                    .map(|d| d.trim().to_string())
                    .unwrap_or_else(|| "none".to_string());
                gpu_info.push(format!("{device} (driver: {driver})"));
            }
        }
    }

    let missing_driver = gpu_info.iter().any(|g| g.contains("(driver: none)"));
    if missing_driver {
        return CheckResult::new(
            "drivers.gpu",
            Category::DriversAndHardware,
            Severity::Fail,
            "GPU detected without an active kernel driver",
            gpu_info.join(" | "),
        )
        .with_fix(
            "Install or rebuild the kernel driver for your GPU.",
            Some("lspci -nnk | grep -A3 -E 'VGA|3D|Display'"),
        );
    }

    let vulkan_note = run_cmd("vulkaninfo", &["--summary"])
        .filter(|o| o.success)
        .and_then(|o| {
            o.stdout
                .lines()
                .find(|l| l.contains("deviceName"))
                .map(|l| l.trim().to_string())
        });

    let summary = if gpu_info.is_empty() {
        "/dev/dri render node is active".to_string()
    } else {
        gpu_info.join(" | ")
    };

    let mut result = CheckResult::new(
        "drivers.gpu",
        Category::DriversAndHardware,
        Severity::Pass,
        "GPU driver and /dev/dri active",
        summary,
    );
    if let Some(vk) = vulkan_note {
        result = result.with_details(format!("Vulkan: {vk}"));
    }
    result
}

fn check_audio_stack() -> CheckResult {
    let pw = run_cmd("systemctl", &["--user", "is-active", "pipewire.service"]);
    let wp = run_cmd("systemctl", &["--user", "is-active", "wireplumber.service"]);
    let pa = run_cmd("systemctl", &["--user", "is-active", "pulseaudio.service"]);

    let pw_active = pw.as_ref().is_some_and(|o| o.stdout.trim() == "active");
    let wp_active = wp.as_ref().is_some_and(|o| o.stdout.trim() == "active");
    let pa_active = pa.as_ref().is_some_and(|o| o.stdout.trim() == "active");

    if pw_active && wp_active {
        CheckResult::new(
            "drivers.audio",
            Category::DriversAndHardware,
            Severity::Pass,
            "Audio stack healthy (PipeWire + WirePlumber)",
            "Both pipewire.service and wireplumber.service are active",
        )
    } else if pw_active && !wp_active {
        CheckResult::new(
            "drivers.audio",
            Category::DriversAndHardware,
            Severity::Warn,
            "PipeWire is active but WirePlumber is not",
            "Session manager wireplumber.service is inactive; audio routing may fail",
        )
        .with_fix(
            "Restart WirePlumber to restore audio device management.",
            Some("systemctl --user restart wireplumber.service"),
        )
    } else if pa_active {
        CheckResult::new(
            "drivers.audio",
            Category::DriversAndHardware,
            Severity::Pass,
            "Audio stack healthy (PulseAudio)",
            "pulseaudio.service is active",
        )
    } else {
        CheckResult::new(
            "drivers.audio",
            Category::DriversAndHardware,
            Severity::Warn,
            "No active user audio daemon detected",
            "Neither PipeWire nor PulseAudio user services reported active",
        )
        .with_fix(
            "Check your audio service status if you have no sound.",
            Some("systemctl --user status pipewire wireplumber"),
        )
    }
}

fn check_network_stack() -> CheckResult {
    let nm = run_cmd("nmcli", &["-t", "-f", "STATE", "general"]);
    if let Some(out) = nm
        && out.success
    {
        let state = out.stdout.trim();
        let has_dns = has_nameserver();
        if state.starts_with("connected") && has_dns {
            return CheckResult::new(
                "drivers.network",
                Category::DriversAndHardware,
                Severity::Pass,
                "Network connected with DNS configured",
                format!("NetworkManager state: {state}"),
            );
        } else if state.starts_with("connected") {
            return CheckResult::new(
                "drivers.network",
                Category::DriversAndHardware,
                Severity::Warn,
                "Network connected but /etc/resolv.conf has no nameserver",
                format!("NetworkManager state: {state}"),
            )
            .with_fix(
                "Check systemd-resolved or NetworkManager DNS configuration.",
                Some("resolvectl status"),
            );
        } else {
            return CheckResult::new(
                "drivers.network",
                Category::DriversAndHardware,
                Severity::Warn,
                format!("NetworkManager state: {state}"),
                "System is not fully connected to a network",
            )
            .with_fix(
                "Inspect active connections or Wi-Fi driver status.",
                Some("nmcli device status"),
            );
        }
    }

    if has_nameserver() {
        CheckResult::new(
            "drivers.network",
            Category::DriversAndHardware,
            Severity::Pass,
            "DNS resolver configured",
            "/etc/resolv.conf contains at least one nameserver",
        )
    } else {
        CheckResult::new(
            "drivers.network",
            Category::DriversAndHardware,
            Severity::Warn,
            "No DNS nameserver found in /etc/resolv.conf",
            "Network name resolution may not work",
        )
        .with_fix(
            "Check your network service (NetworkManager or systemd-networkd).",
            Some("systemctl status NetworkManager systemd-networkd systemd-resolved"),
        )
    }
}

fn has_nameserver() -> bool {
    fs::read_to_string("/etc/resolv.conf")
        .map(|content| {
            content
                .lines()
                .map(str::trim)
                .any(|l| l.starts_with("nameserver "))
        })
        .unwrap_or(false)
}

fn check_dns_and_vpn() -> CheckResult {
    use std::net::ToSocketAddrs as _;
    use std::time::Instant;

    let vpn_ifaces: Vec<String> = fs::read_dir("/sys/class/net")
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("wg")
                || n.starts_with("tun")
                || n.starts_with("tailscale")
                || n.starts_with("proton")
        })
        .collect();

    let start = Instant::now();
    let resolved = ("archlinux.org", 443).to_socket_addrs();
    let elapsed_ms = start.elapsed().as_millis();

    let vpn_note = if vpn_ifaces.is_empty() {
        String::new()
    } else {
        format!(" • VPN: {}", vpn_ifaces.join(", "))
    };

    match resolved {
        Ok(mut addrs) => {
            let mut has_v4 = false;
            let mut has_v6 = false;
            for a in addrs.by_ref() {
                if a.is_ipv4() {
                    has_v4 = true;
                } else {
                    has_v6 = true;
                }
            }
            let stack = match (has_v4, has_v6) {
                (true, true) => "IPv4 + IPv6",
                (true, false) => "IPv4",
                (false, true) => "IPv6",
                (false, false) => "none",
            };
            if elapsed_ms >= 500 {
                CheckResult::new(
                    "drivers.dns_latency",
                    Category::DriversAndHardware,
                    Severity::Warn,
                    format!("Slow DNS resolution ({elapsed_ms}ms)"),
                    format!("Resolved archlinux.org ({stack}){vpn_note}"),
                )
                .with_fix(
                    "Slow DNS lookups make browsing and package updates feel sluggish. Check your DNS server.",
                    Some("resolvectl statistics"),
                )
            } else {
                CheckResult::new(
                    "drivers.dns_latency",
                    Category::DriversAndHardware,
                    Severity::Pass,
                    format!("DNS resolution fast ({elapsed_ms}ms)"),
                    format!("Protocol: {stack}{vpn_note}"),
                )
            }
        }
        Err(_) => CheckResult::new(
            "drivers.dns_latency",
            Category::DriversAndHardware,
            Severity::Info,
            "DNS probe could not resolve archlinux.org",
            format!("System may be offline or sandboxed{vpn_note}"),
        ),
    }
}

fn check_display_and_portals() -> CheckResult {
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string());
    let portal_active = run_cmd("systemctl", &["--user", "is-active", "xdg-desktop-portal.service"])
        .is_some_and(|o| o.stdout.trim() == "active");

    let nvidia_modeset = fs::read_to_string("/sys/module/nvidia_drm/parameters/modeset")
        .ok()
        .map(|s| s.trim().to_string());

    if let Some(ref ms) = nvidia_modeset
        && ms != "Y"
        && ms != "1"
    {
        return CheckResult::new(
            "drivers.display_portal",
            Category::DriversAndHardware,
            Severity::Warn,
            "NVIDIA DRM KMS modeset is disabled",
            format!("Session: {session} | nvidia_drm.modeset={ms} (Wayland and tear-free rendering require modeset=1)"),
        )
        .with_fix(
            "Add nvidia_drm.modeset=1 to your kernel command line and reboot.",
            Some("cat /sys/module/nvidia_drm/parameters/modeset"),
        );
    }

    let mut notes = vec![format!("Session: {session}")];
    if let Some(ms) = nvidia_modeset {
        notes.push(format!("nvidia_drm.modeset={ms}"));
    }
    if portal_active {
        notes.push("xdg-desktop-portal: active".to_string());
        CheckResult::new(
            "drivers.display_portal",
            Category::DriversAndHardware,
            Severity::Pass,
            "Display session & desktop portals healthy",
            notes.join(" | "),
        )
    } else {
        notes.push("xdg-desktop-portal: inactive".to_string());
        CheckResult::new(
            "drivers.display_portal",
            Category::DriversAndHardware,
            Severity::Info,
            "Desktop portal service not active",
            notes.join(" | "),
        )
    }
}

fn check_video_acceleration() -> Option<CheckResult> {
    let out = run_cmd("vainfo", &[])?;
    let combined = format!("{}\n{}", out.stdout, out.stderr);
    if out.success && combined.contains("VAProfile") {
        let driver = combined
            .lines()
            .find(|l| l.contains("Driver version:"))
            .map(|l| l.trim().to_string())
            .unwrap_or_else(|| "VA-API profiles available".to_string());
        Some(CheckResult::new(
            "drivers.vaapi",
            Category::DriversAndHardware,
            Severity::Pass,
            "Hardware video decoding active (VA-API)",
            driver,
        ))
    } else {
        Some(
            CheckResult::new(
                "drivers.vaapi",
                Category::DriversAndHardware,
                Severity::Info,
                "VA-API hardware video decoding unavailable",
                "vainfo did not report active hardware decode profiles (browsers may use CPU decoding)",
            )
            .with_details(combined.lines().take(12).collect::<Vec<_>>().join("\n"))
            .with_fix(
                "Install the VA-API driver for your GPU (intel-media-driver, libva-mesa-driver, or libva-nvidia-driver).",
                Some("vainfo"),
            ),
        )
    }
}

fn check_bluetooth() -> Option<CheckResult> {
    let has_bt = Path::new("/sys/class/bluetooth")
        .read_dir()
        .ok()
        .is_some_and(|mut d| d.next().is_some());
    if !has_bt {
        return None;
    }

    let active = run_cmd("systemctl", &["is-active", "bluetooth.service"])
        .is_some_and(|o| o.stdout.trim() == "active");

    if active {
        Some(CheckResult::new(
            "drivers.bluetooth",
            Category::DriversAndHardware,
            Severity::Pass,
            "Bluetooth controller and service active",
            "bluetooth.service is running",
        ))
    } else {
        Some(
            CheckResult::new(
                "drivers.bluetooth",
                Category::DriversAndHardware,
                Severity::Info,
                "Bluetooth hardware detected but service inactive",
                "bluetooth.service is not running",
            )
            .with_fix(
                "Enable Bluetooth if you use wireless peripherals.",
                Some("sudo systemctl enable --now bluetooth.service"),
            ),
        )
    }
}
