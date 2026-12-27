// src/ui/sftp_view.rs
use crate::modern::{with_alpha, Button3D, ModernIcon};
use crate::sftp::{PaneBrowser, SftpTarget};
use crate::ssh::SshStore;
use crate::AppState;
use eframe::egui;

pub fn render_sftp_browser_view(app: &mut AppState, ui: &mut egui::Ui) {
    ui.vertical(|ui| {
        ui.add_space(4.0);

        // Top Toolbar
        app.theme.card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("SFTP File Explorer")
                        .strong()
                        .size(15.0)
                        .color(app.theme.text_primary_color()),
                );

                if let Some((ref status_msg, is_error, _)) = app.sftp.transfer_status {
                    let col = if is_error {
                        app.theme.danger_color()
                    } else {
                        app.theme.accent_color()
                    };
                    egui::Frame::none()
                        .fill(crate::modern::mix_color(app.theme.bg_card_color(), col, 0.22))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            crate::modern::mix_color(app.theme.bg_card_color(), col, 0.60),
                        ))
                        .rounding(99.0)
                        .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(status_msg)
                                    .small()
                                    .strong()
                                    .color(app.theme.text_primary_color()),
                            );
                        });
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let transfer_count = app.sftp.transfers.lock().map(|t| t.len()).unwrap_or(0);
                    let badge = if transfer_count > 0 {
                        format!("Transfers ({})", transfer_count)
                    } else {
                        "Transfers".to_string()
                    };
                    let xfer_dot = app.sftp.transfer_indicator(&app.theme);
                    if crate::modern::toolbar_button_with_dot(ui, &app.theme, &badge, xfer_dot)
                        .on_hover_text("View active file transfers and status log")
                        .clicked()
                    {
                        app.sftp.show_transfer_history = !app.sftp.show_transfer_history;
                    }
                });
            });
        });

        ui.add_space(6.0);

        let avail_w = ui.available_width();
        let middle_w = 132.0_f32;
        let pane_w = ((avail_w - middle_w - 16.0) * 0.5).max(120.0);
        let avail_h = ui.available_height();

        ui.horizontal(|ui| {
            // LEFT COLUMN
            ui.allocate_ui_with_layout(
                egui::vec2(pane_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    app.theme.card_frame().show(ui, |ui| {
                        let mut connect_profile = None;

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;

                            let is_local = app.sftp.left_pane.target == SftpTarget::Local;
                            let desc = match &app.sftp.left_pane.target {
                                SftpTarget::Local => "Local".to_string(),
                                SftpTarget::RemoteSsh(p) => format!("SSH: {}", p.name),
                            };

                            egui::ComboBox::from_id_source("sftp_left_combo")
                                .width(125.0)
                                .selected_text(desc)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(is_local, "Local Filesystem").clicked() {
                                        app.sftp.left_pane.set_target(SftpTarget::Local);
                                    }
                                    for p in &app.ssh_store.profiles {
                                        let is_this = app.sftp.left_pane.target
                                            == SftpTarget::RemoteSsh(p.clone());
                                        if ui
                                            .selectable_label(is_this, format!("SSH: {}", p.name))
                                            .clicked()
                                        {
                                            app.sftp
                                                .left_pane
                                                .set_target(SftpTarget::RemoteSsh(p.clone()));
                                        }
                                    }
                                });

                            if let SftpTarget::RemoteSsh(ref p) = app.sftp.left_pane.target {
                                let sock = SshStore::sockets_dir().join(format!("{}.sock", p.id));
                                if !sock.exists()
                                    && crate::modern::accent_button_small(ui, &app.theme, "Connect")
                                        .clicked()
                                {
                                    connect_profile = Some(p.clone());
                                }
                            }

                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::ArrowUp)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Go to parent directory")
                                .clicked()
                            {
                                app.sftp.left_pane.go_up();
                            }
                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::Home)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Go to home folder")
                                .clicked()
                            {
                                app.sftp.left_pane.go_home();
                            }
                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::Refresh)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Reload directory")
                                .clicked()
                            {
                                app.sftp.left_pane.refresh();
                            }
                            if Button3D::new("Folder")
                                .small()
                                .icon(ModernIcon::Plus)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Create new directory")
                                .clicked()
                            {
                                app.sftp.left_pane.show_create_dir_modal = true;
                                app.sftp.left_pane.new_dir_name = "new_folder".to_string();
                            }

                            if !app.sftp.left_pane.selected_items.is_empty() {
                                let del_label = if app.sftp.left_pane.selected_items.len() > 1 {
                                    format!("({})", app.sftp.left_pane.selected_items.len())
                                } else {
                                    String::new()
                                };
                                if Button3D::new(del_label)
                                    .small()
                                    .icon(ModernIcon::Trash)
                                    .fill(crate::modern::mix_color(
                                        app.theme.bg_card_color(),
                                        app.theme.danger_color(),
                                        0.20,
                                    ))
                                    .border(crate::modern::mix_color(
                                        app.theme.bg_card_color(),
                                        app.theme.danger_color(),
                                        0.60,
                                    ))
                                    .text_color(crate::modern::mix_color(
                                        app.theme.text_primary_color(),
                                        app.theme.danger_color(),
                                        0.65,
                                    ))
                                    .show(ui, &app.theme)
                                    .on_hover_text("Delete selected item(s)")
                                    .clicked()
                                {
                                    app.sftp.left_pane.items_to_delete =
                                        app.sftp.left_pane.selected_items.clone();
                                    app.sftp.left_pane.show_delete_confirm_modal = true;
                                }
                            }

                            let path_w = ui.available_width().max(40.0);
                            let p_edit = ui.add(
                                egui::TextEdit::singleline(&mut app.sftp.left_pane.current_path)
                                    .desired_width(path_w),
                            );
                            if p_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                app.sftp
                                    .left_pane
                                    .set_path(app.sftp.left_pane.current_path.clone());
                            }
                        });

                        if let Some(p) = connect_profile {
                            app.open_ssh_auth_modal(p, "sftp_left".to_string(), ui.ctx().clone());
                        }

                        ui.add_space(4.0);
                        ui.separator();

                        let auth_req = app.sftp.left_pane.render_file_list(ui, &app.theme);
                        if let Some((p, pane_id)) = auth_req {
                            app.open_ssh_auth_modal(p, pane_id, ui.ctx().clone());
                        }
                    });
                },
            );

            // MIDDLE TRANSFER BRIDGE
            ui.allocate_ui_with_layout(
                egui::vec2(middle_w, avail_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.add_space((avail_h * 0.22).max(12.0));

                    app.theme.card_frame().show(ui, |ui| {
                        ui.set_width(middle_w - 26.0);
                        ui.vertical_centered(|ui| {
                            let lr_title = match (
                                &app.sftp.left_pane.target,
                                &app.sftp.right_pane.target,
                            ) {
                                (SftpTarget::Local, SftpTarget::RemoteSsh(_)) => "Upload",
                                (SftpTarget::RemoteSsh(_), SftpTarget::Local) => "Download",
                                (SftpTarget::RemoteSsh(_), SftpTarget::RemoteSsh(_)) => "VPS → VPS",
                                _ => "Copy",
                            };

                            let l_count = app.sftp.left_pane.selected_items.len();
                            let l_size: u64 = app
                                .sftp
                                .left_pane
                                .entries
                                .iter()
                                .filter(|e| app.sftp.left_pane.selected_items.contains(&e.name))
                                .map(|e| e.size)
                                .sum();

                            ui.label(
                                egui::RichText::new(lr_title)
                                    .strong()
                                    .small()
                                    .color(app.theme.accent_color()),
                            );

                            if l_count == 0 {
                                ui.label(
                                    egui::RichText::new("0 selected")
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            } else if l_count == 1 {
                                let fname = &app.sftp.left_pane.selected_items[0];
                                let disp_name = if fname.len() > 13 {
                                    format!("{}...", &fname[..10])
                                } else {
                                    fname.clone()
                                };
                                ui.label(
                                    egui::RichText::new(disp_name)
                                        .small()
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );
                                ui.label(
                                    egui::RichText::new(PaneBrowser::format_size(l_size))
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new(format!("{} items", l_count))
                                        .small()
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );
                                ui.label(
                                    egui::RichText::new(PaneBrowser::format_size(l_size))
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            }

                            ui.add_space(6.0);

                            let up_active = l_count > 0;
                            let up_resp = Button3D::new("")
                                .icon(ModernIcon::ArrowRight)
                                .fill(if up_active {
                                    app.theme.accent_color()
                                } else {
                                    app.theme.bg_panel_color()
                                })
                                .border(if up_active {
                                    crate::modern::lighten(app.theme.accent_color(), 20)
                                } else {
                                    with_alpha(app.theme.border_color(), 120)
                                })
                                .text_color(if up_active {
                                    app.theme.on_accent_color()
                                } else {
                                    app.theme.text_muted_color()
                                })
                                .min_size(egui::vec2(78.0, 28.0))
                                .show(ui, &app.theme)
                                .on_hover_text("Transfer selected files from Left to Right");

                            if up_active && up_resp.clicked() {
                                app.sftp.upload_selected();
                            }

                            ui.add_space(12.0);
                            ui.separator();
                            ui.add_space(12.0);

                            let rl_title = match (
                                &app.sftp.right_pane.target,
                                &app.sftp.left_pane.target,
                            ) {
                                (SftpTarget::RemoteSsh(_), SftpTarget::Local) => "Download",
                                (SftpTarget::Local, SftpTarget::RemoteSsh(_)) => "Upload",
                                (SftpTarget::RemoteSsh(_), SftpTarget::RemoteSsh(_)) => "VPS → VPS",
                                _ => "Copy",
                            };

                            let r_count = app.sftp.right_pane.selected_items.len();
                            let r_size: u64 = app
                                .sftp
                                .right_pane
                                .entries
                                .iter()
                                .filter(|e| app.sftp.right_pane.selected_items.contains(&e.name))
                                .map(|e| e.size)
                                .sum();

                            ui.label(
                                egui::RichText::new(rl_title)
                                    .strong()
                                    .small()
                                    .color(app.theme.accent_color()),
                            );

                            if r_count == 0 {
                                ui.label(
                                    egui::RichText::new("0 selected")
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            } else if r_count == 1 {
                                let fname = &app.sftp.right_pane.selected_items[0];
                                let disp_name = if fname.len() > 13 {
                                    format!("{}...", &fname[..10])
                                } else {
                                    fname.clone()
                                };
                                ui.label(
                                    egui::RichText::new(disp_name)
                                        .small()
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );
                                ui.label(
                                    egui::RichText::new(PaneBrowser::format_size(r_size))
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new(format!("{} items", r_count))
                                        .small()
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );
                                ui.label(
                                    egui::RichText::new(PaneBrowser::format_size(r_size))
                                        .small()
                                        .color(app.theme.text_muted_color()),
                                );
                            }

                            ui.add_space(6.0);

                            let dl_active = r_count > 0;
                            let dl_resp = Button3D::new("")
                                .icon(ModernIcon::ArrowLeft)
                                .fill(if dl_active {
                                    app.theme.accent_color()
                                } else {
                                    app.theme.bg_panel_color()
                                })
                                .border(if dl_active {
                                    crate::modern::lighten(app.theme.accent_color(), 20)
                                } else {
                                    with_alpha(app.theme.border_color(), 120)
                                })
                                .text_color(if dl_active {
                                    app.theme.on_accent_color()
                                } else {
                                    app.theme.text_muted_color()
                                })
                                .min_size(egui::vec2(78.0, 28.0))
                                .show(ui, &app.theme)
                                .on_hover_text("Transfer selected files from Right to Left");

                            if dl_active && dl_resp.clicked() {
                                app.sftp.download_selected();
                            }
                        });
                    });
                },
            );

            // RIGHT COLUMN
            ui.allocate_ui_with_layout(
                egui::vec2(pane_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    app.theme.card_frame().show(ui, |ui| {
                        let mut connect_profile = None;

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;

                            let is_local = app.sftp.right_pane.target == SftpTarget::Local;
                            let desc = match &app.sftp.right_pane.target {
                                SftpTarget::Local => "Local".to_string(),
                                SftpTarget::RemoteSsh(p) => format!("SSH: {}", p.name),
                            };

                            egui::ComboBox::from_id_source("sftp_right_combo")
                                .width(125.0)
                                .selected_text(desc)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(is_local, "Local Filesystem").clicked() {
                                        app.sftp.right_pane.set_target(SftpTarget::Local);
                                    }
                                    for p in &app.ssh_store.profiles {
                                        let is_this = app.sftp.right_pane.target
                                            == SftpTarget::RemoteSsh(p.clone());
                                        if ui
                                            .selectable_label(is_this, format!("SSH: {}", p.name))
                                            .clicked()
                                        {
                                            app.sftp
                                                .right_pane
                                                .set_target(SftpTarget::RemoteSsh(p.clone()));
                                        }
                                    }
                                });

                            if let SftpTarget::RemoteSsh(ref p) = app.sftp.right_pane.target {
                                let sock = SshStore::sockets_dir().join(format!("{}.sock", p.id));
                                if !sock.exists()
                                    && crate::modern::accent_button_small(ui, &app.theme, "Connect")
                                        .clicked()
                                {
                                    connect_profile = Some(p.clone());
                                }
                            }

                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::ArrowUp)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Go to parent directory")
                                .clicked()
                            {
                                app.sftp.right_pane.go_up();
                            }
                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::Home)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Go to home folder")
                                .clicked()
                            {
                                app.sftp.right_pane.go_home();
                            }
                            if Button3D::new("")
                                .small()
                                .icon(ModernIcon::Refresh)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Reload directory")
                                .clicked()
                            {
                                app.sftp.right_pane.refresh();
                            }
                            if Button3D::new("Folder")
                                .small()
                                .icon(ModernIcon::Plus)
                                .fill(app.theme.bg_panel_color())
                                .border(with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_primary_color())
                                .show(ui, &app.theme)
                                .on_hover_text("Create new directory")
                                .clicked()
                            {
                                app.sftp.right_pane.show_create_dir_modal = true;
                                app.sftp.right_pane.new_dir_name = "new_folder".to_string();
                            }

                            if !app.sftp.right_pane.selected_items.is_empty() {
                                let del_label = if app.sftp.right_pane.selected_items.len() > 1 {
                                    format!("({})", app.sftp.right_pane.selected_items.len())
                                } else {
                                    String::new()
                                };
                                if Button3D::new(del_label)
                                    .small()
                                    .icon(ModernIcon::Trash)
                                    .fill(crate::modern::mix_color(
                                        app.theme.bg_card_color(),
                                        app.theme.danger_color(),
                                        0.20,
                                    ))
                                    .border(crate::modern::mix_color(
                                        app.theme.bg_card_color(),
                                        app.theme.danger_color(),
                                        0.60,
                                    ))
                                    .text_color(crate::modern::mix_color(
                                        app.theme.text_primary_color(),
                                        app.theme.danger_color(),
                                        0.65,
                                    ))
                                    .show(ui, &app.theme)
                                    .on_hover_text("Delete selected item(s)")
                                    .clicked()
                                {
                                    app.sftp.right_pane.items_to_delete =
                                        app.sftp.right_pane.selected_items.clone();
                                    app.sftp.right_pane.show_delete_confirm_modal = true;
                                }
                            }

                            let path_w = ui.available_width().max(40.0);
                            let p_edit = ui.add(
                                egui::TextEdit::singleline(&mut app.sftp.right_pane.current_path)
                                    .desired_width(path_w),
                            );
                            if p_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                app.sftp
                                    .right_pane
                                    .set_path(app.sftp.right_pane.current_path.clone());
                            }
                        });

                        if let Some(p) = connect_profile {
                            app.open_ssh_auth_modal(p, "sftp_right".to_string(), ui.ctx().clone());
                        }

                        ui.add_space(4.0);
                        ui.separator();

                        let auth_req = app.sftp.right_pane.render_file_list(ui, &app.theme);
                        if let Some((p, pane_id)) = auth_req {
                            app.open_ssh_auth_modal(p, pane_id, ui.ctx().clone());
                        }
                    });
                },
            );
        });
    });
}