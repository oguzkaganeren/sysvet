use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::Input,
        scroll::ScrollableElement as _,
        switch::Switch,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::services::{self, ServiceAction, UnitScope};
use crate::ui::theme::palette;
use crate::ui::{RefreshTarget, ServiceFilter, ServicesSubTab, SysvetView};

const SERVICES_PREVIEW_LIMIT: usize = 40;

pub fn render_services(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let sub_bar = h_flex()
        .p_0p5()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .gap_1()
        .child({
            let b = Button::new("svc-sub-units").xsmall().label(s.svc_sub_units);
            let b = if view.services_sub == ServicesSubTab::Units {
                b.primary()
            } else {
                b.ghost()
            };
            b.on_click(cx.listener(|view, _, _, cx| {
                view.services_sub = ServicesSubTab::Units;
                cx.notify();
            }))
        })
        .child({
            let b = Button::new("svc-sub-startup").xsmall().label(s.svc_sub_startup);
            let b = if view.services_sub == ServicesSubTab::Startup {
                b.primary()
            } else {
                b.ghost()
            };
            b.on_click(cx.listener(|view, _, _, cx| {
                view.services_sub = ServicesSubTab::Startup;
                cx.notify();
            }))
        });

    let body = match view.services_sub {
        ServicesSubTab::Units => render_units(view, cx).into_any_element(),
        ServicesSubTab::Startup => render_startup(view, cx).into_any_element(),
    };

    v_flex().w_full().gap_3().child(h_flex().child(sub_bar)).child(body)
}

fn render_units(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);
    let is_running = view.is_task_running();

    let failed_count = view.services_list.iter().filter(|u| u.is_failed()).count();

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    h_flex()
                        .p_0p5()
                        .rounded_md()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .gap_0p5()
                        .child({
                            let b = Button::new("svc-scope-sys").xsmall().label(s.svc_scope_system);
                            let b = if view.service_scope == UnitScope::System {
                                b.primary()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.show_all_services = false;
                                view.expanded_service_unit = None;
                                view.set_service_scope(UnitScope::System, cx);
                            }))
                        })
                        .child({
                            let b = Button::new("svc-scope-usr").xsmall().label(s.svc_scope_user);
                            let b = if view.service_scope == UnitScope::User {
                                b.primary()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.show_all_services = false;
                                view.expanded_service_unit = None;
                                view.set_service_scope(UnitScope::User, cx);
                            }))
                        }),
                )
                .child(
                    h_flex()
                        .p_0p5()
                        .rounded_md()
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .gap_0p5()
                        .child({
                            let lbl = if failed_count > 0 {
                                format!("{} ({failed_count})", s.svc_filter_failed)
                            } else {
                                s.svc_filter_failed.to_string()
                            };
                            let b = Button::new("svc-flt-fail").xsmall().label(lbl);
                            let b = if view.service_filter == ServiceFilter::Failed {
                                b.danger()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.service_filter = ServiceFilter::Failed;
                                view.show_all_services = false;
                                cx.notify();
                            }))
                        })
                        .child({
                            let b = Button::new("svc-flt-active").xsmall().label(s.svc_filter_active);
                            let b = if view.service_filter == ServiceFilter::Active {
                                b.primary()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.service_filter = ServiceFilter::Active;
                                view.show_all_services = false;
                                cx.notify();
                            }))
                        })
                        .child({
                            let b = Button::new("svc-flt-en").xsmall().label(s.svc_filter_enabled);
                            let b = if view.service_filter == ServiceFilter::Enabled {
                                b.primary()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.service_filter = ServiceFilter::Enabled;
                                view.show_all_services = false;
                                cx.notify();
                            }))
                        })
                        .child({
                            let b = Button::new("svc-flt-all").xsmall().label(s.svc_filter_all);
                            let b = if view.service_filter == ServiceFilter::All {
                                b.primary()
                            } else {
                                b.ghost()
                            };
                            b.on_click(cx.listener(|view, _, _, cx| {
                                view.service_filter = ServiceFilter::All;
                                view.show_all_services = false;
                                cx.notify();
                            }))
                        }),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .child(div().w(px(170.)).child(Input::new(&view.search_input).small()))
                .child(
                    Button::new("svc-refresh")
                        .xsmall()
                        .ghost()
                        .icon(IconName::RefreshCw)
                        .disabled(view.services_loading)
                        .label(s.refresh)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.refresh_services(cx);
                        })),
                ),
        );

    let mut page = v_flex().w_full().gap_2().child(toolbar);

    if let Some(err) = &view.services_error {
        return page.child(
            div()
                .w_full()
                .p_4()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.warn)
                .child(err.clone()),
        );
    }

    let query = view.search_query.trim().to_lowercase();
    let matched: Vec<_> = view
        .services_list
        .iter()
        .filter(|u| match view.service_filter {
            ServiceFilter::Failed => u.is_failed(),
            ServiceFilter::Active => u.is_active(),
            ServiceFilter::Enabled => u.is_enabled(),
            ServiceFilter::All => true,
        })
        .filter(|u| {
            if query.is_empty() {
                return true;
            }
            u.name.to_lowercase().contains(&query)
                || u.description.to_lowercase().contains(&query)
        })
        .collect();

    let total = matched.len();
    if total == 0 {
        return page.child(
            div()
                .w_full()
                .p_8()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_center()
                .text_xs()
                .text_color(p.text_muted)
                .child(s.svc_empty),
        );
    }

    page = page.child(
        div()
            .text_xs()
            .text_color(p.text_dim)
            .child(format!("{}  ·  {total}", s.svc_click_hint)),
    );

    let limit = if view.show_all_services || !query.is_empty() {
        total
    } else {
        SERVICES_PREVIEW_LIMIT
    };
    let scope = view.service_scope;

    let mut list_card = v_flex()
        .w_full()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .overflow_hidden();

    for (idx, unit) in matched.into_iter().take(limit).enumerate() {
        let dot_color = if unit.is_failed() {
            p.fail
        } else if unit.is_active() {
            p.pass
        } else {
            p.text_dim
        };

        let unit_toggle = unit.name.clone();
        let unit_start_stop = unit.name.clone();
        let unit_restart = unit.name.clone();
        let unit_enable = unit.name.clone();
        let unit_logs = unit.name.clone();
        let active = unit.is_active();
        let enabled = unit.is_enabled();
        let can_enable = unit.can_toggle_enable();
        let row_open = view.expanded_service_unit.as_deref() == Some(unit.name.as_str());
        let logs_open = view.expanded_service_log.as_deref() == Some(unit.name.as_str());

        list_card = list_card.child(
            v_flex()
                .w_full()
                .border_b_1()
                .border_color(p.border.opacity(0.5))
                .child(
                    h_flex()
                        .id(("svc-row", idx))
                        .w_full()
                        .px_3()
                        .py_2()
                        .cursor_pointer()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .bg(if row_open {
                            p.surface_code
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if view.expanded_service_unit.as_deref() == Some(unit_toggle.as_str()) {
                                view.expanded_service_unit = None;
                            } else {
                                view.expanded_service_unit = Some(unit_toggle.clone());
                            }
                            cx.notify();
                        }))
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(dot_color))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(unit.name.clone()),
                                )
                                .when(!unit.description.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(p.text_dim)
                                            .child(shorten_line(&unit.description, 56)),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(dot_color.opacity(0.14))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(dot_color)
                                        .child(unit.active_state.clone()),
                                )
                                .child(
                                    Icon::new(if row_open {
                                        IconName::ChevronUp
                                    } else {
                                        IconName::ChevronDown
                                    })
                                    .size(px(12.))
                                    .text_color(p.text_dim),
                                ),
                        ),
                )
                .when(row_open, |el| {
                    el.child(
                        v_flex()
                            .w_full()
                            .px_3()
                            .py_2p5()
                            .gap_2()
                            .bg(p.surface_code)
                            .border_t_1()
                            .border_color(p.border.opacity(0.6))
                            .when(!unit.description.is_empty(), |el2| {
                                el2.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(format!(
                                            "{}  ·  {} ({}) · boot: {}",
                                            unit.description,
                                            unit.active_state,
                                            unit.sub_state,
                                            unit.enabled_state
                                        )),
                                )
                            })
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        Button::new(("svc-ss", idx))
                                            .xsmall()
                                            .primary()
                                            .icon(if active {
                                                IconName::Square
                                            } else {
                                                IconName::Play
                                            })
                                            .disabled(is_running)
                                            .label(if active { s.svc_stop } else { s.svc_start })
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                let act = if active {
                                                    ServiceAction::Stop
                                                } else {
                                                    ServiceAction::Start
                                                };
                                                if let Some(spec) =
                                                    services::build_service_action_task(
                                                        scope,
                                                        &unit_start_stop,
                                                        act,
                                                    )
                                                {
                                                    view.run_in_app_task(
                                                        spec,
                                                        RefreshTarget::Services,
                                                        window,
                                                        cx,
                                                    );
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new(("svc-rst", idx))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::RotateCw)
                                            .disabled(is_running)
                                            .label(s.svc_restart)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                if let Some(spec) =
                                                    services::build_service_action_task(
                                                        scope,
                                                        &unit_restart,
                                                        ServiceAction::Restart,
                                                    )
                                                {
                                                    view.run_in_app_task(
                                                        spec,
                                                        RefreshTarget::Services,
                                                        window,
                                                        cx,
                                                    );
                                                }
                                            })),
                                    )
                                    .when(can_enable, |el2| {
                                        el2.child(
                                            Button::new(("svc-en", idx))
                                                .xsmall()
                                                .ghost()
                                                .disabled(is_running)
                                                .label(if enabled {
                                                    s.svc_disable
                                                } else {
                                                    s.svc_enable
                                                })
                                                .on_click(cx.listener(
                                                    move |view, _, window, cx| {
                                                        let act = if enabled {
                                                            ServiceAction::Disable
                                                        } else {
                                                            ServiceAction::Enable
                                                        };
                                                        if let Some(spec) =
                                                            services::build_service_action_task(
                                                                scope,
                                                                &unit_enable,
                                                                act,
                                                            )
                                                        {
                                                            view.run_in_app_task(
                                                                spec,
                                                                RefreshTarget::Services,
                                                                window,
                                                                cx,
                                                            );
                                                        }
                                                    },
                                                )),
                                        )
                                    })
                                    .child(
                                        Button::new(("svc-log", idx))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::FileText)
                                            .label(s.svc_logs)
                                            .on_click(cx.listener(move |view, _, _, cx| {
                                                view.toggle_service_logs(&unit_logs, cx);
                                            })),
                                    ),
                            )
                            .when(logs_open, |el2| {
                                let text = view.expanded_service_log_text.clone();
                                let copy_text = text.clone();
                                el2.child(
                                    v_flex()
                                        .w_full()
                                        .gap_1()
                                        .p_2()
                                        .rounded_md()
                                        .bg(p.canvas)
                                        .border_1()
                                        .border_color(p.border)
                                        .child(
                                            h_flex().w_full().justify_end().child(
                                                Button::new(("svc-log-copy", idx))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(IconName::Copy)
                                                    .label(s.copy_cmd)
                                                    .on_click(cx.listener(
                                                        move |view, _, window, cx| {
                                                            view.copy_command(
                                                                &copy_text, window, cx,
                                                            );
                                                        },
                                                    )),
                                            ),
                                        )
                                        .child(
                                            div()
                                                .id(("svc-log-scroll", idx))
                                                .w_full()
                                                .max_h(px(180.))
                                                .overflow_y_scrollbar()
                                                .child(v_flex().w_full().gap_0p5().children(
                                                    text.lines().map(|line| {
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .child(line.to_string())
                                                    }),
                                                )),
                                        ),
                                )
                            }),
                    )
                }),
        );
    }

    page = page.child(list_card);

    if total > SERVICES_PREVIEW_LIMIT && query.is_empty() {
        page = page.child(
            h_flex().w_full().justify_center().child(
                Button::new("svc-toggle-all")
                    .xsmall()
                    .ghost()
                    .label(if view.show_all_services {
                        s.show_less.to_string()
                    } else {
                        format!("{} {total}", s.show_all_prefix)
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.show_all_services = !view.show_all_services;
                        cx.notify();
                    })),
            ),
        );
    }

    page
}

fn render_startup(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().w(px(210.)).child(Input::new(&view.search_input).small()))
        .child(
            Button::new("startup-refresh")
                .xsmall()
                .ghost()
                .icon(IconName::RefreshCw)
                .label(s.refresh)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.refresh_startup_apps(cx);
                })),
        );

    let query = view.search_query.trim().to_lowercase();
    let apps: Vec<_> = view
        .startup_apps
        .iter()
        .filter(|a| {
            if query.is_empty() {
                return true;
            }
            a.name.to_lowercase().contains(&query)
                || a.comment.to_lowercase().contains(&query)
                || a.exec.to_lowercase().contains(&query)
        })
        .collect();

    let page = v_flex().w_full().gap_2p5().child(toolbar);

    if apps.is_empty() {
        return page.child(
            div()
                .w_full()
                .p_8()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_center()
                .text_xs()
                .text_color(p.text_muted)
                .child(s.svc_startup_empty),
        );
    }

    let mut list_card = v_flex()
        .w_full()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .overflow_hidden();

    for (idx, app) in apps.into_iter().enumerate() {
        let app_key = app.user_path.to_string_lossy().into_owned();
        let app_key_toggle = app_key.clone();
        let app_toggle = app.clone();
        let app_del = app.clone();
        let expanded = view.expanded_startup_app.as_deref() == Some(app_key.as_str());

        list_card = list_card.child(
            v_flex()
                .w_full()
                .border_b_1()
                .border_color(p.border.opacity(0.5))
                .child(
                    h_flex()
                        .w_full()
                        .px_3()
                        .py_2()
                        .gap_3()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .id(("startup-row", idx))
                                .flex_1()
                                .min_w_0()
                                .cursor_pointer()
                                .items_center()
                                .gap_2()
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if view.expanded_startup_app.as_deref()
                                        == Some(app_key_toggle.as_str())
                                    {
                                        view.expanded_startup_app = None;
                                    } else {
                                        view.expanded_startup_app = Some(app_key_toggle.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    Icon::new(IconName::Power)
                                        .size(px(14.))
                                        .text_color(if app.enabled { p.pass } else { p.text_dim }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if app.enabled { p.text } else { p.text_dim })
                                        .child(app.name.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(p.surface_code)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text_dim)
                                        .child(if app.is_system {
                                            s.svc_system_badge
                                        } else {
                                            s.svc_user_badge
                                        }),
                                ),
                        )
                        .child(
                            Switch::new(("startup-sw", idx))
                                .checked(app.enabled)
                                .on_click(cx.listener(move |view, checked: &bool, window, cx| {
                                    view.toggle_startup_app(&app_toggle, *checked, window, cx);
                                })),
                        ),
                )
                .when(expanded, |el| {
                    el.child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .px_3()
                            .py_2()
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .bg(p.surface_code)
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .when(!app.comment.is_empty(), |el2| {
                                        el2.child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(app.comment.clone()),
                                        )
                                    })
                                    .when(!app.exec.is_empty(), |el2| {
                                        el2.child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_dim)
                                                .child(app.exec.clone()),
                                        )
                                    }),
                            )
                            .when(!app.is_system, |el2| {
                                el2.child(
                                    Button::new(("startup-del", idx))
                                        .xsmall()
                                        .danger()
                                        .icon(IconName::Trash)
                                        .label(s.svc_remove)
                                        .on_click(cx.listener(move |view, _, window, cx| {
                                            view.delete_startup_app(&app_del, window, cx);
                                        })),
                                )
                            }),
                    )
                }),
        );
    }

    page.child(list_card)
}

fn shorten_line(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let truncated: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{truncated}…")
}
