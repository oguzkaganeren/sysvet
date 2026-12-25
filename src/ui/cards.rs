use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::model::{CheckResult, Severity};
use crate::ui::{ActiveTab, SeverityFilter, SysvetView};

pub fn render_checks_section(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let lang = view.settings.language;
    let s = i18n::tr(lang);
    let muted = cx.theme().muted_foreground;

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .pb_2()
        .child(
            h_flex()
                .gap_1p5()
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
                .collect()
        })
        .unwrap_or_default();

    let mut list = v_flex().w_full().gap_2().child(toolbar);

    if checks.is_empty() {
        list = list.child(
            div()
                .w_full()
                .py_8()
                .text_center()
                .text_sm()
                .text_color(muted)
                .child(s.empty_checks),
        );
    } else {
        for (idx, check) in checks.into_iter().enumerate() {
            list = list.child(render_check_card(view, idx, check, cx));
        }
    }

    list
}

fn render_check_card(
    view: &SysvetView,
    idx: usize,
    check: &CheckResult,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let theme = cx.theme();
    let bg = theme.secondary;
    let border = theme.border;
    let muted = theme.muted_foreground;
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let badge_color = match check.severity {
        Severity::Fail => theme.danger,
        Severity::Warn => theme.warning,
        Severity::Info => theme.primary,
        Severity::Pass => theme.success,
    };

    let ignored = view.settings.is_ignored(&check.id);
    let expanded = view.expanded_cards.contains(&check.id);
    let check_id_expand = check.id.clone();
    let check_id_ignore = check.id.clone();

    let mut card = v_flex()
        .w_full()
        .p_3()
        .gap_1p5()
        .rounded_lg()
        .bg(bg)
        .border_1()
        .border_color(if check.severity >= Severity::Warn && !ignored {
            badge_color
        } else {
            border
        })
        .child(
            h_flex()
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
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(badge_color)
                                .text_color(theme.primary_foreground)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .child(i18n::severity_label(lang, check.severity)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(i18n::category_label(lang, check.category)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(check.title.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .when(check.details.is_some(), |el| {
                            el.child(
                                Button::new(("expand-card", idx))
                                    .xsmall()
                                    .ghost()
                                    .label(if expanded {
                                        s.details_hide
                                    } else {
                                        s.details_show
                                    })
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.toggle_expanded(&check_id_expand, cx);
                                    })),
                            )
                        })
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
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .child(check.summary.clone()),
        );

    if let Some(hint) = &check.fix_hint {
        let cmd_opt = check.fix_command.clone();
        card = card.child(
            v_flex()
                .w_full()
                .mt_1()
                .p_2()
                .gap_1()
                .rounded_md()
                .bg(theme.background)
                .border_1()
                .border_color(border)
                .child(div().text_xs().child(hint.clone()))
                .when_some(cmd_opt, |el, cmd| {
                    let cmd_copy = cmd.clone();
                    el.child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.primary)
                                    .child(format!("$ {cmd}")),
                            )
                            .child(
                                Button::new(("copy-cmd", idx))
                                    .xsmall()
                                    .ghost()
                                    .label(s.copy_cmd)
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.copy_command(&cmd_copy, window, cx);
                                    })),
                            ),
                    )
                }),
        );
    }

    if expanded
        && let Some(details) = &check.details
    {
        card = card.child(
            div()
                .w_full()
                .mt_1()
                .p_2()
                .rounded_md()
                .bg(theme.background)
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child(details.clone()),
        );
    }

    card
}
