use gpui_kit::{
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    *,
};

use crate::i18n;
use crate::ui::SysvetView;
use crate::ui::theme::{mono_font, theme};

pub fn render_logs(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let benign_total = view.boot_logs.iter().filter(|e| e.is_benign).count();
    let visible: Vec<_> = view
        .boot_logs
        .iter()
        .filter(|e| view.show_benign_logs || !e.is_benign)
        .collect();

    let copy_payload = visible
        .iter()
        .map(|e| {
            if e.count > 1 {
                format!("[{}] (x{}) {}", e.level, e.count, e.message)
            } else {
                format!("[{}] {}", e.level, e.message)
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            Button::new("toggle-benign-logs")
                .xsmall()
                .ghost()
                .label(if view.show_benign_logs {
                    format!("{} ({benign_total})", s.logs_hide_filtered)
                } else {
                    format!("{} ({benign_total})", s.logs_show_filtered)
                })
                .on_click(cx.listener(|view, _, _, cx| {
                    view.show_benign_logs = !view.show_benign_logs;
                    cx.notify();
                })),
        )
        .child(
            Button::new("copy-boot-logs")
                .xsmall()
                .ghost()
                .icon(IconName::Copy)
                .label(s.copy_cmd)
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.copy_command(&copy_payload, window, cx);
                })),
        );

    let body = if visible.is_empty() {
        div()
            .w_full()
            .p_6()
            .rounded_md()
            .bg(t.bg_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .text_center()
            .text_size(px(11.))
            .text_color(t.text_muted)
            .child(s.logs_empty)
            .into_any_element()
    } else {
        v_flex()
            .w_full()
            .p_2p5()
            .gap_1()
            .rounded_md()
            .bg(t.bg_base)
            .border_1()
            .border_color(t.border_subtle)
            .children(visible.into_iter().map(|entry| {
                let (tag_color, msg_color) = match entry.level {
                    "CRITICAL" => (t.danger, t.text_primary),
                    "ERROR" => (t.warning, t.text_secondary),
                    _ => (t.text_muted, t.text_muted),
                };
                let text = if entry.count > 1 {
                    format!("(x{}) {}", entry.count, entry.message)
                } else {
                    entry.message.clone()
                };
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .w(px(64.))
                            .flex_shrink_0()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(tag_color)
                            .child(entry.level),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .text_color(msg_color)
                            .child(text),
                    )
            }))
            .into_any_element()
    };

    v_flex().w_full().gap_2().child(toolbar).child(body)
}
