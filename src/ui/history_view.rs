use gpui_kit::{
    component::{h_flex, v_flex},
    *,
};

use crate::i18n;
use crate::ui::SysvetView;
use crate::ui::theme::{mono_font, pill_badge, score_color, section_label, theme};

pub fn render_history(view: &SysvetView, cx: &App) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);
    let current_boot = view
        .report
        .as_ref()
        .map(|r| r.system.boot_id.as_str())
        .unwrap_or("");

    let container = v_flex()
        .w_full()
        .gap_2()
        .child(section_label(s.history_title, t));

    if view.history.is_empty() {
        return container.child(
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
                .child(s.history_empty),
        );
    }

    let mut table = v_flex()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle);

    for snap in &view.history {
        let is_current = !current_boot.is_empty() && snap.boot_id == current_boot;
        let accent = if !snap.failing_checks.is_empty() {
            t.danger
        } else if !snap.warning_checks.is_empty() {
            t.warning
        } else {
            t.success
        };

        let ts_short = snap.timestamp.replace('T', " ");
        let ts_display = ts_short.get(0..19).unwrap_or(&ts_short).to_string();
        let boot_str = snap
            .boot_seconds
            .map(|sec| format!("{} {sec:.1}s", s.history_boot_time))
            .unwrap_or_else(|| "—".to_string());

        let mut row_body = v_flex()
            .flex_1()
            .min_w_0()
            .px_3()
            .py_2()
            .gap_1()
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
                                    .font_family(mono.clone())
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(format!("kernel {}", snap.kernel_version)),
                            )
                            .children(is_current.then(|| {
                                pill_badge(s.history_current_boot, t.accent, None)
                            })),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_muted)
                                    .child(ts_display),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py(px(1.))
                                    .rounded_sm()
                                    .bg(t.bg_elevated)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .font_family(mono.clone())
                                    .text_size(px(10.))
                                    .text_color(t.text_secondary)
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
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.danger)
                            .child(format!("{} {}", snap.failing_checks.len(), s.fail_short)),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.warning)
                            .child(format!("{} {}", snap.warning_checks.len(), s.warn_short)),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .h(px(4.))
                            .rounded_sm()
                            .bg(t.border_subtle)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((snap.health_score as f32) / 100.0))
                                    .bg(score_color(snap.health_score, t)),
                            ),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(accent)
                            .child(format!("{}/100", snap.health_score)),
                    ),
            );

        if !snap.failing_checks.is_empty() {
            row_body = row_body.child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(11.))
                    .text_color(t.danger)
                    .child(format!("FAIL: {}", snap.failing_checks.join(", "))),
            );
        }

        table = table.child(
            h_flex()
                .w_full()
                .bg(if is_current {
                    t.bg_elevated
                } else {
                    t.bg_surface
                })
                .border_b_1()
                .border_color(t.border_subtle)
                .child(div().w(px(2.)).flex_shrink_0().h_full().bg(accent))
                .child(row_body),
        );
    }

    container.child(table)
}
