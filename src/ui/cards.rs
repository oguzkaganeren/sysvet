use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::model::{CheckResult, Severity};
use crate::ui::theme::{card_gradient, palette, severity_color};
use crate::ui::{ActiveTab, SeverityFilter, SysvetView};

pub fn render_checks_section(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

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
                .child(
                    div()
                        .w(px(210.))
                        .child(Input::new(&view.search_input).small()),
                ),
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
                .filter(|c| match view.active_tab {
                    ActiveTab::Category(cat) => c.category == cat,
                    _ => true,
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

    let mut list = v_flex().w_full().gap_2p5().child(toolbar);

    if view.active_tab == ActiveTab::Category(crate::model::Category::BootAndKernel)
        && let Some(chart) = crate::ui::boot_chart::render_boot_chart(view)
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

pub fn render_check_card(
    view: &SysvetView,
    idx: usize,
    check: &CheckResult,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let accent = severity_color(p, check.severity);
    let ignored = view.settings.is_ignored(&check.id);
    let expanded = view.expanded_cards.contains(&check.id);
    let is_problem = check.severity >= Severity::Warn && !ignored;
    let has_expandable = check.fix_hint.is_some() || check.details.is_some();

    let check_id_row = check.id.clone();
    let check_id_ignore = check.id.clone();

    let mut body = v_flex()
        .flex_1()
        .min_w_0()
        .p_2p5()
        .gap_1p5()
        .child(
            h_flex()
                .id(("card-header", idx))
                .w_full()
                .cursor_pointer()
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.toggle_expanded(&check_id_row, cx);
                }))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(accent.opacity(0.14))
                                        .border_1()
                                        .border_color(accent.opacity(0.32))
                                        .text_color(accent)
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .child(i18n::severity_label(lang, check.severity)),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if ignored { p.text_dim } else { p.text })
                                        .child(i18n::localize_check_title(
                                            lang,
                                            &check.id,
                                            check.severity,
                                            &check.title,
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(check.summary.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .when(has_expandable, |el| {
                            el.child(
                                Icon::new(if expanded {
                                    IconName::ChevronUp
                                } else {
                                    IconName::ChevronDown
                                })
                                .size(px(14.))
                                .text_color(p.text_dim),
                            )
                        }),
                ),
        );

    if expanded {
        if let Some(hint) = &check.fix_hint {
            let cmd_opt = check.fix_command.clone();
            body = body.child(
                v_flex()
                    .w_full()
                    .mt_1()
                    .p_2p5()
                    .gap_1p5()
                    .rounded_lg()
                    .bg(p.surface_code)
                    .border_1()
                    .border_color(p.border)
                    .child(div().text_xs().text_color(p.text).child(hint.clone()))
                    .when_some(cmd_opt, |el, cmd| {
                        let cmd_copy = cmd.clone();
                        let cmd_run = cmd.clone();
                        el.child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .pt_1()
                                .border_t_1()
                                .border_color(p.border)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.pass)
                                                .child("$"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.accent)
                                                .child(cmd),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new(("run-cmd", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Play)
                                                .label(s.run_in_terminal)
                                                .on_click(cx.listener(move |view, _, window, cx| {
                                                    view.run_fix_in_terminal(&cmd_run, window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new(("copy-cmd", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Copy)
                                                .label(s.copy_cmd)
                                                .on_click(cx.listener(move |view, _, window, cx| {
                                                    view.copy_command(&cmd_copy, window, cx);
                                                })),
                                        ),
                                ),
                        )
                    }),
            );
        }

        if let Some(details) = &check.details {
            let log_lines: Vec<String> = details.lines().map(str::to_string).collect();
            body = body.child(
                div()
                    .id(("details-scroll", idx))
                    .w_full()
                    .max_h(px(220.))
                    .overflow_y_scrollbar()
                    .p_2p5()
                    .rounded_lg()
                    .bg(p.surface_code)
                    .border_1()
                    .border_color(p.border)
                    .child(v_flex().w_full().gap_0p5().children(log_lines.into_iter().map(
                        |line| {
                            let line_color = if line.starts_with("[CRITICAL]") {
                                p.fail
                            } else {
                                p.text_muted
                            };
                            div().text_xs().text_color(line_color).child(line)
                        },
                    ))),
            );
        }

        body = body.child(
            h_flex()
                .w_full()
                .justify_end()
                .child(
                    Button::new(("ignore-card", idx))
                        .xsmall()
                        .ghost()
                        .label(if ignored {
                            s.restore_check
                        } else {
                            s.ignore_check
                        })
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.toggle_ignore(&check_id_ignore, cx);
                        })),
                ),
        );
    }

    h_flex()
        .w_full()
        .rounded_xl()
        .overflow_hidden()
        .bg(card_gradient(accent, is_problem, p))
        .border_1()
        .border_color(if is_problem {
            accent.opacity(0.24)
        } else {
            p.border
        })
        .child(
            div()
                .w(px(3.5))
                .h_full()
                .bg(if ignored { p.border_strong } else { accent }),
        )
        .child(body)
}
