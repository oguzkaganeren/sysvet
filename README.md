# sysvet

**sysvet** is a fast, native Linux system health and post-update diagnostic application built with **Rust** and **`gpui-kit`**.

It is designed for rolling-release users (Arch Linux, CachyOS, EndeavourOS, etc.) who want to know immediately after a kernel or system update whether everything booted cleanly, and for Linux newcomers who want a clear check of essential system settings.

## Screenshots

![sysvet Overview](assets/screenshots/overview.png)

![sysvet Hardware & Sensors](assets/screenshots/hardware.png)

![sysvet Maintenance & Pre-Update](assets/screenshots/maintenance.png)

![sysvet Boot Services Chart](assets/screenshots/boot_chart.png)

## Features

- **Post-Boot Diff & Boot History Timeline** — Saves a lightweight snapshot per boot, compares `journalctl -b 0` against `-b -1` for brand-new boot errors, tracks kernel upgrades/regressions, and visualizes your last 10 boots in the **History** tab.
- **Smart Boot & Kernel Diagnostics** — Detects pending kernel reboots, kernel taint flags, missing firmware, failed systemd system/user units, `coredumpctl` application crashes, USB port/over-current errors, and filters known harmless boot noise so users don't get false alarms.
- **Gaming & Performance Readiness** — Checks Steam/Proton kernel limits (`vm.max_map_count`, `nofile`, `ntsync`, `gamemode`, `mangohud`), discrete GPU PCIe lane width (`x16`/`x8` vs bottlenecked `x4`/`x1`), Vulkan ICD conflicts (`radv` vs `amdvlk`), and `zram`/OOM memory tuning.
- **Drivers, Display & Network** — Checks DKMS status, GPU drivers & `/dev/dri` + Vulkan, Wayland/X11 & `xdg-desktop-portal`, NVIDIA `nvidia_drm.modeset=1`, VA-API hardware video decode, PipeWire/WirePlumber audio, Bluetooth, DNS lookup latency, IPv4/IPv6, and active VPN interfaces.
- **Storage, Snapshots & Deep SMART** — Monitors root/home and `/boot`/`/efi` space, read-only mounts, SSD `fstrim.timer`, Btrfs `device stats`, rollback snapshot tooling (Snapper/Timeshift/Limine), reclaimable log/cache bloat, and on-demand privileged NVMe/SATA **Deep SMART** scans (`pkexec smartctl`).
- **Security Audit & System Hygiene** — Audits externally exposed listening ports (`ss`), SSH & `~/.ssh` permissions, Secure Boot & LUKS status, CPU microcode, swap/zram, NTP sync, firewall, hardware temperatures (`/sys/class/hwmon`), and laptop battery wear.
- **Arch & CachyOS + Custom Checks** — Checks stale pacman locks, last `pacman -Syu` upgrade age and updated core packages, `.pacnew`/`.pacsave` merges, orphans, pacman cache, on-demand **Arch Linux News** RSS manual-intervention checks, and user-defined checks in `~/.config/sysvet/custom_checks.json`.
- **Scan Profiles, Quick Actions & System Tray** — One-click **Post-Update / Newcomer / Gaming / Security** profiles, live search, privacy-safe **Copy Report** (`--markdown`), **Run** fix commands directly in your terminal, silent login notifications (`--check --notify`), and a lightweight **System Tray** mode (`--tray`).
- **Dark / Light Theme & Bilingual UI** — Obsidian dark and crisp light themes, English (default) and full Turkish (`tr`) localization.

## Usage

```bash
# Launch the desktop GUI
sysvet

# Open directly on a specific tab
# (overview, kernel, drivers, performance, storage, security, hygiene, packages, hardware, maintenance, logs, history, settings)
sysvet --tab hardware

# Run as a lightweight background system tray icon
sysvet --tray

# Run diagnostics in the terminal (exit code: 0 healthy, 1 warnings, 2 errors)
sysvet --check
sysvet --check --json
sysvet --check --markdown
sysvet --export-html report.html
sysvet --pre-update

# On-demand deep checks & custom checks template
sysvet --smart
sysvet --arch-news
sysvet --init-custom-checks

# Silent post-boot check with desktop notifications & login autostart
sysvet --check --notify
sysvet --enable-autostart
sysvet --disable-autostart
```

## Build & Install

### From Source

```bash
cargo build --release
install -Dm755 target/release/sysvet ~/.local/bin/sysvet
install -Dm644 assets/sysvet.desktop ~/.local/share/applications/sysvet.desktop
install -Dm644 assets/sysvet.svg ~/.local/share/icons/hicolor/scalable/apps/sysvet.svg
```

### Arch Linux / CachyOS (`PKGBUILD`)

```bash
cd packaging
makepkg -si
```

## License

MIT — see [LICENSE](LICENSE).
