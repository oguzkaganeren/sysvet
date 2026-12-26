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
use crate::ui::theme::{palette, score_color, temp_color, usage_color};
use crate::ui::{ActiveTab, DiagnosticsSubTab, MonitorSubTab, ServicesSubTab, StorageSubTab, SysvetView};

pub fn render_overview(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let (fail, warn, _pass) = view.active_severity_counts();
    let score = view
        .report
        .as_ref()
        .map(|r| r.health_score(&view.settings.ignored_checks))
        .unwrap_or(100);
    let sc_color = score_color(score, p);

    let (cpu_pct, cpu_temp, mem_pct, mem_sub) = match &view.monitor_sample {
        Some(m) => {
            let used_gib = m.mem_used_kib as f64 / (1024.0 * 1024.0);
            let total_gib = m.mem_total_kib as f64 / (1024.0 * 1024.0);
            (
                m.cpu_total_pct,
                m.primary_temp_c(),
                m.mem_pct(),
                format!("{used_gib:.1} / {total_gib:.1} GiB"),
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

    let kpi_strip = h_flex()
        .w_full()
        .flex_wrap()
        .gap_2p5()
        .child(
            v_flex()
                .id("ov-kpi-score")
                .w(px(175.))
                .flex_grow(1.0)
                .cursor_pointer()
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Diagnostics;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_dim)
                        .child(if fail > 0 {
                            s.status_issues
                        } else if warn > 0 {
                            s.status_attention
                        } else {
                            s.status_healthy
                        }),
                )
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_1()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(sc_color)
                                .child(format!("{score}")),
                        )
                        .child(div().text_xs().text_color(p.text_dim).child("/ 100")),
                )
                .child(bar_track(score as f32 / 100.0, sc_color, p)),
        )
        .child(
            v_flex()
                .id("ov-kpi-cpu")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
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
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_dim)
                                .child(s.ov_live_cpu),
                        )
                        .when_some(cpu_temp, |el, t| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(temp_color(t, p))
                                    .child(format!("{t:.0}°C")),
                            )
                        }),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(format!("{cpu_pct:.0}%")),
                )
                .child(bar_track(cpu_pct / 100.0, usage_color(cpu_pct, p), p)),
        )
        .child(
            v_flex()
                .id("ov-kpi-ram")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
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
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_dim)
                                .child(s.ov_live_ram),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(mem_sub)),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(format!("{mem_pct:.0}%")),
                )
                .child(bar_track(mem_pct / 100.0, usage_color(mem_pct, p), p)),
        )
        .child(
            v_flex()
                .id("ov-kpi-reclaim")
                .w(px(150.))
                .flex_grow(1.0)
                .cursor_pointer()
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.active_tab = ActiveTab::Cleaner;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_dim)
                        .child(s.ov_reclaimable),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if reclaim_mb >= 1024 {
                            p.warn
                        } else {
                            p.accent
                        })
                        .child(format_mb(reclaim_mb)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(format!(
                            "{orphan_count} {} · {pacnew_count} {}",
                            s.ov_orphans_lbl, s.ov_pacnew_lbl
                        )),
                ),
        );

    let action_row = h_flex()
        .w_full()
        .flex_wrap()
        .gap_2p5()
        .child(quick_action_card(
            "ov-act-cleaner",
            IconName::BroomSparkles,
            s.ov_cleaner_card,
            format!(
                "{} {}  ·  {} {}  ·  {} {}",
                format_mb(reclaim_mb),
                s.ov_reclaimable.to_lowercase(),
                orphan_count,
                s.ov_orphans_lbl,
                pacnew_count,
                s.ov_pacnew_lbl
            ),
            s.ov_cleaner_action,
            if reclaim_mb >= 1024 { p.warn } else { p.accent },
            p,
            cx.listener(|view, _, _, cx| {
                view.active_tab = ActiveTab::Cleaner;
                cx.notify();
            }),
        ))
        .child(quick_action_card(
            "ov-act-services",
            IconName::Server,
            s.ov_services_card,
            format!(
                "{failed_services} {}  ·  {enabled_startup} {}",
                s.ov_failed_lbl, s.ov_startup_lbl
            ),
            s.ov_services_action,
            if failed_services > 0 { p.fail } else { p.pass },
            p,
            cx.listener(move |view, _, _, cx| {
                view.active_tab = ActiveTab::Services;
                view.services_sub = ServicesSubTab::Units;
                cx.notify();
            }),
        ))
        .child(quick_action_card(
            "ov-act-storage",
            IconName::HardDrive,
            s.ov_storage_card,
            format!(
                "{highest_mount}% max used  ·  {}",
                if has_snapshot_tool {
                    s.ov_snapshots_ok
                } else {
                    s.ov_snapshots_none
                }
            ),
            s.ov_storage_action,
            if highest_mount >= 85 { p.warn } else { p.pass },
            p,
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

    let mut content = v_flex().w_full().gap_4().child(kpi_strip).child(action_row);

    if attention.is_empty() {
        content = content.child(
            h_flex()
                .w_full()
                .p_3p5()
                .gap_3()
                .items_center()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(IconName::Check).size(px(18.)).text_color(p.pass))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(s.all_clear_title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(s.all_clear_desc),
                        ),
                ),
        );
    } else {
        let total_attention = attention.len();
        let preview_cap = 5usize;
        let mut issues_col = v_flex().w_full().gap_2().child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_dim)
                        .child(format!("{} ({total_attention})", s.section_attention)),
                )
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
        );
        for (idx, check) in attention.into_iter().take(preview_cap).enumerate() {
            issues_col = issues_col.child(render_check_card(view, idx, check, cx));
        }
        content = content.child(issues_col);
    }

    content
}

fn bar_track(ratio: f32, color: Hsla, p: crate::ui::theme::Palette) -> impl IntoElement {
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(p.border)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(ratio.clamp(0.02, 1.0)))
                .rounded_full()
                .bg(color),
        )
}

#[allow(clippy::too_many_arguments)]
fn quick_action_card(
    id: impl Into<ElementId>,
    icon: IconName,
    title: &'static str,
    subtitle: String,
    action_label: &'static str,
    accent: Hsla,
    p: crate::ui::theme::Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    v_flex()
        .id(id)
        .w(px(210.))
        .flex_grow(1.0)
        .cursor_pointer()
        .p_3p5()
        .gap_2()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .on_click(on_click)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(icon).size(px(15.)).text_color(accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(title),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.accent)
                                .child(action_label),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size(px(12.))
                                .text_color(p.accent),
                        ),
                ),
        )
        .child(div().text_xs().text_color(p.text_muted).child(subtitle))
}
