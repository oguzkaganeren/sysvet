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
use crate::ui::theme::palette;
use crate::ui::{RefreshTarget, SysvetView};

pub fn render_cleaner(view: &SysvetView, cx: &mut Context<SysvetView>) -> impl IntoElement {
    let p = palette(view.settings.theme);
    let s = i18n::tr(view.settings.language);

    let Some(cln) = &view.cleaner else {
        return v_flex()
            .w_full()
            .py_12()
            .items_center()
            .gap_2()
            .child(Icon::new(IconName::RefreshCw).size(px(22.)).text_color(p.accent))
            .child(div().text_sm().text_color(p.text_muted).child(s.scanning));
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

    // Action bar
    let action_bar = h_flex()
        .w_full()
        .flex_wrap()
        .p_3p5()
        .gap_3()
        .items_center()
        .justify_between()
        .rounded_lg()
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_dim)
                                .child(s.cln_total_reclaimable),
                        )
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.accent)
                                .child(format_mb(cln.total_reclaimable_mb)),
                        ),
                )
                .child(div().w(px(1.)).h(px(28.)).bg(p.border))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(div().text_xs().text_color(p.text_dim).child(s.cln_selected))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(format!("{selected_count} · {}", format_mb(selected_mb))),
                        ),
                ),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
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
                    Button::new("cln-sel-all")
                        .xsmall()
                        .ghost()
                        .label(s.cln_select_all)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.select_all_cleanups(cx);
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
                        .small()
                        .primary()
                        .icon(IconName::BroomSparkles)
                        .disabled(selected_count == 0 || is_running)
                        .label(clean_label)
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.run_selected_cleanups(window, cx);
                        })),
                ),
        );

    let mut page = v_flex()
        .w_full()
        .gap_4()
        .child(action_bar)
        .child(render_cleanup_group(
            view,
            "sys",
            s.cln_sys_title,
            &cln.system_items,
            s.cln_empty,
            s.admin_badge,
            s.copy_cmd,
            p,
            cx,
        ));

    if !cln.dev_items.is_empty() {
        page = page.child(render_cleanup_group(
            view,
            "dev",
            s.cln_dev_title,
            &cln.dev_items,
            s.cln_empty,
            s.admin_badge,
            s.copy_cmd,
            p,
            cx,
        ));
    }

    // Orphan packages (Arch)
    if !cln.orphans.is_empty() {
        let sel_orphans = view.selected_orphans.len();
        let total_orphan_kib: u64 = cln.orphans.iter().map(|o| o.size_kib).sum();

        let orphans_card = v_flex()
            .w_full()
            .p_3p5()
            .gap_2p5()
            .rounded_lg()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_dim)
                            .child(format!(
                                "{} ({} · {})",
                                s.cln_orphans_title,
                                cln.orphans.len(),
                                format_kib(total_orphan_kib)
                            )),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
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
                    ),
            )
            .child(
                div()
                    .id("orphans-scroll")
                    .w_full()
                    .max_h(px(260.))
                    .overflow_y_scrollbar()
                    .child(v_flex().w_full().gap_1().children(
                        cln.orphans.iter().enumerate().map(|(idx, pkg)| {
                            let pkg_name = pkg.name.clone();
                            let pkg_toggle = pkg.name.clone();
                            let checked = view.selected_orphans.contains(&pkg_name);
                            h_flex()
                                .w_full()
                                .px_2()
                                .py_1p5()
                                .rounded_md()
                                .bg(p.surface_code.opacity(0.6))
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
                                            v_flex()
                                                .min_w_0()
                                                .child(
                                                    h_flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.text)
                                                                .child(pkg.name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(p.text_dim)
                                                                .child(pkg.version.clone()),
                                                        ),
                                                )
                                                .when(!pkg.description.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(p.text_muted)
                                                            .child(pkg.description.clone()),
                                                    )
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.accent)
                                        .child(format_kib(pkg.size_kib)),
                                )
                        }),
                    )),
            );

        page = page.child(orphans_card);
    }

    // .pacnew / .pacsave merges
    if !cln.pacnew_files.is_empty() {
        let pacnew_card = v_flex()
            .w_full()
            .p_3p5()
            .gap_2()
            .rounded_lg()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_dim)
                            .child(format!(
                                "{} ({})",
                                s.cln_pacnew_title,
                                cln.pacnew_files.len()
                            )),
                    )
                    .child(
                        Button::new("pacdiff-term-btn")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Terminal)
                            .label(s.cln_pacdiff_term)
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.run_fix_in_terminal("sudo DIFFPROG='diff -u' pacdiff", window, cx);
                            })),
                    ),
            )
            .children(cln.pacnew_files.iter().enumerate().map(|(idx, entry)| {
                let is_open = view.expanded_pacnew_path.as_deref() == Some(entry.pacnew_path.as_str());
                let diff_entry = entry.clone();
                let del_path = entry.pacnew_path.clone();
                v_flex()
                    .w_full()
                    .gap_1p5()
                    .p_2p5()
                    .rounded_md()
                    .bg(p.surface_code)
                    .border_1()
                    .border_color(p.border)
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
                                    .child(Icon::new(IconName::FileDiff).size(px(14.)).text_color(p.warn))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text)
                                            .child(entry.pacnew_path.clone()),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(p.warn.opacity(0.14))
                                            .text_xs()
                                            .text_color(p.warn)
                                            .child(entry.kind),
                                    ),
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
                                            .on_click(cx.listener(move |view, _, _, cx| {
                                                view.toggle_pacnew_diff(&diff_entry, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(("pacnew-del", idx))
                                            .xsmall()
                                            .danger()
                                            .disabled(is_running)
                                            .label(s.cln_delete_pacnew)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                if let Some(spec) =
                                                    cleaner::build_remove_pacnew_task(&del_path)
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
                    .when(is_open, |el| {
                        let diff_text = view.expanded_pacnew_diff.clone();
                        el.child(
                            div()
                                .id(("pacnew-diff-scroll", idx))
                                .w_full()
                                .max_h(px(220.))
                                .overflow_y_scrollbar()
                                .p_2()
                                .rounded_sm()
                                .bg(p.canvas)
                                .border_1()
                                .border_color(p.border)
                                .child(
                                    v_flex()
                                        .w_full()
                                        .gap_0p5()
                                        .children(diff_text.lines().map(|line| {
                                            let c = if line.starts_with('+') && !line.starts_with("+++") {
                                                p.pass
                                            } else if line.starts_with('-') && !line.starts_with("---") {
                                                p.fail
                                            } else if line.starts_with("@@") {
                                                p.accent
                                            } else {
                                                p.text_muted
                                            };
                                            div().text_xs().text_color(c).child(line.to_string())
                                        })),
                                ),
                        )
                    })
            }));
        page = page.child(pacnew_card);
    }

    // Largest ~/.cache folders with direct Open / Clean actions
    if !cln.top_caches.is_empty() {
        let max_mb = cln
            .top_caches
            .iter()
            .map(|c| c.size_mb)
            .max()
            .unwrap_or(1)
            .max(1);

        let cache_card = v_flex()
            .w_full()
            .p_3p5()
            .gap_2p5()
            .rounded_lg()
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_dim)
                    .child(s.cln_cache_title),
            )
            .children(cln.top_caches.iter().enumerate().map(|(idx, entry)| {
                let ratio = (entry.size_mb as f32 / max_mb as f32).clamp(0.04, 1.0);
                let open_path = entry.path.clone();
                let clean_path = entry.path.clone();
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(format!("~/.cache/{}", entry.name)),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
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
                            .h(px(4.))
                            .rounded_full()
                            .bg(p.surface_code)
                            .border_1()
                            .border_color(p.border)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(ratio)).rounded_full().bg(p.accent)),
                    )
            }));

        page = page.child(cache_card);
    }

    page
}

#[allow(clippy::too_many_arguments)]
fn render_cleanup_group(
    view: &SysvetView,
    id_prefix: &'static str,
    title: &'static str,
    items: &[CleanupItem],
    empty_label: &'static str,
    admin_label: &'static str,
    copy_label: &'static str,
    p: crate::ui::theme::Palette,
    cx: &mut Context<SysvetView>,
) -> impl IntoElement {
    let mut section = v_flex().w_full().gap_2().child(
        div()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text_dim)
            .child(title),
    );

    if items.is_empty() {
        return section.child(
            div()
                .w_full()
                .p_4()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .text_color(p.text_muted)
                .child(empty_label),
        );
    }

    for (idx, item) in items.iter().enumerate() {
        let checked = view.selected_cleanup_ids.contains(&item.id);
        let item_id = item.id.clone();
        let cmd_copy = item.command.clone();
        let chk_id = format!("{id_prefix}-chk-{idx}");
        let copy_id = format!("{id_prefix}-copy-{idx}");

        section = section.child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .p_3()
                .rounded_lg()
                .bg(p.surface)
                .border_1()
                .border_color(if checked {
                    p.accent.opacity(0.45)
                } else {
                    p.border
                })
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
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.text)
                                                .child(item.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(p.surface_code)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(p.accent)
                                                .child(item.size_label.clone()),
                                        )
                                        .when(item.requires_root, |el| {
                                            el.child(
                                                div()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded_sm()
                                                    .bg(p.warn.opacity(0.14))
                                                    .text_xs()
                                                    .text_color(p.warn)
                                                    .child(admin_label),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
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

    section
}
