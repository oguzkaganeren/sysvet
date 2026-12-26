use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::monitor::SensorKind;
use crate::ui::theme::{palette, temp_color, usage_color};
use crate::ui::{MonitorSubTab, ProcessSort, SysvetView, sysinfo_view};

pub fn render_monitor(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let sub_bar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .p_0p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .gap_1()
                .child({
                    let btn = Button::new("mon-tab-live").xsmall().label(s.mon_sub_live);
                    let btn = if view.monitor_sub == MonitorSubTab::Live {
                        btn.primary()
                    } else {
                        btn.ghost()
                    };
                    btn.on_click(cx.listener(|view, _, _, cx| {
                        view.monitor_sub = MonitorSubTab::Live;
                        cx.notify();
                    }))
                })
                .child({
                    let btn = Button::new("mon-tab-specs").xsmall().label(s.mon_sub_specs);
                    let btn = if view.monitor_sub == MonitorSubTab::Specs {
                        btn.primary()
                    } else {
                        btn.ghost()
                    };
                    btn.on_click(cx.listener(|view, _, _, cx| {
                        view.monitor_sub = MonitorSubTab::Specs;
                        cx.notify();
                    }))
                }),
        )
        .when(view.monitor_sub == MonitorSubTab::Live, |el| {
            el.child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Button::new("mon-toggle-pause")
                            .xsmall()
                            .ghost()
                            .icon(if view.monitor_paused {
                                IconName::Play
                            } else {
                                IconName::Pause
                            })
                            .label(if view.monitor_paused {
                                s.mon_resume
                            } else {
                                s.mon_pause
                            })
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.monitor_paused = !view.monitor_paused;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("mon-refresh")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label(s.refresh)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.poll_monitor_once(cx);
                            })),
                    ),
            )
        });

    let body = match view.monitor_sub {
        MonitorSubTab::Specs => sysinfo_view::render_sysinfo(view, cx).into_any_element(),
        MonitorSubTab::Live => render_live_panel(view, cx).into_any_element(),
    };

    v_flex().w_full().gap_3().child(sub_bar).child(body)
}

fn render_live_panel(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let Some(sample) = &view.monitor_sample else {
        return v_flex()
            .w_full()
            .py_12()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::Activity).size(px(22.)).text_color(p.accent))
            .child(div().text_sm().text_color(p.text_muted).child(s.scanning));
    };

    let cpu_color = usage_color(sample.cpu_total_pct, p);
    let mem_pct = sample.mem_pct();
    let mem_color = usage_color(mem_pct, p);
    let swap_pct = sample.swap_pct();
    let used_gib = sample.mem_used_kib as f64 / (1024.0 * 1024.0);
    let total_gib = sample.mem_total_kib as f64 / (1024.0 * 1024.0);
    let cached_gib = sample.mem_cached_kib as f64 / (1024.0 * 1024.0);
    let swap_used_gib = sample.swap_used_kib as f64 / (1024.0 * 1024.0);
    let swap_total_gib = sample.swap_total_kib as f64 / (1024.0 * 1024.0);

    // Top row: CPU + Memory cards with 30-bar sparklines
    let top_row = h_flex()
        .w_full()
        .flex_wrap()
        .gap_2p5()
        .child(
            v_flex()
                .w(px(300.))
                .flex_grow(1.0)
                .p_3p5()
                .gap_2p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(Icon::new(IconName::Cpu).size(px(14.)).text_color(cpu_color))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(s.mon_cpu_title),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!(
                                    "{}: {:.2} · {:.2} · {:.2}",
                                    s.mon_load_lbl,
                                    sample.load_avg[0],
                                    sample.load_avg[1],
                                    sample.load_avg[2]
                                )),
                        ),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(cpu_color)
                        .child(format!("{:.1}%", sample.cpu_total_pct)),
                )
                .child(sparkline_bars(&sample.cpu_history, cpu_color, p))
                .when(!sample.per_core_pct.is_empty(), |el| {
                    el.child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .gap_1()
                            .children(sample.per_core_pct.iter().take(32).enumerate().map(
                                |(idx, pct)| {
                                    let c = usage_color(*pct, p);
                                    h_flex()
                                        .w(px(58.))
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .w(px(18.))
                                                .text_xs()
                                                .text_color(p.text_dim)
                                                .child(format!("C{idx}")),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .h(px(4.))
                                                .rounded_full()
                                                .bg(p.border)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative((*pct / 100.0).clamp(0.03, 1.0)))
                                                        .rounded_full()
                                                        .bg(c),
                                                ),
                                        )
                                },
                            )),
                    )
                }),
        )
        .child(
            v_flex()
                .w(px(300.))
                .flex_grow(1.0)
                .p_3p5()
                .gap_2p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Icon::new(IconName::MemoryStick)
                                        .size(px(14.))
                                        .text_color(mem_color),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(s.mon_mem_title),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("{}: {cached_gib:.1} GiB", s.mon_cached_lbl)),
                        ),
                )
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(mem_color)
                                .child(format!("{mem_pct:.0}%")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("{used_gib:.1} / {total_gib:.1} GiB")),
                        ),
                )
                .child(sparkline_bars(&sample.mem_history, mem_color, p))
                .when(swap_total_gib > 0.0, |el| {
                    el.child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_dim)
                                            .child(s.mon_swap_lbl),
                                    )
                                    .child(
                                        div().text_xs().text_color(p.text_muted).child(format!(
                                            "{swap_used_gib:.1} / {swap_total_gib:.1} GiB ({swap_pct:.0}%)"
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(5.))
                                    .rounded_full()
                                    .bg(p.border)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((swap_pct / 100.0).clamp(0.01, 1.0)))
                                            .rounded_full()
                                            .bg(p.info),
                                    ),
                            ),
                    )
                }),
        );

    let mut page = v_flex().w_full().gap_3().child(top_row);

    // GPU telemetry cards
    if !sample.gpus.is_empty() {
        page = page.child(
            v_flex()
                .w_full()
                .p_3p5()
                .gap_2()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_dim)
                        .child(s.mon_gpus_title),
                )
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .gap_2()
                        .children(sample.gpus.iter().map(|gpu| {
                            v_flex()
                                .w(px(220.))
                                .flex_grow(1.0)
                                .p_2p5()
                                .gap_1()
                                .rounded_md()
                                .bg(p.surface_code)
                                .border_1()
                                .border_color(p.border)
                                .child(
                                    h_flex()
                                        .w_full()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child(gpu.name.clone()),
                                        )
                                        .when_some(gpu.temp_c, |el, t| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(temp_color(t, p))
                                                    .child(format!("{t:.0}°C")),
                                            )
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .gap_2()
                                        .when_some(gpu.util_pct, |el, u| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.accent)
                                                    .child(format!("Load: {u}%")),
                                            )
                                        })
                                        .when_some(
                                            gpu.vram_used_mib.zip(gpu.vram_total_mib),
                                            |el, (used, total)| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(p.text_muted)
                                                        .child(format!(
                                                            "VRAM: {used} / {total} MiB"
                                                        )),
                                                )
                                            },
                                        )
                                        .when_some(gpu.fan_rpm, |el, rpm| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(format!("Fan: {rpm} RPM")),
                                            )
                                        }),
                                )
                        })),
                ),
        );
    }

    // Sensors grid
    page = page.child(
        v_flex()
            .w_full()
            .p_3p5()
            .gap_2()
            .rounded_lg()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_dim)
                    .child(s.mon_sensors_title),
            )
            .child(if sample.sensors.is_empty() {
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(s.mon_no_sensors)
                    .into_any_element()
            } else {
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_2()
                    .children(sample.sensors.iter().map(|reading| {
                        let (icon, color, val_str) = match reading.kind {
                            SensorKind::Temp => (
                                IconName::Thermometer,
                                temp_color(reading.value, p),
                                format!("{:.1} {}", reading.value, reading.unit),
                            ),
                            SensorKind::Fan => (
                                IconName::Fan,
                                p.info,
                                format!("{:.0} {}", reading.value, reading.unit),
                            ),
                        };
                        h_flex()
                            .w(px(172.))
                            .flex_grow(1.0)
                            .px_2p5()
                            .py_2()
                            .rounded_md()
                            .bg(p.surface_code)
                            .border_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(reading.label.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_dim)
                                            .child(reading.chip.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(Icon::new(icon).size(px(12.)).text_color(color))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(color)
                                            .child(val_str),
                                    ),
                            )
                    }))
                    .into_any_element()
            }),
    );

    // Top processes card
    let proc_query = view.search_query.trim().to_lowercase();
    let mut procs: Vec<_> = sample
        .processes
        .iter()
        .filter(|pr| {
            if proc_query.is_empty() {
                return true;
            }
            pr.name.to_lowercase().contains(&proc_query)
                || pr.cmdline.to_lowercase().contains(&proc_query)
                || pr.pid.to_string().contains(&proc_query)
        })
        .collect();
    match view.process_sort {
        ProcessSort::Cpu => procs.sort_by(|a, b| {
            b.cpu_pct
                .partial_cmp(&a.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        ProcessSort::Memory => procs.sort_by(|a, b| {
            b.mem_mib
                .partial_cmp(&a.mem_mib)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
    }
    procs.truncate(25);

    let proc_card = v_flex()
        .w_full()
        .p_3p5()
        .gap_2()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_dim)
                        .child(s.mon_procs_title),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(div().w(px(160.)).child(Input::new(&view.search_input).small()))
                        .child(
                            h_flex()
                                .p_0p5()
                                .rounded_md()
                                .bg(p.surface_code)
                                .border_1()
                                .border_color(p.border)
                                .gap_0p5()
                                .child({
                                    let b = Button::new("proc-sort-cpu").xsmall().label(s.mon_sort_cpu);
                                    let b = if view.process_sort == ProcessSort::Cpu {
                                        b.primary()
                                    } else {
                                        b.ghost()
                                    };
                                    b.on_click(cx.listener(|view, _, _, cx| {
                                        view.process_sort = ProcessSort::Cpu;
                                        cx.notify();
                                    }))
                                })
                                .child({
                                    let b = Button::new("proc-sort-mem").xsmall().label(s.mon_sort_mem);
                                    let b = if view.process_sort == ProcessSort::Memory {
                                        b.primary()
                                    } else {
                                        b.ghost()
                                    };
                                    b.on_click(cx.listener(|view, _, _, cx| {
                                        view.process_sort = ProcessSort::Memory;
                                        cx.notify();
                                    }))
                                }),
                        ),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(p.border)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_dim)
                .child(div().w(px(58.)).child(s.mon_proc_pid))
                .child(div().flex_1().min_w_0().child(s.mon_proc_name))
                .child(div().w(px(64.)).child(s.mon_proc_cpu))
                .child(div().w(px(76.)).child(s.mon_proc_mem))
                .child(div().w(px(110.)).child("")),
        )
        .children(procs.into_iter().map(|pr| {
            let pid = pr.pid;
            let name = pr.name.clone();
            let self_pid = std::process::id();
            h_flex()
                .w_full()
                .px_2()
                .py_1p5()
                .rounded_sm()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(p.border.opacity(0.45))
                .child(div().w(px(58.)).text_xs().text_color(p.text_dim).child(format!("{pid}")))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(name),
                        )
                        .when(!pr.cmdline.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_dim)
                                    .child(pr.cmdline.clone()),
                            )
                        }),
                )
                .child(
                    div()
                        .w(px(64.))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if pr.cpu_pct >= 25.0 {
                            p.warn
                        } else {
                            p.text_muted
                        })
                        .child(format!("{:.1}%", pr.cpu_pct)),
                )
                .child(
                    div()
                        .w(px(76.))
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!("{:.0} MiB", pr.mem_mib)),
                )
                .child(
                    h_flex()
                        .w(px(110.))
                        .justify_end()
                        .gap_1()
                        .when(pid > 1 && pid != self_pid, |el| {
                            el.child(
                                Button::new(SharedString::from(format!("proc-term-{pid}")))
                                    .xsmall()
                                    .ghost()
                                    .label(s.mon_proc_terminate)
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.send_process_signal(pid, false, window, cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("proc-kill-{pid}")))
                                    .xsmall()
                                    .danger()
                                    .label(s.mon_proc_kill)
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.send_process_signal(pid, true, window, cx);
                                    })),
                            )
                        }),
                )
        }));

    page.child(proc_card)
}

fn sparkline_bars(
    history: &[f32],
    color: Hsla,
    p: crate::ui::theme::Palette,
) -> impl IntoElement {
    let slots = 30usize;
    let pad = slots.saturating_sub(history.len());
    h_flex()
        .w_full()
        .h(px(46.))
        .p_1()
        .gap(px(2.))
        .items_end()
        .rounded_md()
        .bg(p.surface_code)
        .border_1()
        .border_color(p.border)
        .children((0..pad).map(|_| {
            div()
                .flex_1()
                .h(px(2.))
                .rounded_sm()
                .bg(p.border.opacity(0.6))
        }))
        .children(history.iter().copied().rev().take(slots).rev().map(|val| {
            let ratio = (val / 100.0).clamp(0.05, 1.0);
            div()
                .flex_1()
                .h(relative(ratio))
                .rounded_sm()
                .bg(color.opacity(0.85))
        }))
}
