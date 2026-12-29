mod accordion;
mod boot_chart;
mod cards;
mod cleaner_view;
mod console_drawer;
mod diagnostics_view;
mod header;
mod history_view;
mod logs_view;
mod monitor_view;
mod overview;
mod services_view;
mod settings_view;
mod storage_view;
mod sysinfo_view;
mod theme;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
use crate::cleaner::{self, CleanerSnapshot};
use crate::i18n;
use crate::model::{DiagnosticReport, Severity};
use crate::monitor::{self, MonitorSample, MonitorTracker};
use crate::report_export;
use crate::runner::{self, RunnerState, TaskHandle, TaskSpec, TaskStatus};
use crate::services::{self, ServiceUnit, StartupApp, UnitScope};
use crate::settings::{AppSettings, Language, NotifyLevel, ThemePreference};
use crate::smart;
use crate::snapshot::{self, BootSnapshot};
use crate::snapshots::{self, SnapshotsState};
use crate::storage_analyzer::{self, DirectoryAnalysis};
use crate::sysinfo::{self, DetailedSystemInfo};
use crate::terminal;
use crate::ui::theme::{kbd_badge, mono_font, score_color, status_led, sync_gpui_theme, theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Overview,
    Monitor,
    Cleaner,
    Storage,
    Services,
    Diagnostics,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSubTab {
    Live,
    Processes,
    Specs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageSubTab {
    Analyzer,
    Snapshots,
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServicesSubTab {
    Units,
    Startup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticsSubTab {
    Checks,
    BootLogs,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    Cpu,
    Memory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceFilter {
    Failed,
    Active,
    Enabled,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeverityFilter {
    All,
    ProblemsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshTarget {
    Cleaner,
    Services,
    Snapshots,
    Diagnostics,
    #[allow(dead_code)]
    All,
}

pub fn run_gui(initial_tab: ActiveTab) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let settings = AppSettings::load();
            sync_gpui_theme(settings.theme, None, cx);

            let bounds = Bounds::centered(None, size(px(1140.), px(760.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.), px(540.))),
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
    // Core diagnostics & specs
    pub report: Option<DiagnosticReport>,
    pub sysinfo: Option<DetailedSystemInfo>,
    pub boot_logs: Vec<checks::kernel::BootLogEntry>,
    pub show_benign_logs: bool,
    pub history: Vec<BootSnapshot>,
    pub scanning: bool,
    pub smart_scanning: bool,
    pub news_loading: bool,

    // Cleaner
    pub cleaner: Option<CleanerSnapshot>,
    pub selected_cleanup_ids: HashSet<String>,
    pub selected_orphans: HashSet<String>,
    pub expanded_pacnew_path: Option<String>,
    pub expanded_pacnew_diff: String,

    // Live monitor
    monitor_tracker: Arc<Mutex<MonitorTracker>>,
    pub monitor_sample: Option<MonitorSample>,
    pub monitor_paused: bool,
    pub process_sort: ProcessSort,

    // Disk analyzer & snapshots
    pub disk_current_path: String,
    pub disk_analysis: Option<DirectoryAnalysis>,
    pub disk_analyzing: bool,
    pub snapshots_state: Option<SnapshotsState>,
    pub snapshots_loading: bool,
    pub selected_snapshot_ids: HashSet<String>,
    pub snapshot_desc_input: Entity<InputState>,
    pub snapshot_desc_text: String,

    // Services & startup
    pub service_scope: UnitScope,
    pub service_filter: ServiceFilter,
    pub services_list: Vec<ServiceUnit>,
    pub services_loading: bool,
    pub services_error: Option<String>,
    pub expanded_service_log: Option<String>,
    pub expanded_service_log_text: String,
    pub startup_apps: Vec<StartupApp>,

    // In-app task runner & console drawer
    active_task: Option<TaskHandle>,
    pub runner_state: RunnerState,
    pub drawer_open: bool,

    // UI navigation & preferences
    pub settings: AppSettings,
    pub active_tab: ActiveTab,
    pub monitor_sub: MonitorSubTab,
    pub storage_sub: StorageSubTab,
    pub services_sub: ServicesSubTab,
    pub diagnostics_sub: DiagnosticsSubTab,
    pub filter: SeverityFilter,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub show_ignored: bool,
    pub expanded_cards: HashSet<String>,
    pub expanded_sections: HashSet<&'static str>,
    pub expanded_sysinfo_sections: HashSet<&'static str>,
    pub expanded_process_pid: Option<u32>,
    pub expanded_service_unit: Option<String>,
    pub expanded_startup_app: Option<String>,
    pub show_all_orphans: bool,
    pub show_all_disk_entries: bool,
    pub show_all_services: bool,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SysvetView {
    fn new(
        initial_tab: ActiveTab,
        settings: AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let s = i18n::tr(settings.language);
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(s.search_placeholder));
        let sub_search = cx.subscribe(&search_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = state.read(cx).value().to_string();
                cx.notify();
            }
        });

        let snapshot_desc_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(s.st_snap_desc_placeholder));
        let sub_snap = cx.subscribe(&snapshot_desc_input, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.snapshot_desc_text = state.read(cx).value().to_string();
                cx.notify();
            }
        });

        let home_str = dirs::home_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "/".to_string());

        let mut view = Self {
            report: None,
            sysinfo: None,
            boot_logs: Vec::new(),
            show_benign_logs: false,
            history: snapshot::load_history(),
            scanning: false,
            smart_scanning: false,
            news_loading: false,
            cleaner: None,
            selected_cleanup_ids: HashSet::new(),
            selected_orphans: HashSet::new(),
            expanded_pacnew_path: None,
            expanded_pacnew_diff: String::new(),
            monitor_tracker: Arc::new(Mutex::new(MonitorTracker::new())),
            monitor_sample: None,
            monitor_paused: false,
            process_sort: ProcessSort::Cpu,
            disk_current_path: home_str.clone(),
            disk_analysis: None,
            disk_analyzing: false,
            snapshots_state: None,
            snapshots_loading: false,
            selected_snapshot_ids: HashSet::new(),
            snapshot_desc_input,
            snapshot_desc_text: String::new(),
            service_scope: UnitScope::System,
            service_filter: ServiceFilter::Failed,
            services_list: Vec::new(),
            services_loading: false,
            services_error: None,
            expanded_service_log: None,
            expanded_service_log_text: String::new(),
            startup_apps: Vec::new(),
            active_task: None,
            runner_state: RunnerState::default(),
            drawer_open: false,
            settings,
            active_tab: initial_tab,
            monitor_sub: MonitorSubTab::Live,
            storage_sub: StorageSubTab::Analyzer,
            services_sub: ServicesSubTab::Units,
            diagnostics_sub: DiagnosticsSubTab::Checks,
            filter: SeverityFilter::All,
            search_input,
            search_query: String::new(),
            show_ignored: false,
            expanded_cards: HashSet::new(),
            expanded_sections: HashSet::new(),
            expanded_sysinfo_sections: HashSet::new(),
            expanded_process_pid: None,
            expanded_service_unit: None,
            expanded_startup_app: None,
            show_all_orphans: false,
            show_all_disk_entries: false,
            show_all_services: false,
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![sub_search, sub_snap],
        };

        view.trigger_scan(cx);
        view.poll_monitor_once(cx);
        view.refresh_services(cx);
        view.refresh_startup_apps(cx);
        view.analyze_dir(PathBuf::from(home_str), cx);
        view.start_monitor_loop(cx);
        view
    }

    fn start_monitor_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let should_poll = this
                    .update(cx, |view, _| {
                        !view.monitor_paused
                            && matches!(view.active_tab, ActiveTab::Overview | ActiveTab::Monitor)
                            && (view.active_tab != ActiveTab::Monitor
                                || matches!(
                                    view.monitor_sub,
                                    MonitorSubTab::Live | MonitorSubTab::Processes
                                ))
                    })
                    .unwrap_or(false);
                if should_poll {
                    let _ = this.update(cx, |view, cx| {
                        view.poll_monitor_once(cx);
                    });
                }
            }
        })
        .detach();
    }

    pub fn poll_monitor_once(&self, cx: &mut Context<Self>) {
        let tracker = Arc::clone(&self.monitor_tracker);
        cx.spawn(async move |this, cx| {
            let sample = cx
                .background_executor()
                .spawn(async move {
                    tracker.lock().ok().map(|mut t| t.sample())
                })
                .await;
            if let Some(s) = sample {
                let _ = this.update(cx, |view, cx| {
                    view.monitor_sample = Some(s);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn is_task_running(&self) -> bool {
        self.active_task
            .as_ref()
            .is_some_and(TaskHandle::is_running)
    }

    pub fn run_in_app_task(
        &mut self,
        spec: TaskSpec,
        refresh: RefreshTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_task_running() {
            window.push_notification(Notification::warning("Another task is already running."), cx);
            return;
        }
        let handle = runner::spawn_task(spec);
        self.runner_state = handle.snapshot();
        self.active_task = Some(handle.clone());
        self.drawer_open = true;
        cx.notify();

        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let snap = handle.snapshot();
                let finished = snap.status != TaskStatus::Running;
                let _ = this.update(cx, |view, cx| {
                    view.runner_state = snap.clone();
                    if finished {
                        view.active_task = None;
                        match refresh {
                            RefreshTarget::Cleaner => view.refresh_cleaner(cx),
                            RefreshTarget::Services => view.refresh_services(cx),
                            RefreshTarget::Snapshots => {
                                let cfg = view
                                    .snapshots_state
                                    .as_ref()
                                    .map(|s| s.active_config.clone());
                                view.refresh_snapshots(cfg, true, cx);
                            }
                            RefreshTarget::Diagnostics => view.trigger_scan(cx),
                            RefreshTarget::All => {
                                view.trigger_scan(cx);
                                view.refresh_services(cx);
                            }
                        }
                    }
                    cx.notify();
                });
                if finished {
                    let _ = win_handle.update(cx, |_, window, cx| match snap.status {
                        TaskStatus::Succeeded => {
                            window.push_notification(
                                Notification::success(format!("Completed: {}", snap.title)),
                                cx,
                            );
                        }
                        TaskStatus::Failed(code) => {
                            window.push_notification(
                                Notification::error(format!(
                                    "Failed ({code}): {}",
                                    snap.title
                                )),
                                cx,
                            );
                        }
                        _ => {}
                    });
                    break;
                }
            }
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
            let (report, sysinfo, cleaner, boot_logs, history) = cx
                .background_executor()
                .spawn(async {
                    let report = checks::run_all_checks();
                    let sysinfo = sysinfo::collect_detailed_system_info();
                    let cleaner = cleaner::collect_cleaner_snapshot(report.system.is_arch_based);
                    let boot_logs = checks::kernel::collect_boot_log_entries();
                    let history = snapshot::load_history();
                    (report, sysinfo, cleaner, boot_logs, history)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.selected_cleanup_ids.is_empty() {
                    view.selected_cleanup_ids = cleaner
                        .system_items
                        .iter()
                        .chain(cleaner.dev_items.iter())
                        .filter(|i| i.safe_default)
                        .map(|i| i.id.clone())
                        .collect();
                } else {
                    let valid: HashSet<_> = cleaner
                        .system_items
                        .iter()
                        .chain(cleaner.dev_items.iter())
                        .map(|i| i.id.as_str())
                        .collect();
                    view.selected_cleanup_ids.retain(|id| valid.contains(id.as_str()));
                }
                view.report = Some(report);
                view.sysinfo = Some(sysinfo);
                view.cleaner = Some(cleaner);
                view.boot_logs = boot_logs;
                view.history = history;
                view.scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_cleaner(&mut self, cx: &mut Context<Self>) {
        let is_arch = self
            .report
            .as_ref()
            .is_some_and(|r| r.system.is_arch_based);
        cx.spawn(async move |this, cx| {
            let cleaner = cx
                .background_executor()
                .spawn(async move { cleaner::collect_cleaner_snapshot(is_arch) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let valid_ids: HashSet<_> = cleaner
                    .system_items
                    .iter()
                    .chain(cleaner.dev_items.iter())
                    .map(|i| i.id.as_str())
                    .collect();
                view.selected_cleanup_ids
                    .retain(|id| valid_ids.contains(id.as_str()));
                let valid_orphans: HashSet<_> =
                    cleaner.orphans.iter().map(|o| o.name.as_str()).collect();
                view.selected_orphans
                    .retain(|o| valid_orphans.contains(o.as_str()));
                if let Some(ref open) = view.expanded_pacnew_path
                    && !cleaner.pacnew_files.iter().any(|p| &p.pacnew_path == open)
                {
                    view.expanded_pacnew_path = None;
                    view.expanded_pacnew_diff.clear();
                }
                view.cleaner = Some(cleaner);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_safe_cleanups(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = &self.cleaner {
            self.selected_cleanup_ids = c
                .system_items
                .iter()
                .chain(c.dev_items.iter())
                .filter(|i| i.safe_default)
                .map(|i| i.id.clone())
                .collect();
        }
        cx.notify();
    }

    pub fn select_group_cleanups(
        &mut self,
        ids: &[String],
        select: bool,
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            if select {
                self.selected_cleanup_ids.insert(id.clone());
            } else {
                self.selected_cleanup_ids.remove(id);
            }
        }
        cx.notify();
    }

    pub fn toggle_section(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if !self.expanded_sections.remove(key) {
            self.expanded_sections.insert(key);
        }
        cx.notify();
    }

    pub fn toggle_all_sections(&mut self, keys: &[&'static str], cx: &mut Context<Self>) {
        let all_open = keys.iter().all(|k| self.expanded_sections.contains(k));
        if all_open {
            for k in keys {
                self.expanded_sections.remove(k);
            }
        } else {
            for k in keys {
                self.expanded_sections.insert(k);
            }
        }
        cx.notify();
    }

    pub fn run_selected_cleanups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cln) = &self.cleaner else {
            return;
        };
        let items: Vec<_> = cln
            .system_items
            .iter()
            .chain(cln.dev_items.iter())
            .filter(|i| self.selected_cleanup_ids.contains(&i.id))
            .collect();
        if items.is_empty() {
            return;
        }
        let spec = cleaner::build_cleanup_task(&items);
        self.run_in_app_task(spec, RefreshTarget::Cleaner, window, cx);
    }

    pub fn remove_selected_orphans(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pkgs: Vec<String> = self.selected_orphans.iter().cloned().collect();
        if let Some(spec) = cleaner::build_remove_orphans_task(&pkgs) {
            self.run_in_app_task(spec, RefreshTarget::Cleaner, window, cx);
        }
    }

    pub fn toggle_pacnew_diff(&mut self, entry: &cleaner::PacnewEntry, cx: &mut Context<Self>) {
        if self.expanded_pacnew_path.as_deref() == Some(entry.pacnew_path.as_str()) {
            self.expanded_pacnew_path = None;
            self.expanded_pacnew_diff.clear();
            cx.notify();
            return;
        }
        let entry_owned = entry.clone();
        self.expanded_pacnew_path = Some(entry.pacnew_path.clone());
        self.expanded_pacnew_diff = "Loading diff...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let diff = cx
                .background_executor()
                .spawn(async move { cleaner::compute_pacnew_diff(&entry_owned) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.expanded_pacnew_diff = diff;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn analyze_dir(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.disk_current_path = path.to_string_lossy().into_owned();
        self.disk_analyzing = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { storage_analyzer::analyze_directory(&path, 40) })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(analysis) => {
                        view.disk_current_path = analysis.path.clone();
                        view.disk_analysis = Some(analysis);
                    }
                    Err(_) => {
                        view.disk_analysis = None;
                    }
                }
                view.disk_analyzing = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = storage_analyzer::open_in_file_manager(path) {
            window.push_notification(Notification::error(err), cx);
        }
    }

    pub fn trash_disk_entry(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match storage_analyzer::trash_user_path(path) {
            Ok(msg) => {
                window.push_notification(Notification::success(msg), cx);
                let cur = PathBuf::from(&self.disk_current_path);
                self.analyze_dir(cur, cx);
            }
            Err(err) => {
                window.push_notification(Notification::error(err), cx);
            }
        }
    }

    pub fn refresh_snapshots(
        &mut self,
        config: Option<String>,
        allow_pkexec: bool,
        cx: &mut Context<Self>,
    ) {
        if self.snapshots_loading {
            return;
        }
        self.snapshots_loading = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let state = cx
                .background_executor()
                .spawn(async move {
                    snapshots::detect_and_list_snapshots(config.as_deref(), allow_pkexec)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.snapshots_state = Some(state);
                view.snapshots_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_service_scope(&mut self, scope: UnitScope, cx: &mut Context<Self>) {
        if self.service_scope == scope {
            return;
        }
        self.service_scope = scope;
        self.expanded_service_log = None;
        self.refresh_services(cx);
    }

    pub fn refresh_services(&mut self, cx: &mut Context<Self>) {
        let scope = self.service_scope;
        self.services_loading = true;
        self.services_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { services::list_services(scope) })
                .await;
            let _ = this.update(cx, |view, cx| {
                match res {
                    Ok(list) => {
                        let has_failed = list.iter().any(|u| u.is_failed());
                        if !has_failed && view.service_filter == ServiceFilter::Failed {
                            view.service_filter = ServiceFilter::Active;
                        }
                        view.services_list = list;
                        view.services_error = None;
                    }
                    Err(err) => {
                        view.services_list.clear();
                        view.services_error = Some(err);
                    }
                }
                view.services_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_service_logs(&mut self, unit: &str, cx: &mut Context<Self>) {
        if self.expanded_service_log.as_deref() == Some(unit) {
            self.expanded_service_log = None;
            self.expanded_service_log_text.clear();
            cx.notify();
            return;
        }
        let unit_owned = unit.to_string();
        let scope = self.service_scope;
        self.expanded_service_log = Some(unit_owned.clone());
        self.expanded_service_log_text = "Loading logs...".to_string();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let logs = cx
                .background_executor()
                .spawn(async move { services::fetch_service_logs(scope, &unit_owned, 80) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.expanded_service_log_text = logs;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let apps = cx
                .background_executor()
                .spawn(async { services::list_startup_apps() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.startup_apps = apps;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_startup_app(
        &mut self,
        app: &StartupApp,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match services::set_startup_app_enabled(app, enabled) {
            Ok(()) => self.refresh_startup_apps(cx),
            Err(err) => window.push_notification(Notification::error(err), cx),
        }
    }

    pub fn delete_startup_app(
        &mut self,
        app: &StartupApp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match services::remove_user_startup_app(app) {
            Ok(()) => {
                window.push_notification(
                    Notification::success(format!("Removed {}", app.name)),
                    cx,
                );
                self.refresh_startup_apps(cx);
            }
            Err(err) => window.push_notification(Notification::error(err), cx),
        }
    }

    pub fn send_process_signal(
        &mut self,
        pid: u32,
        force_kill: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match monitor::signal_process(pid, force_kill) {
            Ok(()) => {
                let kind = if force_kill { "SIGKILL" } else { "SIGTERM" };
                window.push_notification(
                    Notification::success(format!("Sent {kind} to PID {pid}")),
                    cx,
                );
                self.poll_monitor_once(cx);
            }
            Err(err) => window.push_notification(Notification::error(err), cx),
        }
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
                view.active_tab = ActiveTab::Storage;
                view.storage_sub = StorageSubTab::Smart;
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
                view.active_tab = ActiveTab::Diagnostics;
                view.diagnostics_sub = DiagnosticsSubTab::Checks;
                view.expanded_sections.insert("diag_packages");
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
        sync_gpui_theme(theme, Some(window), cx);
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

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &event.keystroke;
        if ks.modifiers.control && !ks.modifiers.alt && ks.key.eq_ignore_ascii_case("r") {
            self.trigger_scan(cx);
            return;
        }
        if ks.modifiers.alt && !ks.modifiers.control {
            let next_tab = match ks.key.as_str() {
                "1" => Some(ActiveTab::Overview),
                "2" => Some(ActiveTab::Monitor),
                "3" => Some(ActiveTab::Cleaner),
                "4" => Some(ActiveTab::Storage),
                "5" => Some(ActiveTab::Services),
                "6" => Some(ActiveTab::Diagnostics),
                "7" => Some(ActiveTab::Settings),
                _ => None,
            };
            if let Some(tab) = next_tab {
                self.active_tab = tab;
                cx.notify();
                return;
            }
        }
        if ks.key == "escape" && self.drawer_open {
            self.drawer_open = false;
            cx.notify();
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(self.settings.theme);
        let mono = mono_font(cx);
        let s = i18n::tr(self.settings.language);
        let (fail, warn, _) = self.active_severity_counts();
        let diag_badge = if fail > 0 {
            Some((fail, t.danger))
        } else if warn > 0 {
            Some((warn, t.warning))
        } else {
            None
        };

        let failed_svcs = self.services_list.iter().filter(|u| u.is_failed()).count();
        let svc_badge = (failed_svcs > 0).then_some((failed_svcs, t.danger));

        let cleaner_items = self
            .cleaner
            .as_ref()
            .map(|c| c.system_items.len() + c.dev_items.len())
            .unwrap_or(0);
        let cleaner_badge = (cleaner_items > 0).then_some((cleaner_items, t.accent));

        v_flex()
            .w(px(196.))
            .flex_shrink_0()
            .h_full()
            .bg(t.bg_base)
            .border_r_1()
            .border_color(t.border_subtle)
            .justify_between()
            .child(
                v_flex()
                    .w_full()
                    .child(
                        h_flex()
                            .w_full()
                            .h_10()
                            .px_3()
                            .border_b_1()
                            .border_color(t.border_subtle)
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(IconName::HeartPulse)
                                            .size(px(15.))
                                            .text_color(t.accent),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child("sysvet"),
                                    ),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .py(px(1.))
                                    .rounded_sm()
                                    .bg(t.bg_elevated)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .font_family(mono.clone())
                                    .text_size(px(10.))
                                    .text_color(t.text_muted)
                                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .p_2()
                            .gap_0p5()
                            .child(sidebar_nav_item(
                                "nav-overview",
                                s.nav_overview,
                                IconName::Gauge,
                                self.active_tab == ActiveTab::Overview,
                                None,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Overview;
                                    cx.notify();
                                }),
                            ))
                            .child(sidebar_nav_item(
                                "nav-monitor",
                                s.nav_monitor,
                                IconName::Activity,
                                self.active_tab == ActiveTab::Monitor,
                                None,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Monitor;
                                    cx.notify();
                                }),
                            ))
                            .child(sidebar_nav_item(
                                "nav-cleaner",
                                s.nav_cleaner,
                                IconName::BroomSparkles,
                                self.active_tab == ActiveTab::Cleaner,
                                cleaner_badge,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Cleaner;
                                    cx.notify();
                                }),
                            ))
                            .child(sidebar_nav_item(
                                "nav-storage",
                                s.nav_storage,
                                IconName::HardDrive,
                                self.active_tab == ActiveTab::Storage,
                                None,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Storage;
                                    cx.notify();
                                }),
                            ))
                            .child(sidebar_nav_item(
                                "nav-services",
                                s.nav_services,
                                IconName::Server,
                                self.active_tab == ActiveTab::Services,
                                svc_badge,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Services;
                                    cx.notify();
                                }),
                            ))
                            .child(sidebar_nav_item(
                                "nav-diagnostics",
                                s.nav_diagnostics,
                                IconName::HeartPulse,
                                self.active_tab == ActiveTab::Diagnostics,
                                diag_badge,
                                t,
                                mono.clone(),
                                cx.listener(|view, _, _, cx| {
                                    view.active_tab = ActiveTab::Diagnostics;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .p_2()
                    .border_t_1()
                    .border_color(t.border_subtle)
                    .child(sidebar_nav_item(
                        "nav-settings",
                        s.nav_settings,
                        IconName::Settings,
                        self.active_tab == ActiveTab::Settings,
                        None,
                        t,
                        mono,
                        cx.listener(|view, _, _, cx| {
                            view.active_tab = ActiveTab::Settings;
                            cx.notify();
                        }),
                    )),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(self.settings.theme);
        let mono = mono_font(cx);
        let s = i18n::tr(self.settings.language);
        let (fail, warn, pass) = self.active_severity_counts();
        let score = self
            .report
            .as_ref()
            .map(|r| r.health_score(&self.settings.ignored_checks));

        let (led_color, status_text) = if self.scanning {
            (t.accent, s.scanning.to_string())
        } else if let Some(sc) = score {
            let color = score_color(sc, t);
            let summary = if fail > 0 || warn > 0 {
                format!("{sc}/100 · {fail} {} · {warn} {}", s.fail_short, s.warn_short)
            } else {
                format!("{sc}/100 · {pass} OK")
            };
            (color, summary)
        } else {
            (t.text_muted, "—".to_string())
        };

        let vitals_text = self.monitor_sample.as_ref().map(|m| {
            format!("CPU {:>4.1}%  RAM {:>2.0}%", m.cpu_total_pct, m.mem_pct())
        });

        let has_drawer_log =
            self.runner_state.status != TaskStatus::Idle || !self.runner_state.lines.is_empty();
        let task_color = match self.runner_state.status {
            TaskStatus::Running => t.accent,
            TaskStatus::Succeeded => t.success,
            TaskStatus::Failed(_) => t.danger,
            TaskStatus::Idle => t.text_muted,
        };

        h_flex()
            .w_full()
            .h_6()
            .flex_shrink_0()
            .px_3()
            .bg(t.bg_base)
            .border_t_1()
            .border_color(t.border_subtle)
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(status_led(led_color))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_secondary)
                                    .child(status_text),
                            ),
                    )
                    .when_some(vitals_text, |el, txt| {
                        el.child(div().w(px(1.)).h(px(10.)).bg(t.border_subtle))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(11.))
                                    .text_color(t.text_muted)
                                    .child(txt),
                            )
                    })
                    .when(has_drawer_log, |el| {
                        el.child(div().w(px(1.)).h(px(10.)).bg(t.border_subtle))
                            .child(
                                h_flex()
                                    .id("status-drawer-toggle")
                                    .px_1p5()
                                    .py(px(1.))
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .items_center()
                                    .gap_1()
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.drawer_open = !view.drawer_open;
                                        cx.notify();
                                    }))
                                    .child(status_led(task_color))
                                    .child(
                                        div()
                                            .font_family(mono.clone())
                                            .text_size(px(11.))
                                            .text_color(t.text_secondary)
                                            .child(self.runner_state.title.clone()),
                                    ),
                            )
                    }),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(kbd_badge("Alt+1-7", t, mono.clone()))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(t.text_muted)
                                    .child("Tabs"),
                            ),
                    )
                    .child(div().w(px(1.)).h(px(10.)).bg(t.border_subtle))
                    .child(
                        div()
                            .font_family(mono)
                            .text_size(px(11.))
                            .text_color(t.text_muted)
                            .child(concat!("sysvet ", env!("CARGO_PKG_VERSION"))),
                    ),
            )
    }
}

#[allow(clippy::too_many_arguments)]
fn sidebar_nav_item(
    id: impl Into<ElementId>,
    label: &'static str,
    icon: IconName,
    active: bool,
    badge: Option<(usize, Hsla)>,
    t: theme::Theme,
    mono: SharedString,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    h_flex()
        .id(id)
        .w_full()
        .h_7()
        .pr_2()
        .rounded_sm()
        .overflow_hidden()
        .cursor_pointer()
        .items_center()
        .justify_between()
        .bg(if active {
            t.bg_selected
        } else {
            gpui_kit::transparent_black()
        })
        .when(!active, |el| el.hover(move |st| st.bg(t.bg_hover)))
        .on_click(on_click)
        .child(
            h_flex()
                .h_full()
                .items_center()
                .gap_2()
                .child(div().w(px(2.)).h_full().bg(if active {
                    t.accent
                } else {
                    gpui_kit::transparent_black()
                }))
                .child(Icon::new(icon).size(px(14.)).text_color(if active {
                    t.accent
                } else {
                    t.text_muted
                }))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active {
                            t.text_primary
                        } else {
                            t.text_secondary
                        })
                        .child(label),
                ),
        )
        .when_some(badge, |el, (count, color)| {
            el.child(
                div()
                    .px_1p5()
                    .py(px(1.))
                    .rounded_sm()
                    .bg(color.opacity(0.14))
                    .font_family(mono)
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(format!("{count}")),
            )
        })
}

impl Render for SysvetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(self.settings.theme);
        let s = i18n::tr(self.settings.language);
        let drawer = console_drawer::render_console_drawer(self, cx);

        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .bg(t.bg_base)
            .text_color(t.text_primary)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .bg(t.bg_surface)
                            .child(header::render_header(self, cx))
                            .child(
                                div()
                                    .id("main-scroll-content")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scrollbar()
                                    .p_4()
                                    .child(match self.active_tab {
                                        ActiveTab::Settings => {
                                            settings_view::render_settings(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Monitor => {
                                            monitor_view::render_monitor(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Cleaner => {
                                            cleaner_view::render_cleaner(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Storage => {
                                            storage_view::render_storage(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Services => {
                                            services_view::render_services(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Diagnostics => {
                                            diagnostics_view::render_diagnostics(self, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Overview
                                            if self.scanning && self.report.is_none() =>
                                        {
                                            v_flex()
                                                .w_full()
                                                .py_10()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    Icon::new(IconName::RefreshCw)
                                                        .size(px(18.))
                                                        .text_color(t.accent),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(t.text_primary)
                                                        .child(s.scanning),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .text_color(t.text_muted)
                                                        .child(s.scanning_hint),
                                                )
                                                .into_any_element()
                                        }
                                        ActiveTab::Overview => {
                                            overview::render_overview(self, cx).into_any_element()
                                        }
                                    }),
                            )
                            .when_some(drawer, |el, d| el.child(d)),
                    ),
            )
            .child(self.render_status_bar(cx))
    }
}
