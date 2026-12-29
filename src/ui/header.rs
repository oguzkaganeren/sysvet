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
use crate::ui::theme::{format_uptime, kbd_badge, mono_font, theme};
use crate::ui::{ActiveTab, MonitorSubTab, SysvetView};

pub fn render_header(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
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
            "{} · {} · {} {}",
            r.system.distro_name,
            r.system.kernel_version,
            s.uptime_label,
            format_uptime(r.system.uptime_secs),
        ),
        None => s.scanning_hint.to_string(),
    };

    let toolbar = h_flex()
        .w_full()
        .h_10()
        .flex_shrink_0()
        .px_4()
        .bg(t.bg_surface)
        .border_b_1()
        .border_color(t.border_subtle)
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2p5()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(page_title),
                )
                .child(div().w(px(1.)).h(px(14.)).flex_shrink_0().bg(t.border_subtle))
                .child(
                    h_flex()
                        .id("header-sys-line")
                        .min_w_0()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .cursor_pointer()
                        .items_center()
                        .gap_1()
                        .hover(move |st| st.bg(t.bg_hover))
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Monitor;
                            view.monitor_sub = MonitorSubTab::Specs;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(sys_line),
                        )
                        .when(view.report.is_some(), |el| {
                            el.child(
                                Icon::new(IconName::ChevronRight)
                                    .size(px(11.))
                                    .text_color(t.text_muted),
                            )
                        }),
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap_1p5()
                .child(
                    Button::new("copy-report-btn")
                        .xsmall()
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
                        .xsmall()
                        .primary()
                        .icon(IconName::RefreshCw)
                        .disabled(view.scanning)
                        .label(if view.scanning { s.scanning } else { s.rescan })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.trigger_scan(cx);
                        })),
                )
                .child(kbd_badge("Ctrl+R", t, mono)),
        );

    let mut header = v_flex().w_full().flex_shrink_0().child(toolbar);

    if let Some(report) = &view.report
        && let Some(diff) = &report.boot_diff
        && diff.has_any_changes()
    {
        let lines = diff.summary_lines();
        let accent = if diff.has_regressions() {
            t.warning
        } else {
            t.accent
        };
        header = header.child(
            h_flex()
                .w_full()
                .bg(t.bg_elevated)
                .border_b_1()
                .border_color(t.border_subtle)
                .child(div().w(px(2.)).flex_shrink_0().h_full().bg(accent))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .px_4()
                        .py_1p5()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(s.changes_since_boot),
                        )
                        .children(lines.into_iter().map(|line| {
                            div()
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(format!("• {line}"))
                        })),
                ),
        );
    }

    header
}
