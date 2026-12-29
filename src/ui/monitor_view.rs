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
use crate::monitor::{MonitorSample, SensorKind};
use crate::ui::accordion::render_accordion;
use crate::ui::theme::{
    Theme, mono_font, section_label, status_led, temp_color, theme, usage_color,
};
use crate::ui::{MonitorSubTab, ProcessSort, SysvetView, sysinfo_view};

pub fn render_monitor(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let s = i18n::tr(view.settings.language);
    let is_live_or_procs =
        matches!(view.monitor_sub, MonitorSubTab::Live | MonitorSubTab::Processes);

    let sub_bar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .p_0p5()
                .rounded_sm()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .gap_0p5()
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
                    let btn = Button::new("mon-tab-procs").xsmall().label(s.mon_sub_procs);
                    let btn = if view.monitor_sub == MonitorSubTab::Processes {
                        btn.primary()
                    } else {
                        btn.ghost()
                    };
                    btn.on_click(cx.listener(|view, _, _, cx| {
                        view.monitor_sub = MonitorSubTab::Processes;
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
        .when(is_live_or_procs, |el| {
            el.child(
                h_flex()
                    .items_center()
                    .gap_1()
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
        MonitorSubTab::Processes => render_processes_tab(view, cx).into_any_element(),
    };

    v_flex().w_full().gap_3().child(sub_bar).child(body)
}

fn render_live_panel(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let Some(sample) = &view.monitor_sample else {
        return v_flex()
            .w_full()
            .py_10()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::Activity).size(px(18.)).text_color(t.accent))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(s.scanning),
            );
    };

    let cpu_color = usage_color(sample.cpu_total_pct, t);
    let mem_pct = sample.mem_pct();
    let mem_color = usage_color(mem_pct, t);
    let swap_pct = sample.swap_pct();
    let used_gib = sample.mem_used_kib as f64 / (1024.0 * 1024.0);
    let total_gib = sample.mem_total_kib as f64 / (1024.0 * 1024.0);
    let cached_gib = sample.mem_cached_kib as f64 / (1024.0 * 1024.0);
    let swap_used_gib = sample.swap_used_kib as f64 / (1024.0 * 1024.0);
    let swap_total_gib = sample.swap_total_kib as f64 / (1024.0 * 1024.0);

    // Unified 2-pane split vitals bar separated by 1px hairline
    let top_row = h_flex()
        .w_full()
        .flex_wrap()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(
            v_flex()
                .w(px(280.))
                .flex_grow(1.0)
                .p_3()
                .gap_2()
                .border_r_1()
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
                                .child(status_led(cpu_color))
                                .child(section_label(s.mon_cpu_title, t)),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(format!(
                                    "{} {:.2} · {:.2} · {:.2}",
                                    s.mon_load_lbl,
                                    sample.load_avg[0],
                                    sample.load_avg[1],
                                    sample.load_avg[2]
                                )),
                        ),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cpu_color)
                        .child(format!("{:.1}%", sample.cpu_total_pct)),
                )
                .child(sparkline_bars(&sample.cpu_history, cpu_color, t)),
        )
        .child(
            v_flex()
                .w(px(280.))
                .flex_grow(1.0)
                .p_3()
                .gap_2()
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
                                .child(status_led(mem_color))
                                .child(section_label(s.mon_mem_title, t)),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(format!("{} {cached_gib:.1} GiB", s.mon_cached_lbl)),
                        ),
                )
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(mem_color)
                                .child(format!("{mem_pct:.0}%")),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(format!("{used_gib:.1} / {total_gib:.1} GiB")),
                        ),
                )
                .child(sparkline_bars(&sample.mem_history, mem_color, t))
                .when(swap_total_gib > 0.0, |el| {
                    el.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_muted)
                                    .child(format!(
                                        "{} {swap_used_gib:.1}/{swap_total_gib:.1} GiB",
                                        s.mon_swap_lbl
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(3.))
                                    .rounded_sm()
                                    .bg(t.border_subtle)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((swap_pct / 100.0).clamp(0.01, 1.0)))
                                            .bg(t.accent),
                                    ),
                            ),
                    )
                }),
        );

    let mut accordions = v_flex().w_full().gap_2();

    // 1. Per-Core CPU Load
    if !sample.per_core_pct.is_empty() {
        let peak = sample
            .per_core_pct
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        let avg = sample.per_core_pct.iter().copied().sum::<f32>()
            / sample.per_core_pct.len().max(1) as f32;
        let cores_summary = format!(
            "{} threads · peak {peak:.0}% · avg {avg:.0}%",
            sample.per_core_pct.len()
        );
        let cores_open = view.expanded_sections.contains("mon_cores");
        let mono_cores = mono.clone();
        let cores_body = cores_open.then(|| {
            h_flex()
                .w_full()
                .flex_wrap()
                .gap_2()
                .children(sample.per_core_pct.iter().take(64).enumerate().map(|(idx, pct)| {
                    let c = usage_color(*pct, t);
                    h_flex()
                        .w(px(108.))
                        .flex_grow(1.0)
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .w(px(26.))
                                .font_family(mono_cores.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(format!("C{idx:02}")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(px(4.))
                                .rounded_sm()
                                .bg(t.border_subtle)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative((*pct / 100.0).clamp(0.03, 1.0)))
                                        .bg(c),
                                ),
                        )
                        .child(
                            div()
                                .w(px(30.))
                                .text_right()
                                .font_family(mono_cores.clone())
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(format!("{pct:.0}%")),
                        )
                }))
                .into_any_element()
        });
        accordions = accordions.child(render_accordion(
            "mon-acc-cores",
            IconName::Cpu,
            s.mon_sec_cores,
            cores_summary,
            Some((format!("{:.0}%", sample.cpu_total_pct), cpu_color)),
            cores_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("mon_cores", cx)),
            cores_body,
        ));
    }

    // 2. GPU Telemetry
    if !sample.gpus.is_empty() {
        let gpu_summary = sample
            .gpus
            .iter()
            .take(2)
            .map(|g| {
                let mut parts = vec![g.name.clone()];
                if let Some(u) = g.util_pct {
                    parts.push(format!("{u}%"));
                }
                if let Some(temp) = g.temp_c {
                    parts.push(format!("{temp:.0}°C"));
                }
                parts.join(" ")
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let gpu_badge = sample
            .gpus
            .iter()
            .filter_map(|g| g.temp_c)
            .reduce(f32::max)
            .map(|temp| (format!("{temp:.0}°C"), temp_color(temp, t)));
        let gpu_open = view.expanded_sections.contains("mon_gpu");
        let gpu_body = gpu_open.then(|| render_gpu_body(sample, t, mono.clone()));
        accordions = accordions.child(render_accordion(
            "mon-acc-gpu",
            IconName::Gpu,
            s.mon_sec_gpu,
            gpu_summary,
            gpu_badge,
            gpu_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("mon_gpu", cx)),
            gpu_body,
        ));
    }

    // 3. Temperatures & Fans
    let temp_cnt = sample
        .sensors
        .iter()
        .filter(|r| r.kind == SensorKind::Temp)
        .count();
    let fan_cnt = sample
        .sensors
        .iter()
        .filter(|r| r.kind == SensorKind::Fan)
        .count();
    let max_temp = sample
        .sensors
        .iter()
        .filter(|r| r.kind == SensorKind::Temp)
        .map(|r| r.value)
        .reduce(f32::max);
    let sensor_summary = if sample.sensors.is_empty() {
        s.mon_no_sensors.to_string()
    } else {
        format!("{temp_cnt} thermal · {fan_cnt} fan")
    };
    let sensor_badge = max_temp.map(|temp| (format!("{temp:.0}°C"), temp_color(temp, t)));
    let sensors_open = view.expanded_sections.contains("mon_sensors");
    let sensors_body =
        sensors_open.then(|| render_sensors_body(sample, s.mon_no_sensors, t, mono.clone()));
    accordions = accordions.child(render_accordion(
        "mon-acc-sensors",
        IconName::Thermometer,
        s.mon_sec_sensors,
        sensor_summary,
        sensor_badge,
        sensors_open,
        t,
        mono,
        cx.listener(|view, _, _, cx| view.toggle_section("mon_sensors", cx)),
        sensors_body,
    ));

    v_flex().w_full().gap_3().child(top_row).child(accordions)
}

fn render_gpu_body(sample: &MonitorSample, t: Theme, mono: SharedString) -> AnyElement {
    v_flex()
        .w_full()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(t.border_subtle)
        .children(sample.gpus.iter().map(|gpu| {
            h_flex()
                .w_full()
                .flex_wrap()
                .px_2p5()
                .py_2()
                .gap_3()
                .items_center()
                .justify_between()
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
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .when_some(gpu.util_pct, |el, u| {
                            el.child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.accent)
                                    .child(format!("LOAD {u}%")),
                            )
                        })
                        .when_some(
                            gpu.vram_used_mib.zip(gpu.vram_total_mib),
                            |el, (used, total)| {
                                el.child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .text_color(t.text_secondary)
                                        .child(format!("VRAM {used}/{total} MiB")),
                                )
                            },
                        )
                        .when_some(gpu.fan_rpm, |el, rpm| {
                            el.child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_secondary)
                                    .child(format!("{rpm} RPM")),
                            )
                        })
                        .when_some(gpu.temp_c, |el, temp| {
                            el.child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(temp_color(temp, t))
                                    .child(format!("{temp:.0}°C")),
                            )
                        }),
                )
        }))
        .into_any_element()
}

fn render_sensors_body(
    sample: &MonitorSample,
    empty_label: &'static str,
    t: Theme,
    mono: SharedString,
) -> AnyElement {
    if sample.sensors.is_empty() {
        return div()
            .text_size(px(11.))
            .text_color(t.text_muted)
            .child(empty_label)
            .into_any_element();
    }
    h_flex()
        .w_full()
        .flex_wrap()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(t.border_subtle)
        .children(sample.sensors.iter().map(|reading| {
            let (color, val_str) = match reading.kind {
                SensorKind::Temp => (
                    temp_color(reading.value, t),
                    format!("{:.1} {}", reading.value, reading.unit),
                ),
                SensorKind::Fan => (t.accent, format!("{:.0} {}", reading.value, reading.unit)),
            };
            h_flex()
                .w(px(190.))
                .flex_grow(1.0)
                .px_2p5()
                .py_1p5()
                .bg(t.bg_elevated)
                .border_r_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    v_flex()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(reading.label.clone()),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(10.))
                                .text_color(t.text_muted)
                                .child(reading.chip.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(status_led(color))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color)
                                .child(val_str),
                        ),
                )
        }))
        .into_any_element()
}

fn render_processes_tab(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let Some(sample) = &view.monitor_sample else {
        return v_flex()
            .w_full()
            .py_10()
            .items_center()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(s.scanning),
            );
    };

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
    procs.truncate(30);

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(s.mon_proc_click_hint),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .child(div().w(px(180.)).child(Input::new(&view.search_input).small()))
                .child(
                    h_flex()
                        .p_0p5()
                        .rounded_sm()
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border_subtle)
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
        );

    let self_pid = std::process::id();
    let table = v_flex()
        .w_full()
        .rounded_md()
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .overflow_hidden()
        .child(
            h_flex()
                .w_full()
                .h_7()
                .px_3()
                .bg(t.bg_elevated)
                .border_b_1()
                .border_color(t.border_subtle)
                .items_center()
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_muted)
                .child(div().w(px(64.)).child(s.mon_proc_pid))
                .child(div().flex_1().min_w_0().child(s.mon_proc_name))
                .child(div().w(px(64.)).text_right().child(s.mon_proc_cpu))
                .child(div().w(px(84.)).text_right().child(s.mon_proc_mem))
                .child(div().w(px(22.))),
        )
        .children(procs.into_iter().map(|pr| {
            let pid = pr.pid;
            let expanded = view.expanded_process_pid == Some(pid);
            v_flex()
                .w_full()
                .border_b_1()
                .border_color(t.border_subtle)
                .child(
                    h_flex()
                        .id(SharedString::from(format!("proc-row-{pid}")))
                        .w_full()
                        .h_7()
                        .px_3()
                        .cursor_pointer()
                        .items_center()
                        .gap_2()
                        .bg(if expanded {
                            t.bg_selected
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .when(!expanded, |el| el.hover(move |st| st.bg(t.bg_hover)))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if view.expanded_process_pid == Some(pid) {
                                view.expanded_process_pid = None;
                            } else {
                                view.expanded_process_pid = Some(pid);
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(64.))
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(format!("{pid}")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(pr.name.clone()),
                        )
                        .child(
                            div()
                                .w(px(64.))
                                .text_right()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if pr.cpu_pct >= 25.0 {
                                    t.warning
                                } else {
                                    t.text_secondary
                                })
                                .child(format!("{:.1}%", pr.cpu_pct)),
                        )
                        .child(
                            div()
                                .w(px(84.))
                                .text_right()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(format!("{:.0} MiB", pr.mem_mib)),
                        )
                        .child(
                            div().w(px(22.)).flex().justify_end().child(
                                Icon::new(if expanded {
                                    IconName::ChevronUp
                                } else {
                                    IconName::ChevronDown
                                })
                                .size(px(12.))
                                .text_color(t.text_muted),
                            ),
                        ),
                )
                .when(expanded, |el| {
                    el.child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .px_3()
                            .py_2()
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .bg(t.bg_elevated)
                            .border_t_1()
                            .border_color(t.border_subtle)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_secondary)
                                    .child(if pr.cmdline.is_empty() {
                                        pr.name.clone()
                                    } else {
                                        pr.cmdline.clone()
                                    }),
                            )
                            .when(pid > 1 && pid != self_pid, |el2| {
                                el2.child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "proc-term-{pid}"
                                            )))
                                            .xsmall()
                                            .ghost()
                                            .label(s.mon_proc_terminate)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                view.send_process_signal(pid, false, window, cx);
                                            })),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!(
                                                "proc-kill-{pid}"
                                            )))
                                            .xsmall()
                                            .danger()
                                            .label(s.mon_proc_kill)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                view.send_process_signal(pid, true, window, cx);
                                            })),
                                        ),
                                )
                            }),
                    )
                })
        }));

    v_flex().w_full().gap_2().child(toolbar).child(table)
}

fn sparkline_bars(history: &[f32], color: Hsla, t: Theme) -> impl IntoElement {
    let slots = 30usize;
    let pad = slots.saturating_sub(history.len());
    h_flex()
        .w_full()
        .h(px(40.))
        .p_1()
        .gap(px(2.))
        .items_end()
        .rounded_sm()
        .bg(t.bg_base)
        .border_1()
        .border_color(t.border_subtle)
        .children((0..pad).map(|_| div().flex_1().h(px(2.)).bg(t.border_subtle)))
        .children(history.iter().copied().rev().take(slots).rev().map(|val| {
            let ratio = (val / 100.0).clamp(0.05, 1.0);
            div().flex_1().h(relative(ratio)).bg(color.opacity(0.85))
        }))
}
