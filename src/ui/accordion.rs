use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    prelude::FluentBuilder as _,
    *,
};

use crate::ui::theme::Palette;

/// Progressive-disclosure accordion card matching the `sysinfo_view.rs` design language.
#[allow(clippy::too_many_arguments)]
pub fn render_accordion(
    id: impl Into<ElementId>,
    icon: IconName,
    title: impl Into<SharedString>,
    summary: impl Into<SharedString>,
    badge: Option<(String, Hsla)>,
    expanded: bool,
    p: Palette,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    body: Option<AnyElement>,
) -> AnyElement {
    let mut card = v_flex()
        .w_full()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(if expanded { p.border_strong } else { p.border })
        .child(
            h_flex()
                .id(id)
                .w_full()
                .px_3()
                .py_2p5()
                .cursor_pointer()
                .items_center()
                .justify_between()
                .gap_3()
                .on_click(on_toggle)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .p_1p5()
                                .rounded_md()
                                .bg(p.surface_code)
                                .border_1()
                                .border_color(p.border)
                                .child(Icon::new(icon).size(px(14.)).text_color(if expanded {
                                    p.accent
                                } else {
                                    p.text_muted
                                })),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(title.into()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(summary.into()),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_2()
                        .when_some(badge, |el, (label, color)| {
                            el.child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(color.opacity(0.14))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(color)
                                    .child(label),
                            )
                        })
                        .child(
                            Icon::new(if expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .size(px(14.))
                            .text_color(p.text_dim),
                        ),
                ),
        );

    if expanded && let Some(inner) = body {
        card = card.child(
            div()
                .w_full()
                .border_t_1()
                .border_color(p.border)
                .p_3()
                .child(inner),
        );
    }

    card.into_any_element()
}
