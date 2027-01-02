# sysvet

**sysvet** is a fast, native Linux **system health and maintenance** application built with **Rust** and **`gpui-kit`**.

It is designed as a daily-driver maintenance suite focused purely on keeping your system clean, observable, and healthy — **no package installation or system update execution**. Every mutating action runs **in-app** with live streaming output in a collapsible **Console Drawer**, batching privileged steps into a single `pkexec` authorization prompt.

## Screenshots

![sysvet Overview](assets/screenshots/overview.png)

![sysvet Maintenance & Pre-Update](assets/screenshots/maintenance.png)

![sysvet Boot Services Chart](assets/screenshots/boot_chart.png)

## Features (v0.5.0)

- **Overview Dashboard** — Live CPU/temperature, memory usage, health score, and reclaimable space KPIs alongside quick action cards for Cleaner, Services & Startup, Storage & Snapshots, and active warning/failure cards.
- **Live Monitor & Hardware Specs** — Real-time CPU (total + per-core), load average, memory/swap sparkline charts, GPU telemetry (AMD/Intel sysfs + NVIDIA `nvidia-smi`), `hwmon` temperature & fan sensors, and a sortable top-processes table with `SIGTERM`/`SIGKILL` controls. Switch to **Hardware Specs** for progressive-disclosure OS, CPU, memory, GPU, board, storage, network, and audio details.
- **In-App Batch System Cleaner** — Select system & package caches (Pacman `paccache`, AUR helpers `paru`/`yay`/`pikaur`/`trizen`, systemd journal vacuum, crash coredumps, thumbnails, Trash, unused Flatpak runtimes) and developer caches (Cargo, Go, npm, pip, Gradle, Docker) with checkboxes, Safe/All presets, and single-prompt in-app cleanup. Includes:
  - **Orphan Package Inspector** (Arch) — Lists orphans sorted by installed size with multi-select removal.
  - **`.pacnew` / `.pacsave` Manager** — View color-coded unified diffs inline, delete obsolete files in-app, or launch `pacdiff` in your terminal for interactive merges.
  - **Largest `~/.cache` Folders** — Visual breakdown with direct Open and Clean actions.
- **Storage Analyzer, Snapshots & SMART** — Interactive `du` directory size explorer with mount usage bars, breadcrumb navigation, Open in file manager, and safe Move-to-Trash for user files. Manage **Snapper** / **Timeshift** snapshots (on-demand admin unlock, create, multi-delete) and run privileged NVMe/SATA **SMART** scans.
- **Services & Startup Manager** — Manage **systemd** system and user services (`Failed`, `Active`, `Enabled`, `All` filters) with Start/Stop/Restart/Enable/Disable and inline `journalctl` log viewer. Toggle XDG autostart apps (`~/.config/autostart` + `/etc/xdg/autostart`) and delete user-defined entries.
- **Unified Diagnostics, Boot Logs & History** — All health checks (Kernel/Boot, Drivers, Performance, Storage, Security, Hygiene, Packages) in one searchable tab with category filter pills, slowest boot services chart, filtered boot log explorer, boot-to-boot diff & history timeline, and on-demand Arch News advisory checks.
- **In-App Console Drawer & Tray Mode** — Live streaming stdout/stderr drawer for cleanup/service/snapshot jobs, privacy-safe Markdown/HTML report export, Dark/Light themes, English (default) & Turkish (`tr`) localization, silent login notifications (`--check --notify`), and lightweight system tray mode (`--tray`).

## Usage

```bash
# Launch the desktop GUI
sysvet

# Open directly on a specific tab
# (overview, monitor, cleaner, storage, services, diagnostics, settings)
sysvet --tab cleaner

# Run as a lightweight background system tray icon
sysvet --tray

# Run diagnostics in the terminal (exit code: 0 healthy, 1 warnings, 2 errors)
sysvet --check
sysvet --check --category security
sysvet --check --min-severity warn
sysvet --check --json
sysvet --check --markdown
sysvet --export-html report.html
sysvet --pre-update [--json]
sysvet --cleaner-scan [--json]
sysvet --version

# On-demand deep checks & custom checks template
sysvet --smart [--json]
sysvet --arch-news [--json]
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
