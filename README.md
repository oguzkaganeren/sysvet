# sysvet

**sysvet** is a fast, native Linux system health and post-update diagnostic application built with **Rust** and **`gpui-kit`**.

It is designed for rolling-release users (Arch Linux, CachyOS, EndeavourOS, etc.) who want to know immediately after a kernel or system update whether everything booted cleanly, and for Linux newcomers who want a clear check of essential system settings.

## Screenshots

![sysvet Overview](assets/screenshots/overview.png)

![sysvet Settings](assets/screenshots/settings.png)

## Features

- **Post-Boot Diff & Boot History Timeline** — Saves a lightweight snapshot per boot, highlights regressions/changes since the previous boot (kernel updates, newly failing checks, resolved issues, boot time deltas, missing modules), and displays a chronological **History** tab with health scores.
- **Smart Boot & Kernel Diagnostics** — Detects pending kernel reboots (running vs installed modules), kernel taint flags, missing firmware, failed systemd system/user units, `coredumpctl` application crashes, and smartly triages `journalctl -b -p 0..3` errors (filtering known harmless boot noise so users don't get false alarms).
- **Drivers, Display & Hardware** — Checks DKMS build status, GPU drivers & `/dev/dri` + Vulkan readiness, Wayland/X11 session & `xdg-desktop-portal`, NVIDIA `nvidia_drm.modeset=1`, VA-API hardware video decoding, PipeWire/WirePlumber audio, Bluetooth, and NetworkManager/DNS.
- **Storage & Filesystem Health** — Monitors root/home disk usage, `/boot` & `/efi` low-space warnings, unexpected read-only mounts, weekly SSD `fstrim.timer`, and Btrfs device I/O/corruption stats.
- **System Hygiene & Thermals** — Verifies CPU microcode, swap/zram, NTP clock sync, active firewall (`ufw`/`firewalld`/`nftables`), CPU governor & CachyOS `sched_ext` (`scx`), hardware temperatures (`/sys/class/hwmon`), and laptop battery wear.
- **Arch & CachyOS Checks (auto-detected)** — Checks stale pacman locks, last `pacman -Syu` upgrade age and updated core packages, unmerged `.pacnew`/`.pacsave` files, orphan packages, and pacman cache size.
- **One-Click Actions & Privacy-Safe Reports** — Search across all checks and logs, copy a sanitized Markdown support report (`Copy Report` / `--markdown`), or launch fix commands directly in your terminal (`Run`).
- **Silent Login Check & Notifications** — Optional autostart mode (`sysvet --check --notify`) runs silently on login and sends a desktop notification only when regressions or issues appear.
- **Dark / Light Theme & Bilingual UI** — Obsidian dark and crisp light themes, English (default) and Turkish (`tr`), persisted in `~/.config/sysvet/config.json`.

## Usage

```bash
# Launch the desktop GUI
sysvet

# Open the GUI directly on a specific tab
# (overview, kernel, drivers, storage, hygiene, packages, history, settings)
sysvet --tab history

# Run diagnostics in the terminal (exit code: 0 healthy, 1 warnings, 2 errors)
sysvet --check

# Output structured JSON or a privacy-safe Markdown support report
sysvet --check --json
sysvet --check --markdown

# Silent post-boot check with desktop notifications on regressions/issues
sysvet --check --notify

# Toggle login autostart (~/.config/autostart/sysvet-check.desktop)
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
