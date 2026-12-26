mod boot_chart;
mod cards;
mod header;
mod history_view;
mod logs_view;
mod maintenance_view;
mod overview;
mod settings_view;
mod sysinfo_view;
mod theme;

use std::collections::HashSet;

use gpui_kit::{
    assets::IconName,
    component::{
        Icon, WindowExt as _, h_flex,
        input::{InputEvent, InputState},
        notification::Notification,
        scroll::ScrollableElement as _,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::arch_news;
use crate::autostart;
use crate::checks;
use crate::i18n;
use crate::maintenance::{self, MaintenanceSnapshot};
use crate::model::{Category, DiagnosticReport, Severity};
use crate::report_export;
use crate::settings::{AppSettings, Language, NotifyLevel, ThemePreference};
use crate::smart;
use crate::snapshot::{self, BootSnapshot};
use crate::sysinfo::{self, DetailedSystemInfo};
use crate::terminal;
use crate::ui::theme::{category_icon, palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    SystemInfo,
    Category(Category),
    Maintenance,
    Logs,
    History,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeverityFilter {
    All,
    ProblemsOnly,
}

pub fn run_gui(initial_tab: ActiveTab) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let settings = AppSettings::load();
            let mode = match settings.theme {
                ThemePreference::Dark => gpui_kit::component::ThemeMode::Dark,
                ThemePreference::Light => gpui_kit::component::ThemeMode::Light,
            };
            gpui_kit::component::Theme::change(mode, None, cx);

            let bounds = Bounds::centered(None, size(px(1080.), px(720.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(740.), px(520.))),
                app_id: Some("sysvet".to_string()),
                ..Default::default()
            };

            let task = gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("sysvet");
                cx.new(|cx| SysvetView::new(initial_tab, settings, window, cx))
            });
            cx.spawn(async move |cx: &mut AsyncApp| {
                let _ = task.await;
                cx.update(|cx| cx.activate(true));
            })
            .detach();
        });
}

pub struct SysvetView {
    pub report: Option<DiagnosticReport>,
    pub sysinfo: Option<DetailedSystemInfo>,
    pub maintenance: Option<MaintenanceSnapshot>,
    pub boot_logs: Vec<checks::kernel::BootLogEntry>,
    pub show_benign_logs: bool,
    pub history: Vec<BootSnapshot>,
    pub scanning: bool,
    pub smart_scanning: bool,
    pub news_loading: bool,
    pub settings: AppSettings,
    pub active_tab: ActiveTab,
    pub filter: SeverityFilter,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub show_ignored: bool,
    pub expanded_cards: HashSet<String>,
    pub expanded_sysinfo_sections: HashSet<&'static str>,
    _subscriptions: Vec<Subscription>,
}

impl SysvetView {
    fn new(
        initial_tab: ActiveTab,
        settings: AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = i18n::tr(settings.language).search_placeholder;
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let sub = cx.subscribe(&search_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = state.read(cx).value().to_string();
                cx.notify();
            }
        });

        let mut view = Self {
            report: None,
            sysinfo: None,
            maintenance: None,
            boot_logs: Vec::new(),
            show_benign_logs: false,
            history: snapshot::load_history(),
            scanning: false,
            smart_scanning: false,
            news_loading: false,
            settings,
            active_tab: initial_tab,
            filter: SeverityFilter::All,
            search_input,
            search_query: String::new(),
            show_ignored: false,
            expanded_cards: HashSet::new(),
            expanded_sysinfo_sections: HashSet::new(),
            _subscriptions: vec![sub],
        };
        view.trigger_scan(cx);
        view
    }

    pub fn trigger_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (report, sysinfo, maintenance, boot_logs, history) = cx
                .background_executor()
                .spawn(async {
                    let report = checks::run_all_checks();
                    let sysinfo = sysinfo::collect_detailed_system_info();
                    let maintenance = maintenance::collect_maintenance(&report);
                    let boot_logs = checks::kernel::collect_boot_log_entries();
                    let history = snapshot::load_history();
                    (report, sysinfo, maintenance, boot_logs, history)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.report = Some(report);
                view.sysinfo = Some(sysinfo);
                view.maintenance = Some(maintenance);
                view.boot_logs = boot_logs;
                view.history = history;
                view.scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_smart_scan(&mut self, cx: &mut Context<Self>) {
        if self.smart_scanning {
            return;
        }
        self.smart_scanning = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let smart_results = cx
                .background_executor()
                .spawn(async { smart::run_deep_smart_scan() })
                .await;
            let _ = this.update(cx, |view, cx| {
                if let Some(report) = &mut view.report {
                    report.checks.retain(|c| !c.id.starts_with("storage.smart"));
                    report.checks.extend(smart_results);
                    report
                        .checks
                        .sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| a.id.cmp(&b.id)));
                }
                view.active_tab = ActiveTab::Category(Category::Storage);
                view.smart_scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_arch_news(&mut self, cx: &mut Context<Self>) {
        if self.news_loading {
            return;
        }
        self.news_loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let news_result = cx
                .background_executor()
                .spawn(async { arch_news::check_arch_news() })
                .await;
            let _ = this.update(cx, |view, cx| {
                if let Some(report) = &mut view.report {
                    report.checks.retain(|c| c.id != "arch.news");
                    report.checks.push(news_result);
                    report
                        .checks
                        .sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| a.id.cmp(&b.id)));
                }
                view.active_tab = ActiveTab::Category(Category::Packages);
                view.news_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        self.settings.language = lang;
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn set_theme(
        &mut self,
        theme: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.theme = theme;
        let _ = self.settings.save();
        let mode = match theme {
            ThemePreference::Dark => gpui_kit::component::ThemeMode::Dark,
            ThemePreference::Light => gpui_kit::component::ThemeMode::Light,
        };
        gpui_kit::component::Theme::change(mode, Some(window), cx);
        cx.notify();
    }

    pub fn set_autostart(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.check_on_login = enabled;
        if let Err(err) =
            autostart::set_autostart_enabled(enabled).and_then(|()| self.settings.save())
        {
            window.push_notification(
                Notification::error(format!("Failed to update autostart: {err}")),
                cx,
            );
        }
        cx.notify();
    }

    pub fn set_notify_level(&mut self, level: NotifyLevel, cx: &mut Context<Self>) {
        self.settings.notify_level = level;
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn toggle_ignore(&mut self, check_id: &str, cx: &mut Context<Self>) {
        self.settings.toggle_ignored(check_id);
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn clear_ignored(&mut self, cx: &mut Context<Self>) {
        self.settings.ignored_checks.clear();
        let _ = self.settings.save();
        cx.notify();
    }

    pub fn toggle_expanded(&mut self, check_id: &str, cx: &mut Context<Self>) {
        if !self.expanded_cards.remove(check_id) {
            self.expanded_cards.insert(check_id.to_string());
        }
        cx.notify();
    }

    pub fn toggle_sysinfo_section(&mut self, section: &'static str, cx: &mut Context<Self>) {
        if !self.expanded_sysinfo_sections.remove(section) {
            self.expanded_sysinfo_sections.insert(section);
        }
        cx.notify();
    }

    pub fn toggle_all_sysinfo_sections(&mut self, cx: &mut Context<Self>) {
        let all_open = sysinfo_view::ALL_SYSINFO_SECTIONS
            .iter()
            .all(|k| self.expanded_sysinfo_sections.contains(k));
        if all_open {
            self.expanded_sysinfo_sections.clear();
        } else {
            self.expanded_sysinfo_sections
                .extend(sysinfo_view::ALL_SYSINFO_SECTIONS.iter().copied());
        }
        cx.notify();
    }

    pub fn copy_system_specs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(info) = &self.sysinfo else {
            return;
        };
        let text = info.to_summary_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let s = i18n::tr(self.settings.language);
        window.push_notification(Notification::success(s.sys_specs_copied_toast), cx);
    }

    pub fn copy_command(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(cmd.to_string()));
        let s = i18n::tr(self.settings.language);
        window.push_notification(Notification::success(s.copied_toast), cx);
    }

    pub fn run_fix_in_terminal(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        match terminal::run_in_terminal(cmd) {
            Ok(term) => {
                window.push_notification(
                    Notification::success(format!("Opened command in {term}")),
                    cx,
                );
            }
            Err(err) => {
                window.push_notification(Notification::error(err), cx);
            }
        }
    }

    pub fn copy_markdown_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(report) = &self.report else {
            return;
        };
        let md = report_export::to_markdown(report, &self.settings.ignored_checks);
        cx.write_to_clipboard(ClipboardItem::new_string(md));
        let s = i18n::tr(self.settings.language);
        window.push_notification(Notification::success(s.report_copied_toast), cx);
    }

    pub fn active_severity_counts(&self) -> (usize, usize, usize) {
        let Some(report) = &self.report else {
            return (0, 0, 0);
        };
        let mut fail = 0;
        let mut warn = 0;
        let mut pass = 0;
        for c in &report.checks {
            if self.settings.is_ignored(&c.id) {
                continue;
            }
            match c.severity {
                Severity::Fail => fail += 1,
                Severity::Warn => warn += 1,
                Severity::Pass | Severity::Info => pass += 1,
            }
        }
        (fail, warn, pass)
    }

    pub fn category_stats(&self, category: Category) -> (usize, usize, usize) {
        let Some(report) = &self.report else {
            return (0, 0, 0);
        };
        let mut fails = 0;
        let mut warns = 0;
        let mut total = 0;
        for c in &report.checks {
            if c.category != category || self.settings.is_ignored(&c.id) {
                continue;
            }
            total += 1;
            match c.severity {
                Severity::Fail => fails += 1,
                Severity::Warn => warns += 1,
                _ => {}
            }
        }
        (fails, warns, total)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.settings.theme);
        let lang = self.settings.language;
        let s = i18n::tr(lang);
        let is_arch = self
            .report
            .as_ref()
            .is_some_and(|r| r.system.is_arch_based);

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

        v_flex()
            .w(px(212.))
            .flex_shrink_0()
            .h_full()
            .p_3()
            .gap_3()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .justify_between()
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .px_2()
                            .pb_2p5()
                            .mb_1()
                            .border_b_1()
                            .border_color(p.border)
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(IconName::Activity)
                                            .size(px(15.))
                                            .text_color(p.accent),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child("sysvet"),
                                    ),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .text_color(p.text_dim)
                                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                            ),
                    )
                    .child(sidebar_nav_item(
                        "nav-overview",
                        s.tab_all,
                        IconName::Activity,
                        self.active_tab == ActiveTab::Overview,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Overview;
                            cx.notify();
                        }),
                    ))
                    .child(sidebar_nav_item(
                        "nav-sysinfo",
                        s.tab_sysinfo,
                        IconName::Monitor,
                        self.active_tab == ActiveTab::SystemInfo,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::SystemInfo;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .px_2()
                            .pt_3()
                            .pb_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_dim)
                            .child(s.sidebar_categories),
                    )
                    .children(categories.into_iter().enumerate().map(|(idx, cat)| {
                        let (fails, warns, _) = self.category_stats(cat);
                        let badge = if fails > 0 {
                            Some((fails, p.fail))
                        } else if warns > 0 {
                            Some((warns, p.warn))
                        } else {
                            None
                        };
                        sidebar_nav_item(
                            ("nav-cat", idx),
                            i18n::category_label(lang, cat),
                            category_icon(cat),
                            self.active_tab == ActiveTab::Category(cat),
                            badge,
                            p,
                            cx.listener(move |view, _, _, cx| {
                                view.active_tab = ActiveTab::Category(cat);
                                cx.notify();
                            }),
                        )
                    }))
                    .child(
                        div()
                            .px_2()
                            .pt_3()
                            .pb_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_dim)
                            .child(s.sidebar_tools),
                    )
                    .child(sidebar_nav_item(
                        "nav-maintenance",
                        s.tab_maintenance,
                        IconName::Sparkles,
                        self.active_tab == ActiveTab::Maintenance,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Maintenance;
                            cx.notify();
                        }),
                    ))
                    .child(sidebar_nav_item(
                        "nav-logs",
                        s.tab_logs,
                        IconName::Activity,
                        self.active_tab == ActiveTab::Logs,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Logs;
                            cx.notify();
                        }),
                    ))
                    .child(sidebar_nav_item(
                        "nav-history",
                        s.tab_history,
                        IconName::Layers,
                        self.active_tab == ActiveTab::History,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::History;
                            cx.notify();
                        }),
                    ))
                    .child(sidebar_nav_item(
                        "nav-settings",
                        s.tab_settings,
                        IconName::Settings,
                        self.active_tab == ActiveTab::Settings,
                        None,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Settings;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                v_flex()
                    .w_full()
                    .pt_2p5()
                    .border_t_1()
                    .border_color(p.border)
                    .gap_1p5()
                    .child(sidebar_tool_tile(
                        "deep-smart-btn",
                        if self.smart_scanning {
                            s.scanning
                        } else {
                            s.deep_smart
                        },
                        s.deep_smart_desc,
                        IconName::Layers,
                        p,
                        cx.listener(|view, _, _, cx| {
                            view.trigger_smart_scan(cx);
                        }),
                    ))
                    .when(is_arch, |el| {
                        el.child(sidebar_tool_tile(
                            "arch-news-btn",
                            if self.news_loading {
                                s.scanning
                            } else {
                                s.arch_news
                            },
                            s.arch_news_desc,
                            IconName::Activity,
                            p,
                            cx.listener(|view, _, _, cx| {
                                view.trigger_arch_news(cx);
                            }),
                        ))
                    }),
            )
    }
}

fn sidebar_tool_tile(
    id: impl Into<ElementId>,
    title: &'static str,
    subtitle: &'static str,
    icon: IconName,
    p: theme::Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    v_flex()
        .id(id)
        .w_full()
        .px_2p5()
        .py_2()
        .gap_0p5()
        .rounded_lg()
        .cursor_pointer()
        .bg(p.surface_code.opacity(0.65))
        .border_1()
        .border_color(p.border)
        .on_click(on_click)
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .child(Icon::new(icon).size(px(13.)).text_color(p.accent))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(title),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_dim)
                .child(subtitle),
        )
}

fn sidebar_nav_item(
    id: impl Into<ElementId>,
    label: &'static str,
    icon: IconName,
    active: bool,
    badge: Option<(usize, Hsla)>,
    p: theme::Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    h_flex()
        .id(id)
        .w_full()
        .px_2p5()
        .py_1p5()
        .rounded_lg()
        .cursor_pointer()
        .items_center()
        .justify_between()
        .bg(if active {
            p.accent.opacity(0.14)
        } else {
            gpui_kit::transparent_black()
        })
        .border_1()
        .border_color(if active {
            p.accent.opacity(0.32)
        } else {
            gpui_kit::transparent_black()
        })
        .on_click(on_click)
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(Icon::new(icon).size(px(14.)).text_color(if active {
                    p.accent
                } else {
                    p.text_muted
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active { p.text } else { p.text_muted })
                        .child(label),
                ),
        )
        .when_some(badge, |el, (count, color)| {
            el.child(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded_full()
                    .bg(color.opacity(0.18))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(format!("{count}")),
            )
        })
}

impl Render for SysvetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.settings.theme);
        let s = i18n::tr(self.settings.language);

        h_flex()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .child(self.render_sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p_5()
                    .gap_4()
                    .child(header::render_header(self, cx))
                    .child(
                        div()
                            .id("main-scroll-content")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .pr_1()
                            .child(match self.active_tab {
                                ActiveTab::Settings => {
                                    settings_view::render_settings(self, cx).into_any_element()
                                }
                                ActiveTab::Maintenance => {
                                    maintenance_view::render_maintenance(self, cx)
                                        .into_any_element()
                                }
                                ActiveTab::Logs => {
                                    logs_view::render_logs(self, cx).into_any_element()
                                }
                                ActiveTab::History => {
                                    history_view::render_history(self).into_any_element()
                                }
                                _ if self.scanning && self.report.is_none() => v_flex()
                                    .w_full()
                                    .py_12()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(IconName::RefreshCw)
                                            .size(px(24.))
                                            .text_color(p.accent),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(s.scanning),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(p.text_muted)
                                            .child(s.scanning_hint),
                                    )
                                    .into_any_element(),
                                ActiveTab::Overview => {
                                    overview::render_overview(self, cx).into_any_element()
                                }
                                ActiveTab::SystemInfo => {
                                    sysinfo_view::render_sysinfo(self, cx).into_any_element()
                                }
                                ActiveTab::Category(_) => {
                                    cards::render_checks_section(self, cx).into_any_element()
                                }
                            }),
                    ),
            )
    }
}
