use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::model::CheckResult;
use crate::runner::{CommandStep, TaskSpec};
use crate::ui::RefreshTarget;
use crate::ui::SysvetView;
use crate::ui::theme::{palette, severity_color};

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
    let has_expandable = check.fix_hint.is_some() || check.details.is_some();

    let check_id_row = check.id.clone();
    let check_id_ignore = check.id.clone();
    let is_running = view.is_task_running();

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
            let title_for_task = check.title.clone();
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
                        let cmd_term = cmd.clone();
                        let cmd_app = cmd.clone();
                        let is_interactive = cmd.contains("pacdiff") || cmd.contains("nano") || cmd.contains("vim");
                        let needs_root = cmd.trim_start().starts_with("sudo ");
                        let stripped_cmd = cmd
                            .trim_start()
                            .strip_prefix("sudo ")
                            .unwrap_or(&cmd)
                            .to_string();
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
                                        .child(div().text_xs().text_color(p.accent).child(cmd_app)),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .when(!is_interactive, |row| {
                                            let label = title_for_task.clone();
                                            let run_cmd_str = stripped_cmd.clone();
                                            row.child(
                                                Button::new(("run-in-app", idx))
                                                    .xsmall()
                                                    .primary()
                                                    .icon(IconName::Play)
                                                    .disabled(is_running)
                                                    .label(s.run_in_app)
                                                    .on_click(cx.listener(
                                                        move |view, _, window, cx| {
                                                            let spec = TaskSpec {
                                                                title: label.clone(),
                                                                steps: vec![CommandStep {
                                                                    label: label.clone(),
                                                                    command: run_cmd_str.clone(),
                                                                    requires_root: needs_root,
                                                                }],
                                                            };
                                                            view.run_in_app_task(
                                                                spec,
                                                                RefreshTarget::Diagnostics,
                                                                window,
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                        })
                                        .child(
                                            Button::new(("run-term", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Terminal)
                                                .label(s.run_in_terminal)
                                                .on_click(cx.listener(
                                                    move |view, _, window, cx| {
                                                        view.run_fix_in_terminal(
                                                            &cmd_term, window, cx,
                                                        );
                                                    },
                                                )),
                                        )
                                        .child(
                                            Button::new(("copy-cmd", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Copy)
                                                .label(s.copy_cmd)
                                                .on_click(cx.listener(
                                                    move |view, _, window, cx| {
                                                        view.copy_command(&cmd_copy, window, cx);
                                                    },
                                                )),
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
            h_flex().w_full().justify_end().child(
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
        .rounded_lg()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .w(px(3.))
                .h_full()
                .bg(if ignored { p.border_strong } else { accent }),
        )
        .child(body)
}
