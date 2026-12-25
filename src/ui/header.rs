use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    *,
};

use crate::i18n;
use crate::ui::SysvetView;

pub fn render_header(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let theme = cx.theme();
    let card_bg = theme.secondary;
    let border = theme.border;
    let muted = theme.muted_foreground;
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let (fail, warn, pass) = view.active_severity_counts();
    let (status_label, status_color) = if view.scanning && view.report.is_none() {
        (s.scanning, theme.primary)
    } else if fail > 0 {
        (s.status_issues, theme.danger)
    } else if warn > 0 {
        (s.status_attention, theme.warning)
    } else {
        (s.status_healthy, theme.success)
    };

    let sys_meta = match &view.report {
        Some(r) => format!(
            "{}  •  kernel {}  •  {}ms",
            r.system.distro_name, r.system.kernel_version, r.duration_ms
        ),
        None => s.scanning_hint.to_string(),
    };

    let mut container = v_flex()
        .w_full()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(card_bg)
        .border_1()
        .border_color(border)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(div().size(px(10.)).rounded_full().bg(status_color))
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .child(status_label),
                                ),
                        )
                        .child(div().text_xs().text_color(muted).child(sys_meta)),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(count_pill(s.fail_short, fail, theme.danger))
                        .child(count_pill(s.warn_short, warn, theme.warning))
                        .child(count_pill(s.pass_short, pass, theme.success))
                        .child(
                            Button::new("rescan-btn")
                                .small()
                                .primary()
                                .disabled(view.scanning)
                                .label(if view.scanning { s.scanning } else { s.rescan })
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.trigger_scan(cx);
                                })),
                        ),
                ),
        );

    if let Some(report) = &view.report {
        let diff_banner = match &report.boot_diff {
            Some(diff) if diff.has_any_changes() => {
                let lines = diff.summary_lines();
                let accent = if diff.has_regressions() {
                    theme.warning
                } else {
                    theme.primary
                };
                Some(
                    v_flex()
                        .w_full()
                        .mt_1()
                        .p_2p5()
                        .rounded_md()
                        .border_1()
                        .border_color(accent)
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(s.changes_since_boot),
                        )
                        .children(lines.into_iter().map(|line| {
                            div().text_xs().child(format!("• {line}"))
                        })),
                )
            }
            Some(_) => Some(
                div()
                    .w_full()
                    .text_xs()
                    .text_color(muted)
                    .child(s.no_boot_changes),
            ),
            None => Some(
                div()
                    .w_full()
                    .text_xs()
                    .text_color(muted)
                    .child(s.first_boot_snapshot),
            ),
        };

        if let Some(banner) = diff_banner {
            container = container.child(banner);
        }
    }

    container
}

fn count_pill(label: &str, count: usize, color: Hsla) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_0p5()
        .rounded_full()
        .border_1()
        .border_color(color)
        .child(div().size(px(7.)).rounded_full().bg(color))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .child(format!("{count} {label}")),
        )
}
