use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::sysinfo::{
    DetailedSystemInfo, format_bytes, format_freq_mhz, format_kib, format_mib,
};
use crate::ui::SysvetView;
use crate::ui::accordion::render_accordion;
use crate::ui::theme::{
    Theme, format_uptime, mono_font, section_label, status_led, temp_color, theme,
};

pub const ALL_SYSINFO_SECTIONS: &[&str] = &[
    "os",
    "cpu",
    "memory",
    "graphics",
    "board",
    "storage",
    "network",
    "audio_sensors",
];

pub fn render_sysinfo(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let Some(info) = &view.sysinfo else {
        return v_flex()
            .w_full()
            .py_10()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::RefreshCw).size(px(18.)).text_color(t.accent))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(s.scanning),
            );
    };

    let all_expanded = ALL_SYSINFO_SECTIONS
        .iter()
        .all(|k| view.expanded_sysinfo_sections.contains(k));

    let mem_pct = info.memory_used_pct();
    let mem_bar_color = if mem_pct >= 88 {
        t.danger
    } else if mem_pct >= 72 {
        t.warning
    } else {
        t.accent
    };

    let primary_gpu = info
        .graphics
        .gpus
        .first()
        .map(|g| shorten_name(&g.name, 34))
        .unwrap_or_else(|| "—".to_string());
    let primary_gpu_sub = info
        .graphics
        .gpus
        .first()
        .map(|g| {
            let drv = g.driver.as_deref().unwrap_or("—");
            match g.vram_mib {
                Some(v) => format!("{drv} · {}", format_mib(v)),
                None => drv.to_string(),
            }
        })
        .unwrap_or_default();

    // Unified 4-cell hairline summary strip
    let summary_strip = h_flex()
        .w_full()
        .flex_wrap()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(summary_cell(
            "sys-card-os",
            s.sys_card_os,
            info.os.distro_name.clone(),
            format!("{} · {}", info.os.desktop_env, info.os.session_type),
            None,
            true,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.toggle_sysinfo_section("os", cx);
            }),
        ))
        .child(summary_cell(
            "sys-card-cpu",
            s.sys_card_cpu,
            shorten_name(&info.cpu.model, 30),
            format!(
                "{}C/{}T{}",
                info.cpu.physical_cores,
                info.cpu.logical_threads,
                info.cpu
                    .freq_max_mhz
                    .or(info.cpu.freq_current_mhz)
                    .map(|m| format!(" · {}", format_freq_mhz(m)))
                    .unwrap_or_default()
            ),
            None,
            true,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.toggle_sysinfo_section("cpu", cx);
            }),
        ))
        .child(summary_cell(
            "sys-card-mem",
            s.sys_card_memory,
            format!(
                "{} / {}",
                format_kib(info.memory.used_kib),
                format_kib(info.memory.total_kib)
            ),
            format!("{mem_pct}% {}", s.sys_used_label),
            Some((mem_pct as f32 / 100.0, mem_bar_color)),
            true,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.toggle_sysinfo_section("memory", cx);
            }),
        ))
        .child(summary_cell(
            "sys-card-gpu",
            s.sys_card_gpu,
            primary_gpu,
            primary_gpu_sub,
            None,
            false,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.toggle_sysinfo_section("graphics", cx);
            }),
        ));

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(section_label(s.sys_details_hint, t))
        .child(
            h_flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("sys-toggle-all")
                        .xsmall()
                        .ghost()
                        .icon(IconName::ChevronsUpDown)
                        .label(if all_expanded {
                            s.sys_collapse_all
                        } else {
                            s.sys_expand_all
                        })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.toggle_all_sysinfo_sections(cx);
                        })),
                )
                .child(
                    Button::new("sys-copy-specs")
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .label(s.sys_copy_specs)
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.copy_system_specs(window, cx);
                        })),
                ),
        );

    let mut sections = v_flex().w_full().gap_1p5();

    // 1. OS
    let pkg_total = info.total_packages();
    let os_summary = if pkg_total > 0 {
        format!(
            "{} ({}) · {} · {} {}",
            info.os.distro_name,
            info.os.arch,
            info.os.session_type,
            pkg_total,
            s.sys_packages_unit
        )
    } else {
        format!(
            "{} ({}) · {}",
            info.os.distro_name, info.os.arch, info.os.session_type
        )
    };
    let os_open = view.expanded_sysinfo_sections.contains("os");
    sections = sections.child(render_accordion(
        "sysinfo-sec-os",
        IconName::Monitor,
        s.sys_sec_os,
        os_summary,
        None,
        os_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("os", cx)),
        os_open.then(|| build_os_details(info, s, t, mono.clone())),
    ));

    // 2. CPU
    let cpu_summary = format!(
        "{} · {}C/{}T{}",
        shorten_name(&info.cpu.model, 40),
        info.cpu.physical_cores,
        info.cpu.logical_threads,
        info.cpu
            .temp_celsius
            .map(|temp| format!(" · {temp:.0}°C"))
            .unwrap_or_default()
    );
    let cpu_open = view.expanded_sysinfo_sections.contains("cpu");
    sections = sections.child(render_accordion(
        "sysinfo-sec-cpu",
        IconName::Cpu,
        s.sys_sec_cpu,
        cpu_summary,
        None,
        cpu_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("cpu", cx)),
        cpu_open.then(|| build_cpu_details(info, s, t, mono.clone())),
    ));

    // 3. Memory
    let mem_summary = if info.memory.swap_total_kib > 0 {
        format!(
            "{} / {} ({mem_pct}%) · Swap {} / {}",
            format_kib(info.memory.used_kib),
            format_kib(info.memory.total_kib),
            format_kib(info.memory.swap_used_kib),
            format_kib(info.memory.swap_total_kib)
        )
    } else {
        format!(
            "{} / {} ({mem_pct}%)",
            format_kib(info.memory.used_kib),
            format_kib(info.memory.total_kib)
        )
    };
    let mem_open = view.expanded_sysinfo_sections.contains("memory");
    sections = sections.child(render_accordion(
        "sysinfo-sec-memory",
        IconName::MemoryStick,
        s.sys_sec_memory,
        mem_summary,
        None,
        mem_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("memory", cx)),
        mem_open.then(|| build_memory_details(info, s, t, mono.clone())),
    ));

    // 4. Graphics
    let gpu_summary = {
        let gpu_part = match info.graphics.gpus.len() {
            0 => s.sys_none_detected.to_string(),
            1 => shorten_name(&info.graphics.gpus[0].name, 42),
            n => format!(
                "{} (+{})",
                shorten_name(&info.graphics.gpus[0].name, 34),
                n - 1
            ),
        };
        let disp_count = info.graphics.displays.len();
        if disp_count > 0 {
            format!("{gpu_part} · {disp_count} {}", s.sys_displays_unit)
        } else {
            gpu_part
        }
    };
    let gfx_open = view.expanded_sysinfo_sections.contains("graphics");
    sections = sections.child(render_accordion(
        "sysinfo-sec-graphics",
        IconName::Gpu,
        s.sys_sec_graphics,
        gpu_summary,
        None,
        gfx_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("graphics", cx)),
        gfx_open.then(|| build_graphics_details(info, s, t, mono.clone())),
    ));

    // 5. Board & Firmware
    let board_summary = match info.board.display_board() {
        Some(b) => format!("{} · {}", shorten_name(&b, 42), info.board.boot_mode),
        None => info.board.boot_mode.clone(),
    };
    let board_open = view.expanded_sysinfo_sections.contains("board");
    sections = sections.child(render_accordion(
        "sysinfo-sec-board",
        IconName::CircuitBoard,
        s.sys_sec_board,
        board_summary,
        None,
        board_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("board", cx)),
        board_open.then(|| build_board_details(info, s, t, mono.clone())),
    ));

    // 6. Storage
    let total_disk_bytes: u64 = info.storage.disks.iter().map(|d| d.size_bytes).sum();
    let storage_summary = format!(
        "{} {} ({}) · {} {}",
        info.storage.disks.len(),
        s.sys_drives_unit,
        format_bytes(total_disk_bytes),
        info.storage.mounts.len(),
        s.sys_mounts_unit
    );
    let storage_open = view.expanded_sysinfo_sections.contains("storage");
    sections = sections.child(render_accordion(
        "sysinfo-sec-storage",
        IconName::HardDrive,
        s.sys_sec_storage,
        storage_summary,
        None,
        storage_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("storage", cx)),
        storage_open.then(|| build_storage_details(info, s, t, mono.clone())),
    ));

    // 7. Network
    let net_summary = {
        let active: Vec<_> = info
            .network
            .interfaces
            .iter()
            .filter(|i| i.state == "up" || !i.ipv4.is_empty())
            .collect();
        if let Some(first) = active.first() {
            let ip = first.ipv4.first().map(String::as_str).unwrap_or("—");
            let spd = first
                .speed_mbps
                .map(|m| format!(" · {m} Mbps"))
                .unwrap_or_default();
            format!("{} ({}) · {ip}{spd}", first.name, first.kind)
        } else {
            format!("{} {}", info.network.interfaces.len(), s.sys_interfaces_unit)
        }
    };
    let net_open = view.expanded_sysinfo_sections.contains("network");
    sections = sections.child(render_accordion(
        "sysinfo-sec-network",
        IconName::Network,
        s.sys_sec_network,
        net_summary,
        None,
        net_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("network", cx)),
        net_open.then(|| build_network_details(info, s, t, mono.clone())),
    ));

    // 8. Audio, Power & Sensors
    let audio_summary = {
        let mut parts = vec![info.audio_sensors.audio_server.clone()];
        if let Some(bat) = info.audio_sensors.batteries.first()
            && let Some(cap) = bat.capacity_pct
        {
            parts.push(format!("{} {cap}%", bat.name));
        }
        if !info.audio_sensors.sensors.is_empty() {
            parts.push(format!(
                "{} {}",
                info.audio_sensors.sensors.len(),
                s.sys_sensors_unit
            ));
        }
        parts.join(" · ")
    };
    let audio_open = view.expanded_sysinfo_sections.contains("audio_sensors");
    sections = sections.child(render_accordion(
        "sysinfo-sec-audio_sensors",
        IconName::Thermometer,
        s.sys_sec_audio_sensors,
        audio_summary,
        None,
        audio_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_sysinfo_section("audio_sensors", cx)),
        audio_open.then(|| build_audio_sensors_details(info, s, t, mono)),
    ));

    v_flex()
        .w_full()
        .gap_3()
        .child(summary_strip)
        .child(v_flex().w_full().gap_1p5().child(toolbar).child(sections))
}

#[allow(clippy::too_many_arguments)]
fn summary_cell(
    id: &'static str,
    label: &'static str,
    value: String,
    subtitle: String,
    progress: Option<(f32, Hsla)>,
    border_right: bool,
    t: Theme,
    mono: SharedString,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let mut cell = v_flex()
        .id(id)
        .w(px(185.))
        .flex_grow(1.0)
        .cursor_pointer()
        .px_3()
        .py_2p5()
        .gap_1()
        .when(border_right, |el| el.border_r_1())
        .border_b_1()
        .border_color(t.border_subtle)
        .hover(move |st| st.bg(t.bg_hover))
        .on_click(on_click)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(section_label(label, t))
                .child(
                    Icon::new(IconName::ChevronRight)
                        .size(px(11.))
                        .text_color(t.text_muted),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(value),
        );

    if let Some((ratio, color)) = progress {
        cell = cell.child(
            div()
                .w_full()
                .h(px(3.))
                .rounded_sm()
                .bg(t.border_subtle)
                .overflow_hidden()
                .child(div().h_full().w(relative(ratio.clamp(0.0, 1.0))).bg(color)),
        );
    }

    cell.child(
        div()
            .font_family(mono)
            .text_size(px(11.))
            .text_color(t.text_muted)
            .child(subtitle),
    )
}

/// Crisp hairline-divided key-value table grid instead of nested mini-cards.
fn kv_grid(rows: Vec<(&'static str, String)>, t: Theme, mono: SharedString) -> impl IntoElement {
    h_flex()
        .w_full()
        .flex_wrap()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(t.border_subtle)
        .children(rows.into_iter().map(|(label, val)| {
            v_flex()
                .w(px(220.))
                .flex_grow(1.0)
                .px_2p5()
                .py_1p5()
                .gap_0p5()
                .bg(t.bg_elevated)
                .border_r_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .child(section_label(label, t))
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(t.text_primary)
                        .child(val),
                )
        }))
}

fn build_os_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let os = &info.os;
    let pkgs = if os.packages.is_empty() {
        "—".to_string()
    } else {
        os.packages
            .iter()
            .map(|(mgr, n)| format!("{n} ({mgr})"))
            .collect::<Vec<_>>()
            .join(" · ")
    };

    let rows = vec![
        (s.sys_lbl_distro, os.distro_name.clone()),
        (s.sys_lbl_kernel, os.kernel_version.clone()),
        (s.sys_lbl_arch, os.arch.clone()),
        (
            s.sys_lbl_desktop,
            format!("{} ({})", os.desktop_env, os.session_type),
        ),
        (s.sys_lbl_hostname, os.hostname.clone()),
        (s.sys_lbl_uptime, format_uptime(os.uptime_secs)),
        (s.sys_lbl_load, os.load_avg.clone()),
        (s.sys_lbl_init, os.init_system.clone()),
        (s.sys_lbl_shell, os.shell.clone()),
        (s.sys_lbl_packages, pkgs),
        (s.sys_lbl_boot_id, os.boot_id.clone()),
    ];

    let mut body = v_flex().w_full().gap_2().child(kv_grid(rows, t, mono.clone()));
    if !os.kernel_cmdline.is_empty() {
        body = body.child(
            v_flex()
                .w_full()
                .px_2p5()
                .py_1p5()
                .gap_0p5()
                .rounded_sm()
                .bg(t.bg_base)
                .border_1()
                .border_color(t.border_subtle)
                .child(section_label(s.sys_lbl_cmdline, t))
                .child(
                    div()
                        .font_family(mono)
                        .text_size(px(11.))
                        .text_color(t.text_secondary)
                        .child(os.kernel_cmdline.clone()),
                ),
        );
    }
    body.into_any_element()
}

fn build_cpu_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let cpu = &info.cpu;
    let freq_str = match (cpu.freq_current_mhz, cpu.freq_min_mhz, cpu.freq_max_mhz) {
        (Some(cur), Some(min), Some(max)) => format!(
            "{} ({}–{})",
            format_freq_mhz(cur),
            format_freq_mhz(min),
            format_freq_mhz(max)
        ),
        (Some(cur), _, Some(max)) => {
            format!("{} (max {})", format_freq_mhz(cur), format_freq_mhz(max))
        }
        (Some(cur), _, _) => format_freq_mhz(cur),
        (_, _, Some(max)) => format!("max {}", format_freq_mhz(max)),
        _ => "—".to_string(),
    };

    let mut rows = vec![
        (s.sys_lbl_model, cpu.model.clone()),
        (s.sys_lbl_vendor, cpu.vendor.clone()),
        (
            s.sys_lbl_cores,
            format!("{} / {}", cpu.physical_cores, cpu.logical_threads),
        ),
        (s.sys_lbl_freq, freq_str),
        (
            s.sys_lbl_cache,
            cpu.cache_size.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_governor,
            match (&cpu.governor, &cpu.scaling_driver) {
                (Some(g), Some(d)) => format!("{g} ({d})"),
                (Some(g), None) => g.clone(),
                _ => "—".into(),
            },
        ),
        (
            s.sys_lbl_virt,
            cpu.virtualization.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_microcode,
            cpu.microcode.clone().unwrap_or_else(|| "—".into()),
        ),
    ];
    if let Some(temp) = cpu.temp_celsius {
        rows.push((s.sys_lbl_temp, format!("{temp:.1}°C")));
    }
    if !cpu.features.is_empty() {
        rows.push((s.sys_lbl_features, cpu.features.join(", ")));
    }

    kv_grid(rows, t, mono).into_any_element()
}

fn build_memory_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let mem = &info.memory;
    let pct = info.memory_used_pct();
    let rows = vec![
        (s.sys_lbl_ram_total, format_kib(mem.total_kib)),
        (
            s.sys_lbl_ram_used,
            format!("{} ({pct}%)", format_kib(mem.used_kib)),
        ),
        (s.sys_lbl_ram_avail, format_kib(mem.available_kib)),
        (s.sys_lbl_ram_cached, format_kib(mem.cached_kib)),
        (s.sys_lbl_ram_buffers, format_kib(mem.buffers_kib)),
        (
            s.sys_lbl_swap,
            if mem.swap_total_kib > 0 {
                format!(
                    "{} / {}",
                    format_kib(mem.swap_used_kib),
                    format_kib(mem.swap_total_kib)
                )
            } else {
                "—".into()
            },
        ),
    ];

    let mut body = v_flex().w_full().gap_2().child(kv_grid(rows, t, mono.clone()));

    if !mem.swap_devices.is_empty() {
        let mut swap_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for dev in &mem.swap_devices {
            swap_list = swap_list.child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(format!("{} ({})", dev.name, dev.kind)),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(format!(
                                "{} / {}",
                                format_kib(dev.used_kib),
                                format_kib(dev.size_kib)
                            )),
                    ),
            );
        }
        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_swap_devices, t))
                .child(swap_list),
        );
    }

    body.into_any_element()
}

fn build_graphics_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let mut body = v_flex().w_full().gap_2();

    if info.graphics.gpus.is_empty() {
        body = body.child(
            div()
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(s.sys_none_detected),
        );
    } else {
        let mut gpu_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for gpu in &info.graphics.gpus {
            let mut meta = Vec::new();
            if let Some(drv) = &gpu.driver {
                meta.push(format!("{}: {drv}", s.sys_lbl_driver));
            }
            if let Some(vram) = gpu.vram_mib {
                meta.push(format!("VRAM {}", format_mib(vram)));
            }
            if let Some(link) = &gpu.pcie_link {
                meta.push(link.clone());
            }
            if let Some(slot) = &gpu.pci_slot {
                meta.push(format!("PCI {slot}"));
            }
            gpu_list = gpu_list.child(
                v_flex()
                    .w_full()
                    .px_2p5()
                    .py_1p5()
                    .gap_0p5()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(gpu.name.clone()),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(if meta.is_empty() {
                                "—".to_string()
                            } else {
                                meta.join(" · ")
                            }),
                    ),
            );
        }
        body = body.child(gpu_list);
    }

    if !info.graphics.displays.is_empty() {
        let mut disp_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for d in &info.graphics.displays {
            disp_list = disp_list.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_1p5()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(d.connector.clone()),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(format!("{} ({})", d.resolution, d.status)),
                    ),
            );
        }
        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_displays, t))
                .child(disp_list),
        );
    }

    body.into_any_element()
}

fn build_board_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let b = &info.board;
    let rows = vec![
        (
            s.sys_lbl_sys_vendor,
            b.sys_vendor.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_product,
            b.product_name.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_board_vendor,
            b.board_vendor.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_board_name,
            b.board_name.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_bios_vendor,
            b.bios_vendor.clone().unwrap_or_else(|| "—".into()),
        ),
        (
            s.sys_lbl_bios_ver,
            match (&b.bios_version, &b.bios_date) {
                (Some(v), Some(d)) => format!("{v} ({d})"),
                (Some(v), None) => v.clone(),
                _ => "—".into(),
            },
        ),
        (s.sys_lbl_boot_mode, b.boot_mode.clone()),
        (s.sys_lbl_secure_boot, b.secure_boot.clone()),
    ];
    kv_grid(rows, t, mono).into_any_element()
}

fn build_storage_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let mut body = v_flex().w_full().gap_2p5();

    if !info.storage.disks.is_empty() {
        let mut disk_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for d in &info.storage.disks {
            let sched = d
                .scheduler
                .as_deref()
                .map(|sc| format!(" · sched:{sc}"))
                .unwrap_or_default();
            disk_list = disk_list.child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(format!("/dev/{}", d.name)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(t.text_secondary)
                                    .child(d.model.clone()),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(10.))
                                    .text_color(t.text_muted)
                                    .child(format!("{}{sched}", d.kind)),
                            ),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(format_bytes(d.size_bytes)),
                    ),
            );
        }
        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_disks, t))
                .child(disk_list),
        );
    }

    if !info.storage.mounts.is_empty() {
        let mut mnt_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for m in &info.storage.mounts {
            let ratio = if m.total_bytes > 0 {
                (m.used_bytes as f32 / m.total_bytes as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = (ratio * 100.0).round() as u8;
            let bar_col = if pct >= 90 {
                t.danger
            } else if pct >= 78 {
                t.warning
            } else {
                t.accent
            };

            mnt_list = mnt_list.child(
                v_flex()
                    .w_full()
                    .px_2p5()
                    .py_1p5()
                    .gap_1()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(format!(
                                        "{} · {} ({})",
                                        m.mountpoint, m.device, m.fs_type
                                    )),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_secondary)
                                    .child(format!(
                                        "{} / {} ({pct}%)",
                                        format_bytes(m.used_bytes),
                                        format_bytes(m.total_bytes)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(3.))
                            .rounded_sm()
                            .bg(t.border_subtle)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(ratio)).bg(bar_col)),
                    ),
            );
        }
        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_mounts, t))
                .child(mnt_list),
        );
    }

    body.into_any_element()
}

fn build_network_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    if info.network.interfaces.is_empty() {
        return div()
            .text_size(px(11.))
            .text_color(t.text_muted)
            .child(s.sys_none_detected)
            .into_any_element();
    }

    let mut list = v_flex()
        .w_full()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(t.border_subtle);

    for iface in &info.network.interfaces {
        let up = iface.state == "up" || !iface.ipv4.is_empty();
        let dot_col = if up { t.success } else { t.text_muted };
        let mut details = Vec::new();
        if !iface.ipv4.is_empty() {
            details.push(format!("IPv4 {}", iface.ipv4.join(", ")));
        }
        if !iface.ipv6.is_empty() {
            details.push(format!("IPv6 {}", iface.ipv6.join(", ")));
        }
        if let Some(spd) = iface.speed_mbps {
            details.push(format!("{spd} Mbps"));
        }
        if let Some(drv) = &iface.driver {
            details.push(format!("{}: {drv}", s.sys_lbl_driver));
        }
        if let Some(mac) = &iface.mac {
            details.push(format!("MAC {mac}"));
        }

        list = list.child(
            v_flex()
                .w_full()
                .px_2p5()
                .py_1p5()
                .gap_0p5()
                .bg(t.bg_elevated)
                .border_b_1()
                .border_color(t.border_subtle)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(status_led(dot_col))
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(format!("{} · {}", iface.name, iface.kind)),
                                ),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(10.))
                                .text_color(if up { t.success } else { t.text_muted })
                                .child(iface.state.to_uppercase()),
                        ),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(t.text_secondary)
                        .child(if details.is_empty() {
                            "—".to_string()
                        } else {
                            details.join(" · ")
                        }),
                ),
        );
    }

    list.into_any_element()
}

fn build_audio_sensors_details(
    info: &DetailedSystemInfo,
    s: &'static i18n::Strings,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    let a = &info.audio_sensors;
    let mut rows = vec![(s.sys_lbl_audio_server, a.audio_server.clone())];
    if let Some(sink) = &a.default_sink {
        rows.push((s.sys_lbl_audio_sink, sink.clone()));
    }

    let mut body = v_flex().w_full().gap_2().child(kv_grid(rows, t, mono.clone()));

    if !a.batteries.is_empty() {
        let mut bat_list = v_flex()
            .w_full()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for bat in &a.batteries {
            let mut parts = vec![bat.status.clone()];
            if let Some(c) = bat.capacity_pct {
                parts.push(format!("{c}%"));
            }
            if let Some(h) = bat.health_pct {
                parts.push(format!("{} {h}%", s.sys_lbl_health));
            }
            if let Some(cy) = bat.cycles {
                parts.push(format!("{cy} cycles"));
            }
            let title = match &bat.model {
                Some(m) => format!("{} ({m})", bat.name),
                None => bat.name.clone(),
            };
            bat_list = bat_list.child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .bg(t.bg_elevated)
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(title),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(parts.join(" · ")),
                    ),
            );
        }
        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_battery, t))
                .child(bat_list),
        );
    }

    if !a.sensors.is_empty() {
        let sensor_grid = h_flex()
            .w_full()
            .flex_wrap()
            .rounded_sm()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle)
            .children(a.sensors.iter().map(|sen| {
                let col = temp_color(sen.temp_celsius, t);
                h_flex()
                    .w(px(210.))
                    .flex_grow(1.0)
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .bg(t.bg_elevated)
                    .border_r_1()
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(sen.label.clone()),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col)
                            .child(format!("{:.1}°C", sen.temp_celsius)),
                    )
            }));

        body = body.child(
            v_flex()
                .w_full()
                .gap_1()
                .child(section_label(s.sys_lbl_thermals, t))
                .child(sensor_grid),
        );
    }

    body.into_any_element()
}

fn shorten_name(s: &str, max_chars: usize) -> String {
    let clean = s
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("Corporation ", "")
        .replace("Processor", "")
        .replace("CPU ", "");
    let normalized = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= max_chars {
        normalized
    } else {
        let mut out: String = normalized.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
