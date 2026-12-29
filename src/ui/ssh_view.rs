// src/ui/ssh_view.rs
use crate::modern::{paint_icon, with_alpha, Button3D, ModernIcon};
use crate::sftp::SftpTarget;
use crate::ssh::{SshAuthType, SshProfile, SshStore};
use crate::{ActiveView, AppState, SshSubView};
use eframe::egui;

pub fn render_ssh_view(app: &mut AppState, ctx: &egui::Context, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.heading(
                    egui::RichText::new("SSH Manager")
                        .strong()
                        .color(app.theme.text_primary_color()),
                );
                ui.label(
                    egui::RichText::new("Manage saved remote servers, SSH keys, and quick SFTP sessions.")
                        .small()
                        .color(app.theme.text_muted_color()),
                );
            });

            ui.add_space(18.0);

            egui::Frame::none()
                .fill(app.theme.bg_panel_color())
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    with_alpha(app.theme.border_color(), 150),
                ))
                .rounding(8.0)
                .inner_margin(egui::Margin::same(3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let conn_active = app.ssh_subview == SshSubView::Profiles;
                        if Button3D::new("Connections")
                            .small()
                            .fill(if conn_active {
                                app.theme.bg_card_color()
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .border(if conn_active {
                                with_alpha(app.theme.accent_color(), 130)
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .text_color(if conn_active {
                                app.theme.text_primary_color()
                            } else {
                                app.theme.text_muted_color()
                            })
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            app.ssh_subview = SshSubView::Profiles;
                        }

                        let keys_active = app.ssh_subview == SshSubView::KeysManager;
                        if Button3D::new("Saved Keypairs")
                            .small()
                            .fill(if keys_active {
                                app.theme.bg_card_color()
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .border(if keys_active {
                                with_alpha(app.theme.accent_color(), 130)
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .text_color(if keys_active {
                                app.theme.text_primary_color()
                            } else {
                                app.theme.text_muted_color()
                            })
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            app.ssh_subview = SshSubView::KeysManager;
                        }
                    });
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                if Button3D::new("New SSH Profile")
                    .icon(ModernIcon::Plus)
                    .fill(app.theme.accent_color())
                    .border(crate::modern::lighten(app.theme.accent_color(), 25))
                    .text_color(app.theme.on_accent_color())
                    .show(ui, &app.theme)
                    .clicked()
                {
                    app.open_create_profile_modal();
                }
                if Button3D::new("Key Generator")
                    .icon(ModernIcon::Key)
                    .fill(app.theme.bg_card_color())
                    .border(with_alpha(app.theme.border_color(), 180))
                    .text_color(app.theme.text_primary_color())
                    .show(ui, &app.theme)
                    .clicked()
                {
                    app.open_keygen_modal(false);
                }
            });
        });

        ui.add_space(14.0);

        match app.ssh_subview {
            SshSubView::Profiles => {
                let profiles = app.ssh_store.profiles.clone();
                let mut delete_idx: Option<usize> = None;
                let mut connect_profile: Option<SshProfile> = None;
                let mut edit_profile: Option<SshProfile> = None;
                let mut sftp_profile: Option<SshProfile> = None;

                for (idx, profile) in profiles.iter().enumerate() {
                    app.theme.card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ico_rect, _) = ui.allocate_exact_size(
                                egui::vec2(34.0, 34.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                ico_rect,
                                8.0,
                                crate::modern::mix_color(
                                    app.theme.bg_card_color(),
                                    app.theme.accent_color(),
                                    0.18,
                                ),
                            );
                            ui.painter().rect_stroke(
                                ico_rect,
                                8.0,
                                egui::Stroke::new(
                                    1.0_f32,
                                    with_alpha(app.theme.accent_color(), 90),
                                ),
                            );
                            paint_icon(
                                ui.painter(),
                                ico_rect.shrink(6.0),
                                ModernIcon::Server,
                                app.theme.accent_color(),
                            );

                            ui.add_space(6.0);

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&profile.name)
                                            .strong()
                                            .size(15.0)
                                            .color(app.theme.text_primary_color()),
                                    );
                                    let auth_badge = match &profile.auth_type {
                                        SshAuthType::PasswordOrAgent => {
                                            "Password / Agent".to_string()
                                        }
                                        SshAuthType::KeyFile(path) => {
                                            let key_name = std::path::Path::new(path)
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_else(|| "Key File".to_string());
                                            format!("Key · {}", key_name)
                                        }
                                        SshAuthType::PastedKey { .. } => "Inline Key".to_string(),
                                    };
                                    egui::Frame::none()
                                        .fill(crate::modern::mix_color(
                                            app.theme.bg_card_color(),
                                            app.theme.accent_color(),
                                            0.20,
                                        ))
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            crate::modern::mix_color(
                                                app.theme.bg_card_color(),
                                                app.theme.accent_color(),
                                                0.55,
                                            ),
                                        ))
                                        .rounding(99.0)
                                        .inner_margin(egui::Margin::symmetric(8.0, 1.5))
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(&auth_badge)
                                                    .color(app.theme.text_primary_color())
                                                    .small(),
                                            );
                                        });
                                });
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}@{}:{}",
                                        profile.username, profile.host, profile.port
                                    ))
                                    .monospace()
                                    .small()
                                    .color(app.theme.text_muted_color()),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if Button3D::new("")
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
                                        .on_hover_text("Delete profile")
                                        .clicked()
                                    {
                                        delete_idx = Some(idx);
                                    }
                                    if crate::modern::button_small(ui, &app.theme, "Edit").clicked()
                                    {
                                        edit_profile = Some(profile.clone());
                                    }
                                    if crate::modern::button_small(ui, &app.theme, "SFTP").clicked()
                                    {
                                        sftp_profile = Some(profile.clone());
                                    }
                                    if Button3D::new("Connect")
                                        .small()
                                        .icon(ModernIcon::Terminal)
                                        .fill(app.theme.accent_color())
                                        .border(crate::modern::lighten(
                                            app.theme.accent_color(),
                                            25,
                                        ))
                                        .text_color(app.theme.on_accent_color())
                                        .show(ui, &app.theme)
                                        .clicked()
                                    {
                                        connect_profile = Some(profile.clone());
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(8.0);
                }

                if let Some(i) = delete_idx {
                    app.ssh_store.profiles.remove(i);
                    app.ssh_store.save();
                }
                if let Some(p) = edit_profile {
                    app.open_edit_profile_modal(&p);
                }
                if let Some(p) = sftp_profile {
                    app.sftp.right_pane.set_target(SftpTarget::RemoteSsh(p));
                    app.active_view = ActiveView::SftpBrowser;
                }
                if let Some(profile) = connect_profile {
                    app.spawn_ssh_terminal(&profile, ctx.clone());
                }
            }
            SshSubView::KeysManager => {
                let saved_keys = SshStore::list_saved_keys();
                if saved_keys.is_empty() {
                    app.theme.card_frame().show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(
                                "No SSH keys stored in ~/.config/azterm/keys yet.",
                            )
                            .color(app.theme.text_muted_color()),
                        );
                    });
                } else {
                    let mut key_to_create_profile: Option<std::path::PathBuf> = None;
                    let mut key_name_for_profile: Option<String> = None;

                    for key in saved_keys {
                        app.theme.card_frame().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ico_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(32.0, 32.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    ico_rect,
                                    8.0,
                                    with_alpha(app.theme.accent_color(), 24),
                                );
                                paint_icon(
                                    ui.painter(),
                                    ico_rect.shrink(6.0),
                                    ModernIcon::Key,
                                    app.theme.accent_color(),
                                );

                                ui.add_space(6.0);

                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&key.file_name)
                                                .strong()
                                                .color(app.theme.text_primary_color()),
                                        );
                                        let (badge, col) = match key.location {
                                            crate::ssh::KeyLocation::Managed => {
                                                ("azterm", app.theme.text_muted_color())
                                            }
                                            crate::ssh::KeyLocation::SystemSsh => {
                                                ("~/.ssh", app.theme.accent_color())
                                            }
                                        };
                                        egui::Frame::none()
                                            .fill(crate::modern::mix_color(
                                                app.theme.bg_card_color(),
                                                col,
                                                0.20,
                                            ))
                                            .stroke(egui::Stroke::new(
                                                1.0_f32,
                                                crate::modern::mix_color(
                                                    app.theme.bg_card_color(),
                                                    col,
                                                    0.55,
                                                ),
                                            ))
                                            .rounding(99.0)
                                            .inner_margin(egui::Margin::symmetric(7.0, 1.0))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(badge)
                                                        .small()
                                                        .color(app.theme.text_primary_color()),
                                                );
                                            });
                                    });
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}",
                                            key.priv_path.display()
                                        ))
                                        .small()
                                        .monospace()
                                        .color(app.theme.text_muted_color()),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if crate::modern::button_danger(
                                            ui,
                                            &app.theme,
                                            "Delete Key",
                                        )
                                        .clicked()
                                        {
                                            app.pending_key_delete = Some((
                                                key.file_name.clone(),
                                                key.priv_path.clone(),
                                                key.location,
                                            ));
                                            app.key_delete_input.clear();
                                        }
                                        if let Some(ref pub_k) = key.pub_key_content {
                                            if crate::modern::button_small(
                                                ui,
                                                &app.theme,
                                                "Copy Public Key",
                                            )
                                            .clicked()
                                            {
                                                crate::terminal::set_system_clipboard_text(
                                                    Some(ui.ctx()),
                                                    &pub_k.clone(),
                                                );
                                                app.set_toast("Public key copied to clipboard");
                                            }
                                        }
                                        if crate::modern::button_small(
                                            ui,
                                            &app.theme,
                                            "+ New Profile",
                                        )
                                        .on_hover_text("Create a new SSH connection using this key")
                                        .clicked()
                                        {
                                            key_to_create_profile = Some(key.priv_path.clone());
                                            key_name_for_profile = Some(key.file_name.clone());
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(8.0);
                    }

                    if let (Some(path), Some(name)) =
                        (key_to_create_profile, key_name_for_profile)
                    {
                        app.open_create_profile_modal();
                        app.new_ssh_auth_choice = 1;
                        app.new_ssh_key_path = path.to_string_lossy().to_string();
                        let clean_title = name
                            .trim_start_matches("id_ed25519_")
                            .trim_start_matches("id_rsa_")
                            .trim_start_matches("id_ecdsa384_")
                            .trim_start_matches("id_ecdsa256_");
                        if !clean_title.is_empty() {
                            app.new_ssh_name = format!("Server ({})", clean_title);
                        }
                    }
                }
            }
        }
    });
}