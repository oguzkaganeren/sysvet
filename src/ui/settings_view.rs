use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        switch::Switch,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::settings::{Language, NotifyLevel};
use crate::ui::SysvetView;

pub fn render_settings(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let theme = cx.theme();
    let bg = theme.secondary;
    let border = theme.border;
    let muted = theme.muted_foreground;
    let lang = view.settings.language;
    let s = i18n::tr(lang);

    let ignored = view.settings.ignored_checks.clone();

    v_flex()
        .w_full()
        .gap_3()
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(s.settings_title),
        )
        .child(
            v_flex()
                .w_full()
                .p_3()
                .gap_3()
                .rounded_lg()
                .bg(bg)
                .border_1()
                .border_color(border)
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(s.settings_language),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(s.settings_language_desc),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .child({
                                    let btn = Button::new("lang-en").small().label("English");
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
                                    let btn = Button::new("lang-tr").small().label("Türkçe");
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
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(s.settings_autostart),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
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
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(s.settings_notify_level),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(s.settings_notify_desc),
                                ),
                        )
                        .child(
                            h_flex().flex_wrap().gap_1p5().children(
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
        )
        .child(
            v_flex()
                .w_full()
                .p_3()
                .gap_2()
                .rounded_lg()
                .bg(bg)
                .border_1()
                .border_color(border)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(s.settings_ignored_title),
                        )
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
                .child(if ignored.is_empty() {
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(s.settings_ignored_empty)
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .gap_1p5()
                        .children(ignored.into_iter().enumerate().map(|(idx, id)| {
                            let id_restore = id.clone();
                            Button::new(("restore-ignored", idx))
                                .xsmall()
                                .ghost()
                                .label(format!("{id} ×"))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.toggle_ignore(&id_restore, cx);
                                }))
                        }))
                        .into_any_element()
                }),
        )
}
