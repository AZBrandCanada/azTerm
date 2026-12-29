// src/ui/modals.rs
use crate::ssh::{KeyLocation, SshAuthType, SshKeyAlgorithm, SshProfile, SshStore};
use crate::{AppState, InstallMethod};
use eframe::egui;
use std::io::Write;

pub fn render_disable_daemon_modal(app: &mut AppState, ctx: &egui::Context) {
    if !app.show_disable_daemon_modal {
        return;
    }

    let session_count = app.sessions.iter().filter(|s| s.is_daemon()).count();
    let mut confirm = false;
    let mut cancel = false;

    egui::Window::new("Disable Background Sessions?")
        .collapsible(false)
        .resizable(false)
        .default_width(480.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "You have {} background session{} running.",
                        session_count,
                        if session_count == 1 { "" } else { "s" }
                    ))
                    .strong()
                    .size(15.0)
                    .color(app.theme.danger_color()),
                );
                ui.add_space(8.0);
                ui.label(
                    "Turning off \"Keep Sessions Running in Background\" will terminate every shell, SSH connection, and running command currently owned by the background daemon. This cannot be undone.",
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Future sessions will run inside the AZTerm window and will close when the app quits.",
                    )
                    .small()
                    .color(app.theme.text_muted_color()),
                );
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::modern::button_danger(
                        ui,
                        &app.theme,
                        "Disable and Kill Sessions",
                    )
                    .clicked()
                    {
                        confirm = true;
                    }
                    if crate::modern::button(ui, &app.theme, "Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if confirm {
        app.disable_daemon(ctx.clone());
        app.show_disable_daemon_modal = false;
    }
    if cancel {
        // The toggle already flipped use_daemon to false before the
        // modal opened. Restore it so "Cancel" actually means
        // "keep the daemon on".
        app.settings.use_daemon = true;
        app.settings.save();
        app.show_disable_daemon_modal = false;
    }
}

pub fn render_update_modal(app: &mut AppState, ctx: &egui::Context) {
    if let Some(ref new_tag) = app.available_update.clone() {
        egui::Window::new("AZTerm Update Available")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(format!("A new version ({}) of AZTerm is ready", new_tag))
                            .strong()
                            .size(15.0)
                            .color(app.theme.accent_color()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("Current version: v{}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .color(app.theme.text_muted_color()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!("Detected installation: {}", app.install_method.display_name()))
                            .small()
                            .color(app.theme.text_primary_color()),
                    );

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    match &app.install_method {
                        InstallMethod::ScriptInstalled
                        | InstallMethod::PackageManager(_)
                        | InstallMethod::MacOS => {
                            ui.label("Would you like to run the official updater script in a new terminal session?");
                            ui.add_space(6.0);
                            egui::Frame::none()
                                .fill(app.theme.bg_panel_color())
                                .rounding(4.0)
                                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                                .show(ui, |ui| {
                                    ui.monospace("curl -sSL https://raw.githubusercontent.com/AZBrandCanada/azTerm/main/install.sh | bash");
                                });
                        }
                        InstallMethod::AppImage => {
                            ui.label("Download the latest standalone AppImage binary from GitHub:");
                        }
                        InstallMethod::Windows => {
                            ui.label("Download the latest Windows ZIP archive from GitHub:");
                        }
                        InstallMethod::ManualBuild => {
                            ui.label("You can recompile with cargo or run the installer script:");
                        }
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        match &app.install_method {
                            InstallMethod::ScriptInstalled
                            | InstallMethod::ManualBuild
                            | InstallMethod::MacOS => {
                                if crate::modern::button_accent(ui, &app.theme, "Update Now (Run in Shell)").clicked() {
                                    app.run_script_update_in_terminal(ctx.clone());
                                }
                            }
                            _ => {}
                        }

                        let release_url = format!("https://github.com/AZBrandCanada/azTerm/releases/tag/{}", new_tag);
                        if crate::modern::button(ui, &app.theme, "Open GitHub Release").clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(release_url));
                            app.show_update_modal = false;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::modern::button(ui, &app.theme, "Later").clicked() {
                                app.show_update_modal = false;
                            }
                        });
                    });
                });
            });
    }
}

fn keygen_algo_from_idx(idx: usize) -> SshKeyAlgorithm {
    match idx {
        1 => SshKeyAlgorithm::Rsa4096,
        2 => SshKeyAlgorithm::Ecdsa384,
        3 => SshKeyAlgorithm::Ecdsa256,
        _ => SshKeyAlgorithm::Ed25519,
    }
}

fn strip_control_chars(s: &mut String) -> bool {
    let before = s.len();
    s.retain(|c| c != '\0' && c != '\n' && c != '\r');
    s.len() != before
}

fn execute_keygen(app: &mut AppState, algo: SshKeyAlgorithm, overwrite: bool) {
    let comment_opt = if app.keygen_comment.trim().is_empty() {
        None
    } else {
        Some(app.keygen_comment.as_str())
    };

    match SshStore::generate_keypair_with_options(
        &app.keygen_name,
        algo,
        &app.keygen_passphrase,
        comment_opt,
        overwrite,
    ) {
        Ok((priv_path, pub_key)) => {
            app.generated_pub_key = pub_key;
            app.keygen_status = format!("Key generated and saved to: {}", priv_path);

            app.keygen_passphrase.clear();
            app.keygen_confirm_passphrase.clear();
            app.keygen_show_passphrase = false;

            if app.keygen_assign_to_profile && app.show_profile_modal {
                app.new_ssh_auth_choice = 1;
                app.new_ssh_key_path = priv_path;
                app.set_toast("Key generated and selected for this SSH profile");
            }
        }
        Err(e) => {
            app.keygen_status = format!("Error: {}", e);
        }
    }
}

pub fn render_keygen_modal(app: &mut AppState, ctx: &egui::Context) {
    let algo = keygen_algo_from_idx(app.keygen_algo);
    let mut should_close = false;

    egui::Window::new("Generate SSH Keypair")
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .max_height(640.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .max_height(530.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Key identifier name:");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Random").on_hover_text("Generate a random key name").clicked() {
                                    app.keygen_name = SshStore::generate_random_key_name();
                                }
                            });
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut app.keygen_name)
                                .desired_width(f32::INFINITY)
                                .hint_text("e.g. prod_server"),
                        );

                        let sanitized_name = SshStore::sanitize_key_name(&app.keygen_name);
                        if sanitized_name != app.keygen_name {
                            app.keygen_name = sanitized_name;
                        }

                        let preview_name = SshStore::preview_key_filename(&app.keygen_name, algo);
                        let existing_key = SshStore::key_exists(&app.keygen_name, algo);

                        if let Some(ref fname) = preview_name {
                            ui.label(
                                egui::RichText::new(format!("Will save as: ~/.config/azterm/keys/{}", fname))
                                    .small()
                                    .monospace()
                                    .color(app.theme.text_muted_color()),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Enter a valid name (letters, numbers, _, -).")
                                    .small()
                                    .color(app.theme.danger_color()),
                            );
                        }

                        if let Some((ref existing_fname, _)) = existing_key {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Warning: '{}' already exists — generating will ask you to confirm replacing it.",
                                    existing_fname
                                ))
                                .small()
                                .color(app.theme.danger_color()),
                            );
                        }

                        ui.add_space(8.0);
                        ui.label("Key Type / Algorithm:");
                        let algo_label = algo.display_name();

                        egui::ComboBox::from_id_source("keygen_algo_combo")
                            .width(380.0)
                            .selected_text(algo_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut app.keygen_algo, 0, SshKeyAlgorithm::Ed25519.display_name());
                                ui.selectable_value(&mut app.keygen_algo, 1, SshKeyAlgorithm::Rsa4096.display_name());
                                ui.selectable_value(&mut app.keygen_algo, 2, SshKeyAlgorithm::Ecdsa384.display_name());
                                ui.selectable_value(&mut app.keygen_algo, 3, SshKeyAlgorithm::Ecdsa256.display_name());
                            });

                        ui.add_space(8.0);
                        ui.label("Key Comment (optional, shown in authorized_keys):");
                        let default_comment_hint = preview_name
                            .as_deref()
                            .map(|_| format!("azterm-{}", app.keygen_name.trim_matches(|c| c == '_' || c == '-')))
                            .unwrap_or_else(|| "azterm-key".to_string());
                        ui.add(
                            egui::TextEdit::singleline(&mut app.keygen_comment)
                                .desired_width(f32::INFINITY)
                                .hint_text(default_comment_hint),
                        );
                        strip_control_chars(&mut app.keygen_comment);

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Passphrase (optional, recommended):").strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.checkbox(&mut app.keygen_show_passphrase, "Show passphrase");
                            });
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut app.keygen_passphrase)
                                .password(!app.keygen_show_passphrase)
                                .desired_width(f32::INFINITY)
                                .hint_text("Leave blank for unencrypted key (less secure)"),
                        );
                        if strip_control_chars(&mut app.keygen_passphrase) {
                            app.set_toast("Removed newline/control characters from passphrase");
                        }

                        ui.add_space(6.0);
                        ui.label("Confirm Passphrase:");
                        ui.add(
                            egui::TextEdit::singleline(&mut app.keygen_confirm_passphrase)
                                .password(!app.keygen_show_passphrase)
                                .desired_width(f32::INFINITY)
                                .hint_text("Re-enter passphrase to verify"),
                        );
                        if strip_control_chars(&mut app.keygen_confirm_passphrase) {
                            app.set_toast("Removed newline/control characters from confirmation");
                        }

                        ui.add_space(4.0);
                        let has_pass = !app.keygen_passphrase.is_empty();
                        let has_confirm = !app.keygen_confirm_passphrase.is_empty();
                        let passphrases_match = app.keygen_passphrase == app.keygen_confirm_passphrase;

                        if !has_pass && !has_confirm {
                            ui.label(
                                egui::RichText::new("No passphrase set — private key will be stored unencrypted on disk.")
                                    .small()
                                    .color(app.theme.text_muted_color()),
                            );
                        } else {
                            let len = app.keygen_passphrase.chars().count();
                            let (strength_txt, strength_col) = if len < 8 {
                                ("Weak (recommend 12+ characters)", app.theme.danger_color())
                            } else if len < 12 {
                                ("Fair (12+ characters recommended)", app.theme.accent_color())
                            } else {
                                ("Strong passphrase length", app.theme.success_color())
                            };
                            ui.label(egui::RichText::new(strength_txt).small().color(strength_col));

                            if app.keygen_passphrase != app.keygen_passphrase.trim() {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Note: Passphrase starts or ends with spaces.")
                                            .small()
                                            .color(app.theme.danger_color()),
                                    );
                                    if ui.small_button("Trim spaces").clicked() {
                                        app.keygen_passphrase = app.keygen_passphrase.trim().to_string();
                                        app.keygen_confirm_passphrase = app.keygen_confirm_passphrase.trim().to_string();
                                    }
                                });
                            }

                            if passphrases_match {
                                ui.label(
                                    egui::RichText::new("Passphrases match")
                                        .small()
                                        .color(app.theme.success_color()),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new("Passphrases do not match")
                                        .small()
                                        .color(app.theme.danger_color()),
                                );
                            }
                        }

                        ui.add_space(10.0);

                        let can_generate = preview_name.is_some()
                            && passphrases_match
                            && app.pending_keygen_overwrite.is_none();

                        let gen_btn = if can_generate {
                            crate::modern::Button3D::new("Generate Keypair")
                                .fill(app.theme.accent_color())
                                .edge(crate::modern::darken(app.theme.accent_color(), 55))
                                .text_color(app.theme.on_accent_color())
                        } else {
                            crate::modern::Button3D::new("Generate Keypair")
                                .fill(app.theme.bg_panel_color())
                                .border(crate::modern::with_alpha(app.theme.border_color(), 160))
                                .text_color(app.theme.text_muted_color())
                        };
                        let gen_clicked = gen_btn.show(ui, &app.theme).clicked() && can_generate;

                        if gen_clicked {
                            if let Some((existing_fname, existing_path)) = existing_key {
                                app.pending_keygen_overwrite = Some((existing_fname, existing_path));
                                app.keygen_overwrite_input.clear();
                            } else {
                                execute_keygen(app, algo, false);
                            }
                        }

                        if !app.generated_pub_key.is_empty() {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Public Key (Paste into remote ~/.ssh/authorized_keys):").strong());
                            ui.add(
                                egui::TextEdit::multiline(&mut app.generated_pub_key)
                                    .desired_rows(5)
                                    .desired_width(f32::INFINITY),
                            );
                            if crate::modern::button(ui, &app.theme, "Copy Public Key to Clipboard").clicked() {
                                crate::terminal::set_system_clipboard_text(
                                    Some(ui.ctx()),
                                    &app.generated_pub_key.clone(),
                                );
                                app.set_toast("Public key copied to clipboard");
                            }
                        }

                        if !app.keygen_status.is_empty() {
                            ui.add_space(6.0);
                            ui.label(&app.keygen_status);
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    if crate::modern::button(ui, &app.theme, "Close").clicked() {
                        should_close = true;
                    }
                });
            });
        });

    if let Some((file_name, priv_path)) = app.pending_keygen_overwrite.clone() {
        let mut confirm = false;
        let mut cancel = false;

        egui::Window::new("Replace Existing Keypair?")
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Keypair \"{}\" already exists.", file_name))
                            .strong()
                            .size(15.0)
                            .color(app.theme.danger_color()),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!("Path: {}", priv_path.display()))
                            .small()
                            .monospace()
                            .color(app.theme.text_muted_color()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        "Replacing it will permanently delete the existing private key and its .pub companion. \
                         Any servers using the old key will stop accepting it.",
                    );
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    ui.label("Type \"delete\" to confirm replacing the existing key:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.keygen_overwrite_input)
                            .hint_text("delete")
                            .desired_width(200.0),
                    );
                    if ui.memory(|m| m.focused().is_none()) {
                        resp.request_focus();
                    }

                    let armed = app.keygen_overwrite_input.trim().eq_ignore_ascii_case("delete");
                    let enter = resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && armed;

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let btn = crate::modern::Button3D::new("Delete & Replace Keypair")
                            .fill(if armed {
                                app.theme.danger_color()
                            } else {
                                crate::modern::darken(app.theme.danger_color(), 40)
                            })
                            .edge(crate::modern::darken(app.theme.danger_color(), 70))
                            .text_color(egui::Color32::WHITE);
                        if (btn.show(ui, &app.theme).clicked() && armed) || enter {
                            confirm = true;
                        }
                        if crate::modern::button(ui, &app.theme, "Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            });

        if confirm {
            app.pending_keygen_overwrite = None;
            app.keygen_overwrite_input.clear();
            execute_keygen(app, algo, true);
        } else if cancel {
            app.pending_keygen_overwrite = None;
            app.keygen_overwrite_input.clear();
        }
    }

    if should_close {
        app.close_keygen_modal();
    }
}

pub fn render_profile_modal(app: &mut AppState, ctx: &egui::Context) {
    let modal_title = if app.editing_profile_id.is_some() {
        "Edit SSH Profile"
    } else {
        "Create New SSH Profile"
    };

    egui::Window::new(modal_title)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .max_height(580.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .max_height(460.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("profile_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                            ui.label("Profile Name:");
                            ui.text_edit_singleline(&mut app.new_ssh_name);
                            ui.end_row();

                            ui.label("Host / IP:");
                            ui.text_edit_singleline(&mut app.new_ssh_host);
                            ui.end_row();

                            ui.label("Port:");
                            ui.text_edit_singleline(&mut app.new_ssh_port);
                            ui.end_row();

                            ui.label("Username:");
                            ui.text_edit_singleline(&mut app.new_ssh_user);
                            ui.end_row();

                            ui.label("Authentication:");
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut app.new_ssh_auth_choice, 0, "Password / Agent");
                                ui.radio_value(&mut app.new_ssh_auth_choice, 1, "Key File / Saved Key");
                                ui.radio_value(&mut app.new_ssh_auth_choice, 2, "Paste Key");
                            });
                            ui.end_row();

                            if app.new_ssh_auth_choice == 1 {
                                let saved_keys = SshStore::list_saved_keys();
                                if !saved_keys.is_empty() {
                                    ui.label("Saved Keypair:");
                                    ui.horizontal(|ui| {
                                        let current_label = saved_keys.iter()
                                            .find(|k| k.priv_path.to_string_lossy() == app.new_ssh_key_path)
                                            .map(|k| k.file_name.as_str())
                                            .unwrap_or("-- Select from saved keys --");

                                        egui::ComboBox::from_id_source("profile_saved_keys_combo")
                                            .width(230.0)
                                            .selected_text(current_label)
                                            .show_ui(ui, |ui| {
                                                for key in &saved_keys {
                                                    let is_selected = key.priv_path.to_string_lossy() == app.new_ssh_key_path;
                                                    if ui.selectable_label(is_selected, &key.file_name).clicked() {
                                                        app.new_ssh_key_path = key.priv_path.to_string_lossy().to_string();
                                                    }
                                                }
                                            });

                                        if ui.small_button("+ Gen New").on_hover_text("Open SSH Key Generator modal").clicked() {
                                            app.open_keygen_modal(true);
                                        }
                                    });
                                    ui.end_row();
                                }

                                ui.label("Key File Path:");
                                ui.horizontal(|ui| {
                                    ui.text_edit_singleline(&mut app.new_ssh_key_path);
                                    if saved_keys.is_empty() {
                                        if ui.small_button("+ Generate Key").clicked() {
                                            app.open_keygen_modal(true);
                                        }
                                    }
                                });
                                ui.end_row();
                            } else if app.new_ssh_auth_choice == 2 {
                                ui.label("Paste Private Key:");
                                ui.add(
                                    egui::TextEdit::multiline(&mut app.new_ssh_pasted_key)
                                        .desired_rows(6)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("-----BEGIN OPENSSH PRIVATE KEY-----\n..."),
                                );
                                ui.end_row();
                            }
                        });
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    if crate::modern::button_accent(ui, &app.theme, "Save Profile").clicked() {
                        let port = app.new_ssh_port.parse().unwrap_or(22);

                        // Pre-validate the pasted key BEFORE building the
                        // profile. Previously a bad paste silently wrote a
                        // malformed .pem and the profile pointed at it; the
                        // user only saw the failure much later as ssh's
                        // cryptic "Load key ...: invalid format".
                        if app.new_ssh_auth_choice == 2
                            && !app.new_ssh_pasted_key.trim().is_empty()
                            && !SshStore::looks_like_private_key(&app.new_ssh_pasted_key)
                        {
                            app.set_toast(
                                "Pasted text is not a PEM private key — expected a -----BEGIN ... PRIVATE KEY----- header",
                            );
                            return;
                        }

                        let auth_type = if app.new_ssh_auth_choice == 1 && !app.new_ssh_key_path.trim().is_empty() {
                            SshStore::ensure_secure_permissions(&app.new_ssh_key_path);
                            SshAuthType::KeyFile(app.new_ssh_key_path.clone())
                        } else if app.new_ssh_auth_choice == 2 && !app.new_ssh_pasted_key.trim().is_empty() {
                            let key_id = SshStore::sanitize_key_id(&format!("{}_{}", app.new_ssh_host, port));
                            match SshStore::save_pasted_key(&key_id, &app.new_ssh_pasted_key) {
                                Ok(_) => SshAuthType::PastedKey { key_id },
                                Err(e) => {
                                    app.set_toast(format!("Failed to save pasted key: {}", e));
                                    return;
                                }
                            }
                        } else {
                            SshAuthType::PasswordOrAgent
                        };

                        if let Some(ref edit_id) = app.editing_profile_id {
                            if let Some(existing) = app.ssh_store.profiles.iter_mut().find(|p| p.id == *edit_id) {
                                existing.name = app.new_ssh_name.clone();
                                existing.host = app.new_ssh_host.clone();
                                existing.port = port;
                                existing.username = app.new_ssh_user.clone();
                                existing.auth_type = auth_type;
                            }
                            app.set_toast("SSH Profile Updated");
                        } else {
                            let mut profile = SshProfile::new(&app.new_ssh_name, &app.new_ssh_host, port, &app.new_ssh_user);
                            profile.auth_type = auth_type;
                            app.ssh_store.profiles.push(profile);
                            app.set_toast("SSH Profile Created");
                        }

                        app.ssh_store.save();
                        app.show_profile_modal = false;
                    }
                    if crate::modern::button(ui, &app.theme, "Cancel").clicked() {
                        app.show_profile_modal = false;
                    }
                });
            });
        });
}

pub fn render_ssh_auth_modal(app: &mut AppState, ctx: &egui::Context) {
    let mut should_close = false;
    let mut refresh_pane_id: Option<String> = None;

    if let Some(ref mut modal) = app.ssh_auth_modal {
        let socket_path = SshStore::sockets_dir().join(format!("{}.sock", modal.profile.id));
        if socket_path.exists() {
            modal.is_connected = true;
        }

        egui::Window::new(format!("SSH Login: {}", modal.profile.name))
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Target:").strong());
                        ui.label(
                            egui::RichText::new(format!("{}@{}:{}", modal.profile.username, modal.profile.host, modal.profile.port))
                                .color(app.theme.accent_color()),
                        );
                    });
                    ui.add_space(4.0);

                    if modal.is_connected {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("[Success] Authenticated")
                                .strong()
                                .size(16.0)
                                .color(app.theme.success_color()),
                        );
                        ui.label("Remote session multiplexed. SFTP file transfer is now ready.");
                        ui.add_space(12.0);
                        if crate::modern::button_accent(ui, &app.theme, "Continue to SFTP").clicked() {
                            refresh_pane_id = Some(modal.target_pane_id.clone());
                            should_close = true;
                        }
                        return;
                    }

                    ui.label(egui::RichText::new("Server Output:").small().color(app.theme.text_muted_color()));

                    let out_str = modal.output.lock().map(|s| s.clone()).unwrap_or_default();
                    egui::Frame::none()
                        .fill(app.theme.bg_main_color())
                        .stroke(egui::Stroke::new(1.0_f32, app.theme.border_color()))
                        .rounding(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_source("ssh_modal_out_scroll")
                                .max_height(160.0)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&out_str)
                                                .monospace()
                                                .size(12.5)
                                                .color(app.theme.text_primary_color()),
                                        )
                                        .wrap(),
                                    );
                                });
                        });

                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Input:").strong());
                        let input_w = (ui.available_width() - 170.0).max(120.0);

                        let text_edit = egui::TextEdit::singleline(&mut modal.input_text)
                            .password(!modal.show_plain)
                            .hint_text("Password, OTP, or 'yes'...")
                            .desired_width(input_w);

                        let edit_resp = ui.add(text_edit);

                        if !edit_resp.has_focus() && !ui.input(|i| i.pointer.any_pressed()) {
                            edit_resp.request_focus();
                        }

                        let enter_pressed = edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if enter_pressed || crate::modern::button_accent(ui, &app.theme, "Send").clicked() {
                            let to_send = format!("{}\r", modal.input_text);
                            if let Ok(mut w) = modal.writer.lock() {
                                let _ = w.write_all(to_send.as_bytes());
                                let _ = w.flush();
                            }
                            modal.input_text.clear();
                            edit_resp.request_focus();
                            ui.ctx().request_repaint();
                        }

                        ui.checkbox(&mut modal.show_plain, "Show");
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if crate::modern::button(ui, &app.theme, "Cancel").clicked() {
                            should_close = true;
                        }
                    });
                });
            });
    }

    if let Some(pane_id) = refresh_pane_id {
        if pane_id == "sftp_left" {
            app.sftp.left_pane.refresh();
        } else {
            app.sftp.right_pane.refresh();
        }
    }

    if should_close {
        app.ssh_auth_modal = None;
    }
}


/// Typed-confirmation delete. Requires the user to type "delete"
/// (case-insensitive) before the destructive button arms. Warns
/// differently depending on whether the key is AZTerm-managed or a
/// shared system key in ~/.ssh.
pub fn render_key_delete_modal(app: &mut AppState, ctx: &egui::Context) {
    let info = match &app.pending_key_delete {
        Some(t) => t.clone(),
        None => return,
    };
    let (file_name, priv_path, location) = info;

    let mut confirm = false;
    let mut cancel = false;

    egui::Window::new("Confirm Key Deletion")
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!("Delete keypair \"{}\"?", file_name))
                        .strong()
                        .size(15.0)
                        .color(app.theme.danger_color()),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!("Path: {}", priv_path.display()))
                        .small()
                        .monospace()
                        .color(app.theme.text_muted_color()),
                );
                ui.add_space(8.0);

                match location {
                    KeyLocation::Managed => {
                        ui.label(
                            "This key is managed by AZTerm in ~/.config/azterm/keys/. \
                             The private key and its .pub companion will be removed.",
                        );
                    }
                    KeyLocation::SystemSsh => {
                        ui.label(
                            egui::RichText::new(
                                "This key lives in ~/.ssh and is shared with every other \
                                 SSH client on this machine (ssh, git, scp, VS Code Remote, …). \
                                 Deleting it here deletes it for all of them.",
                            )
                            .color(app.theme.danger_color()),
                        );
                    }
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label("Type \"delete\" to confirm:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut app.key_delete_input)
                        .hint_text("delete")
                        .desired_width(200.0),
                );
                if ui.memory(|m| m.focused().is_none()) {
                    resp.request_focus();
                }

                let armed = app.key_delete_input.trim().eq_ignore_ascii_case("delete");
                let enter = resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && armed;

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let btn = crate::modern::Button3D::new("Delete Keypair")
                        .fill(if armed {
                            app.theme.danger_color()
                        } else {
                            crate::modern::darken(app.theme.danger_color(), 40)
                        })
                        .edge(crate::modern::darken(app.theme.danger_color(), 70))
                        .text_color(egui::Color32::WHITE);
                    if btn.show(ui, &app.theme).clicked() && armed {
                        confirm = true;
                    } else if enter {
                        confirm = true;
                    }
                    if crate::modern::button(ui, &app.theme, "Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        });

    if confirm {
        SshStore::delete_key_at(location, &file_name);
        app.set_toast(format!("Deleted keypair: {}", file_name));
        app.pending_key_delete = None;
        app.key_delete_input.clear();
    }
    if cancel {
        app.pending_key_delete = None;
        app.key_delete_input.clear();
    }
}
pub fn render_lock_screen(app: &mut AppState, ctx: &egui::Context) {
    if !app.settings.use_system_titlebar {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let win_r = if !is_max { 12.0 } else { 0.0 };
        egui::TopBottomPanel::top("lock_titlebar")
            .frame(
                egui::Frame::none()
                    .fill(app.theme.bg_panel_color())
                    .rounding(egui::Rounding {
                        nw: win_r,
                        ne: win_r,
                        sw: 0.0,
                        se: 0.0,
                    })
                    .inner_margin(egui::Margin::symmetric(12.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let drag = ui.add(
                        egui::Label::new(
                            egui::RichText::new("AZTerm · Locked")
                                .strong()
                                .color(app.theme.text_primary_color()),
                        )
                        .sense(egui::Sense::click_and_drag()),
                    );
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::modern::Button3D::new("")
                            .compact()
                            .ghost()
                            .min_size(egui::vec2(28.0, 24.0))
                            .icon(crate::modern::ModernIcon::Close)
                            .text_color(app.theme.text_muted_color())
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if crate::modern::Button3D::new("")
                            .compact()
                            .ghost()
                            .min_size(egui::vec2(28.0, 24.0))
                            .icon(crate::modern::ModernIcon::Minimize)
                            .text_color(app.theme.text_muted_color())
                            .show(ui, &app.theme)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(app.theme.bg_main_color()))
        .show(ctx, |ui| {
            let cooldown_secs = app
                .unlock_cooldown_until
                .and_then(|t| t.checked_duration_since(std::time::Instant::now()))
                .map(|d| d.as_secs() + 1);
            if cooldown_secs.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }

            ui.centered_and_justified(|ui| {
                egui::Frame::none()
                    .fill(app.theme.bg_card_color())
                    .stroke(egui::Stroke::new(1.0_f32, app.theme.border_color()))
                    .rounding(12.0)
                    .inner_margin(egui::Margin::same(26.0))
                    .show(ui, |ui| {
                        ui.set_max_width(400.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("AZTerm is Locked")
                                    .strong()
                                    .size(20.0)
                                    .color(app.theme.accent_color()),
                            );
                            ui.add_space(4.0);
                            let subtitle = match app.lock_reason {
                                crate::LockReason::Startup => {
                                    "Enter your app password to unlock AZTerm."
                                }
                                crate::LockReason::Timeout => {
                                    "Locked automatically due to inactivity."
                                }
                                crate::LockReason::Manual => {
                                    "Locked by user. Enter your password to continue."
                                }
                            };
                            ui.label(
                                egui::RichText::new(subtitle)
                                    .small()
                                    .color(app.theme.text_muted_color()),
                            );

                            if app.settings.use_daemon {
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Background sessions remain active and encrypted.",
                                    )
                                    .small()
                                    .color(app.theme.success_color()),
                                );
                            }

                            ui.add_space(14.0);
                            ui.label("App Password:");

                            let can_try = cooldown_secs.is_none();
                            let resp = ui.add_enabled(
                                can_try,
                                egui::TextEdit::singleline(&mut app.unlock_password_input)
                                    .password(!app.unlock_show_password)
                                    .hint_text("Enter app password...")
                                    .desired_width(f32::INFINITY),
                            );

                            let can_unlock = can_try && !app.unlock_password_input.is_empty();
                            let enter_pressed = can_unlock
                                && (resp.lost_focus() || resp.has_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));

                            if can_try && !resp.has_focus() && !ui.input(|i| i.pointer.any_pressed()) {
                                resp.request_focus();
                            }

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut app.unlock_show_password, "Show");
                            });

                            if let Some(secs) = cooldown_secs {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Too many failed attempts. Try again in {}s.",
                                        secs
                                    ))
                                    .small()
                                    .color(app.theme.danger_color()),
                                );
                            } else if let Some(ref err) = app.unlock_error {
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(err)
                                        .small()
                                        .color(app.theme.danger_color()),
                                );
                            }

                            ui.add_space(12.0);
                            let unlock_btn = if can_unlock {
                                crate::modern::Button3D::new("Unlock")
                                    .fill(app.theme.accent_color())
                                    .edge(crate::modern::darken(app.theme.accent_color(), 55))
                                    .text_color(app.theme.on_accent_color())
                            } else {
                                crate::modern::Button3D::new("Unlock")
                                    .fill(app.theme.bg_panel_color())
                                    .border(crate::modern::with_alpha(app.theme.border_color(), 160))
                                    .text_color(app.theme.text_muted_color())
                            };
                            let btn_clicked = unlock_btn.show(ui, &app.theme).clicked() && can_unlock;

                            if enter_pressed || btn_clicked {
                                app.attempt_unlock(ctx.clone());
                            }
                        });
                    });
            });
        });
}