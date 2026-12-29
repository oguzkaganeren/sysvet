use std::path::Path;

use gpui_kit::{
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::cleaner::{self, CleanupItem, format_kib, format_mb};
use crate::i18n;
use crate::ui::accordion::render_accordion;
use crate::ui::theme::{Theme, mono_font, pill_badge, section_label, theme};
use crate::ui::{RefreshTarget, SysvetView};

const ORPHANS_PREVIEW_LIMIT: usize = 20;

pub fn render_cleaner(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let t = theme(view.settings.theme);
    let mono = mono_font(cx);
    let s = i18n::tr(view.settings.language);

    let Some(cln) = &view.cleaner else {
        return v_flex()
            .w_full()
            .py_10()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::RefreshCw).size(px(18.)).text_color(t.accent))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t.text_muted)
                    .child(s.scanning),
            );
    };

    let all_items: Vec<&CleanupItem> = cln
        .system_items
        .iter()
        .chain(cln.dev_items.iter())
        .collect();
    let selected_items: Vec<&CleanupItem> = all_items
        .iter()
        .copied()
        .filter(|i| view.selected_cleanup_ids.contains(&i.id))
        .collect();
    let selected_mb: u64 = selected_items.iter().map(|i| i.reclaimable_mb).sum();
    let selected_count = selected_items.len();
    let is_running = view.is_task_running();

    let clean_label = if selected_mb > 0 {
        format!("{} ({})", s.cln_clean_selected, format_mb(selected_mb))
    } else if selected_count > 0 {
        format!("{} ({selected_count})", s.cln_clean_selected)
    } else {
        s.cln_clean_selected.to_string()
    };

    let mut section_keys: Vec<&'static str> = vec!["cleaner_sys"];
    if !cln.dev_items.is_empty() {
        section_keys.push("cleaner_dev");
    }
    if !cln.orphans.is_empty() {
        section_keys.push("cleaner_orphans");
    }
    if !cln.pacnew_files.is_empty() {
        section_keys.push("cleaner_pacnew");
    }
    if !cln.top_caches.is_empty() {
        section_keys.push("cleaner_caches");
    }
    let all_expanded = section_keys
        .iter()
        .all(|k| view.expanded_sections.contains(k));
    let keys_for_toggle = section_keys.clone();

    // Compact structural action toolbar
    let action_bar = h_flex()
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
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(section_label(s.cln_total_reclaimable, t))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent)
                                .child(format_mb(cln.total_reclaimable_mb)),
                        ),
                )
                .child(div().w(px(1.)).h(px(24.)).bg(t.border_subtle))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(section_label(s.cln_selected, t))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(format!("{selected_count} · {}", format_mb(selected_mb))),
                        ),
                ),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(
                    Button::new("cln-sel-safe")
                        .xsmall()
                        .ghost()
                        .label(s.cln_select_safe)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.select_safe_cleanups(cx);
                        })),
                )
                .child(
                    Button::new("cln-sel-clear")
                        .xsmall()
                        .ghost()
                        .label(s.cln_clear)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.selected_cleanup_ids.clear();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("cln-run-batch")
                        .xsmall()
                        .primary()
                        .icon(IconName::BroomSparkles)
                        .disabled(selected_count == 0 || is_running)
                        .label(clean_label)
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.run_selected_cleanups(window, cx);
                        })),
                ),
        );

    let toolbar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(section_label(s.cln_hint, t))
        .child(
            Button::new("cln-toggle-all")
                .xsmall()
                .ghost()
                .icon(IconName::ChevronsUpDown)
                .label(if all_expanded {
                    s.sys_collapse_all
                } else {
                    s.sys_expand_all
                })
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.toggle_all_sections(&keys_for_toggle, cx);
                })),
        );

    let mut accordions = v_flex().w_full().gap_1p5();

    // 1. System & Package Caches
    let sys_mb: u64 = cln.system_items.iter().map(|i| i.reclaimable_mb).sum();
    let sys_summary = summarize_items(&cln.system_items, s.cln_all_clean);
    let sys_badge = if cln.system_items.is_empty() {
        Some((s.cln_all_clean.to_string(), t.success))
    } else if sys_mb > 0 {
        Some((format_mb(sys_mb), t.accent))
    } else {
        Some((format!("{}", cln.system_items.len()), t.text_muted))
    };
    let sys_open = view.expanded_sections.contains("cleaner_sys");
    let sys_body = sys_open.then(|| {
        render_cleanup_group_body(
            view,
            "sys",
            &cln.system_items,
            s.cln_empty,
            s.cln_select_all,
            s.cln_clear,
            s.admin_badge,
            s.copy_cmd,
            t,
            mono.clone(),
            cx,
        )
    });
    accordions = accordions.child(render_accordion(
        "cln-acc-sys",
        IconName::HardDrive,
        s.cln_sys_title,
        sys_summary,
        sys_badge,
        sys_open,
        t,
        mono.clone(),
        cx.listener(|view, _, _, cx| view.toggle_section("cleaner_sys", cx)),
        sys_body,
    ));

    // 2. Developer & Container Caches
    if !cln.dev_items.is_empty() {
        let dev_mb: u64 = cln.dev_items.iter().map(|i| i.reclaimable_mb).sum();
        let dev_summary = summarize_items(&cln.dev_items, s.cln_all_clean);
        let dev_badge = if dev_mb > 0 {
            Some((format_mb(dev_mb), t.accent))
        } else {
            Some((format!("{}", cln.dev_items.len()), t.text_muted))
        };
        let dev_open = view.expanded_sections.contains("cleaner_dev");
        let dev_body = dev_open.then(|| {
            render_cleanup_group_body(
                view,
                "dev",
                &cln.dev_items,
                s.cln_empty,
                s.cln_select_all,
                s.cln_clear,
                s.admin_badge,
                s.copy_cmd,
                t,
                mono.clone(),
                cx,
            )
        });
        accordions = accordions.child(render_accordion(
            "cln-acc-dev",
            IconName::Terminal,
            s.cln_dev_title,
            dev_summary,
            dev_badge,
            dev_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("cleaner_dev", cx)),
            dev_body,
        ));
    }

    // 3. Orphan Packages
    if !cln.orphans.is_empty() {
        let total_orphan_kib: u64 = cln.orphans.iter().map(|o| o.size_kib).sum();
        let orphans_summary = format!(
            "{} package(s) · {}",
            cln.orphans.len(),
            format_kib(total_orphan_kib)
        );
        let orphans_open = view.expanded_sections.contains("cleaner_orphans");
        let mono_orph = mono.clone();
        let orphans_body = orphans_open.then(|| {
            let sel_orphans = view.selected_orphans.len();
            let total = cln.orphans.len();
            let visible_limit = if view.show_all_orphans {
                total
            } else {
                ORPHANS_PREVIEW_LIMIT
            };

            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .child(
                            Button::new("orph-sel-all")
                                .xsmall()
                                .ghost()
                                .label(s.cln_select_all)
                                .on_click(cx.listener(|view, _, _, cx| {
                                    if let Some(c) = &view.cleaner {
                                        view.selected_orphans =
                                            c.orphans.iter().map(|o| o.name.clone()).collect();
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("orph-clear")
                                .xsmall()
                                .ghost()
                                .label(s.cln_clear)
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.selected_orphans.clear();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("orph-remove")
                                .xsmall()
                                .danger()
                                .icon(IconName::Trash)
                                .disabled(sel_orphans == 0 || is_running)
                                .label(format!("{} ({sel_orphans})", s.cln_remove_orphans))
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.remove_selected_orphans(window, cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .rounded_sm()
                        .overflow_hidden()
                        .border_1()
                        .border_color(t.border_subtle)
                        .children(cln.orphans.iter().take(visible_limit).enumerate().map(
                            |(idx, pkg)| {
                                let pkg_name = pkg.name.clone();
                                let pkg_toggle = pkg.name.clone();
                                let checked = view.selected_orphans.contains(&pkg_name);
                                h_flex()
                                    .w_full()
                                    .min_h(px(30.))
                                    .px_2p5()
                                    .py_1()
                                    .bg(if checked {
                                        t.bg_selected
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
                                            .child(
                                                Checkbox::new(("orph-chk", idx))
                                                    .checked(checked)
                                                    .on_click(cx.listener(
                                                        move |view, state: &bool, _, cx| {
                                                            if *state {
                                                                view.selected_orphans
                                                                    .insert(pkg_toggle.clone());
                                                            } else {
                                                                view.selected_orphans
                                                                    .remove(&pkg_toggle);
                                                            }
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                            .child(
                                                h_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .font_family(mono_orph.clone())
                                                            .text_size(px(11.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(t.text_primary)
                                                            .child(pkg.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(mono_orph.clone())
                                                            .text_size(px(11.))
                                                            .text_color(t.text_muted)
                                                            .child(pkg.version.clone()),
                                                    )
                                                    .when(!pkg.description.is_empty(), |el| {
                                                        el.child(
                                                            div()
                                                                .text_size(px(11.))
                                                                .text_color(t.text_secondary)
                                                                .child(short_orphan_desc(
                                                                    &pkg.description,
                                                                )),
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .font_family(mono_orph.clone())
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.accent)
                                            .child(format_kib(pkg.size_kib)),
                                    )
                            },
                        )),
                )
                .when(total > ORPHANS_PREVIEW_LIMIT, |el| {
                    el.child(
                        h_flex().w_full().justify_center().child(
                            Button::new("orph-toggle-all")
                                .xsmall()
                                .ghost()
                                .label(if view.show_all_orphans {
                                    s.show_less.to_string()
                                } else {
                                    format!("{} {total}", s.show_all_prefix)
                                })
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.show_all_orphans = !view.show_all_orphans;
                                    cx.notify();
                                })),
                        ),
                    )
                })
                .into_any_element()
        });

        accordions = accordions.child(render_accordion(
            "cln-acc-orphans",
            IconName::Package,
            s.cln_orphans_title,
            orphans_summary,
            Some((format!("{}", cln.orphans.len()), t.warning)),
            orphans_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("cleaner_orphans", cx)),
            orphans_body,
        ));
    }

    // 4. Configuration Merges (.pacnew / .pacsave)
    if !cln.pacnew_files.is_empty() {
        let pacnew_summary = format!("{} config file(s) in /etc", cln.pacnew_files.len());
        let pacnew_open = view.expanded_sections.contains("cleaner_pacnew");
        let mono_pac = mono.clone();
        let pacnew_body = pacnew_open.then(|| {
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex().w_full().justify_end().child(
                        Button::new("pacdiff-term-btn")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Terminal)
                            .label(s.cln_pacdiff_term)
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.run_fix_in_terminal(
                                    "sudo DIFFPROG='diff -u' pacdiff",
                                    window,
                                    cx,
                                );
                            })),
                    ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .rounded_sm()
                        .overflow_hidden()
                        .border_1()
                        .border_color(t.border_subtle)
                        .children(cln.pacnew_files.iter().enumerate().map(|(idx, entry)| {
                            let is_open = view.expanded_pacnew_path.as_deref()
                                == Some(entry.pacnew_path.as_str());
                            let diff_entry = entry.clone();
                            let del_path = entry.pacnew_path.clone();
                            v_flex()
                                .w_full()
                                .bg(t.bg_elevated)
                                .border_b_1()
                                .border_color(t.border_subtle)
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
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    Icon::new(IconName::FileDiff)
                                                        .size(px(13.))
                                                        .text_color(t.warning),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(mono_pac.clone())
                                                        .text_size(px(11.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(t.text_primary)
                                                        .child(entry.pacnew_path.clone()),
                                                )
                                                .child(pill_badge(
                                                    entry.kind,
                                                    t.warning,
                                                    Some(mono_pac.clone()),
                                                )),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    Button::new(("pacnew-diff", idx))
                                                        .xsmall()
                                                        .ghost()
                                                        .label(if is_open {
                                                            s.cln_hide_diff
                                                        } else {
                                                            s.cln_view_diff
                                                        })
                                                        .on_click(cx.listener(
                                                            move |view, _, _, cx| {
                                                                view.toggle_pacnew_diff(
                                                                    &diff_entry,
                                                                    cx,
                                                                );
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    Button::new(("pacnew-del", idx))
                                                        .xsmall()
                                                        .danger()
                                                        .disabled(is_running)
                                                        .label(s.cln_delete_pacnew)
                                                        .on_click(cx.listener(
                                                            move |view, _, window, cx| {
                                                                if let Some(spec) =
                                                                    cleaner::build_remove_pacnew_task(
                                                                        &del_path,
                                                                    )
                                                                {
                                                                    view.run_in_app_task(
                                                                        spec,
                                                                        RefreshTarget::Cleaner,
                                                                        window,
                                                                        cx,
                                                                    );
                                                                }
                                                            },
                                                        )),
                                                ),
                                        ),
                                )
                                .when(is_open, |el| {
                                    let diff_text = view.expanded_pacnew_diff.clone();
                                    let mono_diff = mono_pac.clone();
                                    el.child(
                                        div()
                                            .id(("pacnew-diff-scroll", idx))
                                            .w_full()
                                            .max_h(px(220.))
                                            .overflow_y_scrollbar()
                                            .px_2p5()
                                            .py_2()
                                            .bg(t.bg_base)
                                            .border_t_1()
                                            .border_color(t.border_subtle)
                                            .child(v_flex().w_full().gap_0p5().children(
                                                diff_text.lines().map(move |line| {
                                                    let c = if line.starts_with('+')
                                                        && !line.starts_with("+++")
                                                    {
                                                        t.success
                                                    } else if line.starts_with('-')
                                                        && !line.starts_with("---")
                                                    {
                                                        t.danger
                                                    } else if line.starts_with("@@") {
                                                        t.accent
                                                    } else {
                                                        t.text_secondary
                                                    };
                                                    div()
                                                        .font_family(mono_diff.clone())
                                                        .text_size(px(11.))
                                                        .text_color(c)
                                                        .child(line.to_string())
                                                }),
                                            )),
                                    )
                                })
                        })),
                )
                .into_any_element()
        });

        accordions = accordions.child(render_accordion(
            "cln-acc-pacnew",
            IconName::FileDiff,
            s.cln_pacnew_title,
            pacnew_summary,
            Some((format!("{}", cln.pacnew_files.len()), t.warning)),
            pacnew_open,
            t,
            mono.clone(),
            cx.listener(|view, _, _, cx| view.toggle_section("cleaner_pacnew", cx)),
            pacnew_body,
        ));
    }

    // 5. Largest ~/.cache folders
    if !cln.top_caches.is_empty() {
        let sum_mb: u64 = cln.top_caches.iter().map(|c| c.size_mb).sum();
        let top_summary = cln
            .top_caches
            .iter()
            .take(3)
            .map(|c| format!("{} ({})", c.name, format_mb(c.size_mb)))
            .collect::<Vec<_>>()
            .join(" · ");
        let caches_open = view.expanded_sections.contains("cleaner_caches");
        let mono_cache = mono.clone();
        let caches_body = caches_open.then(|| {
            let max_mb = cln
                .top_caches
                .iter()
                .map(|c| c.size_mb)
                .max()
                .unwrap_or(1)
                .max(1);
            v_flex()
                .w_full()
                .rounded_sm()
                .overflow_hidden()
                .border_1()
                .border_color(t.border_subtle)
                .children(cln.top_caches.iter().enumerate().map(|(idx, entry)| {
                    let ratio = (entry.size_mb as f32 / max_mb as f32).clamp(0.04, 1.0);
                    let open_path = entry.path.clone();
                    let clean_path = entry.path.clone();
                    v_flex()
                        .w_full()
                        .px_2p5()
                        .py_1p5()
                        .gap_1()
                        .bg(t.bg_elevated)
                        .border_b_1()
                        .border_color(t.border_subtle)
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(mono_cache.clone())
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(format!("~/.cache/{}", entry.name)),
                                )
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .font_family(mono_cache.clone())
                                                .text_size(px(11.))
                                                .text_color(t.text_secondary)
                                                .child(format_mb(entry.size_mb)),
                                        )
                                        .child(
                                            Button::new(("cache-open", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::FolderOpen)
                                                .label(s.open_label)
                                                .on_click(cx.listener(move |view, _, window, cx| {
                                                    view.open_path(&open_path, window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new(("cache-clean", idx))
                                                .xsmall()
                                                .ghost()
                                                .icon(IconName::Trash)
                                                .disabled(is_running)
                                                .label(s.cln_clean_btn)
                                                .on_click(cx.listener(move |view, _, window, cx| {
                                                    if let Some(home) = dirs::home_dir()
                                                        && let Some(spec) =
                                                            cleaner::build_clean_cache_dir_task(
                                                                Path::new(&clean_path),
                                                                &home,
                                                            )
                                                    {
                                                        view.run_in_app_task(
                                                            spec,
                                                            RefreshTarget::Cleaner,
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(3.))
                                .rounded_sm()
                                .bg(t.border_subtle)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(ratio)).bg(t.accent)),
                        )
                }))
                .into_any_element()
        });

        accordions = accordions.child(render_accordion(
            "cln-acc-caches",
            IconName::Folder,
            s.cln_cache_title,
            top_summary,
            Some((format_mb(sum_mb), t.text_secondary)),
            caches_open,
            t,
            mono,
            cx.listener(|view, _, _, cx| view.toggle_section("cleaner_caches", cx)),
            caches_body,
        ));
    }

    v_flex()
        .w_full()
        .gap_3()
        .child(action_bar)
        .child(v_flex().w_full().gap_1p5().child(toolbar).child(accordions))
}

fn summarize_items(items: &[CleanupItem], empty_label: &str) -> String {
    if items.is_empty() {
        return empty_label.to_string();
    }
    let mut parts: Vec<String> = items
        .iter()
        .take(3)
        .map(|i| format!("{} ({})", short_item_name(&i.title), i.size_label))
        .collect();
    if items.len() > 3 {
        parts.push(format!("+{} more", items.len() - 3));
    }
    parts.join(" · ")
}

fn short_orphan_desc(desc: &str) -> String {
    if desc.chars().count() <= 46 {
        return desc.to_string();
    }
    let truncated: String = desc.chars().take(45).collect();
    format!("{truncated}…")
}

fn short_item_name(title: &str) -> &str {
    title
        .strip_prefix("Clean ")
        .or_else(|| title.strip_prefix("Vacuum "))
        .or_else(|| title.strip_prefix("Clear "))
        .or_else(|| title.strip_prefix("Prune "))
        .or_else(|| title.strip_prefix("Remove "))
        .or_else(|| title.strip_prefix("Empty "))
        .unwrap_or(title)
}

#[allow(clippy::too_many_arguments)]
fn render_cleanup_group_body(
    view: &SysvetView,
    id_prefix: &'static str,
    items: &[CleanupItem],
    empty_label: &'static str,
    sel_all_label: &'static str,
    clear_label: &'static str,
    admin_label: &'static str,
    copy_label: &'static str,
    t: Theme,
    mono: SharedString,
    cx: &mut Context<SysvetView>,
) -> AnyElement {
    if items.is_empty() {
        return div()
            .text_size(px(11.))
            .text_color(t.text_muted)
            .child(empty_label)
            .into_any_element();
    }

    let group_ids_all: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
    let group_ids_clear = group_ids_all.clone();

    let mut list = v_flex()
        .w_full()
        .rounded_sm()
        .overflow_hidden()
        .border_1()
        .border_color(t.border_subtle);

    for (idx, item) in items.iter().enumerate() {
        let checked = view.selected_cleanup_ids.contains(&item.id);
        let item_id = item.id.clone();
        let cmd_copy = item.command.clone();
        let chk_id = format!("{id_prefix}-chk-{idx}");
        let copy_id = format!("{id_prefix}-copy-{idx}");

        list = list.child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2p5()
                .py_1p5()
                .bg(if checked {
                    t.bg_selected
                } else {
                    t.bg_surface
                })
                .border_b_1()
                .border_color(t.border_subtle)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2p5()
                        .child(
                            Checkbox::new(SharedString::from(chk_id))
                                .checked(checked)
                                .on_click(cx.listener(move |view, state: &bool, _, cx| {
                                    if *state {
                                        view.selected_cleanup_ids.insert(item_id.clone());
                                    } else {
                                        view.selected_cleanup_ids.remove(&item_id);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(item.title.clone()),
                                        )
                                        .child(pill_badge(
                                            item.size_label.clone(),
                                            t.accent,
                                            Some(mono.clone()),
                                        ))
                                        .when(item.requires_root, |el| {
                                            el.child(pill_badge(admin_label, t.warning, None))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(t.text_secondary)
                                        .child(item.description.clone()),
                                ),
                        ),
                )
                .child(
                    Button::new(SharedString::from(copy_id))
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .label(copy_label)
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.copy_command(&cmd_copy, window, cx);
                        })),
                ),
        );
    }

    v_flex()
        .w_full()
        .gap_1p5()
        .child(
            h_flex()
                .w_full()
                .justify_end()
                .gap_1()
                .child(
                    Button::new(SharedString::from(format!("{id_prefix}-grp-all")))
                        .xsmall()
                        .ghost()
                        .label(sel_all_label)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.select_group_cleanups(&group_ids_all, true, cx);
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("{id_prefix}-grp-clr")))
                        .xsmall()
                        .ghost()
                        .label(clear_label)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.select_group_cleanups(&group_ids_clear, false, cx);
                        })),
                ),
        )
        .child(list)
        .into_any_element()
}
