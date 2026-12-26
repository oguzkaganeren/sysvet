use gpui_kit::{Hsla, assets::IconName, rgb};

use crate::model::{Category, Severity};
use crate::settings::ThemePreference;

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub sidebar: Hsla,
    pub surface: Hsla,
    pub surface_recessed: Hsla,
    pub surface_code: Hsla,
    pub footer: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_dim: Hsla,
    pub accent: Hsla,
    pub accent_bar: Hsla,
    pub pass: Hsla,
    pub pass_bar: Hsla,
    pub info: Hsla,
    pub warn: Hsla,
    pub fail: Hsla,
}

pub fn palette(theme: ThemePreference) -> Palette {
    match theme {
        ThemePreference::Dark => Palette {
            canvas: rgb(0x1b1f27).into(),
            sidebar: rgb(0x222732).into(),
            surface: rgb(0x282e3a).into(),
            surface_recessed: rgb(0x1e232d).into(),
            surface_code: rgb(0x161a21).into(),
            footer: rgb(0x171b22).into(),
            border: rgb(0x343c4b).into(),
            border_strong: rgb(0x454f62).into(),
            text: rgb(0xf3f6fa).into(),
            text_muted: rgb(0xa3b0c4).into(),
            text_dim: rgb(0x748196).into(),
            accent: rgb(0x2f9cf4).into(),
            accent_bar: rgb(0x1d82e0).into(),
            pass: rgb(0x47b824).into(),
            pass_bar: rgb(0x46a818).into(),
            info: rgb(0x38bdf8).into(),
            warn: rgb(0xe59417).into(),
            fail: rgb(0xe5484d).into(),
        },
        ThemePreference::Light => Palette {
            canvas: rgb(0xf1f4f8).into(),
            sidebar: rgb(0xe8edf4).into(),
            surface: rgb(0xffffff).into(),
            surface_recessed: rgb(0xf0f4f9).into(),
            surface_code: rgb(0xf1f5f9).into(),
            footer: rgb(0xe4eaf2).into(),
            border: rgb(0xd7e0ec).into(),
            border_strong: rgb(0xbcc8d9).into(),
            text: rgb(0x111827).into(),
            text_muted: rgb(0x4b5563).into(),
            text_dim: rgb(0x6b7280).into(),
            accent: rgb(0x1d82e0).into(),
            accent_bar: rgb(0x1d82e0).into(),
            pass: rgb(0x16a34a).into(),
            pass_bar: rgb(0x22a634).into(),
            info: rgb(0x2563eb).into(),
            warn: rgb(0xd97706).into(),
            fail: rgb(0xdc2626).into(),
        },
    }
}

pub fn severity_color(p: Palette, severity: Severity) -> Hsla {
    match severity {
        Severity::Fail => p.fail,
        Severity::Warn => p.warn,
        Severity::Info => p.info,
        Severity::Pass => p.pass,
    }
}

pub fn score_color(score: u8, p: Palette) -> Hsla {
    if score >= 85 {
        p.pass
    } else if score >= 60 {
        p.accent
    } else {
        p.fail
    }
}

pub fn category_icon(category: Category) -> IconName {
    match category {
        Category::BootAndKernel => IconName::Cpu,
        Category::DriversAndHardware => IconName::Gpu,
        Category::Performance => IconName::Zap,
        Category::Storage => IconName::Layers,
        Category::Security => IconName::Power,
        Category::SystemHygiene => IconName::Sparkles,
        Category::Packages => IconName::Activity,
    }
}

pub fn format_uptime(secs: u64) -> String {
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    if hours >= 24 {
        let days = hours / 24;
        let rem_h = hours % 24;
        format!("{days}d {rem_h}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}
