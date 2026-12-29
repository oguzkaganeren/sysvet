use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::model::{Category, CheckResult, Severity};
use crate::ui::accordion::render_accordion;
use crate::ui::cards::render_check_card;
use crate::ui::theme::{category_icon, mono_font, section_label, theme};
use crate::ui::{DiagnosticsSubTab, SeverityFilter, SysvetView, boot_chart, history_view, logs_view};

fn cat_section_key(cat: Category) -> &'static str {
    match cat {
        Category::BootAndKernel => "diag_boot",
        Category::DriversAndHardware => "diag_drivers",
        Category::Performance => "diag_perf",
        Category::Storage => "diag_storage",
        Category::Security => "diag_security",
        Category::SystemHygiene => "diag_hygiene",
        Category::Packages => "diag_packages",
    }
}

pub fn render_diagnostics(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let s = i18n::tr(view.settings.language);
    let is_arch = view
        .report
        .as_ref()
        .is_some_and(|r| r.system.is_arch_based);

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
                    let b = Button::new("diag-sub-checks")
                        .xsmall()
                        .label(s.diag_sub_checks);
                    let b = if view.diagnostics_sub == DiagnosticsSubTab::Checks {
                        b.primary()
                    } else {
                        b.ghost()
                    };
                    b.on_click(cx.listener(|view, _, _, cx| {
                        view.diagnostics_sub = DiagnosticsSubTab::Checks;
                        cx.notify();
                    }))
                })
                .child({
                    let b = Button::new("diag-sub-logs").xsmall().label(s.diag_sub_logs);
                    let b = if view.diagnostics_sub == DiagnosticsSubTab::BootLogs {
                        b.primary()
                    } else {
                        b.ghost()
                    };
                    b.on_click(cx.listener(|view, _, _, cx| {
                        view.diagnostics_sub = DiagnosticsSubTab::BootLogs;
                        cx.notify();
                    }))
                })
                .child({
                    let b = Button::new("diag-sub-hist")
                        .xsmall()
                        .label(s.diag_sub_history);
                    let b = if view.diagnostics_sub == DiagnosticsSubTab::History {
                        b.primary()
                    } else {
                        b.ghost()
                    };
                    b.on_click(cx.listener(|view, _, _, cx| {
                        view.diagnostics_sub = DiagnosticsSubTab::History;
                        cx.notify();
                    }))
                }),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1()
                .when(is_arch, |el| {
                    el.child(
                        Button::new("diag-arch-news")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Activity)
                            .disabled(view.news_loading)
                            .label(if view.news_loading {
                                s.scanning
                            } else {
                                s.arch_news
                            })
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.trigger_arch_news(cx);
                            })),
                    )
                })
                .child(
                    Button::new("diag-smart-btn")
                        .xsmall()
                        .ghost()
                        .icon(IconName::HardDrive)
                        .disabled(view.smart_scanning)
                        .label(if view.smart_scanning {
                            s.scanning
                        } else {
                            s.deep_smart
                        })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.trigger_smart_scan(cx);
                        })),
                ),
        );

    let body = match view.diagnostics_sub {
        DiagnosticsSubTab::Checks => render_checks_tab(view, cx).into_any_element(),
        DiagnosticsSubTab::BootLogs => logs_view::render_logs(view, cx).into_any_element(),
        DiagnosticsSubTab::History => history_view::render_history(view, cx).into_any_element(),
    };

    v_flex().w_full().gap_3().child(sub_bar).child(body)
}

fn render_checks_tab(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let lang = view.settings.language;
    let s = i18n::tr(lang);
    let is_arch = view
        .report
        .as_ref()
        .is_some_and(|r| r.system.is_arch_based);

    let mut categories = vec![
        Category::BootAndKernel,
        Category::DriversAndHardware,
        Category::Performance,
        Category::Storage,
        Category::Security,
        Category::SystemHygiene,
    ];
    if is_arch {
        categories.push(Category::Packages);
    }

    let mut all_keys: Vec<&'static str> = categories.iter().map(|c| cat_section_key(*c)).collect();
    let has_boot_chart = view
        .report
        .as_ref()
        .is_some_and(|r| !r.slowest_boot_units.is_empty());
    if has_boot_chart {
        all_keys.push("diag_boot_chart");
    }
    let all_expanded = all_keys
        .iter()
        .all(|k| view.expanded_sections.contains(k));
    let keys_toggle = all_keys.clone();

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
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
                            let btn = Button::new("filter-all").xsmall().label(s.filter_all);
                            let btn = if view.filter == SeverityFilter::All {
                                btn.primary()
                            } else {
                                btn.ghost()
                            };
                            btn.on_click(cx.listener(|view, _, _, cx| {
                                view.filter = SeverityFilter::All;
                                cx.notify();
                            }))
                        })
                        .child({
                            let btn = Button::new("filter-problems")
                                .xsmall()
                                .label(s.filter_problems);
                            let btn = if view.filter == SeverityFilter::ProblemsOnly {
                                btn.primary()
                            } else {
                                btn.ghost()
                            };
                            btn.on_click(cx.listener(|view, _, _, cx| {
                                view.filter = SeverityFilter::ProblemsOnly;
                                cx.notify();
                            }))
                        }),
                )
                .child(div().w(px(200.)).child(Input::new(&view.search_input).small())),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("toggle-ignored-vis")
                        .xsmall()
                        .ghost()
                        .label(if view.show_ignored {
                            s.hide_ignored
                        } else {
                            s.show_ignored
                        })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.show_ignored = !view.show_ignored;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("diag-toggle-all")
                        .xsmall()
                        .ghost()
                        .icon(IconName::ChevronsUpDown)
                        .label(if all_expanded {
                            s.sys_collapse_all
                        } else {
                            s.sys_expand_all
                        })
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.toggle_all_sections(&keys_toggle, cx);
                        })),
                ),
        );

    let query = view.search_query.trim().to_lowercase();
    let matching_checks: Vec<&CheckResult> = view
        .report
        .as_ref()
        .map(|r| {
            r.checks
                .iter()
                .filter(|c| match view.filter {
                    SeverityFilter::All => true,
                    SeverityFilter::ProblemsOnly => c.severity >= Severity::Warn,
                })
                .filter(|c| view.show_ignored || !view.settings.is_ignored(&c.id))
                .filter(|c| {
                    if query.is_empty() {
                        return true;
                    }
                    c.title.to_lowercase().contains(&query)
                        || c.summary.to_lowercase().contains(&query)
                        || c.id.to_lowercase().contains(&query)
                        || c.details
                            .as_ref()
                            .is_some_and(|d| d.to_lowercase().contains(&query))
                })
                .collect()
        })
        .unwrap_or_default();

    // When searching, show flat hairline list immediately.
    if !query.is_empty() {
        let mut list = v_flex().w_full().gap_2().child(toolbar);
        if matching_checks.is_empty() {
            list = list.child(
                div()
                    .w_full()
                    .py_8()
                    .rounded_md()
                    .bg(t.bg_elevated)
                    .border_1()
                    .border_color(t.border_subtle)
                    .text_center()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(s.empty_checks),
            );
        } else {
            let mut rows = v_flex()
                .w_full()
                .rounded_md()
                .overflow_hidden()
                .border_1()
                .border_color(t.border_subtle);
            for (idx, check) in matching_checks.into_iter().enumerate() {
                rows = rows.child(render_check_card(view, idx, check, cx));
            }
            list = list.child(rows);
        }
        return list;
    }

    let mut accordions = v_flex().w_full().gap_1p5().child(section_label(s.diag_hint, t));

    let mut card_idx = 0usize;
    for cat in categories {
        let cat_checks: Vec<&CheckResult> = matching_checks
            .iter()
            .copied()
            .filter(|c| c.category == cat)
            .collect();
        if cat_checks.is_empty() && view.filter == SeverityFilter::ProblemsOnly {
            continue;
        }
        let key = cat_section_key(cat);
        let fails = cat_checks
            .iter()
            .filter(|c| c.severity == Severity::Fail)
            .count();
        let warns = cat_checks
            .iter()
            .filter(|c| c.severity == Severity::Warn)
            .count();
        let healthy = cat_checks.len().saturating_sub(fails + warns);

        let summary = if fails > 0 || warns > 0 {
            let mut parts = Vec::new();
            if fails > 0 {
                parts.push(format!("{fails} {}", s.fail_short));
            }
            if warns > 0 {
                parts.push(format!("{warns} {}", s.warn_short));
            }
            if healthy > 0 {
                parts.push(format!("{healthy} {}", s.diag_cat_healthy));
            }
            parts.join(" · ")
        } else {
            format!("{} check(s) passed", cat_checks.len())
        };

        let badge = if fails > 0 {
            Some((format!("{fails} {}", s.fail_short), t.danger))
        } else if warns > 0 {
            Some((format!("{warns} {}", s.warn_short), t.warning))
        } else {
            Some((s.diag_cat_healthy.to_string(), t.success))
        };

        let expanded = view.expanded_sections.contains(key);
        let body = expanded.then(|| {
            let mut rows = v_flex()
                .w_full()
                .rounded_sm()
                .overflow_hidden()
                .border_1()
                .border_color(t.border_subtle);
            for check in cat_checks {
                rows = rows.child(render_check_card(view, card_idx, check, cx));
                card_idx += 1;
            }
            rows.into_any_element()
        });

        accordions = accordions.child(render_accordion(
            SharedString::from(format!("diag-acc-{key}")),
            category_icon(cat),
            i18n::category_label(lang, cat),
            summary,
            badge,
            expanded,
            t,
            mono.clone(),
            cx.listener(move |view, _, _, cx| view.toggle_section(key, cx)),
            body,
        ));
    }

    if let Some(report) = &view.report
        && let Some(first) = report.slowest_boot_units.first()
    {
        let boot_open = view.expanded_sections.contains("diag_boot_chart");
        let summary = format!(
            "{}: {} ({:.2}s)",
            s.diag_slow_boot_summary,
            first.unit,
            first.duration_ms as f64 / 1000.0
        );
        let boot_body = boot_open
            .then(|| boot_chart::render_boot_chart(view, cx).map(IntoElement::into_any_element))
            .flatten();
        accordions = accordions.child(render_accordion(
            "diag-acc-boot-chart",
            IconName::Activity,
            s.boot_chart_title,
            summary,
            None,
            boot_open,
            t,
            mono,
            cx.listener(|view, _, _, cx| view.toggle_section("diag_boot_chart", cx)),
            boot_body,
        ));
    }

    v_flex().w_full().gap_2p5().child(toolbar).child(accordions)
}
