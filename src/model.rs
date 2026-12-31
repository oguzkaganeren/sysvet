use serde::{Deserialize, Serialize};

use crate::snapshot::BootDiff;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Pass,
    Info,
    Warn,
    Fail,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Pass => "PASS",
            Severity::Info => "INFO",
            Severity::Warn => "WARN",
            Severity::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    BootAndKernel,
    DriversAndHardware,
    Performance,
    Storage,
    Security,
    SystemHygiene,
    Packages,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::BootAndKernel => "Boot & Kernel",
            Category::DriversAndHardware => "Drivers & Hardware",
            Category::Performance => "Gaming & Performance",
            Category::Storage => "Storage",
            Category::Security => "Security",
            Category::SystemHygiene => "System Hygiene",
            Category::Packages => "Packages",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub id: String,
    pub category: Category,
    pub severity: Severity,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix_command: Option<String>,
}

impl CheckResult {
    pub fn new(
        id: impl Into<String>,
        category: Category,
        severity: Severity,
        title: impl Into<String>,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            category,
            severity,
            title: title.into(),
            summary: summary.into(),
            details: None,
            fix_hint: None,
            fix_command: None,
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        let d = details.into();
        if !d.trim().is_empty() {
            self.details = Some(d);
        }
        self
    }

    pub fn with_fix(
        mut self,
        hint: impl Into<String>,
        command: Option<impl Into<String>>,
    ) -> Self {
        self.fix_hint = Some(hint.into());
        self.fix_command = command.map(Into::into);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub distro_name: String,
    pub distro_id: String,
    pub distro_id_like: String,
    pub kernel_version: String,
    pub boot_id: String,
    pub hostname: String,
    pub uptime_secs: u64,
    pub is_arch_based: bool,
    pub is_cachyos: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BootUnitTiming {
    pub unit: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub timestamp: String,
    pub system: SystemInfo,
    pub checks: Vec<CheckResult>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slowest_boot_units: Vec<BootUnitTiming>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boot_diff: Option<BootDiff>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeverityCounts {
    pub pass: usize,
    pub info: usize,
    pub warn: usize,
    pub fail: usize,
}

impl DiagnosticReport {
    #[cfg(test)]
    pub fn counts(&self) -> SeverityCounts {
        self.counts_filtered(&[])
    }

    pub fn counts_filtered(&self, ignored_ids: &[String]) -> SeverityCounts {
        let mut counts = SeverityCounts::default();
        for check in &self.checks {
            if ignored_ids.iter().any(|id| id == &check.id) {
                continue;
            }
            match check.severity {
                Severity::Pass => counts.pass += 1,
                Severity::Info => counts.info += 1,
                Severity::Warn => counts.warn += 1,
                Severity::Fail => counts.fail += 1,
            }
        }
        counts
    }

    #[cfg(test)]
    pub fn overall_severity(&self) -> Severity {
        self.overall_severity_filtered(&[])
    }

    pub fn overall_severity_filtered(&self, ignored_ids: &[String]) -> Severity {
        self.checks
            .iter()
            .filter(|c| !ignored_ids.iter().any(|id| id == &c.id))
            .map(|c| c.severity)
            .max()
            .unwrap_or(Severity::Pass)
    }

    pub fn health_score(&self, ignored_ids: &[String]) -> u8 {
        let mut score: i32 = 100;
        for check in &self.checks {
            if ignored_ids.iter().any(|id| id == &check.id) {
                continue;
            }
            match check.severity {
                Severity::Fail => score -= 22,
                Severity::Warn => score -= 6,
                Severity::Info | Severity::Pass => {}
            }
        }
        score.clamp(0, 100) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_counts_and_overall_severity() {
        let report = DiagnosticReport {
            timestamp: "2026-12-25T22:00:00Z".into(),
            system: SystemInfo {
                distro_name: "CachyOS".into(),
                distro_id: "cachyos".into(),
                distro_id_like: "arch".into(),
                kernel_version: "6.18.2-cachyos".into(),
                boot_id: "test-boot".into(),
                hostname: "test-host".into(),
                uptime_secs: 120,
                is_arch_based: true,
                is_cachyos: true,
            },
            checks: vec![
                CheckResult::new("a", Category::BootAndKernel, Severity::Pass, "A", "ok"),
                CheckResult::new("b", Category::Storage, Severity::Warn, "B", "warn"),
                CheckResult::new("c", Category::Packages, Severity::Info, "C", "info"),
            ],
            slowest_boot_units: Vec::new(),
            boot_diff: None,
            duration_ms: 42,
        };

        assert_eq!(
            report.counts(),
            SeverityCounts {
                pass: 1,
                info: 1,
                warn: 1,
                fail: 0,
            }
        );
        assert_eq!(report.overall_severity(), Severity::Warn);
        assert_eq!(report.overall_severity_filtered(&["b".into()]), Severity::Info);
        assert_eq!(
            report.overall_severity_filtered(&["b".into(), "c".into()]),
            Severity::Pass
        );
    }
}
