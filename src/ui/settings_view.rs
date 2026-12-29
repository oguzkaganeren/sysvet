use gpui_kit::{
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        switch::Switch,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::settings::{Language, NotifyLevel, ThemePreference};
use crate::ui::SysvetView;
use crate::ui::theme::{mono_font, section_label, theme};

pub fn render_settings(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let ignored = view.settings.ignored_checks.clone();

    v_flex()
        .w_full()
        .gap_3()
        .child(
            v_flex()
                .w_full()
                .gap_1p5()
                .child(section_label(s.settings_title, t))
                .child(
                    v_flex()
                        .w_full()
                        .rounded_md()
                        .overflow_hidden()
                        .bg(t.bg_surface)
                        .border_1()
                        .border_color(t.border_subtle)
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .px_3()
                                .py_2p5()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .border_b_1()
                                .border_color(t.border_subtle)
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(s.settings_language),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(t.text_muted)
                                                .child(s.settings_language_desc),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .p_0p5()
                                        .rounded_sm()
                                        .bg(t.bg_elevated)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .gap_0p5()
                                        .child({
                                            let btn = Button::new("lang-en").xsmall().label("English");
                                            let btn = if lang == Language::En {
                                                btn.primary()
                                            } else {
                                                btn.ghost()
                                            };
                                            btn.on_click(cx.listener(|view, _, _, cx| {
                                                view.set_language(Language::En, cx);
                                            }))
                                        })
                                        .child({
                                            let btn = Button::new("lang-tr").xsmall().label("Türkçe");
                                            let btn = if lang == Language::Tr {
                                                btn.primary()
                                            } else {
                                                btn.ghost()
                                            };
                                            btn.on_click(cx.listener(|view, _, _, cx| {
                                                view.set_language(Language::Tr, cx);
                                            }))
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .px_3()
                                .py_2p5()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .border_b_1()
                                .border_color(t.border_subtle)
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(s.settings_theme),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(t.text_muted)
                                                .child(s.settings_theme_desc),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .p_0p5()
                                        .rounded_sm()
                                        .bg(t.bg_elevated)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .gap_0p5()
                                        .child({
                                            let btn = Button::new("theme-dark")
                                                .xsmall()
                                                .icon(IconName::Moon)
                                                .label(s.theme_dark);
                                            let btn = if view.settings.theme == ThemePreference::Dark
                                            {
                                                btn.primary()
                                            } else {
                                                btn.ghost()
                                            };
                                            btn.on_click(cx.listener(|view, _, window, cx| {
                                                view.set_theme(ThemePreference::Dark, window, cx);
                                            }))
                                        })
                                        .child({
                                            let btn = Button::new("theme-light")
                                                .xsmall()
                                                .icon(IconName::Sun)
                                                .label(s.theme_light);
                                            let btn =
                                                if view.settings.theme == ThemePreference::Light {
                                                    btn.primary()
                                                } else {
                                                    btn.ghost()
                                                };
                                            btn.on_click(cx.listener(|view, _, window, cx| {
                                                view.set_theme(ThemePreference::Light, window, cx);
                                            }))
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .px_3()
                                .py_2p5()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .border_b_1()
                                .border_color(t.border_subtle)
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(s.settings_autostart),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(t.text_muted)
                                                .child(s.settings_autostart_desc),
                                        ),
                                )
                                .child(
                                    Switch::new("autostart-switch")
                                        .checked(view.settings.check_on_login)
                                        .on_click(cx.listener(|view, checked: &bool, window, cx| {
                                            view.set_autostart(*checked, window, cx);
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .px_3()
                                .py_2p5()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    v_flex()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(s.settings_notify_level),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(t.text_muted)
                                                .child(s.settings_notify_desc),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .p_0p5()
                                        .rounded_sm()
                                        .bg(t.bg_elevated)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .flex_wrap()
                                        .gap_0p5()
                                        .children(
                                            [
                                                NotifyLevel::RegressionsOnly,
                                                NotifyLevel::WarningsAndErrors,
                                                NotifyLevel::ErrorsOnly,
                                            ]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(idx, level)| {
                                                let btn = Button::new(("notify-level", idx))
                                                    .xsmall()
                                                    .label(i18n::notify_level_label(lang, level));
                                                let btn = if view.settings.notify_level == level {
                                                    btn.primary()
                                                } else {
                                                    btn.ghost()
                                                };
                                                btn.on_click(cx.listener(move |view, _, _, cx| {
                                                    view.set_notify_level(level, cx);
                                                }))
                                            }),
                                        ),
                                ),
                        ),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .gap_1p5()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(section_label(s.settings_ignored_title, t))
                        .when(!ignored.is_empty(), |el| {
                            el.child(
                                Button::new("clear-ignored-btn")
                                    .xsmall()
                                    .ghost()
                                    .label(s.settings_clear_ignored)
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.clear_ignored(cx);
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .px_3()
                        .py_2p5()
                        .rounded_md()
                        .bg(t.bg_surface)
                        .border_1()
                        .border_color(t.border_subtle)
                        .child(if ignored.is_empty() {
                            div()
                                .text_size(px(11.))
                                .text_color(t.text_muted)
                                .child(s.settings_ignored_empty)
                                .into_any_element()
                        } else {
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .gap_1p5()
                                .children(ignored.into_iter().enumerate().map(|(idx, id)| {
                                    let id_restore = id.clone();
                                    h_flex()
                                        .id(("restore-ignored", idx))
                                        .px_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(t.bg_elevated)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .hover(move |st| st.bg(t.bg_hover))
                                        .items_center()
                                        .gap_1p5()
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.toggle_ignore(&id_restore, cx);
                                        }))
                                        .child(
                                            div()
                                                .font_family(mono.clone())
                                                .text_size(px(11.))
                                                .text_color(t.text_secondary)
                                                .child(id),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(t.text_muted)
                                                .child("×"),
                                        )
                                }))
                                .into_any_element()
                        }),
                ),
        )
}
