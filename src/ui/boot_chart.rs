use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    *,
};

use crate::i18n;
use crate::model::BootUnitTiming;
use crate::ui::SysvetView;
use crate::ui::theme::{card_gradient, palette};

pub fn render_boot_chart(view: &SysvetView) -> Option<AnyElement> {
    let units = &view.report.as_ref()?.slowest_boot_units;
    if units.is_empty() {
        return None;
    }

    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);
    let max_ms = units.iter().map(|u| u.duration_ms).max().unwrap_or(1).max(1);

    let card = v_flex()
        .w_full()
        .p_3()
        .gap_2p5()
        .rounded_xl()
        .bg(card_gradient(p.accent, false, p))
        .border_1()
        .border_color(p.border)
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
                            Icon::new(IconName::Cpu)
                                .size(px(15.))
                                .text_color(p.accent),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(s.boot_chart_title),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_dim)
                        .child("systemd-analyze blame"),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .gap_2()
                .children(units.iter().map(|u| render_bar_row(u, max_ms, p))),
        );

    Some(card.into_any_element())
}

fn render_bar_row(
    item: &BootUnitTiming,
    max_ms: u64,
    p: crate::ui::theme::Palette,
) -> impl IntoElement {
    let ratio = (item.duration_ms as f32 / max_ms as f32).clamp(0.03, 1.0);
    let (bar_start, bar_end, label_color) = if item.duration_ms >= 5000 {
        (p.fail, p.warn, p.fail)
    } else if item.duration_ms >= 1500 {
        (p.warn, rgb(0xfbbf24).into(), p.warn)
    } else {
        (p.accent, p.pass, p.text_muted)
    };

    let bar_bg = linear_gradient(
        90.0,
        linear_color_stop(bar_start, 0.0),
        linear_color_stop(bar_end, 1.0),
    );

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
                        .text_xs()
                        .text_color(p.text)
                        .child(item.unit.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(label_color)
                        .child(format_duration_ms(item.duration_ms)),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(7.))
                .rounded_full()
                .bg(p.surface_code)
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .child(div().h_full().w(relative(ratio)).rounded_full().bg(bar_bg)),
        )
}

fn format_duration_ms(ms: u64) -> String {
    if ms >= 1000 {
        format!("{:.2}s", ms as f64 / 1000.0)
    } else {
        format!("{ms}ms")
    }
}
