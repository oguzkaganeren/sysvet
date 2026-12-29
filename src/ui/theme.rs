use gpui_kit::{
    App, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    assets::IconName,
    component::{Theme as GpuiTheme, ThemeMode, h_flex},
    div, px, rgb,
};

use crate::model::{Category, Severity};
use crate::settings::ThemePreference;

/// Centralized semantic design tokens following Profile A: Technical Precision.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    // Surfaces (4-level desktop elevation hierarchy)
    pub bg_base: Hsla,
    pub bg_surface: Hsla,
    pub bg_elevated: Hsla,
    pub bg_hover: Hsla,
    pub bg_selected: Hsla,

    // Borders
    pub border_subtle: Hsla,
    pub border_strong: Hsla,

    // Text
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,

    // Semantic Accents (single primary accent + semantic status)
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
}

pub fn theme(pref: ThemePreference) -> Theme {
    match pref {
        ThemePreference::Dark => Theme {
            bg_base: rgb(0x111214).into(),
            bg_surface: rgb(0x18191c).into(),
            bg_elevated: rgb(0x202226).into(),
            bg_hover: rgb(0x26292f).into(),
            bg_selected: rgb(0x2b2f37).into(),
            border_subtle: rgb(0x2a2d32).into(),
            border_strong: rgb(0x3a3e47).into(),
            text_primary: rgb(0xeceef2).into(),
            text_secondary: rgb(0xa6abb6).into(),
            text_muted: rgb(0x727885).into(),
            accent: rgb(0x3b82f6).into(),
            accent_hover: rgb(0x2563eb).into(),
            success: rgb(0x22c55e).into(),
            warning: rgb(0xe5a00d).into(),
            danger: rgb(0xef4444).into(),
        },
        ThemePreference::Light => Theme {
            bg_base: rgb(0xf2f3f5).into(),
            bg_surface: rgb(0xffffff).into(),
            bg_elevated: rgb(0xf7f8fa).into(),
            bg_hover: rgb(0xeceef2).into(),
            bg_selected: rgb(0xe4e8f0).into(),
            border_subtle: rgb(0xdfe2e8).into(),
            border_strong: rgb(0xc6cbd4).into(),
            text_primary: rgb(0x111317).into(),
            text_secondary: rgb(0x4b5160).into(),
            text_muted: rgb(0x737a8a).into(),
            accent: rgb(0x2563eb).into(),
            accent_hover: rgb(0x1d4ed8).into(),
            success: rgb(0x16a34a).into(),
            warning: rgb(0xd97706).into(),
            danger: rgb(0xdc2626).into(),
        },
    }
}

/// Syncs `gpui-kit`'s global component theme with our Technical Precision tokens.
pub fn sync_gpui_theme(pref: ThemePreference, window: Option<&mut Window>, cx: &mut App) {
    let mode = match pref {
        ThemePreference::Dark => ThemeMode::Dark,
        ThemePreference::Light => ThemeMode::Light,
    };
    GpuiTheme::change(mode, window, cx);

    let t = theme(pref);
    let gt = GpuiTheme::global_mut(cx);
    gt.radius = px(4.);
    gt.radius_lg = px(6.);
    gt.shadow = false;
    gt.colors.background = t.bg_surface;
    gt.colors.border = t.border_subtle;
    gt.colors.primary = t.accent;
    gt.colors.primary_hover = t.accent_hover;
    gt.colors.primary_active = t.accent_hover;
    gt.colors.button_primary = t.accent;
    gt.colors.button_primary_hover = t.accent_hover;
    gt.colors.button_primary_active = t.accent_hover;
    gt.colors.ring = t.accent;
    gt.colors.accent = t.bg_hover;
    gt.colors.accent_foreground = t.text_primary;
    gt.colors.secondary = t.bg_elevated;
    gt.colors.secondary_hover = t.bg_hover;
    gt.colors.secondary_foreground = t.text_primary;
    gt.colors.muted = t.bg_elevated;
    gt.colors.muted_foreground = t.text_muted;
    gt.colors.sidebar = t.bg_base;
    gt.colors.sidebar_border = t.border_subtle;
    gt.colors.sidebar_foreground = t.text_secondary;
    gt.colors.danger = t.danger;
    gt.colors.success = t.success;
    gt.colors.warning = t.warning;
}

/// Returns the safely-resolved system monospace font family from `gpui-kit`.
pub fn mono_font(cx: &App) -> SharedString {
    GpuiTheme::global(cx).mono_font_family.clone()
}

/// Compact keyboard shortcut hint badge (`Ctrl+R`, `Esc`, `1-7`, etc.).
pub fn kbd_badge(label: &'static str, t: Theme, mono: SharedString) -> impl IntoElement {
    div()
        .px_1()
        .py(px(1.))
        .rounded_sm()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .font_family(mono)
        .text_size(px(10.))
        .text_color(t.text_muted)
        .child(label)
}

/// Crisp 6px status LED dot.
pub fn status_led(color: Hsla) -> impl IntoElement {
    div()
        .size(px(6.))
        .flex_shrink_0()
        .rounded_full()
        .bg(color)
}

/// Subtle uppercase tracked section header label (`10px` Medium).
pub fn section_label(label: impl Into<SharedString>, t: Theme) -> impl IntoElement {
    div()
        .text_size(px(10.))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(t.text_muted)
        .child(label.into().to_uppercase())
}

/// Compact tabular badge (`10px` Medium, `rounded_sm()`).
pub fn pill_badge(
    label: impl Into<SharedString>,
    color: Hsla,
    mono: Option<SharedString>,
) -> impl IntoElement {
    let mut el = h_flex()
        .px_1p5()
        .py(px(1.))
        .rounded_sm()
        .bg(color.opacity(0.14))
        .border_1()
        .border_color(color.opacity(0.28))
        .text_size(px(10.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(color);
    if let Some(m) = mono {
        el = el.font_family(m);
    }
    el.child(label.into())
}

pub fn severity_color(t: Theme, severity: Severity) -> Hsla {
    match severity {
        Severity::Fail => t.danger,
        Severity::Warn => t.warning,
        Severity::Info => t.accent,
        Severity::Pass => t.success,
    }
}

pub fn score_color(score: u8, t: Theme) -> Hsla {
    if score >= 85 {
        t.success
    } else if score >= 60 {
        t.warning
    } else {
        t.danger
    }
}

pub fn temp_color(temp_c: f32, t: Theme) -> Hsla {
    if temp_c >= 82.0 {
        t.danger
    } else if temp_c >= 66.0 {
        t.warning
    } else {
        t.success
    }
}

pub fn usage_color(pct: f32, t: Theme) -> Hsla {
    if pct >= 90.0 {
        t.danger
    } else if pct >= 75.0 {
        t.warning
    } else {
        t.accent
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
