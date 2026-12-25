use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    *,
};

use crate::i18n;
use crate::maintenance::{MaintenanceTask, format_mb};
use crate::ui::SysvetView;
use crate::ui::theme::palette;

pub fn render_maintenance(
    view: &SysvetView,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let Some(maint) = &view.maintenance else {
        return v_flex()
            .w_full()
            .py_12()
            .items_center()
            .child(div().text_sm().text_color(p.text_muted).child(s.scanning));
    };

    let gate = &maint.pre_update;
    let gate_color = if gate.ready { p.pass } else { p.warn };
    let update_cmd = gate.update_command.clone();

    let pre_update_card = h_flex()
        .w_full()
        .rounded_lg()
        .overflow_hidden()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(div().w(px(3.)).h_full().bg(gate_color))
        .child(
            v_flex()
                .flex_1()
                .p_3p5()
                .gap_2p5()
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(if gate.ready {
                                        IconName::Check
                                    } else {
                                        IconName::Activity
                                    })
                                    .size(px(15.))
                                    .text_color(gate_color),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(if gate.ready {
                                            s.pre_update_ready
                                        } else {
                                            s.pre_update_caution
                                        }),
                                ),
                        )
                        .child(
                            Button::new("run-sys-update")
                                .small()
                                .primary()
                                .icon(IconName::Play)
                                .label(s.run_system_update)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.run_fix_in_terminal(&update_cmd, window, cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .children(gate.items.iter().map(|(ok, msg)| {
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(if *ok { p.pass } else { p.warn }),
                                )
                                .child(div().text_xs().text_color(p.text_muted).child(msg.clone()))
                        })),
                ),
        );

    let sys_header = if maint.total_reclaimable_mb > 0 {
        format!(
            "{}  ·  ~{} reclaimable",
            s.maint_tasks_title,
            format_mb(maint.total_reclaimable_mb)
        )
    } else {
        s.maint_tasks_title.to_string()
    };

    let mut page = v_flex()
        .w_full()
        .gap_4()
        .child(pre_update_card)
        .child(render_task_group(
            "sys",
            &sys_header,
            &maint.system_tasks,
            s.maint_nothing_to_clean,
            s.run_in_terminal,
            s.copy_cmd,
            p,
            cx,
        ));

    if !maint.dev_tasks.is_empty() {
        page = page.child(render_task_group(
            "dev",
            s.maint_dev_title,
            &maint.dev_tasks,
            s.maint_nothing_to_clean,
            s.run_in_terminal,
            s.copy_cmd,
            p,
            cx,
        ));
    }

    if !maint.top_caches.is_empty() {
        let max_mb = maint
            .top_caches
            .iter()
            .map(|c| c.size_mb)
            .max()
            .unwrap_or(1)
            .max(1);

        let cache_card = v_flex()
            .w_full()
            .p_3p5()
            .gap_2p5()
            .rounded_lg()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_dim)
                    .child(s.maint_cache_title),
            )
            .children(maint.top_caches.iter().map(|entry| {
                let ratio = (entry.size_mb as f32 / max_mb as f32).clamp(0.04, 1.0);
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text)
                                    .child(format!("~/.cache/{}", entry.name)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format_mb(entry.size_mb)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(5.))
                            .rounded_full()
                            .bg(p.surface_code)
                            .border_1()
                            .border_color(p.border)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(ratio)).rounded_full().bg(p.accent)),
                    )
            }));

        page = page.child(cache_card);
    }

    page
}

#[allow(clippy::too_many_arguments)]
fn render_task_group(
    id_prefix: &'static str,
    title: &str,
    tasks: &[MaintenanceTask],
    empty_label: &'static str,
    run_label: &'static str,
    copy_label: &'static str,
    p: crate::ui::theme::Palette,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let mut section = v_flex().w_full().gap_2().child(
        div()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text_dim)
            .child(title.to_string()),
    );

    if tasks.is_empty() {
        return section.child(
            div()
                .w_full()
                .p_4()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_muted)
                .child(empty_label),
        );
    }

    for (idx, task) in tasks.iter().enumerate() {
        let cmd_run = task.command.clone();
        let cmd_copy = task.command.clone();
        let run_id = format!("{id_prefix}-run-{idx}");
        let copy_id = format!("{id_prefix}-copy-{idx}");

        section = section.child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .p_3()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(task.title.clone()),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(p.surface_code)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.accent)
                                        .child(task.size_label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(task.description.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new(SharedString::from(run_id))
                                .xsmall()
                                .primary()
                                .icon(IconName::Play)
                                .label(run_label)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.run_fix_in_terminal(&cmd_run, window, cx);
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(copy_id))
                                .xsmall()
                                .ghost()
                                .icon(IconName::Copy)
                                .label(copy_label)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.copy_command(&cmd_copy, window, cx);
                                })),
                        ),
                ),
        );
    }

    section
}
