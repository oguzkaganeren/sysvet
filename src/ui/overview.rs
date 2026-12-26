use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    *,
};

use crate::i18n;
use crate::maintenance::format_mb;
use crate::model::Category;
use crate::ui::theme::{category_icon, palette, score_color};
use crate::ui::{ActiveTab, SysvetView};

pub fn render_overview(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let (fail, warn, _pass) = view.active_severity_counts();
    let total_issues = fail + warn;
    let score = view
        .report
        .as_ref()
        .map(|r| r.health_score(&view.settings.ignored_checks))
        .unwrap_or(100);
    let reclaimable_mb = view
        .maintenance
        .as_ref()
        .map(|m| m.total_reclaimable_mb)
        .unwrap_or(0);

    let headline = if total_issues > 0 && reclaimable_mb > 0 {
        format!(
            "{total_issues} issue(s) ({}) found",
            format_mb(reclaimable_mb)
        )
    } else if total_issues > 0 {
        format!("{total_issues} item(s) need attention")
    } else if reclaimable_mb > 0 {
        format!("System Healthy ({} reclaimable)", format_mb(reclaimable_mb))
    } else {
        s.status_healthy.to_string()
    };

    let headline_color = if fail > 0 {
        p.fail
    } else if warn > 0 || reclaimable_mb > 0 {
        p.accent
    } else {
        p.pass
    };

    let subtitle = if total_issues > 0 {
        s.review_subtitle
    } else {
        s.healthy_subtitle
    };

    let gauge_color = score_color(score, p);

    // Top Hero Row (WinOptimizer style: Left emblem + headline + primary button | Right circular health gauge)
    let hero = h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .px_2()
        .py_3()
        .child(
            h_flex()
                .items_center()
                .gap_4()
                .child(
                    // Left monitor / shield icon emblem
                    div()
                        .size(px(64.))
                        .rounded_xl()
                        .bg(p.surface)
                        .border_2()
                        .border_color(headline_color.opacity(0.65))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            Icon::new(if fail > 0 {
                                IconName::CircleX
                            } else if warn > 0 {
                                IconName::Activity
                            } else {
                                IconName::Check
                            })
                            .size(px(30.))
                            .text_color(headline_color),
                        ),
                )
                .child(
                    v_flex()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(headline_color)
                                .child(headline),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(subtitle))
                        .child(
                            h_flex()
                                .pt_1()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("hero-clean-btn")
                                        .small()
                                        .primary()
                                        .label(if reclaimable_mb > 0 {
                                            s.clean_now
                                        } else {
                                            s.rescan
                                        })
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            if reclaimable_mb > 0 {
                                                view.active_tab = ActiveTab::Maintenance;
                                                cx.notify();
                                            } else {
                                                view.trigger_scan(cx);
                                            }
                                        })),
                                )
                                .child(
                                    Button::new("hero-rescan-btn")
                                        .small()
                                        .ghost()
                                        .icon(IconName::RefreshCw)
                                        .disabled(view.scanning)
                                        .label(if view.scanning { s.scanning } else { s.rescan })
                                        .on_click(cx.listener(|view, _, _, cx| {
                                            view.trigger_scan(cx);
                                        })),
                                )
                                .child(
                                    Button::new("hero-copy-report-btn")
                                        .small()
                                        .ghost()
                                        .icon(IconName::Copy)
                                        .disabled(view.report.is_none())
                                        .label(s.copy_report)
                                        .on_click(cx.listener(|view, _, window, cx| {
                                            view.copy_markdown_report(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
        .child(
            // Right circular Health Gauge
            div()
                .size(px(96.))
                .flex_shrink_0()
                .rounded_full()
                .bg(p.surface_recessed)
                .border_4()
                .border_color(gauge_color)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_0p5()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(format!("{score}%")),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_dim)
                        .child(s.health_label),
                ),
        );

    // 8 Visual Tiles (4x2 Grid)
    let tile_specs: Vec<(
        &str,
        IconName,
        ActiveTab,
        TileBarState,
    )> = vec![
        make_category_tile(view, lang, Category::BootAndKernel, p),
        make_category_tile(view, lang, Category::DriversAndHardware, p),
        make_category_tile(view, lang, Category::Performance, p),
        make_category_tile(view, lang, Category::Storage, p),
        make_category_tile(view, lang, Category::Security, p),
        make_category_tile(view, lang, Category::SystemHygiene, p),
        make_category_tile(view, lang, Category::Packages, p),
        (
            s.tile_cleanup,
            IconName::Sparkles,
            ActiveTab::Maintenance,
            if reclaimable_mb > 0 {
                let task_count = view
                    .maintenance
                    .as_ref()
                    .map(|m| m.system_tasks.len() + m.dev_tasks.len())
                    .unwrap_or(0);
                TileBarState::Metric {
                    color: p.accent_bar,
                    left: format!("{task_count}"),
                    right: Some(format_mb(reclaimable_mb)),
                }
            } else {
                TileBarState::Healthy(p.pass_bar)
            },
        ),
    ];

    let mut row1 = h_flex().w_full().gap_3();
    for (i, (title, icon, tab, bar)) in tile_specs.iter().take(4).enumerate() {
        row1 = row1.child(render_module_tile(i, title, *icon, *tab, bar.clone(), p, cx));
    }

    let mut row2 = h_flex().w_full().gap_3();
    for (i, (title, icon, tab, bar)) in tile_specs.iter().skip(4).enumerate() {
        row2 = row2.child(render_module_tile(i + 4, title, *icon, *tab, bar.clone(), p, cx));
    }

    let mut page = v_flex()
        .w_full()
        .gap_4()
        .child(hero)
        .child(row1)
        .child(row2);

    if let Some(report) = &view.report
        && let Some(diff) = &report.boot_diff
        && diff.has_any_changes()
    {
        let lines = diff.summary_lines();
        let accent = if diff.has_regressions() {
            p.warn
        } else {
            p.accent
        };
        page = page.child(
            h_flex()
                .w_full()
                .rounded_lg()
                .overflow_hidden()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(div().w(px(3.)).h_full().bg(accent))
                .child(
                    v_flex()
                        .flex_1()
                        .p_2p5()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(s.changes_since_boot),
                        )
                        .children(lines.into_iter().map(|line| {
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("• {line}"))
                        })),
                ),
        );
    }

    page
}

#[derive(Clone)]
enum TileBarState {
    Healthy(Hsla),
    Metric {
        color: Hsla,
        left: String,
        right: Option<String>,
    },
}

fn make_category_tile(
    view: &SysvetView,
    lang: crate::settings::Language,
    cat: Category,
    p: crate::ui::theme::Palette,
) -> (&'static str, IconName, ActiveTab, TileBarState) {
    let (fails, warns, _total) = view.category_stats(cat);
    let state = if fails > 0 {
        TileBarState::Metric {
            color: p.fail,
            left: format!("{fails}"),
            right: (warns > 0).then(|| format!("+{warns} warn")),
        }
    } else if warns > 0 {
        TileBarState::Metric {
            color: p.accent_bar,
            left: format!("{warns}"),
            right: None,
        }
    } else {
        TileBarState::Healthy(p.pass_bar)
    };
    (
        i18n::category_label(lang, cat),
        category_icon(cat),
        ActiveTab::Category(cat),
        state,
    )
}

fn render_module_tile(
    idx: usize,
    title: &'static str,
    icon: IconName,
    target_tab: ActiveTab,
    bar: TileBarState,
    p: crate::ui::theme::Palette,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let icon_color = match &bar {
        TileBarState::Healthy(_) => p.pass,
        TileBarState::Metric { color, .. } => *color,
    };

    let footer_bar = match bar {
        TileBarState::Healthy(color) => h_flex()
            .w_full()
            .h(px(36.))
            .bg(color)
            .items_center()
            .justify_center()
            .child(Icon::new(IconName::Check).size(px(16.)).text_color(rgb(0xffffff))),
        TileBarState::Metric { color, left, right } => {
            if let Some(right_text) = right {
                h_flex()
                    .w_full()
                    .h(px(36.))
                    .px_3()
                    .bg(color)
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff))
                            .child(left),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xe8f4ff))
                            .child(right_text),
                    )
            } else {
                h_flex()
                    .w_full()
                    .h(px(36.))
                    .bg(color)
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff))
                            .child(left),
                    )
            }
        }
    };

    v_flex()
        .id(("module-tile", idx))
        .flex_1()
        .min_w(px(155.))
        .h(px(168.))
        .cursor_pointer()
        .rounded_xl()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .justify_between()
        .on_click(cx.listener(move |view, _, _, cx| {
            view.active_tab = target_tab;
            cx.notify();
        }))
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .px_3()
                .py_3()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_muted)
                        .text_center()
                        .child(title),
                )
                .child(
                    div()
                        .size(px(56.))
                        .rounded_full()
                        .bg(p.surface_recessed)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).size(px(24.)).text_color(icon_color)),
                ),
        )
        .child(footer_bar)
}
