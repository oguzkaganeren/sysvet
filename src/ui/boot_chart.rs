use gpui_kit::{
    component::{h_flex, v_flex},
    *,
};

use crate::model::BootUnitTiming;
use crate::ui::SysvetView;
use crate::ui::theme::{Theme, mono_font, theme};

pub fn render_boot_chart(view: &SysvetView, cx: &App) -> Option<AnyElement> {
    let units = &view.report.as_ref()?.slowest_boot_units;
    if units.is_empty() {
        return None;
    }

    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let max_ms = units.iter().map(|u| u.duration_ms).max().unwrap_or(1).max(1);

    let panel = v_flex()
        .w_full()
        .rounded_sm()
        .overflow_hidden()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(
            h_flex()
                .w_full()
                .px_2p5()
                .py_1p5()
                .border_b_1()
                .border_color(t.border_subtle)
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.))
                        .text_color(t.text_muted)
                        .child("systemd-analyze blame"),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.))
                        .text_color(t.text_muted)
                        .child(format!("{} units", units.len())),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .p_2p5()
                .gap_2()
                .children(units.iter().map(|u| render_bar_row(u, max_ms, t, mono.clone()))),
        );

    Some(panel.into_any_element())
}

fn render_bar_row(
    item: &BootUnitTiming,
    max_ms: u64,
    t: Theme,
    mono: SharedString,
) -> impl IntoElement {
    let ratio = (item.duration_ms as f32 / max_ms as f32).clamp(0.03, 1.0);
    let (bar_color, label_color) = if item.duration_ms >= 5000 {
        (t.danger, t.danger)
    } else if item.duration_ms >= 1500 {
        (t.warning, t.warning)
    } else {
        (t.accent, t.text_secondary)
    };

    v_flex()
        .w_full()
        .gap_1()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(t.text_primary)
                        .child(item.unit.clone()),
                )
                .child(
                    div()
                        .font_family(mono)
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(label_color)
                        .child(format_duration_ms(item.duration_ms)),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(4.))
                .rounded_sm()
                .bg(t.border_subtle)
                .overflow_hidden()
                .child(div().h_full().w(relative(ratio)).bg(bar_color)),
        )
}

fn format_duration_ms(ms: u64) -> String {
    if ms >= 1000 {
        format!("{:.2}s", ms as f64 / 1000.0)
    } else {
        format!("{ms}ms")
    }
}
