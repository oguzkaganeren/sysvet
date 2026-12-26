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
use crate::ui::cards::render_check_card;
use crate::ui::theme::palette;
use crate::ui::{DiagnosticsSubTab, SeverityFilter, SysvetView, boot_chart, history_view, logs_view};

pub fn render_diagnostics(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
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
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .gap_1()
                .child({
                    let b = Button::new("diag-sub-checks").xsmall().label(s.diag_sub_checks);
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
                    let b = Button::new("diag-sub-hist").xsmall().label(s.diag_sub_history);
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
                .gap_1p5()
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
        DiagnosticsSubTab::History => history_view::render_history(view).into_any_element(),
    };

    v_flex().w_full().gap_3().child(sub_bar).child(body)
}

fn render_checks_tab(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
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

    let category_pills = h_flex()
        .w_full()
        .flex_wrap()
        .gap_1p5()
        .child({
            let active = view.selected_diag_category.is_none();
            let b = Button::new("diag-cat-all").xsmall().label(s.diag_cat_all);
            let b = if active { b.primary() } else { b.ghost() };
            b.on_click(cx.listener(|view, _, _, cx| {
                view.selected_diag_category = None;
                cx.notify();
            }))
        })
        .children(categories.into_iter().enumerate().map(|(idx, cat)| {
            let (fails, warns, _) = view.category_stats(cat);
            let active = view.selected_diag_category == Some(cat);
            let label = if fails > 0 {
                format!("{} ({fails})", i18n::category_label(lang, cat))
            } else if warns > 0 {
                format!("{} ({warns})", i18n::category_label(lang, cat))
            } else {
                i18n::category_label(lang, cat).to_string()
            };
            let b = Button::new(("diag-cat", idx)).xsmall().label(label);
            let b = if active { b.primary() } else { b.ghost() };
            b.on_click(cx.listener(move |view, _, _, cx| {
                view.selected_diag_category = Some(cat);
                cx.notify();
            }))
        }));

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
                        .rounded_lg()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .gap_1()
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
                .child(div().w(px(210.)).child(Input::new(&view.search_input).small())),
        )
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
        );

    let query = view.search_query.trim().to_lowercase();
    let checks: Vec<&CheckResult> = view
        .report
        .as_ref()
        .map(|r| {
            r.checks
                .iter()
                .filter(|c| match view.selected_diag_category {
                    Some(cat) => c.category == cat,
                    None => true,
                })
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

    let mut list = v_flex().w_full().gap_2p5().child(category_pills).child(toolbar);

    if (view.selected_diag_category.is_none()
        || view.selected_diag_category == Some(Category::BootAndKernel))
        && let Some(chart) = boot_chart::render_boot_chart(view)
    {
        list = list.child(chart);
    }

    if checks.is_empty() {
        list = list.child(
            div()
                .w_full()
                .py_10()
                .rounded_xl()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_center()
                .text_sm()
                .text_color(p.text_muted)
                .child(s.empty_checks),
        );
    } else {
        for (idx, check) in checks.into_iter().enumerate() {
            list = list.child(render_check_card(view, idx, check, cx));
        }
    }

    list
}
