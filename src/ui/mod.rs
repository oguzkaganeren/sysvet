mod boot_chart;
mod cards;
mod header;
mod history_view;
mod settings_view;
mod theme;

use std::collections::HashSet;

use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _, TitleBar, WindowExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{InputEvent, InputState},
        notification::Notification,
        scroll::ScrollableElement as _,
        v_flex,
    },
    *,
};

use crate::arch_news;
use crate::autostart;
use crate::checks;
use crate::i18n;
use crate::model::{Category, DiagnosticReport, Severity};
use crate::report_export;
use crate::settings::{AppSettings, Language, NotifyLevel, ThemePreference};
use crate::smart;
use crate::snapshot::{self, BootSnapshot};
use crate::terminal;
use crate::ui::theme::{category_icon, palette, titlebar_gradient};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    Category(Category),
    History,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanProfile {
    All,
    PostUpdate,
    Newcomer,
    Gaming,
    Security,
}

impl ScanProfile {
    pub fn matches(self, category: Category) -> bool {
        match self {
            ScanProfile::All => true,
            ScanProfile::PostUpdate => matches!(
                category,
                Category::BootAndKernel | Category::DriversAndHardware | Category::Packages
            ),
            ScanProfile::Newcomer => matches!(
                category,
                Category::SystemHygiene | Category::Storage | Category::DriversAndHardware
            ),
            ScanProfile::Gaming => matches!(
                category,
                Category::Performance | Category::DriversAndHardware
            ),
            ScanProfile::Security => matches!(category, Category::Security | Category::SystemHygiene),
        }
    }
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

            let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(660.), px(500.))),
                app_id: Some("sysvet".to_string()),
                ..TitleBar::window_options()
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
    pub history: Vec<BootSnapshot>,
    pub scanning: bool,
    pub smart_scanning: bool,
    pub news_loading: bool,
    pub settings: AppSettings,
    pub active_tab: ActiveTab,
    pub profile: ScanProfile,
    pub filter: SeverityFilter,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub show_ignored: bool,
    pub expanded_cards: HashSet<String>,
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
            history: snapshot::load_history(),
            scanning: false,
            smart_scanning: false,
            news_loading: false,
            settings,
            active_tab: initial_tab,
            profile: ScanProfile::All,
            filter: SeverityFilter::All,
            search_input,
            search_query: String::new(),
            show_ignored: false,
            expanded_cards: HashSet::new(),
            _subscriptions: vec![sub],
        };
        view.trigger_scan(cx);
        view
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
                view.news_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (report, history) = cx
                .background_executor()
                .spawn(async {
                    let report = checks::run_all_checks();
                    let history = snapshot::load_history();
                    (report, history)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.report = Some(report);
                view.history = history;
                view.scanning = false;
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

    pub fn set_theme(&mut self, theme: ThemePreference, window: &mut Window, cx: &mut Context<Self>) {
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

    fn category_issue_count(&self, category: Category) -> usize {
        let Some(report) = &self.report else {
            return 0;
        };
        report
            .checks
            .iter()
            .filter(|c| {
                c.category == category
                    && c.severity >= Severity::Warn
                    && !self.settings.is_ignored(&c.id)
            })
            .count()
    }

    fn render_nav_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.settings.theme);
        let lang = self.settings.language;
        let s = i18n::tr(lang);
        let is_arch = self
            .report
            .as_ref()
            .is_some_and(|r| r.system.is_arch_based);

        let mut tabs: Vec<(ActiveTab, String, IconName)> = vec![
            (ActiveTab::Overview, s.tab_all.to_string(), IconName::Activity),
            (
                ActiveTab::Category(Category::BootAndKernel),
                tab_label_with_count(
                    i18n::category_label(lang, Category::BootAndKernel),
                    self.category_issue_count(Category::BootAndKernel),
                ),
                category_icon(Category::BootAndKernel),
            ),
            (
                ActiveTab::Category(Category::DriversAndHardware),
                tab_label_with_count(
                    i18n::category_label(lang, Category::DriversAndHardware),
                    self.category_issue_count(Category::DriversAndHardware),
                ),
                category_icon(Category::DriversAndHardware),
            ),
            (
                ActiveTab::Category(Category::Performance),
                tab_label_with_count(
                    i18n::category_label(lang, Category::Performance),
                    self.category_issue_count(Category::Performance),
                ),
                category_icon(Category::Performance),
            ),
            (
                ActiveTab::Category(Category::Storage),
                tab_label_with_count(
                    i18n::category_label(lang, Category::Storage),
                    self.category_issue_count(Category::Storage),
                ),
                category_icon(Category::Storage),
            ),
            (
                ActiveTab::Category(Category::Security),
                tab_label_with_count(
                    i18n::category_label(lang, Category::Security),
                    self.category_issue_count(Category::Security),
                ),
                category_icon(Category::Security),
            ),
            (
                ActiveTab::Category(Category::SystemHygiene),
                tab_label_with_count(
                    i18n::category_label(lang, Category::SystemHygiene),
                    self.category_issue_count(Category::SystemHygiene),
                ),
                category_icon(Category::SystemHygiene),
            ),
        ];

        if is_arch {
            tabs.push((
                ActiveTab::Category(Category::Packages),
                tab_label_with_count(
                    i18n::category_label(lang, Category::Packages),
                    self.category_issue_count(Category::Packages),
                ),
                category_icon(Category::Packages),
            ));
        }
        tabs.push((
            ActiveTab::History,
            s.tab_history.to_string(),
            IconName::Layers,
        ));
        tabs.push((
            ActiveTab::Settings,
            s.tab_settings.to_string(),
            IconName::Settings,
        ));

        h_flex()
            .w_full()
            .flex_wrap()
            .p_1()
            .rounded_xl()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .gap_1()
            .children(
                tabs.into_iter()
                    .enumerate()
                    .map(|(idx, (tab, label, icon))| {
                        let active = self.active_tab == tab;
                        let btn = Button::new(("nav-tab", idx))
                            .small()
                            .icon(icon)
                            .label(label);
                        let btn = if active { btn.primary() } else { btn.ghost() };
                        btn.on_click(cx.listener(move |view, _, _, cx| {
                            view.active_tab = tab;
                            cx.notify();
                        }))
                    }),
            )
    }
}

fn tab_label_with_count(label: &str, count: usize) -> String {
    if count > 0 {
        format!("{label} ({count})")
    } else {
        label.to_string()
    }
}

impl Render for SysvetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.settings.theme);
        let s = i18n::tr(self.settings.language);

        v_flex()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .child(
                div()
                    .w_full()
                    .bg(titlebar_gradient(p))
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        TitleBar::new().child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .px_3()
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
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(s.app_subtitle),
                                        ),
                                ),
                        ),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_3()
                    .child(header::render_header(self, cx))
                    .child(self.render_nav_tabs(cx))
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
                                _ => cards::render_checks_section(self, cx).into_any_element(),
                            }),
                    ),
            )
    }
}
