use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::runner::TaskStatus;
use crate::ui::SysvetView;
use crate::ui::theme::palette;

pub fn render_console_drawer(
    view: &SysvetView,
    cx: &mut Context<SysvetView>,
) -> Option<impl IntoElement + use<>> {
    if !view.drawer_open {
        return None;
    }
    let st = &view.runner_state;
    if st.status == TaskStatus::Idle && st.lines.is_empty() {
        return None;
    }

    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let (status_color, status_label) = match st.status {
        TaskStatus::Running => (p.accent, s.drawer_running),
        TaskStatus::Succeeded => (p.pass, s.drawer_done),
        TaskStatus::Failed(_) => (p.fail, s.drawer_failed),
        TaskStatus::Idle => (p.text_dim, ""),
    };

    let elapsed = format!("{:.1}s", st.elapsed_secs());
    let step_badge = if st.total_steps > 0 {
        format!("{}/{}", st.current_step, st.total_steps)
    } else {
        String::new()
    };
    let copy_payload = st.lines.join("\n");

    let header = h_flex()
        .w_full()
        .px_3()
        .py_2()
        .items_center()
        .justify_between()
        .gap_2()
        .border_b_1()
        .border_color(p.border)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(div().size(px(7.)).rounded_full().bg(status_color))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(st.title.clone()),
                )
                .child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(status_color.opacity(0.14))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(status_color)
                        .child(status_label),
                )
                .when(!step_badge.is_empty(), |el| {
                    el.child(div().text_xs().text_color(p.text_dim).child(step_badge))
                })
                .child(div().text_xs().text_color(p.text_dim).child(elapsed)),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("drawer-copy")
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .label(s.drawer_copy)
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.copy_command(&copy_payload, window, cx);
                        })),
                )
                .child(
                    Button::new("drawer-close")
                        .xsmall()
                        .ghost()
                        .icon(IconName::X)
                        .label(s.drawer_hide)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.drawer_open = false;
                            cx.notify();
                        })),
                ),
        );

    let log_view = div()
        .id("console-drawer-scroll")
        .w_full()
        .max_h(px(160.))
        .overflow_y_scrollbar()
        .p_2p5()
        .bg(p.surface_code)
        .child(
            v_flex()
                .w_full()
                .gap_0p5()
                .children(st.lines.iter().rev().take(200).rev().map(|line| {
                    let color = if line.starts_with("==>") {
                        p.accent
                    } else if line.starts_with("ERROR:")
                        || line.to_lowercase().contains("failed")
                        || line.contains("cancelled")
                    {
                        p.fail
                    } else {
                        p.text_muted
                    };
                    div().text_xs().text_color(color).child(line.clone())
                }))
                .when(st.lines.is_empty(), |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Icon::new(IconName::RefreshCw)
                                    .size(px(12.))
                                    .text_color(p.accent),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_dim)
                                    .child(s.drawer_running),
                            ),
                    )
                }),
        );

    Some(
        v_flex()
            .w_full()
            .flex_shrink_0()
            .rounded_lg()
            .overflow_hidden()
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .child(header)
            .child(log_view),
    )
}
