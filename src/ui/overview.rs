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

use crate::cleaner::format_mb;
use crate::i18n;
use crate::model::{CheckResult, Severity};
use crate::ui::cards::render_check_card;
use crate::ui::theme::{
    Theme, mono_font, score_color, section_label, status_led, temp_color, theme, usage_color,
};
use crate::ui::{
    ActiveTab, DiagnosticsSubTab, MonitorSubTab, ServicesSubTab, StorageSubTab, SysvetView,
};

pub fn render_overview(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let (fail, warn, _pass) = view.active_severity_counts();
    let score = view
        .report
        .as_ref()
        .map(|r| r.health_score(&view.settings.ignored_checks))
        .unwrap_or(100);
    let sc_color = score_color(score, t);

    let (cpu_pct, cpu_temp, mem_pct, mem_sub) = match &view.monitor_sample {
        Some(m) => {
            let used_gib = m.mem_used_kib as f64 / (1024.0 * 1024.0);
            let total_gib = m.mem_total_kib as f64 / (1024.0 * 1024.0);
            (
                m.cpu_total_pct,
                m.primary_temp_c(),
                m.mem_pct(),
                format!("{used_gib:.1}/{total_gib:.1} GiB"),
            )
        }
        None => (0.0, None, 0.0, "—".to_string()),
    };

    let reclaim_mb = view
        .cleaner
        .as_ref()
        .map(|c| c.total_reclaimable_mb)
        .unwrap_or(0);
    let orphan_count = view.cleaner.as_ref().map(|c| c.orphans.len()).unwrap_or(0);
    let pacnew_count = view
        .cleaner
        .as_ref()
        .map(|c| c.pacnew_files.len())
        .unwrap_or(0);

    let failed_services = view
        .services_list
        .iter()
        .filter(|u| u.is_failed())
        .count();
    let enabled_startup = view.startup_apps.iter().filter(|a| a.enabled).count();

    let highest_mount = view
        .sysinfo
        .as_ref()
        .and_then(|si| {
            si.storage
                .mounts
                .iter()
                .filter(|m| m.total_bytes > 0)
                .map(|m| (m.used_bytes as f32 / m.total_bytes as f32 * 100.0) as u32)
                .max()
        })
        .unwrap_or(0);
    let has_snapshot_tool = view.report.as_ref().is_some_and(|r| {
        r.checks
            .iter()
            .any(|c| c.id == "storage.snapshots" && c.severity == Severity::Pass)
    });

    // Unified 4-cell hairline telemetry strip (no floating card soup)
    let telemetry_strip = h_flex()
        .w_full()
        .flex_wrap()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(
            v_flex()
                .id("ov-kpi-score")
                .w(px(160.))
                .flex_grow(1.0)
                .cursor_pointer()
                .px_3()
                .py_2p5()
                .gap_1()
                .border_r_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .hover(move |st| st.bg(t.bg_hover))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Diagnostics;
                    cx.notify();
                }))
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(section_label(
                            if fail > 0 {
                                s.status_issues
                            } else if warn > 0 {
                                s.status_attention
                            } else {
                                s.status_healthy
                            },
                            t,
                        ))
                        .child(status_led(sc_color)),
                )
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_1()
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(sc_color)
                                .child(format!("{score}")),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child("/100"),
                        ),
                )
                .child(bar_track(score as f32 / 100.0, sc_color, t)),
        )
        .child(
            v_flex()
                .id("ov-kpi-cpu")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .px_3()
                .py_2p5()
                .gap_1()
                .border_r_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .hover(move |st| st.bg(t.bg_hover))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Monitor;
                    view.monitor_sub = MonitorSubTab::Live;
                    cx.notify();
                }))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(section_label(s.ov_live_cpu, t))
                        .when_some(cpu_temp, |el, temp| {
                            el.child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(temp_color(temp, t))
                                    .child(format!("{temp:.0}°C")),
                            )
                        }),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("{cpu_pct:.0}%")),
                )
                .child(bar_track(cpu_pct / 100.0, usage_color(cpu_pct, t), t)),
        )
        .child(
            v_flex()
                .id("ov-kpi-ram")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .px_3()
                .py_2p5()
                .gap_1()
                .border_r_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .hover(move |st| st.bg(t.bg_hover))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Monitor;
                    view.monitor_sub = MonitorSubTab::Live;
                    cx.notify();
                }))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(section_label(s.ov_live_ram, t))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(mem_sub),
                        ),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format!("{mem_pct:.0}%")),
                )
                .child(bar_track(mem_pct / 100.0, usage_color(mem_pct, t), t)),
        )
        .child(
            v_flex()
                .id("ov-kpi-reclaim")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .px_3()
                .py_2p5()
                .gap_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .hover(move |st| st.bg(t.bg_hover))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Cleaner;
                    cx.notify();
                }))
                .child(section_label(s.ov_reclaimable, t))
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if reclaim_mb >= 1024 {
                            t.warning
                        } else {
                            t.accent
                        })
                        .child(format_mb(reclaim_mb)),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(t.text_muted)
                        .child(format!(
                            "{orphan_count} {} · {pacnew_count} {}",
                            s.ov_orphans_lbl, s.ov_pacnew_lbl
                        )),
                ),
        );

    // Unified 3-cell hairline quick-modules strip
    let module_strip = h_flex()
        .w_full()
        .flex_wrap()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .child(module_cell(
            "ov-act-cleaner",
            IconName::BroomSparkles,
            s.ov_cleaner_card,
            format!(
                "{} · {orphan_count} {} · {pacnew_count} {}",
                format_mb(reclaim_mb),
                s.ov_orphans_lbl,
                s.ov_pacnew_lbl
            ),
            s.ov_cleaner_action,
            if reclaim_mb >= 1024 {
                t.warning
            } else {
                t.accent
            },
            true,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.active_tab = ActiveTab::Cleaner;
                cx.notify();
            }),
        ))
        .child(module_cell(
            "ov-act-services",
            IconName::Server,
            s.ov_services_card,
            format!(
                "{failed_services} {} · {enabled_startup} {}",
                s.ov_failed_lbl, s.ov_startup_lbl
            ),
            s.ov_services_action,
            if failed_services > 0 {
                t.danger
            } else {
                t.success
            },
            true,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| {
                view.active_tab = ActiveTab::Services;
                view.services_sub = ServicesSubTab::Units;
                cx.notify();
            }),
        ))
        .child(module_cell(
            "ov-act-storage",
            IconName::HardDrive,
            s.ov_storage_card,
            format!(
                "{highest_mount}% max · {}",
                if has_snapshot_tool {
                    s.ov_snapshots_ok
                } else {
                    s.ov_snapshots_none
                }
            ),
            s.ov_storage_action,
            if highest_mount >= 85 {
                t.warning
            } else {
                t.success
            },
            false,
            t,
            mono,
            cx.listener(|view, _, _, cx| {
                view.active_tab = ActiveTab::Storage;
                view.storage_sub = StorageSubTab::Analyzer;
                cx.notify();
            }),
        ));

    let attention: Vec<&CheckResult> = view
        .report
        .as_ref()
        .map(|r| {
            r.checks
                .iter()
                .filter(|c| c.severity >= Severity::Warn && !view.settings.is_ignored(&c.id))
                .collect()
        })
        .unwrap_or_default();

    let mut content = v_flex()
        .w_full()
        .gap_3()
        .child(telemetry_strip)
        .child(module_strip);

    if attention.is_empty() {
        content = content.child(
            h_flex()
                .w_full()
                .px_3()
                .py_2p5()
                .gap_2p5()
                .items_center()
                .rounded_md()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .child(status_led(t.success))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(s.all_clear_title),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(t.text_muted)
                        .child(s.all_clear_desc),
                ),
        );
    } else {
        let total_attention = attention.len();
        let preview_cap = 5usize;
        let mut list_box = v_flex()
            .w_full()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for (idx, check) in attention.into_iter().take(preview_cap).enumerate() {
            list_box = list_box.child(render_check_card(view, idx, check, cx));
        }

        content = content.child(
            v_flex()
                .w_full()
                .gap_1p5()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(section_label(
                            format!("{} ({total_attention})", s.section_attention),
                            t,
                        ))
                        .when(total_attention > preview_cap, |el| {
                            el.child(
                                Button::new("ov-view-all-diag")
                                    .xsmall()
                                    .ghost()
                                    .label(format!("{} ({total_attention}) →", s.view_all_diag))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.active_tab = ActiveTab::Diagnostics;
                                        view.diagnostics_sub = DiagnosticsSubTab::Checks;
                                        view.filter = crate::ui::SeverityFilter::ProblemsOnly;
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                .child(list_box),
        );
    }

    content
}

fn bar_track(ratio: f32, color: Hsla, t: Theme) -> impl IntoElement {
    div()
        .w_full()
        .h(px(3.))
        .rounded_sm()
        .bg(t.border_subtle)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(ratio.clamp(0.02, 1.0)))
                .bg(color),
        )
}

#[allow(clippy::too_many_arguments)]
fn module_cell(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    subtitle: String,
    action_label: &'static str,
    led_color: Hsla,
    border_right: bool,
    t: Theme,
    mono: SharedString,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    v_flex()
        .id(id)
        .w(px(200.))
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
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(status_led(led_color))
                        .child(Icon::new(icon).size(px(13.)).text_color(t.text_secondary))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(title),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.accent)
                                .child(action_label),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size(px(11.))
                                .text_color(t.accent),
                        ),
                ),
        )
        .child(
            div()
                .font_family(mono)
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(subtitle),
        )
}
