use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::ui::theme::{format_uptime, palette};
use crate::ui::{ActiveTab, MonitorSubTab, SysvetView};

pub fn render_header(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let page_title = match view.active_tab {
        ActiveTab::Overview => s.nav_overview,
        ActiveTab::Monitor => s.nav_monitor,
        ActiveTab::Cleaner => s.nav_cleaner,
        ActiveTab::Storage => s.nav_storage,
        ActiveTab::Services => s.nav_services,
        ActiveTab::Diagnostics => s.nav_diagnostics,
        ActiveTab::Settings => s.nav_settings,
    };

    let sys_line = match &view.report {
        Some(r) => format!(
            "{}  ·  kernel {}  ·  {} {}",
            r.system.distro_name,
            r.system.kernel_version,
            s.uptime_label,
            format_uptime(r.system.uptime_secs),
        ),
        None => s.scanning_hint.to_string(),
    };

    let mut header = v_flex()
        .w_full()
        .gap_2p5()
        .pb_2()
        .border_b_1()
        .border_color(p.border)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(page_title),
                        )
                        .child(
                            h_flex()
                                .id("header-sys-line")
                                .cursor_pointer()
                                .items_center()
                                .gap_1()
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Monitor;
                                    view.monitor_sub = MonitorSubTab::Specs;
                                    cx.notify();
                                }))
                                .child(div().text_xs().text_color(p.text_muted).child(sys_line))
                                .when(view.report.is_some(), |el| {
                                    el.child(
                                        Icon::new(IconName::ChevronRight)
                                            .size(px(11.))
                                            .text_color(p.text_dim),
                                    )
                                }),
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
        header = header.child(
            h_flex()
                .w_full()
                .rounded_lg()
                .overflow_hidden()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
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

    header
}
