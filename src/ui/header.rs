use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    *,
};

use crate::i18n;
use crate::ui::SysvetView;
use crate::ui::theme::{format_uptime, hero_gradient, palette, score_bar_gradient};

pub fn render_header(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let (fail, warn, pass) = view.active_severity_counts();
    let score = view
        .report
        .as_ref()
        .map(|r| r.health_score(&view.settings.ignored_checks))
        .unwrap_or(100);

    let (status_label, status_color, status_icon) = if view.scanning && view.report.is_none() {
        (s.scanning, p.accent, IconName::RefreshCw)
    } else if fail > 0 {
        (s.status_issues, p.fail, IconName::CircleX)
    } else if warn > 0 {
        (s.status_attention, p.warn, IconName::Activity)
    } else {
        (s.status_healthy, p.pass, IconName::Check)
    };

    let sys_line = match &view.report {
        Some(r) => format!(
            "{}  •  kernel {}  •  {} {}  •  {} {}, {} {}, {} {}",
            r.system.distro_name,
            r.system.kernel_version,
            s.uptime_label,
            format_uptime(r.system.uptime_secs),
            fail,
            s.fail_short,
            warn,
            s.warn_short,
            pass,
            s.pass_short,
        ),
        None => s.scanning_hint.to_string(),
    };

    let mut hero = v_flex()
        .w_full()
        .gap_2p5()
        .p_3p5()
        .rounded_xl()
        .bg(hero_gradient(status_color, p))
        .border_1()
        .border_color(status_color.opacity(0.22))
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            v_flex()
                                .w(px(62.))
                                .py_1p5()
                                .px_2()
                                .rounded_lg()
                                .bg(p.surface_code.opacity(0.85))
                                .border_1()
                                .border_color(status_color.opacity(0.35))
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(status_color)
                                        .child(if view.report.is_some() {
                                            format!("{score}")
                                        } else {
                                            "--".to_string()
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(3.5))
                                        .rounded_full()
                                        .bg(p.border_strong)
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative((score as f32) / 100.0))
                                                .rounded_full()
                                                .bg(score_bar_gradient(score, p)),
                                        ),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            Icon::new(status_icon)
                                                .size(px(15.))
                                                .text_color(status_color),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.text)
                                                .child(status_label),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(sys_line),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("copy-report-btn")
                                .small()
                                .ghost()
                                .icon(IconName::Copy)
                                .disabled(view.report.is_none())
                                .label(s.copy_report)
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.copy_markdown_report(window, cx);
                                })),
                        )
                        .child(
                            Button::new("rescan-btn")
                                .small()
                                .primary()
                                .icon(IconName::RefreshCw)
                                .disabled(view.scanning)
                                .label(if view.scanning { s.scanning } else { s.rescan })
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.trigger_scan(cx);
                                })),
                        ),
                ),
        );

    if let Some(report) = &view.report
        && let Some(diff) = &report.boot_diff
        && diff.has_any_changes()
    {
        let lines = diff.summary_lines();
        let accent = if diff.has_regressions() {
            p.warn
        } else {
            p.accent
        };
        hero = hero.child(
            h_flex()
                .w_full()
                .rounded_lg()
                .overflow_hidden()
                .bg(p.surface_code.opacity(0.65))
                .border_1()
                .border_color(accent.opacity(0.3))
                .child(div().w(px(3.)).h_full().bg(accent))
                .child(
                    v_flex()
                        .flex_1()
                        .p_2()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(s.changes_since_boot),
                        )
                        .children(lines.into_iter().map(|line| {
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(format!("• {line}"))
                        })),
                ),
        );
    }

    hero
}
