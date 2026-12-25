use std::process::Command;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use ksni::blocking::TrayMethods as _;

use crate::checks;
use crate::model::{DiagnosticReport, Severity};
use crate::settings::AppSettings;

struct SysvetTray {
    score: u8,
    fail: usize,
    warn: usize,
    quit_flag: Arc<AtomicBool>,
    rescan_flag: Arc<AtomicBool>,
}

impl SysvetTray {
    fn from_report(
        report: &DiagnosticReport,
        settings: &AppSettings,
        quit_flag: Arc<AtomicBool>,
        rescan_flag: Arc<AtomicBool>,
    ) -> Self {
        let mut fail = 0;
        let mut warn = 0;
        for c in &report.checks {
            if settings.is_ignored(&c.id) {
                continue;
            }
            match c.severity {
                Severity::Fail => fail += 1,
                Severity::Warn => warn += 1,
                _ => {}
            }
        }
        Self {
            score: report.health_score(&settings.ignored_checks),
            fail,
            warn,
            quit_flag,
            rescan_flag,
        }
    }
}

impl ksni::Tray for SysvetTray {
    fn id(&self) -> String {
        "sysvet".to_string()
    }

    fn icon_name(&self) -> String {
        if self.fail > 0 {
            "dialog-error".to_string()
        } else if self.warn > 0 {
            "dialog-warning".to_string()
        } else {
            "emblem-default".to_string()
        }
    }

    fn title(&self) -> String {
        format!("sysvet — Health {}/100", self.score)
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let desc = format!(
            "Score: {}/100 ({} fail, {} warn)",
            self.score, self.fail, self.warn
        );
        ksni::ToolTip {
            title: "sysvet".to_string(),
            description: desc,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        launch_gui_window();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: format!("Health Score: {}/100", self.score),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Open sysvet".to_string(),
                activate: Box::new(|_| launch_gui_window()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Re-scan Now".to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.rescan_flag.store(true, Ordering::SeqCst);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.quit_flag.store(true, Ordering::SeqCst);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn launch_gui_window() {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(str::to_string))
        .unwrap_or_else(|| "sysvet".to_string());
    let _ = Command::new(exe).spawn();
}

pub fn run_tray_mode() {
    let quit_flag = Arc::new(AtomicBool::new(false));
    let rescan_flag = Arc::new(AtomicBool::new(false));

    let settings = AppSettings::load();
    let initial_report = checks::run_all_checks();
    let tray = SysvetTray::from_report(
        &initial_report,
        &settings,
        Arc::clone(&quit_flag),
        Arc::clone(&rescan_flag),
    );

    let Ok(handle) = tray.spawn() else {
        eprintln!("Failed to initialize system tray icon.");
        return;
    };

    while !quit_flag.load(Ordering::SeqCst) {
        if rescan_flag.swap(false, Ordering::SeqCst) {
            let cfg = AppSettings::load();
            let report = checks::run_all_checks();
            let score = report.health_score(&cfg.ignored_checks);
            let fail = report
                .checks
                .iter()
                .filter(|c| !cfg.is_ignored(&c.id) && c.severity == Severity::Fail)
                .count();
            let warn = report
                .checks
                .iter()
                .filter(|c| !cfg.is_ignored(&c.id) && c.severity == Severity::Warn)
                .count();
            handle.update(|t| {
                t.score = score;
                t.fail = fail;
                t.warn = warn;
            });
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}
