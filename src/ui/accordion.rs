use gpui_kit::{
    assets::IconName,
    component::{Icon, h_flex, v_flex},
    prelude::FluentBuilder as _,
    *,
};

use crate::ui::theme::{Theme, pill_badge};

/// Flat, hairline-bordered progressive-disclosure section following Technical Precision.
#[allow(clippy::too_many_arguments)]
pub fn render_accordion(
    id: impl Into<ElementId>,
    icon: IconName,
    title: impl Into<SharedString>,
    summary: impl Into<SharedString>,
    badge: Option<(String, Hsla)>,
    expanded: bool,
    t: Theme,
    mono: SharedString,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    body: Option<AnyElement>,
) -> AnyElement {
    let mut section = v_flex()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_surface)
        .border_1()
        .border_color(if expanded {
            t.border_strong
        } else {
            t.border_subtle
        })
        .child(
            h_flex()
                .id(id)
                .w_full()
                .min_h(px(36.))
                .pr_3()
                .cursor_pointer()
                .items_center()
                .justify_between()
                .gap_3()
                .bg(if expanded {
                    t.bg_elevated
                } else {
                    t.bg_surface
                })
                .hover(move |st| st.bg(t.bg_hover))
                .on_click(on_toggle)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2p5()
                        .py_1p5()
                        .child(
                            div()
                                .w(px(2.))
                                .h(px(20.))
                                .flex_shrink_0()
                                .bg(if expanded {
                                    t.accent
                                } else {
                                    gpui_kit::transparent_black()
                                }),
                        )
                        .child(
                            Icon::new(icon)
                                .size(px(14.))
                                .text_color(if expanded { t.accent } else { t.text_muted }),
                        )
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .flex_wrap()
                                .items_baseline()
                                .gap_x_2()
                                .gap_y_0p5()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(title.into()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(t.text_muted)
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
                            el.child(pill_badge(label, color, Some(mono)))
                        })
                        .child(
                            Icon::new(if expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .size(px(13.))
                            .text_color(t.text_muted),
                        ),
                ),
        );

    if expanded && let Some(inner) = body {
        section = section.child(
            div()
                .w_full()
                .border_t_1()
                .border_color(t.border_subtle)
                .p_3()
                .bg(t.bg_surface)
                .child(inner),
        );
    }

    section.into_any_element()
}
