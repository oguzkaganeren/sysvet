use std::path::Path;

use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::Input,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::i18n;
use crate::runner::is_safe_user_delete_path;
use crate::snapshots::{self, SnapshotBackend};
use crate::storage_analyzer::format_bytes_short;
use crate::ui::accordion::render_accordion;
use crate::ui::cards::render_check_card;
use crate::ui::theme::{mono_font, pill_badge, theme, usage_color};
use crate::ui::{RefreshTarget, StorageSubTab, SysvetView};

const DISK_PREVIEW_LIMIT: usize = 15;

pub fn render_storage(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let sub_bar = h_flex()
        .p_0p5()
        .rounded_sm()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .gap_0p5()
        .child(sub_btn(
            "st-tab-analyzer",
            s.st_sub_analyzer,
            view.storage_sub == StorageSubTab::Analyzer,
            cx.listener(|view, _, _, cx| {
                view.storage_sub = StorageSubTab::Analyzer;
                if view.disk_analysis.is_none()
                    && !view.disk_analyzing
                    && let Some(home) = dirs::home_dir()
                {
                    view.analyze_dir(home, cx);
                }
                cx.notify();
            }),
        ))
        .child(sub_btn(
            "st-tab-snapshots",
            s.st_sub_snapshots,
            view.storage_sub == StorageSubTab::Snapshots,
            cx.listener(|view, _, _, cx| {
                view.storage_sub = StorageSubTab::Snapshots;
                if view.snapshots_state.is_none() && !view.snapshots_loading {
                    view.refresh_snapshots(None, false, cx);
                }
                cx.notify();
            }),
        ))
        .child(sub_btn(
            "st-tab-smart",
            s.st_sub_smart,
            view.storage_sub == StorageSubTab::Smart,
            cx.listener(|view, _, _, cx| {
                view.storage_sub = StorageSubTab::Smart;
                cx.notify();
            }),
        ));

    let body = match view.storage_sub {
        StorageSubTab::Analyzer => render_analyzer(view, cx).into_any_element(),
        StorageSubTab::Snapshots => render_snapshots(view, cx).into_any_element(),
        StorageSubTab::Smart => render_smart(view, cx).into_any_element(),
    };

    v_flex().w_full().gap_3().child(h_flex().child(sub_bar)).child(body)
}

fn sub_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let b = Button::new(id).xsmall().label(label);
    let b = if active { b.primary() } else { b.ghost() };
    b.on_click(on_click)
}

fn render_analyzer(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);
    let home = dirs::home_dir();

    let mut page = v_flex().w_full().gap_2p5();

    // Mounted filesystems accordion
    if let Some(si) = &view.sysinfo
        && !si.storage.mounts.is_empty()
    {
        let max_pct = si
            .storage
            .mounts
            .iter()
            .filter(|m| m.total_bytes > 0)
            .map(|m| (m.used_bytes as f32 / m.total_bytes as f32 * 100.0).clamp(0.0, 100.0))
            .fold(0.0f32, f32::max);
        let summary = format!(
            "{} mount(s) · highest {max_pct:.0}%",
            si.storage.mounts.len()
        );
        let mounts_open = view.expanded_sections.contains("st_mounts");
        let mono_mnt = mono.clone();
        let mounts_body = mounts_open.then(|| {
            h_flex()
                .w_full()
                .flex_wrap()
                .rounded_sm()
                .overflow_hidden()
                .border_1()
                .border_color(t.border_subtle)
                .children(si.storage.mounts.iter().enumerate().map(|(idx, m)| {
                    let pct = if m.total_bytes > 0 {
                        (m.used_bytes as f32 / m.total_bytes as f32 * 100.0).clamp(0.0, 100.0)
                    } else {
                        0.0
                    };
                    let c = usage_color(pct, t);
                    let mp = m.mountpoint.clone();
                    v_flex()
                        .w(px(210.))
                        .flex_grow(1.0)
                        .p_2p5()
                        .gap_1()
                        .bg(t.bg_elevated)
                        .border_r_1()
                        .border_b_1()
                        .border_color(t.border_subtle)
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .font_family(mono_mnt.clone())
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .child(m.mountpoint.clone()),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono_mnt.clone())
                                                .text_size(px(10.))
                                                .text_color(t.text_muted)
                                                .child(m.fs_type.clone()),
                                        ),
                                )
                                .child(
                                    Button::new(("mnt-browse", idx))
                                        .xsmall()
                                        .ghost()
                                        .label(s.st_browse)
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.analyze_dir(mp.clone().into(), cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(3.))
                                .rounded_sm()
                                .bg(t.border_subtle)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative((pct / 100.0).clamp(0.02, 1.0)))
                                        .bg(c),
                                ),
                        )
                        .child(
                            div()
                                .font_family(mono_mnt.clone())
                                .text_size(px(11.))
                                .text_color(t.text_secondary)
                                .child(format!(
                                    "{} / {} ({pct:.0}%)",
                                    format_bytes_short(m.used_bytes),
                                    format_bytes_short(m.total_bytes)
                                )),
                        )
                }))
                .into_any_element()
        });
        page = page.child(render_accordion(
            "st-acc-mounts",
            IconName::HardDrive,
            s.st_mounts_title,
            summary,
            Some((format!("{max_pct:.0}%"), usage_color(max_pct, t))),
            mounts_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("st_mounts", cx)),
            mounts_body,
        ));
    }

    // Quick jump chips + path toolbar
    let mut quick_paths: Vec<(&'static str, std::path::PathBuf)> = Vec::new();
    if let Some(ref h) = home {
        quick_paths.push(("Home", h.clone()));
        quick_paths.push(("~/.cache", h.join(".cache")));
        quick_paths.push(("~/.local/share", h.join(".local/share")));
    }
    quick_paths.push(("/var/log", "/var/log".into()));
    quick_paths.push(("/", "/".into()));

    let current_path = view.disk_current_path.clone();
    let parent_path = Path::new(&current_path).parent().map(|p| p.to_path_buf());
    let refresh_path = current_path.clone();

    let nav_bar = v_flex()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .px_2p5()
                .py_1p5()
                .items_center()
                .gap_1()
                .border_b_1()
                .border_color(t.border_subtle)
                .children(quick_paths.into_iter().enumerate().map(|(idx, (lbl, path))| {
                    let is_curr = path.to_string_lossy() == current_path;
                    let b = Button::new(("disk-quick", idx)).xsmall().label(lbl);
                    let b = if is_curr { b.primary() } else { b.ghost() };
                    b.on_click(cx.listener(move |view, _, _, cx| {
                        view.analyze_dir(path.clone(), cx);
                    }))
                })),
        )
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .px_2p5()
                .py_1p5()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("disk-up")
                                .xsmall()
                                .ghost()
                                .icon(IconName::ArrowUp)
                                .disabled(parent_path.is_none())
                                .label(s.st_up)
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if let Some(ref pp) = parent_path {
                                        view.analyze_dir(pp.clone(), cx);
                                    }
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(current_path.clone()),
                        ),
                )
                .child(
                    Button::new("disk-refresh")
                        .xsmall()
                        .ghost()
                        .icon(IconName::RefreshCw)
                        .disabled(view.disk_analyzing)
                        .label(s.refresh)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.analyze_dir(refresh_path.clone().into(), cx);
                        })),
                ),
        );

    page = page.child(nav_bar);

    if view.disk_analyzing {
        return page.child(
            v_flex()
                .w_full()
                .py_8()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::RefreshCw).size(px(16.)).text_color(t.accent))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(t.text_muted)
                        .child(s.st_analyzing),
                ),
        );
    }

    let Some(analysis) = &view.disk_analysis else {
        return page;
    };

    if analysis.entries.is_empty() {
        return page.child(
            div()
                .w_full()
                .p_4()
                .rounded_md()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .text_center()
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(s.st_empty_dir),
        );
    }

    let max_bytes = analysis
        .entries
        .iter()
        .map(|e| e.size_bytes)
        .max()
        .unwrap_or(1)
        .max(1);

    let total_entries = analysis.entries.len();
    let visible_limit = if view.show_all_disk_entries {
        total_entries
    } else {
        DISK_PREVIEW_LIMIT
    };

    let entries_table = v_flex()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .children(
            analysis
                .entries
                .iter()
                .take(visible_limit)
                .enumerate()
                .map(|(idx, entry)| {
                    let ratio = (entry.size_bytes as f32 / max_bytes as f32).clamp(0.03, 1.0);
                    let pct = if analysis.total_bytes > 0 {
                        (entry.size_bytes as f32 / analysis.total_bytes as f32 * 100.0)
                            .clamp(0.0, 100.0)
                    } else {
                        0.0
                    };
                    let drill_path = entry.path.clone();
                    let open_path = entry.path.clone();
                    let trash_path = entry.path.clone();
                    let can_trash = home
                        .as_deref()
                        .is_some_and(|h| is_safe_user_delete_path(Path::new(&entry.path), h));

                    h_flex()
                        .w_full()
                        .h_8()
                        .px_2p5()
                        .border_b_1()
                        .border_color(t.border_subtle)
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .hover(move |st| st.bg(t.bg_hover))
                        .child(
                            h_flex()
                                .id(("disk-entry", idx))
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .items_center()
                                .gap_2()
                                .when(entry.is_dir, |el| {
                                    el.cursor_pointer().on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.show_all_disk_entries = false;
                                            view.analyze_dir(drill_path.clone().into(), cx);
                                        },
                                    ))
                                })
                                .child(
                                    Icon::new(if entry.is_dir {
                                        IconName::Folder
                                    } else {
                                        IconName::FileText
                                    })
                                    .size(px(13.))
                                    .text_color(if entry.is_dir {
                                        t.accent
                                    } else {
                                        t.text_muted
                                    }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(entry.name.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(64.))
                                        .h(px(3.))
                                        .rounded_sm()
                                        .bg(t.border_subtle)
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(ratio))
                                                .bg(t.accent.opacity(0.85)),
                                        ),
                                )
                                .child(
                                    div()
                                        .w(px(32.))
                                        .text_right()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .text_color(t.text_muted)
                                        .child(format!("{pct:.0}%")),
                                )
                                .child(
                                    div()
                                        .w(px(66.))
                                        .text_right()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.text_secondary)
                                        .child(format_bytes_short(entry.size_bytes)),
                                )
                                .child(
                                    Button::new(("disk-open", idx))
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::FolderOpen)
                                        .on_click(cx.listener(move |view, _, window, cx| {
                                            view.open_path(&open_path, window, cx);
                                        })),
                                )
                                .when(can_trash, |el| {
                                    el.child(
                                        Button::new(("disk-trash", idx))
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Trash)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                view.trash_disk_entry(
                                                    Path::new(&trash_path),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                }),
                        )
                }),
        )
        .when(total_entries > DISK_PREVIEW_LIMIT, |el| {
            el.child(
                h_flex().w_full().py_1().justify_center().bg(t.bg_elevated).child(
                    Button::new("disk-toggle-all")
                        .xsmall()
                        .ghost()
                        .label(if view.show_all_disk_entries {
                            s.show_less.to_string()
                        } else {
                            format!("{} {total_entries}", s.show_all_prefix)
                        })
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.show_all_disk_entries = !view.show_all_disk_entries;
                            cx.notify();
                        })),
                ),
            )
        });

    page.child(entries_table)
}

fn render_snapshots(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);
    let is_running = view.is_task_running();

    if view.snapshots_loading {
        return v_flex()
            .w_full()
            .py_8()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::RefreshCw).size(px(16.)).text_color(t.accent))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(t.text_muted)
                    .child(s.scanning),
            );
    }

    let Some(state) = &view.snapshots_state else {
        return v_flex()
            .w_full()
            .p_4()
            .rounded_md()
            .bg(t.bg_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .items_center()
            .child(
                Button::new("snap-init-load")
                    .xsmall()
                    .primary()
                    .label(s.st_snap_load_admin)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.refresh_snapshots(None, true, cx);
                    })),
            );
    };

    if state.backend == SnapshotBackend::None {
        return v_flex()
            .w_full()
            .p_4()
            .rounded_md()
            .bg(t.bg_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(t.text_muted)
                    .child(s.st_snap_none),
            );
    }

    let backend_name = match state.backend {
        SnapshotBackend::Snapper => "Snapper",
        SnapshotBackend::Timeshift => "Timeshift",
        SnapshotBackend::None => "None",
    };

    let mut page = v_flex().w_full().gap_2p5();

    let header = v_flex()
        .w_full()
        .p_3()
        .gap_2()
        .rounded_md()
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_subtle)
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(IconName::Camera).size(px(14.)).text_color(t.accent))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(format!("{}: {backend_name}", s.st_snap_backend)),
                        )
                        .when(state.limine_sync_enabled, |el| {
                            el.child(pill_badge(s.st_snap_limine, t.success, None))
                        }),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .children(state.configs.iter().enumerate().map(|(idx, cfg)| {
                            let active = *cfg == state.active_config;
                            let cfg_click = cfg.clone();
                            let b = Button::new(("snap-cfg", idx)).xsmall().label(cfg.clone());
                            let b = if active { b.primary() } else { b.ghost() };
                            b.on_click(cx.listener(move |view, _, _, cx| {
                                view.refresh_snapshots(Some(cfg_click.clone()), true, cx);
                            }))
                        }))
                        .child(
                            Button::new("snap-reload")
                                .xsmall()
                                .ghost()
                                .icon(IconName::RefreshCw)
                                .label(s.refresh)
                                .on_click(cx.listener(|view, _, _, cx| {
                                    let cfg = view
                                        .snapshots_state
                                        .as_ref()
                                        .map(|s| s.active_config.clone());
                                    view.refresh_snapshots(cfg, true, cx);
                                })),
                        ),
                ),
        )
        .when(!state.needs_privilege, |el| {
            let sel_count = view.selected_snapshot_ids.len();
            let backend = state.backend;
            let active_cfg = state.active_config.clone();
            let backend_del = state.backend;
            let cfg_del = state.active_config.clone();
            el.child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .child(Input::new(&view.snapshot_desc_input).small()),
                    )
                    .child(
                        Button::new("snap-create-btn")
                            .xsmall()
                            .primary()
                            .icon(IconName::Camera)
                            .disabled(is_running)
                            .label(s.st_snap_create)
                            .on_click(cx.listener(move |view, _, window, cx| {
                                let desc = view.snapshot_desc_text.clone();
                                if let Some(spec) = snapshots::build_create_snapshot_task(
                                    backend,
                                    &active_cfg,
                                    &desc,
                                ) {
                                    view.run_in_app_task(
                                        spec,
                                        RefreshTarget::Snapshots,
                                        window,
                                        cx,
                                    );
                                }
                            })),
                    )
                    .when(sel_count > 0, |el2| {
                        el2.child(
                            Button::new("snap-delete-btn")
                                .xsmall()
                                .danger()
                                .icon(IconName::Trash)
                                .disabled(is_running)
                                .label(format!("{} ({sel_count})", s.st_snap_delete_sel))
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    let ids: Vec<String> =
                                        view.selected_snapshot_ids.iter().cloned().collect();
                                    if let Some(spec) = snapshots::build_delete_snapshots_task(
                                        backend_del,
                                        &cfg_del,
                                        &ids,
                                    ) {
                                        view.selected_snapshot_ids.clear();
                                        view.run_in_app_task(
                                            spec,
                                            RefreshTarget::Snapshots,
                                            window,
                                            cx,
                                        );
                                    }
                                })),
                        )
                    }),
            )
        });

    page = page.child(header);

    if let Some(err) = &state.error {
        page = page.child(
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded_sm()
                .bg(t.warning.opacity(0.12))
                .border_1()
                .border_color(t.warning.opacity(0.35))
                .text_size(px(11.))
                .text_color(t.warning)
                .child(err.clone()),
        );
    }

    if state.needs_privilege {
        return page.child(
            v_flex()
                .w_full()
                .p_6()
                .gap_2p5()
                .items_center()
                .rounded_md()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(t.text_secondary)
                        .child("Snapshot listing requires administrator permission."),
                )
                .child(
                    Button::new("snap-unlock-btn")
                        .xsmall()
                        .primary()
                        .icon(IconName::Shield)
                        .label(s.st_snap_load_admin)
                        .on_click(cx.listener(|view, _, _, cx| {
                            let cfg = view
                                .snapshots_state
                                .as_ref()
                                .map(|s| s.active_config.clone());
                            view.refresh_snapshots(cfg, true, cx);
                        })),
                ),
        );
    }

    if state.snapshots.is_empty() {
        return page.child(
            div()
                .w_full()
                .p_4()
                .rounded_md()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .text_center()
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(s.st_snap_empty),
        );
    }

    let list_table = v_flex()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border_subtle)
        .children(state.snapshots.iter().enumerate().map(|(idx, snap)| {
            let can_delete = snap.id != "0" && !snap.is_current;
            let id_chk = snap.id.clone();
            let checked = view.selected_snapshot_ids.contains(&snap.id);
            h_flex()
                .w_full()
                .flex_wrap()
                .px_3()
                .py_2()
                .bg(if checked {
                    t.bg_selected
                } else if snap.is_current {
                    t.bg_elevated
                } else {
                    t.bg_surface
                })
                .border_b_1()
                .border_color(t.border_subtle)
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .when(can_delete, |el| {
                            el.child(
                                Checkbox::new(("snap-chk", idx))
                                    .checked(checked)
                                    .on_click(cx.listener(move |view, st: &bool, _, cx| {
                                        if *st {
                                            view.selected_snapshot_ids.insert(id_chk.clone());
                                        } else {
                                            view.selected_snapshot_ids.remove(&id_chk);
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(pill_badge(
                            format!("#{}", snap.id),
                            t.accent,
                            Some(mono.clone()),
                        ))
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(if snap.description.is_empty() {
                                                    snap.snap_type.clone()
                                                } else {
                                                    snap.description.clone()
                                                }),
                                        )
                                        .when(snap.is_current, |el| {
                                            el.child(pill_badge(s.st_snap_current, t.accent, None))
                                        }),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(11.))
                                        .text_color(t.text_muted)
                                        .child(snap.date.clone()),
                                ),
                        ),
                )
                .when(!snap.cleanup.is_empty(), |el| {
                    el.child(
                        div()
                            .px_1p5()
                            .py(px(1.))
                            .rounded_sm()
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_subtle)
                            .font_family(mono.clone())
                            .text_size(px(10.))
                            .text_color(t.text_muted)
                            .child(snap.cleanup.clone()),
                    )
                })
        }));

    page.child(list_table)
}

fn render_smart(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let smart_checks: Vec<_> = view
        .report
        .as_ref()
        .map(|r| {
            r.checks
                .iter()
                .filter(|c| c.id.starts_with("storage.smart"))
                .collect()
        })
        .unwrap_or_default();

    let mut page = v_flex().w_full().gap_2p5().child(
        h_flex()
            .w_full()
            .flex_wrap()
            .px_3()
            .py_2p5()
            .gap_3()
            .items_center()
            .justify_between()
            .rounded_md()
            .bg(t.bg_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(s.st_smart_title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.text_secondary)
                            .child(s.st_smart_desc),
                    ),
            )
            .child(
                Button::new("st-run-smart")
                    .xsmall()
                    .primary()
                    .icon(IconName::HardDrive)
                    .disabled(view.smart_scanning)
                    .label(if view.smart_scanning {
                        s.scanning
                    } else {
                        s.st_smart_run
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.trigger_smart_scan(cx);
                    })),
            ),
    );

    if smart_checks.is_empty() {
        page = page.child(
            div()
                .w_full()
                .p_6()
                .rounded_md()
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_subtle)
                .text_center()
                .text_size(px(11.))
                .text_color(t.text_muted)
                .child(s.st_smart_empty),
        );
    } else {
        let mut list = v_flex()
            .w_full()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(t.border_subtle);
        for (idx, check) in smart_checks.into_iter().enumerate() {
            list = list.child(render_check_card(view, idx, check, cx));
        }
        page = page.child(list);
    }

    page
}
