use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    *,
};

use crate::i18n;
use crate::ui::SysvetView;
use crate::ui::theme::{card_gradient, palette, score_bar_gradient};

pub fn render_history(view: &SysvetView) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);
    let current_boot = view
        .report
        .as_ref()
        .map(|r| r.system.boot_id.as_str())
        .unwrap_or("");

    let mut container = v_flex().w_full().gap_3().child(
        h_flex()
            .items_center()
            .gap_2()
            .child(
                Icon::new(IconName::Activity)
                    .size(px(16.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(s.history_title),
            ),
    );

    if view.history.is_empty() {
        return container.child(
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
                .child(s.history_empty),
        );
    }

    for snap in &view.history {
        let is_current = !current_boot.is_empty() && snap.boot_id == current_boot;
        let accent = if !snap.failing_checks.is_empty() {
            p.fail
        } else if !snap.warning_checks.is_empty() {
            p.warn
        } else {
            p.pass
        };

        let ts_short = snap.timestamp.replace('T', " ");
        let ts_display = ts_short.get(0..19).unwrap_or(&ts_short).to_string();
        let boot_str = snap
            .boot_seconds
            .map(|sec| format!("{} {sec:.1}s", s.history_boot_time))
            .unwrap_or_else(|| "—".to_string());

        let mut card_body = v_flex()
            .flex_1()
            .p_3()
            .gap_1p5()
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
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!("kernel {}", snap.kernel_version)),
                            )
                            .children(is_current.then(|| {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(p.accent.opacity(0.16))
                                    .border_1()
                                    .border_color(p.accent.opacity(0.4))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.accent)
                                    .child(s.history_current_boot)
                            })),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(ts_display),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(p.surface_code)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(boot_str),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.fail)
                            .child(format!("{} {}", snap.failing_checks.len(), s.fail_short)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.warn)
                            .child(format!("{} {}", snap.warning_checks.len(), s.warn_short)),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(p.border_strong)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((snap.health_score as f32) / 100.0))
                                    .rounded_full()
                                    .bg(score_bar_gradient(snap.health_score, p)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(format!("{}/100", snap.health_score)),
                    ),
            );

        if !snap.failing_checks.is_empty() {
            card_body = card_body.child(
                div()
                    .text_xs()
                    .text_color(p.fail)
                    .child(format!("FAIL: {}", snap.failing_checks.join(", "))),
            );
        }

        container = container.child(
            h_flex()
                .w_full()
                .rounded_xl()
                .overflow_hidden()
                .bg(card_gradient(accent, is_current, p))
                .border_1()
                .border_color(if is_current {
                    p.accent.opacity(0.4)
                } else {
                    p.border
                })
                .child(div().w(px(4.)).h_full().bg(accent))
                .child(card_body),
        );
    }

    container
}
