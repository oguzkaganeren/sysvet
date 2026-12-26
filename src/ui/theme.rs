use gpui_kit::{Hsla, assets::IconName, rgb};

use crate::model::{Category, Severity};
use crate::settings::ThemePreference;

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub sidebar: Hsla,
    pub surface: Hsla,
    pub surface_code: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_dim: Hsla,
    pub accent: Hsla,
    pub pass: Hsla,
    pub info: Hsla,
    pub warn: Hsla,
    pub fail: Hsla,
}

pub fn palette(theme: ThemePreference) -> Palette {
    match theme {
        ThemePreference::Dark => Palette {
            canvas: rgb(0x09090b).into(),
            sidebar: rgb(0x0e0e11).into(),
            surface: rgb(0x141418).into(),
            surface_code: rgb(0x0c0c0f).into(),
            border: rgb(0x23232a).into(),
            border_strong: rgb(0x32323c).into(),
            text: rgb(0xfafafa).into(),
            text_muted: rgb(0xa1a1aa).into(),
            text_dim: rgb(0x71717a).into(),
            accent: rgb(0x38bdf8).into(),
            pass: rgb(0x22c55e).into(),
            info: rgb(0x60a5fa).into(),
            warn: rgb(0xf59e0b).into(),
            fail: rgb(0xf43f5e).into(),
        },
        ThemePreference::Light => Palette {
            canvas: rgb(0xf8f9fb).into(),
            sidebar: rgb(0xf1f3f6).into(),
            surface: rgb(0xffffff).into(),
            surface_code: rgb(0xf1f5f9).into(),
            border: rgb(0xe4e7ec).into(),
            border_strong: rgb(0xcbd5e1).into(),
            text: rgb(0x0f172a).into(),
            text_muted: rgb(0x475569).into(),
            text_dim: rgb(0x64748b).into(),
            accent: rgb(0x0284c7).into(),
            pass: rgb(0x16a34a).into(),
            info: rgb(0x2563eb).into(),
            warn: rgb(0xd97706).into(),
            fail: rgb(0xe11d48).into(),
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
        p.warn
    } else {
        p.fail
    }
}

pub fn temp_color(temp_c: f32, p: Palette) -> Hsla {
    if temp_c >= 82.0 {
        p.fail
    } else if temp_c >= 66.0 {
        p.warn
    } else {
        p.pass
    }
}

pub fn usage_color(pct: f32, p: Palette) -> Hsla {
    if pct >= 90.0 {
        p.fail
    } else if pct >= 75.0 {
        p.warn
    } else {
        p.accent
    }
}

pub fn category_icon(category: Category) -> IconName {
    match category {
        Category::BootAndKernel => IconName::Cpu,
        Category::DriversAndHardware => IconName::Gpu,
        Category::Performance => IconName::Zap,
        Category::Storage => IconName::HardDrive,
        Category::Security => IconName::Shield,
        Category::SystemHygiene => IconName::Sparkles,
        Category::Packages => IconName::Package,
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
