// src/ui/navbar.rs
use crate::modern::{paint_icon, with_alpha, Button3D, ModernIcon};
use crate::ssh::SshProfile;
use crate::terminal::SessionType;
use crate::theme::{nav_tab_button, session_tab_chip};
use crate::tiling::SplitDirection;
use crate::{ActiveView, AppState};
use eframe::egui;

pub fn render_top_nav(app: &mut AppState, ctx: &egui::Context) {
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let win_r = if !app.settings.use_system_titlebar && !is_max {
        12.0
    } else {
        0.0
    };
    let border_col = with_alpha(app.theme.border_color(), 160);
    egui::TopBottomPanel::top("top_nav")
        .frame(
            egui::Frame::none()
                .fill(app.theme.bg_panel_color())
                .rounding(egui::Rounding {
                    nw: win_r,
                    ne: win_r,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(12.0, 7.0)),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect().expand2(egui::vec2(12.0, 7.0));
            ui.painter().line_segment(
                [
                    egui::pos2(panel_rect.left(), panel_rect.bottom()),
                    egui::pos2(panel_rect.right(), panel_rect.bottom()),
                ],
                egui::Stroke::new(1.0_f32, border_col),
            );

            ui.horizontal(|ui| {
                // Brand badge + drag region
                let (brand_icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                paint_icon(
                    ui.painter(),
                    brand_icon_rect,
                    ModernIcon::Terminal,
                    app.theme.accent_color(),
                );

                let brand_resp = ui.add(
                    egui::Label::new(
                        egui::RichText::new("AZTerm")
                            .color(app.theme.text_primary_color())
                            .strong()
                            .size(15.0),
                    )
                    .sense(egui::Sense::click_and_drag()),
                );
                if !app.settings.use_system_titlebar {
                    if brand_resp.drag_started_by(egui::PointerButton::Primary)
                        || (brand_resp.hovered()
                            && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)))
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if brand_resp.double_clicked() {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                    }
                }

                ui.add_space(10.0);

                // Segmented pill switcher
                egui::Frame::none()
                    .fill(with_alpha(app.theme.bg_main_color(), 200))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        with_alpha(app.theme.border_color(), 140),
                    ))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(3.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            if nav_tab_button(
                                ui,
                                "Terminal",
                                app.active_view == ActiveView::Terminal,
                                &app.theme,
                            ) && app.active_view != ActiveView::Terminal
                            {
                                app.active_view = ActiveView::Terminal;
                                app.trigger_transition();
                            }
                            if nav_tab_button(
                                ui,
                                "SSH Profiles",
                                app.active_view == ActiveView::SshBookmarks,
                                &app.theme,
                            ) && app.active_view != ActiveView::SshBookmarks
                            {
                                app.active_view = ActiveView::SshBookmarks;
                                app.trigger_transition();
                            }
                            if nav_tab_button(
                                ui,
                                "SFTP",
                                app.active_view == ActiveView::SftpBrowser,
                                &app.theme,
                            ) && app.active_view != ActiveView::SftpBrowser
                            {
                                app.active_view = ActiveView::SftpBrowser;
                                app.trigger_transition();
                            }
                            if nav_tab_button(
                                ui,
                                "Settings",
                                app.active_view == ActiveView::Settings,
                                &app.theme,
                            ) && app.active_view != ActiveView::Settings
                            {
                                app.active_view = ActiveView::Settings;
                                app.trigger_transition();
                            }
                        });
                    });

                ui.add_space(6.0);

                // "+ Shell" secondary pill
                if Button3D::new("Shell")
                    .small()
                    .icon(ModernIcon::Plus)
                    .fill(app.theme.bg_card_color())
                    .border(with_alpha(app.theme.border_color(), 180))
                    .text_color(app.theme.text_primary_color())
                    .show(ui, &app.theme)
                    .on_hover_text("Open a new local terminal tab")
                    .clicked()
                {
                    app.spawn_local_terminal(ctx.clone(), None);
                }

                // "+ SSH" soft-accent CTA + searchable popup
                {
                    let accent = app.theme.accent_color();
                    let ssh_btn = Button3D::new("SSH")
                        .small()
                        .icon(ModernIcon::Server)
                        .fill(accent)
                        .border(crate::modern::lighten(accent, 20))
                        .text_color(app.theme.on_accent_color())
                        .show(ui, &app.theme)
                        .on_hover_text("Connect to a saved SSH profile");

                    let popup_id = ui.make_persistent_id("azterm_new_ssh_popup");
                    let search_key = popup_id.with("search_query");
                    let fresh_key = popup_id.with("fresh");

                    if !ui.memory(|m| m.is_popup_open(popup_id)) {
                        ui.memory_mut(|m| {
                            m.data.remove::<String>(search_key);
                            m.data.insert_temp(fresh_key, true);
                        });
                    }

                    if ssh_btn.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }

                    let mut connect_profile: Option<SshProfile> = None;
                    let mut open_new_profile = false;
                    let mut close_menu = false;

                    egui::popup::popup_below_widget(
                        ui,
                        popup_id,
                        &ssh_btn,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui: &mut egui::Ui| {
                            ui.set_min_width(300.0);
                            ui.set_max_width(380.0);

                            ui.label(
                                egui::RichText::new("Quick Connect (SSH)")
                                    .strong()
                                    .color(app.theme.text_primary_color()),
                            );
                            ui.add_space(4.0);

                            let mut query: String =
                                ui.memory(|m| m.data.get_temp(search_key).unwrap_or_default());

                            let search_resp = ui.add(
                                egui::TextEdit::singleline(&mut query)
                                    .hint_text("Search name, host, or user...")
                                    .desired_width(f32::INFINITY),
                            );

                            let is_fresh: bool =
                                ui.memory(|m| m.data.get_temp(fresh_key).unwrap_or(true));
                            if is_fresh {
                                search_resp.request_focus();
                                ui.memory_mut(|m| m.data.insert_temp(fresh_key, false));
                            }

                            ui.memory_mut(|m| {
                                m.data.insert_temp(search_key, query.clone());
                            });

                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(2.0);

                            if app.ssh_store.profiles.is_empty() {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new("No saved SSH profiles yet.")
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                                ui.add_space(6.0);
                            } else {
                                let q = query.to_lowercase();
                                let matches: Vec<&SshProfile> = app
                                    .ssh_store
                                    .profiles
                                    .iter()
                                    .filter(|p| {
                                        q.is_empty()
                                            || p.name.to_lowercase().contains(&q)
                                            || p.host.to_lowercase().contains(&q)
                                            || p.username.to_lowercase().contains(&q)
                                    })
                                    .collect();

                                if matches.is_empty() {
                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("No profiles match your search.")
                                            .small()
                                            .color(app.theme.text_muted_color()),
                                    );
                                    ui.add_space(10.0);
                                } else {
                                    egui::ScrollArea::vertical()
                                        .max_height(320.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            for profile in matches {
                                                let title = profile.name.clone();
                                                let subtitle = format!(
                                                    "{}@{}:{}",
                                                    profile.username, profile.host, profile.port
                                                );

                                                let row_height = 46.0_f32;
                                                let row_width = ui.available_width().max(220.0);
                                                let (row_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(row_width, row_height),
                                                    egui::Sense::hover(),
                                                );

                                                let pointer_over_row =
                                                    ui.rect_contains_pointer(row_rect);
                                                if pointer_over_row {
                                                    ui.painter().rect_filled(
                                                        row_rect,
                                                        6.0,
                                                        app.theme.bg_card_color(),
                                                    );
                                                }

                                                let inner = row_rect.shrink2(egui::vec2(12.0, 8.0));
                                                ui.allocate_ui_at_rect(inner, |ui| {
                                                    ui.vertical(|ui| {
                                                        ui.label(
                                                            egui::RichText::new(&title)
                                                                .strong()
                                                                .color(app.theme.text_primary_color()),
                                                        );
                                                        ui.label(
                                                            egui::RichText::new(&subtitle)
                                                                .small()
                                                                .color(app.theme.text_muted_color()),
                                                        );
                                                    });
                                                });

                                                let row_id = ui
                                                    .id()
                                                    .with("ssh_profile_row")
                                                    .with(&profile.id);
                                                let row_resp = ui.interact(
                                                    row_rect,
                                                    row_id,
                                                    egui::Sense::click(),
                                                );

                                                if row_resp.hovered() {
                                                    ui.ctx().set_cursor_icon(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                }
                                                if row_resp.clicked() {
                                                    connect_profile = Some(profile.clone());
                                                    close_menu = true;
                                                }

                                                ui.add_space(4.0);
                                                ui.separator();
                                            }
                                        });
                                }
                            }

                            ui.add_space(2.0);
                            ui.separator();
                            ui.add_space(2.0);
                            if Button3D::new("New SSH Profile…")
                                .small()
                                .icon(ModernIcon::Plus)
                                .ghost()
                                .text_color(app.theme.accent_color())
                                .show(ui, &app.theme)
                                .clicked()
                            {
                                open_new_profile = true;
                                close_menu = true;
                            }
                        },
                    );

                    if close_menu {
                        ui.memory_mut(|m| m.close_popup());
                    }
                    if let Some(p) = connect_profile {
                        app.spawn_ssh_terminal(&p, ctx.clone());
                    }
                    if open_new_profile {
                        app.open_create_profile_modal();
                    }
                }

                if app.active_view == ActiveView::Terminal {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(2.0);

                    if crate::modern::accent_icon_button_small(
                        ui,
                        &app.theme,
                        ModernIcon::SplitH,
                        "Split H",
                    )
                    .on_hover_text("Split active pane side-by-side (Ctrl+Shift+D)")
                    .clicked()
                    {
                        app.split_active_pane(SplitDirection::Horizontal, ctx.clone());
                    }
                    if crate::modern::accent_icon_button_small(
                        ui,
                        &app.theme,
                        ModernIcon::SplitV,
                        "Split V",
                    )
                    .on_hover_text("Split active pane top-and-bottom (Ctrl+Shift+E)")
                    .clicked()
                    {
                        app.split_active_pane(SplitDirection::Vertical, ctx.clone());
                    }
                    if let Some(ws) = app.workspaces.get(app.active_workspace_idx) {
                        if !ws.is_single_pane() {
                            let max_label = if ws.maximized_session.is_some() {
                                "Restore"
                            } else {
                                "Max"
                            };
                            if crate::modern::accent_icon_button_small(
                                ui,
                                &app.theme,
                                if ws.maximized_session.is_some() {
                                    ModernIcon::Restore
                                } else {
                                    ModernIcon::Maximize
                                },
                                max_label,
                            )
                            .on_hover_text("Toggle maximize active pane (Ctrl+Shift+M)")
                            .clicked()
                            {
                                if let Some(ws_mut) =
                                    app.workspaces.get_mut(app.active_workspace_idx)
                                {
                                    ws_mut.maximized_session = if ws_mut.maximized_session.is_some()
                                    {
                                        None
                                    } else {
                                        Some(app.active_session_id)
                                    };
                                }
                            }
                        }
                    }

                    let current_is_multi = app
                        .workspaces
                        .get(app.active_workspace_idx)
                        .map_or(false, |w| !w.is_single_pane());
                    if current_is_multi {
                        if crate::modern::accent_button_small(ui, &app.theme, "Untile")
                            .on_hover_text("Detach tiled panes in this tab into separate tabs")
                            .clicked()
                        {
                            app.untile_all_to_tabs();
                        }
                    }

                    let all_sessions_count = app.sessions.len();
                    let optimal_tabs_count = (all_sessions_count + 15) / 16;
                    let can_tile_more = all_sessions_count >= 2
                        && (app.workspaces.len() > optimal_tabs_count
                            || app.workspaces.iter().any(|w| w.is_single_pane()));

                    if can_tile_more {
                        if crate::modern::accent_button_small(ui, &app.theme, "Tile All")
                            .on_hover_text(
                                "Tile all open tabs into balanced grids (batches of 16 per tab)",
                            )
                            .clicked()
                        {
                            app.tile_all_tabs();
                        }
                    }
                }

                if !app.settings.use_system_titlebar {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        // Close button
                        let close_btn = Button3D::new("")
                            .compact()
                            .ghost()
                            .rounding(6.0)
                            .min_size(egui::vec2(28.0, 24.0))
                            .icon(ModernIcon::Close)
                            .text_color(app.theme.text_muted_color())
                            .show(ui, &app.theme);
                        if close_btn.hovered() {
                            ui.painter().rect_filled(
                                close_btn.rect,
                                6.0,
                                with_alpha(app.theme.danger_color(), 210),
                            );
                            paint_icon(
                                ui.painter(),
                                close_btn.rect.shrink(4.0),
                                ModernIcon::Close,
                                egui::Color32::WHITE,
                            );
                        }
                        if close_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        if Button3D::new("")
                            .compact()
                            .ghost()
                            .rounding(6.0)
                            .min_size(egui::vec2(28.0, 24.0))
                            .icon(if is_max {
                                ModernIcon::Restore
                            } else {
                                ModernIcon::Maximize
                            })
                            .text_color(app.theme.text_muted_color())
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }

                        if Button3D::new("")
                            .compact()
                            .ghost()
                            .rounding(6.0)
                            .min_size(egui::vec2(28.0, 24.0))
                            .icon(ModernIcon::Minimize)
                            .text_color(app.theme.text_muted_color())
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        let drag_w = ui.available_width().max(0.0);
                        if drag_w > 10.0 {
                            let (_drag_rect, drag_resp) = ui.allocate_exact_size(
                                egui::vec2(drag_w, 24.0),
                                egui::Sense::click_and_drag(),
                            );
                            if drag_resp.drag_started_by(egui::PointerButton::Primary)
                                || (drag_resp.hovered()
                                    && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)))
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                            if drag_resp.double_clicked() {
                                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                            }
                        }
                    });
                }
            });
        });
}

pub fn render_tabs_bar(app: &mut AppState, ctx: &egui::Context) {
    if app.workspaces.len() <= 1 {
        return;
    }

    let border_col = with_alpha(app.theme.border_color(), 140);
    egui::TopBottomPanel::top("session_tabs_bar")
        .frame(
            egui::Frame::none()
                .fill(with_alpha(app.theme.bg_panel_color(), 235))
                .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect().expand2(egui::vec2(12.0, 4.0));
            ui.painter().line_segment(
                [
                    egui::pos2(panel_rect.left(), panel_rect.bottom()),
                    egui::pos2(panel_rect.right(), panel_rect.bottom()),
                ],
                egui::Stroke::new(1.0_f32, border_col),
            );

            let mut transition_pending = false;
            ui.horizontal(|ui| {
                let mut tab_to_close: Option<usize> = None;
                let avail_w = (ui.available_width() - 20.0).max(100.0);
                let num_tabs = app.workspaces.len() as f32;
                let computed_tab_width = ((avail_w / num_tabs) - 6.0).clamp(100.0, 210.0);
                let max_chars = ((computed_tab_width - 42.0) / 7.2).max(4.0) as usize;

                egui::ScrollArea::horizontal()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, ws) in app.workspaces.iter().enumerate() {
                                let is_active = app.active_view == ActiveView::Terminal
                                    && app.active_workspace_idx == i;
                                let tab_title = if ws.is_single_pane() {
                                    ws.title.clone()
                                } else {
                                    format!("{} ({} panes)", ws.title, ws.leaves().len())
                                };

                                let label_text = if tab_title.len() > max_chars {
                                    format!("{}...", &tab_title[..max_chars.saturating_sub(3)])
                                } else {
                                    tab_title
                                };

                                let (tab_clicked, close_clicked) = session_tab_chip(
                                    ui,
                                    ws.id,
                                    &label_text,
                                    is_active,
                                    computed_tab_width,
                                    true,
                                    &app.theme,
                                );

                                let chip_rect = egui::Rect::from_min_size(
                                    ui.cursor().min,
                                    egui::vec2(computed_tab_width, 26.0),
                                );
                                let chip_resp = ui.interact(
                                    chip_rect,
                                    ui.id().with("chip_drag").with(ws.id),
                                    egui::Sense::drag(),
                                );
                                if chip_resp.drag_started_by(egui::PointerButton::Primary) {
                                    app.dragging_tab_idx = Some(i);
                                }

                                if tab_clicked {
                                    app.active_workspace_idx = i;
                                    app.active_session_id = ws.root.first_leaf();
                                    app.active_view = ActiveView::Terminal;
                                    transition_pending = true;
                                }

                                if close_clicked {
                                    tab_to_close = Some(i);
                                }

                                ui.add_space(4.0);
                            }
                        });
                    });

                if transition_pending {
                    app.trigger_transition();
                }

                if let Some(i) = tab_to_close {
                    let leaves = app.workspaces[i].leaves();
                    for leaf_id in leaves {
                        if app.sessions.iter().any(|s| s.id == leaf_id) {
                            app.close_session(leaf_id, ctx.clone());
                        }
                    }
                    app.reconcile_workspaces(ctx.clone());
                    app.persist_sessions();
                }
            });
        });
}

pub fn render_status_bar(app: &mut AppState, ctx: &egui::Context) {
    app.sftp.poll_transfers(ctx);

    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let win_r = if !app.settings.use_system_titlebar && !is_max {
        12.0
    } else {
        0.0
    };
    let border_col = with_alpha(app.theme.border_color(), 160);
    egui::TopBottomPanel::bottom("bottom_status_bar")
        .frame(
            egui::Frame::none()
                .fill(app.theme.bg_panel_color())
                .rounding(egui::Rounding {
                    nw: 0.0,
                    ne: 0.0,
                    sw: win_r,
                    se: win_r,
                })
                .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect().expand2(egui::vec2(12.0, 4.0));
            ui.painter().line_segment(
                [
                    egui::pos2(panel_rect.left(), panel_rect.top()),
                    egui::pos2(panel_rect.right(), panel_rect.top()),
                ],
                egui::Stroke::new(1.0_f32, border_col),
            );

            ui.horizontal(|ui| {
                if let Some(session) = app.sessions.iter().find(|s| s.id == app.active_session_id) {
                    let alive = !session.session_ended();
                    let dot_col = if alive {
                        app.theme.success_color()
                    } else {
                        app.theme.danger_color()
                    };
                    let (dot_r, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 3.2, dot_col);

                    let info = match &session.session_type {
                        SessionType::Local { working_dir } => {
                            format!("Local #{} · {}", session.id, working_dir)
                        }
                        SessionType::Ssh { profile_id } => {
                            format!("SSH #{} · {}", session.id, profile_id)
                        }
                    };
                    ui.label(
                        egui::RichText::new(info)
                            .small()
                            .color(app.theme.text_muted_color()),
                    );
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(2.0);

                let drawer_open = app.settings.show_sftp_split_view;
                let sftp_btn = if drawer_open {
                    let accent = app.theme.accent_color();
                    Button3D::new("SFTP Drawer")
                        .compact()
                        .icon(ModernIcon::PanelRight)
                        .fill(accent)
                        .border(crate::modern::lighten(accent, 20))
                        .text_color(app.theme.on_accent_color())
                } else {
                    Button3D::new("SFTP Drawer")
                        .compact()
                        .ghost()
                        .icon(ModernIcon::PanelRight)
                        .text_color(app.theme.text_muted_color())
                };
                if sftp_btn.show(ui, &app.theme).clicked() {
                    app.settings.show_sftp_split_view = !app.settings.show_sftp_split_view;
                    app.settings.save();
                    app.trigger_transition();
                    app.set_toast(if app.settings.show_sftp_split_view {
                        "SFTP split panel opened"
                    } else {
                        "SFTP split panel closed"
                    });
                }

                if app.settings.has_app_password() {
                    ui.add_space(4.0);
                    let accent = app.theme.accent_color();
                    if Button3D::new("Lock Now")
                        .compact()
                        .icon(ModernIcon::Key)
                        .fill(accent)
                        .border(crate::modern::lighten(accent, 20))
                        .text_color(app.theme.on_accent_color())
                        .show(ui, &app.theme)
                        .on_hover_text("Lock AZTerm now (Ctrl+Shift+L)")
                        .clicked()
                    {
                        app.lock_app(crate::LockReason::Manual);
                    }
                }

                if app.settings.check_updates {
                    if let Some(ref update_tag) = app.available_update {
                        ui.separator();
                        let accent = app.theme.accent_color();
                        if Button3D::new(format!("Update {}", update_tag))
                            .compact()
                            .fill(accent)
                            .border(crate::modern::lighten(accent, 20))
                            .text_color(app.theme.on_accent_color())
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            app.show_update_modal = true;
                        }
                    }
                }

                if let Some((ref text, is_error, _)) = app.sftp.transfer_status {
                    ui.separator();
                    let col = if is_error {
                        app.theme.danger_color()
                    } else {
                        app.theme.accent_color()
                    };
                    let resp = ui.add(
                        egui::Button::new(egui::RichText::new(text).small().color(col))
                            .fill(egui::Color32::TRANSPARENT),
                    );
                    if resp.clicked() {
                        app.sftp.show_transfer_history = true;
                    }
                }

                if let Some((msg, time)) = &app.toast_message {
                    if time.elapsed().as_secs_f32() < 3.0 {
                        ui.with_layout(
                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                egui::Frame::none()
                                    .fill(app.theme.bg_card_color())
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        with_alpha(app.theme.accent_color(), 140),
                                    ))
                                    .rounding(99.0)
                                    .inner_margin(egui::Margin::symmetric(12.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(msg)
                                                .color(app.theme.accent_color())
                                                .strong()
                                                .small(),
                                        );
                                    });
                            },
                        );
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !app.settings.use_system_titlebar && !is_max {
                        let (grip_rect, grip_resp) = ui.allocate_exact_size(
                            egui::vec2(16.0, 16.0),
                            egui::Sense::click_and_drag(),
                        );
                        let grip_hov = grip_resp.hovered();
                        let grip_col = if grip_hov {
                            app.theme.accent_color()
                        } else {
                            with_alpha(app.theme.text_muted_color(), 160)
                        };
                        for offset in [3.5_f32, 7.5, 11.5] {
                            ui.painter().line_segment(
                                [
                                    egui::pos2(grip_rect.right() - offset, grip_rect.bottom() - 1.0),
                                    egui::pos2(grip_rect.right() - 1.0, grip_rect.bottom() - offset),
                                ],
                                egui::Stroke::new(1.4_f32, grip_col),
                            );
                        }
                        if grip_hov {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeSouthEast);
                        }
                        if grip_resp.drag_started_by(egui::PointerButton::Primary)
                            || (grip_hov
                                && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)))
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                                egui::viewport::ResizeDirection::SouthEast,
                            ));
                        }
                        ui.add_space(4.0);
                    }

                    if let Some(session) =
                        app.sessions.iter().find(|s| s.id == app.active_session_id)
                    {
                        let scroll_info = if session.scroll_offset > 0 {
                            format!(
                                "-{} lines  ·  {}×{}",
                                session.scroll_offset, session.cols, session.rows
                            )
                        } else {
                            format!("{}×{}", session.cols, session.rows)
                        };
                        let col = if session.scroll_offset > 0 {
                            app.theme.accent_color()
                        } else {
                            app.theme.text_muted_color()
                        };
                        ui.label(
                            egui::RichText::new(scroll_info)
                                .small()
                                .monospace()
                                .color(col),
                        );
                    }
                });
            });
        });
}