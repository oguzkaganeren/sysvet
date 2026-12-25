# sysvet

**sysvet** is a fast, native Linux system health and post-update diagnostic application built with **Rust** and **`gpui-kit`**.

It is designed for rolling-release users (Arch Linux, CachyOS, EndeavourOS, etc.) who want to know immediately after a kernel or system update whether everything booted cleanly, and for Linux newcomers who want a clear check of essential system settings.

## Screenshots

![sysvet Overview](assets/screenshots/overview.png)

![sysvet Settings](assets/screenshots/settings.png)

## Features

- **Post-Boot Diff & Snapshot Comparison** — Saves a lightweight snapshot per boot and highlights what changed since the previous boot (kernel updates, newly failing checks, resolved issues, boot time regressions, and missing kernel modules).
- **Boot & Kernel Diagnostics** — Detects pending kernel reboots (running vs installed modules), kernel taint flags, grouped `journalctl -b -p 0..3` boot errors, missing device firmware, failed systemd system/user units, and boot timing.
- **Drivers & Hardware** — Checks DKMS build status, GPU drivers & `/dev/dri` + Vulkan readiness, PipeWire/WirePlumber audio services, and NetworkManager/DNS connectivity.
- **Storage Health** — Monitors disk usage thresholds, unexpected read-only mounts, and weekly SSD `fstrim.timer`.
- **System Hygiene** — Verifies CPU microcode, swap/zram, NTP clock synchronization, active firewall (`ufw`/`firewalld`/`nftables`), and CPU governor / `sched_ext` (`scx`) status.
- **Arch & CachyOS Checks (auto-detected)** — Checks stale pacman locks, unmerged `.pacnew`/`.pacsave` files, orphan packages, and pacman cache size.
- **Silent Login Check & Notifications** — Optional autostart mode (`sysvet --check --notify`) runs silently on login and sends a desktop notification only when regressions or issues are detected.
- **Bilingual UI** — English (default) and Turkish (`tr`), persisted in `~/.config/sysvet/config.json`.

## Usage

```bash
# Launch the desktop GUI
sysvet

# Open the GUI directly on a specific tab (overview, kernel, drivers, storage, hygiene, packages, settings)
sysvet --tab settings

# Run diagnostics in the terminal (exit code: 0 healthy, 1 warnings, 2 errors)
sysvet --check

# Output structured JSON
sysvet --check --json

# Silent post-boot check with desktop notifications on regressions/issues
sysvet --check --notify

# Toggle login autostart (~/.config/autostart/sysvet-check.desktop)
sysvet --enable-autostart
sysvet --disable-autostart
```

## Build from Source

```bash
cargo build --release
```

Install the binary and desktop entry locally:

```bash
install -Dm755 target/release/sysvet ~/.local/bin/sysvet
install -Dm644 assets/sysvet.desktop ~/.local/share/applications/sysvet.desktop
install -Dm644 assets/sysvet.svg ~/.local/share/icons/hicolor/scalable/apps/sysvet.svg
```

## License

MIT — see [LICENSE](LICENSE).
