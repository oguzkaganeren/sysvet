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
use crate::ui::theme::{kbd_badge, mono_font, pill_badge, status_led, theme};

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

    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let (status_color, status_label) = match st.status {
        TaskStatus::Running => (t.accent, s.drawer_running),
        TaskStatus::Succeeded => (t.success, s.drawer_done),
        TaskStatus::Failed(_) => (t.danger, s.drawer_failed),
        TaskStatus::Idle => (t.text_muted, ""),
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
        .h_8()
        .px_3()
        .bg(t.bg_elevated)
        .items_center()
        .justify_between()
        .gap_2()
        .border_b_1()
        .border_color(t.border_subtle)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(status_led(status_color))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(st.title.clone()),
                )
                .child(pill_badge(status_label, status_color, None))
                .when(!step_badge.is_empty(), |el| {
                    el.child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(t.text_muted)
                            .child(step_badge),
                    )
                })
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(t.text_muted)
                        .child(elapsed),
                ),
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
                )
                .child(kbd_badge("Esc", t, mono.clone())),
        );

    let log_view = div()
        .id("console-drawer-scroll")
        .w_full()
        .max_h(px(160.))
        .overflow_y_scrollbar()
        .px_3()
        .py_2()
        .bg(t.bg_base)
        .child(
            v_flex()
                .w_full()
                .gap_0p5()
                .children(st.lines.iter().rev().take(200).rev().map(|line| {
                    let color = if line.starts_with("==>") {
                        t.accent
                    } else if line.starts_with("ERROR:")
                        || line.to_lowercase().contains("failed")
                        || line.contains("cancelled")
                    {
                        t.danger
                    } else {
                        t.text_secondary
                    };
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(color)
                        .child(line.clone())
                }))
                .when(st.lines.is_empty(), |el| {
                    el.child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Icon::new(IconName::RefreshCw)
                                    .size(px(12.))
                                    .text_color(t.accent),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_muted)
                                    .child(s.drawer_running),
                            ),
                    )
                }),
        );

    Some(
        v_flex()
            .w_full()
            .flex_shrink_0()
            .bg(t.bg_base)
            .border_t_1()
            .border_color(t.border_strong)
            .child(header)
            .child(log_view),
    )
}
