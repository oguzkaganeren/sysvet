use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
    },
    *,
};

use crate::i18n;
use crate::ui::theme::palette;
use crate::ui::{ActiveTab, SysvetView};

pub fn render_header(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let page_title = match view.active_tab {
        ActiveTab::Overview => s.tab_all,
        ActiveTab::AllChecks => s.tab_diagnostics,
        ActiveTab::Category(cat) => i18n::category_label(lang, cat),
        ActiveTab::Maintenance => s.tab_maintenance,
        ActiveTab::Logs => s.tab_logs,
        ActiveTab::History => s.tab_history,
        ActiveTab::Settings => s.tab_settings,
    };

    let show_back = matches!(view.active_tab, ActiveTab::Category(_));

    h_flex()
        .w_full()
        .pb_2p5()
        .border_b_1()
        .border_color(p.border)
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .children(show_back.then(|| {
                    Button::new("back-analysis-btn")
                        .xsmall()
                        .ghost()
                        .label(format!("← {}", s.back_to_analysis))
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Overview;
                            cx.notify();
                        }))
                }))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(page_title),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .child(
                    Button::new("sub-copy-report-btn")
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
                    Button::new("sub-rescan-btn")
                        .xsmall()
                        .primary()
                        .icon(IconName::RefreshCw)
                        .disabled(view.scanning)
                        .label(if view.scanning { s.scanning } else { s.rescan })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.trigger_scan(cx);
                        })),
                ),
        )
}
