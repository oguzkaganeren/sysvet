use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    *,
};

use crate::i18n;
use crate::model::{Category, CheckResult, Severity};
use crate::ui::cards::render_check_card;
use crate::ui::theme::{category_icon, palette, score_color};
use crate::ui::{ActiveTab, SysvetView};

pub fn render_overview(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let lang = view.settings.language;
    let s = i18n::tr(lang);
    let is_arch = view
        .report
        .as_ref()
        .is_some_and(|r| r.system.is_arch_based);

    let (fail, warn, pass) = view.active_severity_counts();
    let score = view
        .report
        .as_ref()
        .map(|r| r.health_score(&view.settings.ignored_checks))
        .unwrap_or(100);
    let sc_color = score_color(score, p);

    let kpi_strip = h_flex()
        .w_full()
        .flex_wrap()
        .gap_2p5()
        .child(
            v_flex()
                .w(px(170.))
                .flex_grow(1.0)
                .p_3()
                .gap_1p5()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_dim)
                        .child(if fail > 0 {
                            s.status_issues
                        } else if warn > 0 {
                            s.status_attention
                        } else {
                            s.status_healthy
                        }),
                )
                .child(
                    h_flex()
                        .items_baseline()
                        .gap_1()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(sc_color)
                                .child(format!("{score}")),
                        )
                        .child(div().text_xs().text_color(p.text_dim).child("/ 100")),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(p.border)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative((score as f32) / 100.0))
                                .rounded_full()
                                .bg(sc_color),
                        ),
                ),
        )
        .child(kpi_card(s.fail_short, fail, if fail > 0 { p.fail } else { p.text_muted }, p))
        .child(kpi_card(s.warn_short, warn, if warn > 0 { p.warn } else { p.text_muted }, p))
        .child(kpi_card(s.pass_short, pass, p.pass, p));

    let mut categories = vec![
        Category::BootAndKernel,
        Category::DriversAndHardware,
        Category::Performance,
        Category::Storage,
        Category::Security,
        Category::SystemHygiene,
    ];
    if is_arch {
        categories.push(Category::Packages);
    }

    let category_grid = h_flex()
        .w_full()
        .flex_wrap()
        .gap_2()
        .children(categories.into_iter().enumerate().map(|(idx, cat)| {
            let (fails, warns, total) = view.category_stats(cat);
            let accent = if fails > 0 {
                p.fail
            } else if warns > 0 {
                p.warn
            } else {
                p.pass
            };
            let status_text = if fails > 0 {
                format!("{fails} {}", s.fail_short)
            } else if warns > 0 {
                format!("{warns} {}", s.warn_short)
            } else {
                format!("{} ({total})", s.cat_healthy)
            };

            div()
                .id(("cat-tile", idx))
                .w(px(176.))
                .flex_grow(1.0)
                .cursor_pointer()
                .rounded_lg()
                .p_3()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.active_tab = ActiveTab::Category(cat);
                    cx.notify();
                }))
                .child(
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            Icon::new(category_icon(cat))
                                                .size(px(14.))
                                                .text_color(p.text_muted),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child(i18n::category_label(lang, cat)),
                                        ),
                                )
                                .child(
                                    Icon::new(IconName::ChevronRight)
                                        .size(px(12.))
                                        .text_color(p.text_dim),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(div().size(px(6.)).rounded_full().bg(accent))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(accent)
                                        .child(status_text),
                                ),
                        ),
                )
        }));

    let attention: Vec<&CheckResult> = view
        .report
        .as_ref()
        .map(|r| {
            r.checks
                .iter()
                .filter(|c| c.severity >= Severity::Warn && !view.settings.is_ignored(&c.id))
                .collect()
        })
        .unwrap_or_default();

    let mut content = v_flex()
        .w_full()
        .gap_4()
        .child(kpi_strip)
        .child(
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_dim)
                        .child(s.section_categories),
                )
                .child(category_grid),
        );

    if attention.is_empty() {
        content = content.child(
            h_flex()
                .w_full()
                .p_3p5()
                .gap_3()
                .items_center()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(IconName::Check).size(px(18.)).text_color(p.pass))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(s.all_clear_title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child(s.all_clear_desc),
                        ),
                ),
        );
    } else {
        let mut issues_col = v_flex().w_full().gap_2().child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_dim)
                .child(format!("{} ({})", s.section_attention, attention.len())),
        );
        for (idx, check) in attention.into_iter().enumerate() {
            issues_col = issues_col.child(render_check_card(view, idx, check, cx));
        }
        content = content.child(issues_col);
    }

    content
}

fn kpi_card(label: &str, value: usize, value_color: Hsla, p: crate::ui::theme::Palette) -> impl IntoElement {
    v_flex()
        .w(px(130.))
        .flex_grow(1.0)
        .p_3()
        .gap_1()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_dim)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(format!("{value}")),
        )
}
