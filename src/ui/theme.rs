use gpui_kit::{
    Background, Hsla, assets::IconName, hsla, linear_color_stop, linear_gradient, rgb,
};

use crate::model::{Category, Severity};
use crate::settings::ThemePreference;

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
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
            canvas: rgb(0x0b0e14).into(),
            surface: rgb(0x121722).into(),
            surface_elevated: rgb(0x181f2e).into(),
            surface_code: rgb(0x090c12).into(),
            border: hsla(0.0, 0.0, 1.0, 0.08),
            border_strong: hsla(0.0, 0.0, 1.0, 0.16),
            text: rgb(0xf1f5f9).into(),
            text_muted: rgb(0x94a3b8).into(),
            text_dim: rgb(0x64748b).into(),
            accent: rgb(0x38bdf8).into(),
            pass: rgb(0x22c55e).into(),
            info: rgb(0x60a5fa).into(),
            warn: rgb(0xf59e0b).into(),
            fail: rgb(0xf43f5e).into(),
        },
        ThemePreference::Light => Palette {
            canvas: rgb(0xf4f6fa).into(),
            surface: rgb(0xffffff).into(),
            surface_elevated: rgb(0xf8fafc).into(),
            surface_code: rgb(0xf1f5f9).into(),
            border: rgb(0xe2e8f0).into(),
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

pub fn hero_gradient(status_color: Hsla, p: Palette) -> Background {
    linear_gradient(
        135.0,
        linear_color_stop(status_color.opacity(0.08), 0.0),
        linear_color_stop(p.surface, 0.48),
    )
}

pub fn titlebar_gradient(p: Palette) -> Background {
    linear_gradient(
        90.0,
        linear_color_stop(p.accent.opacity(0.07), 0.0),
        linear_color_stop(p.canvas, 0.45),
    )
}

pub fn card_gradient(accent: Hsla, highlight: bool, p: Palette) -> Background {
    if highlight {
        linear_gradient(
            125.0,
            linear_color_stop(accent.opacity(0.045), 0.0),
            linear_color_stop(p.surface, 0.34),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(p.surface_elevated, 0.0),
            linear_color_stop(p.surface, 1.0),
        )
    }
}

pub fn score_bar_gradient(score: u8, p: Palette) -> Background {
    let (start, end) = if score >= 85 {
        (p.pass, p.accent)
    } else if score >= 60 {
        (p.warn, rgb(0xfbbf24).into())
    } else {
        (p.fail, p.warn)
    };
    linear_gradient(
        90.0,
        linear_color_stop(start, 0.0),
        linear_color_stop(end, 1.0),
    )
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
