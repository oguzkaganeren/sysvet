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
use crate::ui::theme::{mono_font, pill_badge, severity_color, theme};

/// Renders a flat, hairline-separated check row inside a structured list panel.
pub fn render_check_card(
    view: &SysvetView,
    idx: usize,
    check: &CheckResult,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let accent = severity_color(t, check.severity);
    let ignored = view.settings.is_ignored(&check.id);
    let expanded = view.expanded_cards.contains(&check.id);
    let has_expandable = check.fix_hint.is_some() || check.details.is_some();

    let check_id_row = check.id.clone();
    let check_id_ignore = check.id.clone();
    let is_running = view.is_task_running();

    let mut body = v_flex()
        .flex_1()
        .min_w_0()
        .child(
            h_flex()
                .id(("card-header", idx))
                .w_full()
                .px_3()
                .py_2()
                .cursor_pointer()
                .items_center()
                .justify_between()
                .gap_2()
                .bg(if expanded {
                    t.bg_elevated
                } else {
                    gpui_kit::transparent_black()
                })
                .hover(move |st| st.bg(t.bg_hover))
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
                                .child(pill_badge(
                                    i18n::severity_label(lang, check.severity),
                                    if ignored { t.text_muted } else { accent },
                                    Some(mono.clone()),
                                ))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if ignored {
                                            t.text_muted
                                        } else {
                                            t.text_primary
                                        })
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
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(check.summary.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_1()
                        .when(has_expandable, |el| {
                            el.child(
                                Icon::new(if expanded {
                                    IconName::ChevronUp
                                } else {
                                    IconName::ChevronDown
                                })
                                .size(px(13.))
                                .text_color(t.text_muted),
                            )
                        }),
                ),
        );

    if expanded {
        let mut details_col = v_flex()
            .w_full()
            .px_3()
            .py_2p5()
            .gap_2()
            .bg(t.bg_elevated)
            .border_t_1()
            .border_color(t.border_subtle);

        if let Some(hint) = &check.fix_hint {
            let cmd_opt = check.fix_command.clone();
            let title_for_task = check.title.clone();
            let mono_cmd = mono.clone();
            details_col = details_col.child(
                v_flex()
                    .w_full()
                    .p_2()
                    .gap_1p5()
                    .rounded_sm()
                    .bg(t.bg_base)
                    .border_1()
                    .border_color(t.border_subtle)
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.text_primary)
                            .child(hint.clone()),
                    )
                    .when_some(cmd_opt, |el, cmd| {
                        let cmd_copy = cmd.clone();
                        let cmd_term = cmd.clone();
                        let cmd_app = cmd.clone();
                        let is_interactive =
                            cmd.contains("pacdiff") || cmd.contains("nano") || cmd.contains("vim");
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
                                .pt_1p5()
                                .border_t_1()
                                .border_color(t.border_subtle)
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .font_family(mono_cmd.clone())
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(t.success)
                                                .child("$"),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_family(mono_cmd)
                                                .text_size(px(11.))
                                                .text_color(t.accent)
                                                .child(cmd_app),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .flex_shrink_0()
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
            let mono_log = mono.clone();
            details_col = details_col.child(
                div()
                    .id(("details-scroll", idx))
                    .w_full()
                    .max_h(px(220.))
                    .overflow_y_scrollbar()
                    .p_2()
                    .rounded_sm()
                    .bg(t.bg_base)
                    .border_1()
                    .border_color(t.border_subtle)
                    .child(v_flex().w_full().gap_0p5().children(log_lines.into_iter().map(
                        move |line| {
                            let line_color = if line.starts_with("[CRITICAL]") {
                                t.danger
                            } else {
                                t.text_secondary
                            };
                            div()
                                .font_family(mono_log.clone())
                                .text_size(px(11.))
                                .text_color(line_color)
                                .child(line)
                        },
                    ))),
            );
        }

        details_col = details_col.child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(mono)
                        .text_size(px(10.))
                        .text_color(t.text_muted)
                        .child(check.id.clone()),
                )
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

        body = body.child(details_col);
    }

    h_flex()
        .w_full()
        .border_b_1()
        .border_color(t.border_subtle)
        .bg(t.bg_surface)
        .child(
            div()
                .w(px(2.))
                .flex_shrink_0()
                .h_full()
                .bg(if ignored { t.border_strong } else { accent }),
        )
        .child(body)
}
