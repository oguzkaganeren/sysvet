use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    *,
};

use crate::i18n;
use crate::ui::SysvetView;
use crate::ui::theme::palette;

pub fn render_hardware(view: &SysvetView) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let Some(hw) = &view.hardware else {
        return v_flex()
            .w_full()
            .py_12()
            .items_center()
            .child(div().text_sm().text_color(p.text_muted).child(s.scanning));
    };

    let mem_pct = if hw.mem_total_mb > 0 {
        (hw.mem_used_mb as f32 / hw.mem_total_mb as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let swap_pct = if hw.swap_total_mb > 0 {
        (hw.swap_used_mb as f32 / hw.swap_total_mb as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let freq_str = hw
        .cpu_freq_mhz
        .map(|m| format!("{:.2} GHz", m as f64 / 1000.0))
        .unwrap_or_else(|| "—".to_string());

    let top_row = h_flex()
        .w_full()
        .flex_wrap()
        .gap_3()
        .child(
            v_flex()
                .w(px(340.))
                .flex_grow(1.0)
                .p_3p5()
                .gap_2()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(section_header(IconName::Cpu, s.hw_cpu_title, p))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(hw.cpu_model.clone()),
                )
                .child(kv_row("Threads", format!("{}", hw.cpu_threads), p))
                .child(kv_row("Clock", freq_str, p))
                .child(kv_row("Governor", hw.cpu_governor.clone(), p))
                .child(kv_row("Scheduler", hw.scheduler.clone(), p))
                .child(kv_row("Microcode", hw.microcode.clone(), p)),
        )
        .child(
            v_flex()
                .w(px(300.))
                .flex_grow(1.0)
                .p_3p5()
                .gap_3()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(section_header(IconName::Layers, s.hw_mem_title, p))
                .child(usage_bar_block(
                    "RAM",
                    format!(
                        "{:.1} / {:.1} GiB",
                        hw.mem_used_mb as f64 / 1024.0,
                        hw.mem_total_mb as f64 / 1024.0
                    ),
                    mem_pct,
                    if mem_pct >= 0.9 { p.fail } else if mem_pct >= 0.75 { p.warn } else { p.accent },
                    p,
                ))
                .child(usage_bar_block(
                    "Swap / zram",
                    if hw.swap_total_mb > 0 {
                        format!(
                            "{:.1} / {:.1} GiB",
                            hw.swap_used_mb as f64 / 1024.0,
                            hw.swap_total_mb as f64 / 1024.0
                        )
                    } else {
                        "Not configured".to_string()
                    },
                    swap_pct,
                    p.info,
                    p,
                )),
        );

    let gpus_card = v_flex()
        .w_full()
        .p_3p5()
        .gap_2()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(section_header(IconName::Gpu, s.hw_gpu_title, p))
        .children(hw.gpus.iter().map(|g| {
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .py_1()
                .border_t_1()
                .border_color(p.border)
                .child(div().text_xs().text_color(p.text).child(g.name.clone()))
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(p.surface_code)
                        .border_1()
                        .border_color(p.border)
                        .text_xs()
                        .text_color(p.accent)
                        .child(format!("driver: {}", g.driver)),
                )
        }));

    let mounts_card = v_flex()
        .w_full()
        .p_3p5()
        .gap_2p5()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(section_header(IconName::Layers, s.hw_storage_title, p))
        .children(hw.mounts.iter().map(|m| {
            let pct = (m.used_pct as f32 / 100.0).clamp(0.02, 1.0);
            let bar_color = if m.used_pct >= 90 {
                p.fail
            } else if m.used_pct >= 80 {
                p.warn
            } else {
                p.pass
            };
            usage_bar_block(
                format!("{} ({})", m.mount_point, m.fs_type),
                format!("{}% · {} free of {}", m.used_pct, m.avail, m.total),
                pct,
                bar_color,
                p,
            )
        }));

    let thermals_card = v_flex()
        .w_full()
        .p_3p5()
        .gap_2()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(section_header(IconName::Activity, s.hw_thermals_title, p))
        .children(hw.sensors.iter().map(|t| {
            let pct = (t.temp_c as f32 / 100.0).clamp(0.05, 1.0);
            let color = if t.temp_c >= 90.0 {
                p.fail
            } else if t.temp_c >= 75.0 {
                p.warn
            } else {
                p.pass
            };
            usage_bar_block(&t.label, format!("{:.1}°C", t.temp_c), pct, color, p)
        }));

    v_flex()
        .w_full()
        .gap_3()
        .child(top_row)
        .child(gpus_card)
        .child(mounts_card)
        .child(thermals_card)
}

fn section_header(icon: IconName, title: &str, p: crate::ui::theme::Palette) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_1p5()
        .child(Icon::new(icon).size(px(14.)).text_color(p.accent))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_dim)
                .child(title.to_string()),
        )
}

fn kv_row(key: &str, val: String, p: crate::ui::theme::Palette) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_xs().text_color(p.text_dim).child(key.to_string()))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(val),
        )
}

fn usage_bar_block(
    label: impl Into<String>,
    value: String,
    ratio: f32,
    color: Hsla,
    p: crate::ui::theme::Palette,
) -> impl IntoElement {
    let label_str: String = label.into();
    v_flex()
        .w_full()
        .gap_1()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_xs().text_color(p.text).child(label_str))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .child(value),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(5.))
                .rounded_full()
                .bg(p.surface_code)
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .child(div().h_full().w(relative(ratio)).rounded_full().bg(color)),
        )
}
