// src/ui/settings_view.rs
use crate::db::Database;
use crate::settings::BackspaceSequence;
use crate::theme::{setting_row_disabled, setting_row_toggle, ThemeConfig};
use crate::{AppState, SettingsCategory};
use eframe::egui;

pub fn render_settings_view(app: &mut AppState, ctx: &egui::Context, ui: &mut egui::Ui) {
    // Reset the "which previews do we want loaded" set every frame.
    // The UI font combo repopulates it while its popup is open, with
    // only the items currently inside the scroll viewport. If the
    // popup isn't open (or we're on a different Settings tab), the
    // set stays empty and any preview families get dropped from the
    // atlas on the next frame.
    app.preview_fonts_wanted.clear();

    ui.columns(2, |columns| {
        columns[0].set_max_width(210.0);
        columns[0].vertical(|ui| {
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Preferences").strong().size(16.0).color(app.theme.text_primary_color()));
            ui.add_space(12.0);

            let nav_item = |ui: &mut egui::Ui, cat: SettingsCategory, label: &str, current: SettingsCategory, theme: &ThemeConfig| -> bool {
                let is_active = current == cat;

                let (fill, edge, text_color) = if is_active {
                    (
                        theme.accent_color(),
                        crate::modern::darken(theme.accent_color(), 55),
                        theme.on_accent_color(),
                    )
                } else {
                    (
                        theme.bg_card_color(),
                        crate::modern::darken(theme.bg_card_color(), 40),
                        theme.text_primary_color(),
                    )
                };

                crate::modern::Button3D::new(label)
                    .fill(fill)
                    .edge(edge)
                    .text_color(text_color)
                    .min_size(egui::vec2(180.0, 30.0))
                    .show(ui, theme)
                    .clicked()
            };

            if nav_item(ui, SettingsCategory::Appearance, "Themes & Window", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::Appearance;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::Terminal, "Terminal Interaction", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::Terminal;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::ShellEnv, "Shell & Environment", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::ShellEnv;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::Sftp, "SFTP & Transfers", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::Sftp;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::System, "Application & System", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::System;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::Backup, "Backup & Restore", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::Backup;
            }
            ui.add_space(4.0);
            if nav_item(ui, SettingsCategory::Security, "Security & Lock", app.settings_category, &app.theme) {
                app.settings_category = SettingsCategory::Security;
            }

            ui.add_space(20.0);
            ui.separator();
            ui.add_space(8.0);
            if crate::modern::button(ui, &app.theme, "Restore Defaults").clicked() {
                let mut defaults = crate::settings::AppSettings::default();
                // Never wipe app lock credentials via Restore Defaults.
                defaults.app_lock_salt_b64 = app.settings.app_lock_salt_b64.clone();
                defaults.app_lock_hash_b64 = app.settings.app_lock_hash_b64.clone();
                defaults.app_lock_mode = app.settings.app_lock_mode;
                defaults.app_lock_timeout_minutes = app.settings.app_lock_timeout_minutes;
                defaults.lock_clear_control_sockets = app.settings.lock_clear_control_sockets;
                defaults.app_locked_persisted = app.settings.app_locked_persisted;
                defaults.app_last_unlocked_boot_id = app.settings.app_last_unlocked_boot_id.clone();
                app.settings = defaults;
                app.settings.save();
                app.theme = ThemeConfig::default();
                Database::save_active_theme(&app.theme);
                ctx.set_zoom_factor(1.0);
                app.set_toast("Defaults Restored (security settings preserved)");
            }
        });

        columns[1].vertical(|ui| {
            ui.add_space(10.0);
            let mut changed = false;

            app.theme.card_frame().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    match app.settings_category {
                        SettingsCategory::Appearance => {
                            ui.label(egui::RichText::new("Themes & Window Appearance").strong().size(16.0).color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Choose from built-in themes, customize colors, transparency, and window decorations.").small().color(app.theme.text_muted_color()));
                            ui.add_space(12.0);

                            if setting_row_toggle(
                                ui,
                                "Use OS Native Title Bar",
                                "Use system window decorations. Toggle off to use the sleek custom integrated AZTerm titlebar.",
                                &mut app.settings.use_system_titlebar,
                                &app.theme,
                            ) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(app.settings.use_system_titlebar));
                                changed = true;
                            }

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Window Zoom Level").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("Current scale (Ctrl +, Ctrl -, Ctrl 0 to reset).").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::modern::button_small(ui, &app.theme, "Reset (100%)").clicked() {
                                        app.settings.zoom_factor = 1.0;
                                        ctx.set_zoom_factor(1.0);
                                        changed = true;
                                    }
                                    ui.label(format!("{}%", (app.settings.zoom_factor * 100.0).round() as u32));
                                });
                            });
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Window Background Opacity").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("Set terminal transparency (0% = fully transparent, 100% = opaque). Live preview as you drag.").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let pct = (app.theme.opacity * 100.0).round() as u32;
                                    ui.label(format!("{}%", pct));
                                    if ui.add(egui::Slider::new(&mut app.theme.opacity, 0.0..=1.0).show_value(false)).changed() {
                                        Database::save_active_theme(&app.theme);
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);

                            // ---------- Fonts ----------
                            ui.label(
                                egui::RichText::new("Fonts")
                                    .strong()
                                    .size(14.0)
                                    .color(app.theme.accent_color()),
                            );
                            ui.label(
                                egui::RichText::new("Pick a typeface for the app UI (buttons, labels, nav) and a separate one for terminal sessions. Changes apply live.")
                                    .small()
                                    .color(app.theme.text_muted_color()),
                            );
                            ui.add_space(10.0);

                            // Lazy-load the font list on first render.
                            if app.cached_fonts.is_none() {
                                app.cached_fonts = Some(crate::fonts::list_system_fonts());
                            }
                            let font_list: Vec<crate::fonts::FontEntry> =
                                app.cached_fonts.clone().unwrap_or_default();

                            // (Preview-atlas repaint scheduling lives
                            // in AppState::update, right after the
                            // CentralPanel render — that way it also
                            // fires on the first frame the popup is
                            // open, before this function has had a
                            // chance to populate preview_fonts_wanted.)

                            // ===== UI Font =====
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("UI Font:")
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );

                                let current_label = if app.settings.ui_font_path.is_empty() {
                                    "Default (egui)".to_string()
                                } else {
                                    font_list
                                        .iter()
                                        .find(|f| f.path.to_string_lossy() == app.settings.ui_font_path)
                                        .map(|f| f.family.clone())
                                        .unwrap_or_else(|| "(missing font)".to_string())
                                };

                                egui::ComboBox::from_id_source("ui_font_combo")
                                    .width(260.0)
                                    .selected_text(current_label)
                                    .show_ui(ui, |ui| {
                                        // Fixed-width popup so items
                                        // with wider glyphs don't
                                        // resize it mid-interaction.
                                        ui.set_min_width(260.0);
                                        ui.set_max_width(260.0);

                                        // Which preview indices are
                                        // wanted this frame (only the
                                        // items inside the scroll
                                        // viewport, plus a small
                                        // buffer). Populated as we
                                        // iterate, then written to
                                        // app.preview_fonts_wanted.
                                        let mut wanted: Vec<(usize, std::path::PathBuf)> =
                                            Vec::new();

                                        // Row height estimate for the
                                        // pre-load buffer.
                                        let row_h =
                                            ui.spacing().interact_size.y.max(14.0);
                                        // Vertical buffer in pixels —
                                        // one row above and one below
                                        // the visible window, so a
                                        // single scroll notch doesn't
                                        // flash plain text on the
                                        // newly-revealed rows.
                                        let buffer = row_h;

                                        // Default (egui) row.
                                        if ui
                                            .selectable_label(
                                                app.settings.ui_font_path.is_empty(),
                                                "Default (egui)",
                                            )
                                            .clicked()
                                        {
                                            app.settings.ui_font_path = String::new();
                                            app.settings.save();
                                        }

                                        for (idx, font) in font_list.iter().enumerate() {
                                            // Is this row's allocated
                                            // space inside (or within
                                            // buffer of) the scroll
                                            // viewport?
                                            let row_rect = egui::Rect::from_min_size(
                                                ui.cursor().min,
                                                egui::vec2(
                                                    ui.available_width(),
                                                    row_h,
                                                ),
                                            );
                                            let visible = ui.is_rect_visible(
                                                row_rect.expand2(egui::vec2(0.0, buffer)),
                                            );
                                            if visible {
                                                wanted.push((idx, font.path.clone()));
                                            }

                                            let path_str =
                                                font.path.to_string_lossy().to_string();
                                            let is_selected =
                                                app.settings.ui_font_path == path_str;

                                            // Render this item in its own
                                            // typeface if the atlas
                                            // already has the family.
                                            // (On the very first frame
                                            // after the popup opens the
                                            // preview may not be loaded
                                            // yet — the next frame has
                                            // it. Imperceptible.)
                                            let already_loaded = app
                                                .preview_fonts_loaded
                                                .iter()
                                                .any(|(i, _)| *i == idx);
                                            let label = if already_loaded {
                                                let family =
                                                    crate::fonts::preview_family_name(idx);
                                                egui::RichText::new(&font.family)
                                                    .font(egui::FontId::new(
                                                        14.0,
                                                        egui::FontFamily::Name(
                                                            family.into(),
                                                        ),
                                                    ))
                                            } else {
                                                egui::RichText::new(&font.family)
                                            };

                                            if ui
                                                .selectable_label(is_selected, label)
                                                .clicked()
                                            {
                                                app.settings.ui_font_path = path_str;
                                                app.settings.save();
                                            }
                                        }

                                        app.preview_fonts_wanted = wanted;
                                    });

                                if ui.button("↻").on_hover_text("Rescan installed fonts").clicked() {
                                    app.cached_fonts = None;
                                    // Font indices are positional — a
                                    // rescan can reorder the list, so
                                    // every cached preview mapping is
                                    // now stale. Drop them all so the
                                    // next frame's apply_to_egui
                                    // rebuilds from scratch.
                                    app.preview_fonts_loaded.clear();
                                    app.preview_fonts_in_flight = None;
                                }
                                if ui.button("Use Default").clicked() {
                                    app.settings.ui_font_path = String::new();
                                    app.settings.save();
                                }
                            });

                            ui.add_space(6.0);

                            // Terminal font is no longer user-selectable.
                            // Arbitrary monospace fonts broke cell
                            // alignment, cursor math, and copy/paste
                            // geometry because different fonts round
                            // glyph advances differently. It is now
                            // fixed to the built-in fallback chain (see
                            // src/fonts.rs). Font size is still tunable
                            // below.

                            // ===== Terminal Font Size =====
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Terminal Font Size:")
                                        .strong()
                                        .color(app.theme.text_primary_color()),
                                );
                                let sz = ui.add(
                                    egui::Slider::new(&mut app.settings.terminal_font_size, 6.0..=32.0)
                                        .suffix(" pt"),
                                );
                                if sz.changed() {
                                    app.settings.save();
                                }
                            });

                            ui.add_space(10.0);

                            // ===== Preview =====
                            ui.label(
                                egui::RichText::new("Terminal preview:")
                                    .small()
                                    .color(app.theme.text_muted_color()),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "The quick brown fox jumps over the lazy dog 0123456789",
                                )
                                .monospace()
                                .size(app.settings.terminal_font_size)
                                .color(app.theme.text_primary_color()),
                            );
                            ui.label(
                                egui::RichText::new("$ ls -la ~/.config/azterm/")
                                    .monospace()
                                    .size(app.settings.terminal_font_size)
                                    .color(app.theme.text_muted_color()),
                            );

                            ui.add_space(12.0);
                            ui.separator();
                            ui.add_space(12.0);

                            ui.label(egui::RichText::new("Select Theme Preset").strong().color(app.theme.text_primary_color()));
                            ui.add_space(4.0);

                            let builtins = ThemeConfig::builtins();
                            let mut selected_theme_to_apply: Option<ThemeConfig> = None;

                            ui.horizontal_wrapped(|ui| {
                                for preset in &builtins {
                                    let is_active = app.theme.id == preset.id;
                                    let (fill, edge, txt) = if is_active {
                                        (app.theme.accent_color(), crate::modern::darken(app.theme.accent_color(), 55), app.theme.on_accent_color())
                                    } else {
                                        (app.theme.bg_card_color(), crate::modern::darken(app.theme.bg_card_color(), 40), app.theme.text_primary_color())
                                    };
                                    let btn = crate::modern::Button3D::new(&preset.name)
                                        .small()
                                        .fill(fill).edge(edge).text_color(txt)
                                        .show(ui, &app.theme);
                                    if btn.clicked() {
                                        let mut new_th = preset.clone();
                                        new_th.opacity = app.theme.opacity;
                                        selected_theme_to_apply = Some(new_th);
                                    }
                                }
                                for custom in &app.custom_themes {
                                    let is_active = app.theme.id == custom.id;
                                    let label = format!("* {}", custom.name);
                                    let (fill, edge, txt) = if is_active {
                                        (app.theme.accent_color(), crate::modern::darken(app.theme.accent_color(), 55), app.theme.on_accent_color())
                                    } else {
                                        (app.theme.bg_card_color(), crate::modern::darken(app.theme.bg_card_color(), 40), app.theme.text_primary_color())
                                    };
                                    let btn = crate::modern::Button3D::new(&label)
                                        .small()
                                        .fill(fill).edge(edge).text_color(txt)
                                        .show(ui, &app.theme);
                                    if btn.clicked() {
                                        let mut new_th = custom.clone();
                                        new_th.opacity = app.theme.opacity;
                                        selected_theme_to_apply = Some(new_th);
                                    }
                                }
                            });

                            if let Some(new_th) = selected_theme_to_apply {
                                app.theme = new_th;
                                Database::save_active_theme(&app.theme);
                                app.set_toast(format!("Theme applied: {}", app.theme.name));
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut app.new_theme_name);
                                if crate::modern::button(ui, &app.theme, "+ Duplicate Current as Custom").clicked() {
                                    let mut custom = app.theme.clone();
                                    custom.id = format!("custom_{}", chrono::Utc::now().timestamp_millis());
                                    custom.name = app.new_theme_name.clone();
                                    custom.is_builtin = false;
                                    app.custom_themes.push(custom.clone());
                                    app.theme = custom;
                                    Database::save_custom_themes(&app.custom_themes);
                                    Database::save_active_theme(&app.theme);
                                    app.set_toast("Custom Theme Created");
                                }

                                if !app.theme.is_builtin {
                                    if crate::modern::button_danger(ui, &app.theme, "Delete This Custom Theme").clicked() {
                                        let delete_id = app.theme.id.clone();
                                        app.custom_themes.retain(|t| t.id != delete_id);
                                        Database::save_custom_themes(&app.custom_themes);
                                        app.theme = ThemeConfig::cyber_cyan();
                                        Database::save_active_theme(&app.theme);
                                        app.set_toast("Custom Theme Deleted");
                                    }
                                }
                            });

                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);

                            ui.label(egui::RichText::new("Theme Colors (Real-Time Customization)").strong().color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Click any color swatch below to open the color picker. Changes take effect instantly.").small().color(app.theme.text_muted_color()));
                            ui.add_space(8.0);

                            let mut color_modified = false;

                            egui::Grid::new("colors_grid").num_columns(4).spacing([18.0, 8.0]).show(ui, |ui| {
                                ui.label("Terminal Background:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.bg_main).changed();

                                ui.label("Panel & Nav Background:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.bg_panel).changed();
                                ui.end_row();

                                ui.label("Card Background:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.bg_card).changed();

                                ui.label("Borders & Dividers:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.border).changed();
                                ui.end_row();

                                ui.label("Primary Accent:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.accent).changed();

                                ui.label("Accent Hover:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.accent_hover).changed();
                                ui.end_row();

                                ui.label("Primary Text:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.text_primary).changed();

                                ui.label("Muted Text:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.text_muted).changed();
                                ui.end_row();

                                ui.label("Success Badge:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.success).changed();

                                ui.label("Danger / Close:");
                                color_modified |= ui.color_edit_button_srgb(&mut app.theme.danger).changed();
                                ui.end_row();

                                // Text rendered on top of accent-colored buttons
                                // and active tabs. [0,0,0] = auto (WCAG-based
                                // pick from the accent color). Click the swatch
                                // to set an explicit override.
                                ui.label("Text on Accent:");
                                let auto_pick = crate::modern::on_accent_text(app.theme.accent_color());
                                let is_auto = app.theme.on_accent == [0, 0, 0];
                                let mut display = if is_auto {
                                    [auto_pick.r(), auto_pick.g(), auto_pick.b()]
                                } else {
                                    app.theme.on_accent
                                };
                                if ui.color_edit_button_srgb(&mut display).changed() {
                                    app.theme.on_accent = display;
                                    color_modified = true;
                                }

                                // Reset-to-auto button (only enabled when
                                // an explicit override is set).
                                if !is_auto {
                                    if ui
                                        .small_button("auto")
                                        .on_hover_text("Reset to auto (based on accent)")
                                        .clicked()
                                    {
                                        app.theme.on_accent = [0, 0, 0];
                                        color_modified = true;
                                    }
                                } else {
                                    ui.label(
                                        egui::RichText::new("(auto)")
                                            .small()
                                            .color(app.theme.text_muted_color()),
                                    );
                                }
                                ui.end_row();
                            });

                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Terminal 16 ANSI Palette").strong().color(app.theme.text_primary_color()));
                            ui.add_space(6.0);

                            egui::Grid::new("ansi_grid").num_columns(8).spacing([10.0, 6.0]).show(ui, |ui| {
                                let labels = ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"];
                                for (i, name) in labels.iter().enumerate() {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(*name).small().color(app.theme.text_muted_color()));
                                        color_modified |= ui.color_edit_button_srgb(&mut app.theme.ansi_colors[i]).changed();
                                    });
                                }
                                ui.end_row();

                                let bright_labels = ["Br-Black", "Br-Red", "Br-Green", "Br-Yellow", "Br-Blue", "Br-Magenta", "Br-Cyan", "Br-White"];
                                for (i, name) in bright_labels.iter().enumerate() {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(*name).small().color(app.theme.text_muted_color()));
                                        color_modified |= ui.color_edit_button_srgb(&mut app.theme.ansi_colors[i + 8]).changed();
                                    });
                                }
                                ui.end_row();
                            });

                            if color_modified {
                                if !app.theme.is_builtin {
                                    if let Some(existing) = app.custom_themes.iter_mut().find(|t| t.id == app.theme.id) {
                                        *existing = app.theme.clone();
                                        Database::save_custom_themes(&app.custom_themes);
                                    }
                                }
                                Database::save_active_theme(&app.theme);
                            }
                        }
                        SettingsCategory::Terminal => {
                            ui.label(egui::RichText::new("Terminal Interaction").strong().size(16.0).color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Configure mouse behavior, clipboard actions, and scrollback depth.").small().color(app.theme.text_muted_color()));
                            ui.add_space(12.0);

                            if setting_row_toggle(
                                ui,
                                "Keep Sessions Running in Background",
                                "Runs shells, SSH, and long-running commands in a background daemon so they survive closing the AZTerm window. Disabling immediately stops the daemon and ends every background session; enabling takes effect on next launch.",
                                &mut app.settings.use_daemon,
                                &app.theme,
                            ) {
                                changed = true;
                                if !app.settings.use_daemon {
                                    let daemon_session_count = app
                                        .sessions
                                        .iter()
                                        .filter(|s| s.is_daemon())
                                        .count();
                                    if daemon_session_count > 0 {
                                        app.show_disable_daemon_modal = true;
                                    } else if app.daemon.is_some() {
                                        // No live sessions, but the daemon
                                        // process is still around. Shut it
                                        // down quietly, no modal needed.
                                        app.disable_daemon(ctx.clone());
                                    }
                                }
                            }
                            changed |= setting_row_toggle(ui, "Cursor Blink", "Animate cursor blinking in the active terminal buffer.", &mut app.settings.cursor_blink, &app.theme);
                            changed |= setting_row_toggle(ui, "Copy Selected Text on Select", "Automatically copy highlighted text to OS clipboard on drag release.", &mut app.settings.copy_on_select, &app.theme);
                            changed |= setting_row_toggle(ui, "Paste on Right Click", "Immediately write clipboard text into the terminal on right click.", &mut app.settings.paste_on_right_click, &app.theme);

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Mouse Wheel Scroll Amount").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("How far each wheel notch scrolls the terminal buffer. Page sizes adapt to window height.").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    egui::ComboBox::from_id_source("wheel_scroll_amount_combo")
                                        .selected_text(app.settings.mouse_wheel_scroll.display_name())
                                        .show_ui(ui, |ui| {
                                            use crate::settings::WheelScrollAmount::*;
                                            let opts = [Lines1, Lines3, Lines5, Lines10, HalfPage, FullPage];
                                            for opt in opts {
                                                if ui.selectable_value(&mut app.settings.mouse_wheel_scroll, opt, opt.display_name()).clicked() {
                                                    changed = true;
                                                }
                                            }
                                        });
                                });
                            });
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Scrollback Buffer Depth").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("Total lines of output history retained per tab (scroll with mouse wheel).").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    egui::ComboBox::from_id_source("scrollback_depth_combo")
                                        .selected_text(format!("{} lines", app.settings.scrollback_lines))
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_value(&mut app.settings.scrollback_lines, 2000, "2,000 lines").clicked() { changed = true; }
                                            if ui.selectable_value(&mut app.settings.scrollback_lines, 5000, "5,000 lines").clicked() { changed = true; }
                                            if ui.selectable_value(&mut app.settings.scrollback_lines, 10000, "10,000 lines").clicked() { changed = true; }
                                            if ui.selectable_value(&mut app.settings.scrollback_lines, 25000, "25,000 lines").clicked() { changed = true; }
                                            if ui.selectable_value(&mut app.settings.scrollback_lines, 50000, "50,000 lines").clicked() { changed = true; }
                                        });
                                });
                            });
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);

                            setting_row_disabled(ui, "Right Click Auto Select Word", "Double click/right click to select full alphanumeric words.", app.settings.right_click_select_word);
                            setting_row_disabled(ui, "Hold Ctrl / Meta to Open Links", "Require modifier key press before launching detected URL hyperlinks.", app.settings.must_hold_ctrl_for_links);
                            setting_row_disabled(ui, "Command Suggestions", "Display autocompletion hints based on history.", app.settings.show_command_suggestions);
                            setting_row_disabled(ui, "Auto Reconnect on Disconnect", "Automatically retry remote SSH sessions when connection drops.", app.settings.auto_reconnect_terminal);
                        }
                        SettingsCategory::ShellEnv => {
                            ui.label(egui::RichText::new("Shell & Environment").strong().size(16.0).color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Set your default command interpreter, session log directories, and keycodes.").small().color(app.theme.text_muted_color()));
                            ui.add_space(12.0);

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Default Shell Path").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("Executable path spawned when opening new local tabs.").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(egui::TextEdit::singleline(&mut app.settings.default_shell).desired_width(180.0)).changed() {
                                        changed = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Shell Presets:").small().color(app.theme.text_muted_color()));
                                if crate::modern::button_small(ui, &app.theme, "bash").clicked() { app.settings.default_shell = "/bin/bash".to_string(); changed = true; }
                                if crate::modern::button_small(ui, &app.theme, "zsh").clicked() { app.settings.default_shell = "/bin/zsh".to_string(); changed = true; }
                                if crate::modern::button_small(ui, &app.theme, "fish").clicked() { app.settings.default_shell = "/bin/fish".to_string(); changed = true; }
                            });
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Backspace Keycode Sequence").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("Control character code sent to PTY upon pressing Backspace.").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    egui::ComboBox::from_id_source("backspace_seq_select")
                                        .selected_text(match app.settings.backspace_sequence {
                                            BackspaceSequence::Delete127 => "^? (Delete 0x7F)",
                                            BackspaceSequence::Backspace8 => "^H (Backspace 0x08)",
                                        })
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_value(&mut app.settings.backspace_sequence, BackspaceSequence::Delete127, "^? (Delete 0x7F)").clicked() { changed = true; }
                                            if ui.selectable_value(&mut app.settings.backspace_sequence, BackspaceSequence::Backspace8, "^H (Backspace 0x08)").clicked() { changed = true; }
                                        });
                                });
                            });
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);

                            setting_row_disabled(ui, "Terminal Log Directory", "Target filesystem folder for saved session transcripts.", false);
                            setting_row_disabled(ui, "Save Terminal Session Logs", "Write all output streams into timestamped log files.", app.settings.save_terminal_log);
                            setting_row_disabled(ui, "Timestamp Log Entries", "Prefix each logged output line with local ISO timestamp.", app.settings.add_timestamp_to_log);
                        }
                        SettingsCategory::Sftp => {
                            ui.label(egui::RichText::new("SFTP & File Transfers").strong().size(16.0).color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Manage remote directory traversal, split paneling, and file syncing.").small().color(app.theme.text_muted_color()));
                            ui.add_space(12.0);

                            changed |= setting_row_toggle(ui, "Split View SFTP Explorer", "Show terminal on the left and directory browser on the right.", &mut app.settings.show_sftp_split_view, &app.theme);
                            changed |= setting_row_toggle(ui, "Synchronize SFTP with Terminal Path", "Automatically follow the current directory of the active shell.", &mut app.settings.sftp_path_sync, &app.theme);

                            setting_row_disabled(ui, "Auto Refresh on Tab Switch", "Query remote directory metadata when navigating between sessions.", app.settings.auto_refresh_sftp);
                            setting_row_disabled(ui, "Show Hidden Dotfiles", "Display files and folders prefixed with a dot by default.", app.settings.show_hidden_sftp);
                            setting_row_disabled(ui, "Disable SFTP Transfer History", "Do not write upload/download records to disk.", app.settings.disable_sftp_history);
                        }
                        SettingsCategory::Backup => {
                            render_backup_category(app, ctx, ui);
                        }
                        SettingsCategory::Security => {
                            render_security_category(app, ui, &mut changed);
                        }
                        SettingsCategory::System => {
                            ui.label(egui::RichText::new("Application & System").strong().size(16.0).color(app.theme.accent_color()));
                            ui.label(egui::RichText::new("Window behavior, multi-instance options, and update checks.").small().color(app.theme.text_muted_color()));
                            ui.add_space(12.0);

                            changed |= setting_row_toggle(ui, "Open Default Tab on Startup", "Spawn a fresh local shell if no previous session was restored.", &mut app.settings.open_default_tab, &app.theme);

                            if setting_row_toggle(ui, "Check for Updates on Startup", "Check for newer releases on GitHub.", &mut app.settings.check_updates, &app.theme) {
                                changed = true;
                                if !app.settings.check_updates {
                                    app.available_update = None;
                                    app.settings.pending_update = None;
                                    app.show_update_modal = false;
                                }
                            }

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Manual Update Check").strong().color(app.theme.text_primary_color()));
                                    let status_text = if app.is_checking_update {
                                        "Checking GitHub releases...".to_string()
                                    } else if let Some(ref tag) = app.available_update {
                                        format!("New version available: {}", tag)
                                    } else {
                                        format!("Current version is v{}", env!("CARGO_PKG_VERSION"))
                                    };
                                    ui.label(egui::RichText::new(status_text).small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::modern::button_accent(ui, &app.theme, "Check for Updates Now").clicked() {
                                        app.trigger_update_check(true, ctx.clone());
                                        app.set_toast("Checking for updates...");
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);

                            setting_row_disabled(ui, "Allow Multi-Instance Execution", "Permit launching multiple independent AZTerm window processes.", app.settings.allow_multi_instance);
                            setting_row_disabled(ui, "Confirm Before Window Exit", "Ask for confirmation before terminating running session processes.", app.settings.confirm_before_exit);
                            setting_row_disabled(ui, "Mask Host IP Address", "Hide server IPs from status bars and session titles.", app.settings.hide_ip);
                            setting_row_disabled(ui, "Disable Connection History", "Do not cache recent SSH session targets in SQLite.", app.settings.disable_connection_history);
                            changed |= setting_row_toggle(
                                ui,
                                "Debug Logging Mode",
                                "Write timestamped traces of PTY, SSH, SFTP and layout operations to a log file. Leave on if you are chasing a freeze or crash.",
                                &mut app.settings.debug_mode,
                                &app.theme,
                            );

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new("Debug Log Path").strong().color(app.theme.text_primary_color()));
                                    ui.label(egui::RichText::new("File is appended to on each run; rotates to .old at 20 MB.").small().color(app.theme.text_muted_color()));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(egui::TextEdit::singleline(&mut app.settings.debug_log_path).desired_width(280.0)).changed() {
                                        changed = true;
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);
                        }
                    }
                });
            });

            if changed {
                app.settings.save();
            }
        });
    });
}


/// Backup & Restore panel, shown under Settings → Backup.
///
/// All actual work happens in the `backup` module on a worker thread;
/// this function only builds the UI and posts results back through
/// `app.backup_rx`, which AppState::update drains every frame.
fn render_backup_category(app: &mut AppState, ctx: &egui::Context, ui: &mut egui::Ui) {
    use crate::backup;

    ui.label(
        egui::RichText::new("Backup & Restore")
            .strong()
            .size(16.0)
            .color(app.theme.accent_color()),
    );
    ui.label(
        egui::RichText::new(
            "Package azterm.db and (optionally) your keypairs into a single \
             AES-256 encrypted archive, and sync it to Google Drive via rclone.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );
    ui.add_space(12.0);

    let gpg_ok    = backup::gpg_available();
    let rclone_ok = backup::rclone_available();
    let remote    = backup::has_gdrive_remote();
    let remote_ok = remote.is_some();

    // ---- Tool availability ------------------------------------------------
    ui.label(
        egui::RichText::new("Tool Availability")
            .strong()
            .color(app.theme.text_primary_color()),
    );
    ui.label(
        egui::RichText::new(
            "AZTerm shells out to gpg for encryption and rclone for Drive \
             transport — no built-in OAuth setup required.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );
    ui.add_space(6.0);

    let tool_row = |ui: &mut egui::Ui,
                    theme: &ThemeConfig,
                    name: &str,
                    ok: bool,
                    hint: &str| {
        ui.horizontal(|ui| {
            let (mark, col) = if ok {
                ("[OK]", theme.success_color())
            } else {
                ("[MISSING]", theme.danger_color())
            };
            ui.label(egui::RichText::new(mark).small().strong().color(col));
            ui.label(egui::RichText::new(name).strong().color(theme.text_primary_color()));
            if !ok {
                ui.label(
                    egui::RichText::new(hint)
                        .small()
                        .color(theme.text_muted_color()),
                );
            }
        });
    };
    tool_row(ui, &app.theme, "gpg", gpg_ok, "install gnupg");
    tool_row(ui, &app.theme, "rclone", rclone_ok, "install rclone");

    ui.horizontal(|ui| {
        let (mark, col) = if remote_ok {
            ("[OK]", app.theme.success_color())
        } else {
            ("[NOT SET]", app.theme.danger_color())
        };
        ui.label(egui::RichText::new(mark).small().strong().color(col));
        ui.label(
            egui::RichText::new("Google Drive remote")
                .strong()
                .color(app.theme.text_primary_color()),
        );
        if let Some(ref r) = remote {
            ui.label(
                egui::RichText::new(format!("using remote \"{}\"", r))
                    .small()
                    .color(app.theme.text_muted_color()),
            );
        } else {
            ui.label(
                egui::RichText::new(
                    "run: rclone config  →  add a remote named \"gdrive\" of type \"drive\"",
                )
                .small()
                .color(app.theme.text_muted_color()),
            );
        }
    });

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(12.0);

    // ---- Create backup ----------------------------------------------------
    ui.label(
        egui::RichText::new("Create Backup")
            .strong()
            .color(app.theme.accent_color()),
    );
    ui.label(
        egui::RichText::new(
            "Uploads an AES-256 encrypted archive to Google Drive → \
             AZTerm-files/. The password IS the key — there is no recovery \
             if you lose it.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Password:").color(app.theme.text_primary_color()));
        ui.add(
            egui::TextEdit::singleline(&mut app.backup_password)
                .password(true)
                .desired_width(240.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Confirm: ").color(app.theme.text_primary_color()));
        ui.add(
            egui::TextEdit::singleline(&mut app.backup_confirm_password)
                .password(true)
                .desired_width(240.0),
        );
    });
    ui.add_space(4.0);
    ui.checkbox(
        &mut app.backup_include_keys,
        "Include keypairs from ~/.config/azterm/keys/",
    );
    ui.checkbox(
        &mut app.backup_include_scrollback,
        "Include terminal scrollback history",
    );

    ui.add_space(8.0);

    let pw_ok = !app.backup_password.is_empty()
        && app.backup_password == app.backup_confirm_password;
    let busy = app.backup_rx.is_some();
    // ---- Save to file -----------------------------------------------------
    // Local-file backup is independent of Drive: gpg is required, but
    // rclone and a configured remote are not. That way someone who
    // doesn't use Drive at all can still make encrypted backups.
    ui.label(
        egui::RichText::new("Save to file:")
            .small()
            .color(app.theme.text_muted_color()),
    );
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.backup_local_path)
                .hint_text("~/azterm-backups/  or  /full/path/backup.tar.gz.gpg")
                .desired_width(380.0),
        );

        let can_save_file = gpg_ok && pw_ok && !busy;
        let save_btn = crate::modern::Button3D::new("Save Backup to File")
            .small()
            .fill(if can_save_file {
                app.theme.accent_color()
            } else {
                crate::modern::darken(app.theme.bg_card_color(), 10)
            })
            .edge(crate::modern::darken(app.theme.accent_color(), 55))
            .text_color(if can_save_file {
                app.theme.on_accent_color()
            } else {
                app.theme.text_muted_color()
            });

        if save_btn.show(ui, &app.theme).clicked() && can_save_file {
            let pw = app.backup_password.clone();
            let keys = app.backup_include_keys;
            let scroll = app.backup_include_scrollback;
            let path_str = app.backup_local_path.clone();
            app.backup_status = Some(("Creating archive…".into(), false));
            let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
            app.backup_rx = Some(rx);
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                // Expand a leading ~ since Rust doesn't do this for us.
                let expanded = if let Some(stripped) = path_str.strip_prefix("~/") {
                    let home = std::env::var("HOME").unwrap_or_default();
                    format!("{}/{}", home, stripped)
                } else if path_str == "~" {
                    std::env::var("HOME").unwrap_or_else(|_| ".".into())
                } else {
                    path_str.clone()
                };
                let dest = std::path::PathBuf::from(expanded);
                let r = backup::create_backup_to_file(&pw, &dest, keys, scroll);
                let _ = tx.send(match r {
                    Ok(p) => (format!("Saved backup to: {}", p.display()), false),
                    Err(e) => (format!("Save failed: {}", e), true),
                });
                ctx2.request_repaint();
            });
        }
    });

    ui.label(
        egui::RichText::new(
            "Tip: a directory path generates a timestamped file inside it. \
             A full filename writes exactly there. Existing files are never \
             overwritten.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );

    ui.add_space(12.0);
    ui.label(
        egui::RichText::new("…or upload to Google Drive:")
            .small()
            .color(app.theme.text_muted_color()),
    );

    let can_backup = gpg_ok && rclone_ok && remote_ok && pw_ok && !busy;

    ui.horizontal(|ui| {
        let btn = crate::modern::Button3D::new(if busy {
            "Working…"
        } else {
            "Encrypt & Upload Backup"
        })
        .fill(if can_backup {
            app.theme.accent_color()
        } else {
            crate::modern::darken(app.theme.bg_card_color(), 10)
        })
        .edge(crate::modern::darken(app.theme.accent_color(), 55))
        .text_color(if can_backup {
            app.theme.on_accent_color()
        } else {
            app.theme.text_muted_color()
        });
        if btn.show(ui, &app.theme).clicked() && can_backup {
            let pw = app.backup_password.clone();
            let keys = app.backup_include_keys;
            let scroll = app.backup_include_scrollback;
            app.backup_status = Some(("Creating archive…".into(), false));
            let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
            app.backup_rx = Some(rx);
            let ctx2 = ctx.clone();
            std::thread::spawn(move || {
                let r = backup::create_and_upload_backup(&pw, keys, scroll);
                let _ = tx.send(match r {
                    Ok(path) => (format!("Backup complete: {}", path), false),
                    Err(e)   => (format!("Backup failed: {}", e), true),
                });
                ctx2.request_repaint();
            });
        }
        if !pw_ok && !app.backup_password.is_empty() {
            ui.label(
                egui::RichText::new("passwords must match")
                    .small()
                    .color(app.theme.danger_color()),
            );
        }
    });

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(14.0);

    // ---- Restore ----------------------------------------------------------
    ui.label(
        egui::RichText::new("Restore")
            .strong()
            .color(app.theme.accent_color()),
    );
    ui.label(
        egui::RichText::new(
            "Restoring replaces azterm.db and (if present) the key store. \
             Restart AZTerm afterwards — the running process does not reload \
             in-memory state.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if crate::modern::toolbar_button(ui, &app.theme, "Refresh Drive list").clicked()
            && rclone_ok
            && remote_ok
        {
            app.backup_remote_list = backup::list_gdrive_backups();
        }
    });
    ui.add_space(4.0);

    if app.backup_remote_list.is_empty() {
        ui.label(
            egui::RichText::new("(no remote backups listed — click Refresh)")
                .small()
                .color(app.theme.text_muted_color()),
        );
    } else {
        let mut chosen: Option<String> = None;
        for name in &app.backup_remote_list {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(name)
                        .monospace()
                        .small()
                        .color(app.theme.text_primary_color()),
                );
                if crate::modern::accent_button_small(ui, &app.theme, "Restore").clicked() {
                    chosen = Some(name.clone());
                }
            });
        }
        if let Some(remote_name) = chosen {
            if app.backup_password.is_empty() {
                app.backup_status =
                    Some(("Enter the backup password above first".into(), true));
            } else {
                let pw = app.backup_password.clone();
                let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
                app.backup_rx = Some(rx);
                app.backup_status =
                    Some((format!("Downloading {}…", remote_name), false));
                let ctx2 = ctx.clone();
                std::thread::spawn(move || {
                    let r = backup::restore_from_gdrive(&remote_name, &pw);
                    let _ = tx.send(match r {
                        Ok(())  => ("Restore complete — restart AZTerm now".into(), false),
                        Err(e)  => (format!("Restore failed: {}", e), true),
                    });
                    ctx2.request_repaint();
                });
            }
        }
    }

    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("…or restore from a local .gpg file:")
            .small()
            .color(app.theme.text_muted_color()),
    );
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.backup_restore_local_path)
                .hint_text("/path/to/backup.tar.gz.gpg")
                .desired_width(340.0),
        );
        if crate::modern::toolbar_button(ui, &app.theme, "Restore from file").clicked() {
            if app.backup_password.is_empty() {
                app.backup_status =
                    Some(("Enter the backup password above first".into(), true));
            } else {
                let pw = app.backup_password.clone();
                let path = std::path::PathBuf::from(app.backup_restore_local_path.trim());
                let (tx, rx) = std::sync::mpsc::channel::<(String, bool)>();
                app.backup_rx = Some(rx);
                app.backup_status = Some(("Restoring…".into(), false));
                let ctx2 = ctx.clone();
                std::thread::spawn(move || {
                    let r = backup::restore_from_local(&path, &pw);
                    let _ = tx.send(match r {
                        Ok(())  => ("Restore complete — restart AZTerm now".into(), false),
                        Err(e)  => (format!("Restore failed: {}", e), true),
                    });
                    ctx2.request_repaint();
                });
            }
        }
    });

    if let Some((ref msg, is_err)) = app.backup_status {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(msg).small().color(if is_err {
                app.theme.danger_color()
            } else {
                app.theme.success_color()
            }),
        );
    }
}
fn format_timeout_label(minutes: u32) -> String {
    if minutes == 0 {
        "Off (Never auto-lock)".to_string()
    } else if minutes < 60 {
        format!("{} minutes", minutes)
    } else {
        let hrs = minutes / 60;
        let mins = minutes % 60;
        if mins == 0 {
            format!("{} hour{}", hrs, if hrs == 1 { "" } else { "s" })
        } else {
            format!("{}h {}m", hrs, mins)
        }
    }
}

fn render_security_category(app: &mut AppState, ui: &mut egui::Ui, changed: &mut bool) {
    use crate::settings::AppLockMode;

    ui.label(
        egui::RichText::new("Security & App Lock")
            .strong()
            .size(16.0)
            .color(app.theme.accent_color()),
    );
    ui.label(
        egui::RichText::new(
            "Protect AZTerm, active background sessions, SSH profiles, and SFTP behind a local password.",
        )
        .small()
        .color(app.theme.text_muted_color()),
    );
    ui.add_space(12.0);

    let has_pw = app.settings.has_app_password();
    ui.horizontal(|ui| {
        let (badge_txt, badge_col) = if has_pw {
            ("App Lock: Enabled", app.theme.success_color())
        } else {
            ("App Lock: Disabled", app.theme.text_muted_color())
        };
        ui.label(egui::RichText::new(badge_txt).strong().color(badge_col));

        if has_pw {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::modern::button_accent(ui, &app.theme, "Lock Now").clicked() {
                    app.lock_app(crate::LockReason::Manual);
                }
            });
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(10.0);

    // ---- Password setup / change / remove ----
    ui.label(
        egui::RichText::new(if has_pw {
            "Change or Remove App Password"
        } else {
            "Set App Password"
        })
        .strong()
        .color(app.theme.text_primary_color()),
    );
    ui.add_space(6.0);

    egui::Grid::new("sec_pw_grid")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            if has_pw {
                ui.label("Current Password:");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.sec_current_pw)
                            .password(!app.sec_show_pw)
                            .desired_width(240.0),
                    );
                    ui.checkbox(&mut app.sec_show_pw, "Show");
                });
                ui.end_row();
            }

            ui.label("New Password:");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.sec_new_pw)
                        .password(!app.sec_show_pw)
                        .desired_width(240.0)
                        .hint_text("Minimum 6 characters"),
                );
                if !has_pw {
                    ui.checkbox(&mut app.sec_show_pw, "Show");
                }
            });
            ui.end_row();

            ui.label("Confirm Password:");
            ui.add(
                egui::TextEdit::singleline(&mut app.sec_confirm_pw)
                    .password(!app.sec_show_pw)
                    .desired_width(240.0),
            );
            ui.end_row();
        });

    let pw_match = !app.sec_new_pw.is_empty() && app.sec_new_pw == app.sec_confirm_pw;
    let pw_len_ok = app.sec_new_pw.chars().count() >= 6;
    if !app.sec_new_pw.is_empty() || !app.sec_confirm_pw.is_empty() {
        if !pw_len_ok {
            ui.label(
                egui::RichText::new("Password must be at least 6 characters.")
                    .small()
                    .color(app.theme.danger_color()),
            );
        } else if !pw_match {
            ui.label(
                egui::RichText::new("Passwords do not match.")
                    .small()
                    .color(app.theme.danger_color()),
            );
        } else {
            ui.label(
                egui::RichText::new("Passwords match.")
                    .small()
                    .color(app.theme.success_color()),
            );
        }
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let can_set = pw_match
            && pw_len_ok
            && (!has_pw || !app.sec_current_pw.is_empty());
        let btn_label = if has_pw {
            "Update Password"
        } else {
            "Enable App Lock"
        };

        let set_btn = if can_set {
            crate::modern::Button3D::new(btn_label)
                .fill(app.theme.accent_color())
                .edge(crate::modern::darken(app.theme.accent_color(), 55))
                .text_color(app.theme.on_accent_color())
        } else {
            crate::modern::Button3D::new(btn_label)
                .fill(app.theme.bg_card_color())
                .border(crate::modern::with_alpha(app.theme.border_color(), 140))
                .text_color(app.theme.text_muted_color())
        };
        if set_btn.show(ui, &app.theme).clicked() && can_set {
            if has_pw
                && crate::security::verify_password(
                    &app.sec_current_pw,
                    &app.settings.app_lock_salt_b64,
                    &app.settings.app_lock_hash_b64,
                )
                .is_none()
            {
                app.sec_status = Some(("Current password is incorrect.".into(), true));
            } else {
                let (salt, verifier, daemon_key) =
                    crate::security::create_password_credentials(&app.sec_new_pw);
                app.settings.app_lock_salt_b64 = salt;
                app.settings.app_lock_hash_b64 = verifier;
                app.settings.app_locked_persisted = false;
                app.settings.app_last_unlocked_boot_id = crate::security::current_boot_id();
                app.settings.save();

                app.unlocked_daemon_key = Some(daemon_key);
                if app.settings.app_lock_mode == AppLockMode::RebootOnly {
                    crate::security::write_runtime_daemon_key(&daemon_key);
                } else {
                    crate::security::clear_runtime_daemon_key();
                }

                if let Some(ref daemon) = app.daemon {
                    let _ = daemon.set_auth_key(Some(&daemon_key));
                }

                app.sec_current_pw.clear();
                app.sec_new_pw.clear();
                app.sec_confirm_pw.clear();
                app.sec_show_pw = false;
                app.last_activity = std::time::Instant::now();
                app.sec_status = Some((
                    "App password saved and background daemon secured.".into(),
                    false,
                ));
                app.set_toast("App Lock enabled");
            }
        }

        if has_pw {
            let can_remove = !app.sec_current_pw.is_empty();
            let rm_btn = if can_remove {
                crate::modern::Button3D::new("Disable App Lock")
                    .fill(app.theme.danger_color())
                    .edge(crate::modern::darken(app.theme.danger_color(), 65))
                    .text_color(egui::Color32::WHITE)
            } else {
                crate::modern::Button3D::new("Disable App Lock")
                    .fill(app.theme.bg_card_color())
                    .border(crate::modern::with_alpha(app.theme.danger_color(), 120))
                    .text_color(crate::modern::mix_color(
                        app.theme.text_muted_color(),
                        app.theme.danger_color(),
                        0.45,
                    ))
            };
            if rm_btn.show(ui, &app.theme).clicked() && can_remove {
                if crate::security::verify_password(
                    &app.sec_current_pw,
                    &app.settings.app_lock_salt_b64,
                    &app.settings.app_lock_hash_b64,
                )
                .is_none()
                {
                    app.sec_status = Some(("Current password is incorrect.".into(), true));
                } else {
                    app.settings.app_lock_salt_b64.clear();
                    app.settings.app_lock_hash_b64.clear();
                    app.settings.app_locked_persisted = false;
                    app.settings.save();

                    app.unlocked_daemon_key = None;
                    crate::security::clear_runtime_daemon_key();
                    if let Some(ref daemon) = app.daemon {
                        let _ = daemon.set_auth_key(None);
                    }

                    app.sec_current_pw.clear();
                    app.sec_new_pw.clear();
                    app.sec_confirm_pw.clear();
                    app.sec_show_pw = false;
                    app.sec_status = Some(("App Lock disabled.".into(), false));
                    app.set_toast("App Lock disabled");
                }
            }
        }
    });

    if let Some((ref msg, is_err)) = app.sec_status {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(msg).small().color(if is_err {
                app.theme.danger_color()
            } else {
                app.theme.success_color()
            }),
        );
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);

    // ---- Launch Lock Mode ----
    ui.label(
        egui::RichText::new("Startup Lock Behavior")
            .strong()
            .color(app.theme.text_primary_color()),
    );
    ui.add_space(4.0);

    if ui
        .radio_value(
            &mut app.settings.app_lock_mode,
            AppLockMode::EveryOpen,
            "Ask every time AZTerm opens (Most secure — daemon key stays strictly in RAM)",
        )
        .changed()
    {
        crate::security::clear_runtime_daemon_key();
        *changed = true;
    }

    if ui
        .radio_value(
            &mut app.settings.app_lock_mode,
            AppLockMode::RebootOnly,
            "Only on fresh startup / reboot (Keeps an unlock token in RAM tmpfs until reboot or Lock Now)",
        )
        .changed()
    {
        if let Some(ref dk) = app.unlocked_daemon_key {
            crate::security::write_runtime_daemon_key(dk);
        }
        *changed = true;
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);

    // ---- Inactivity Timeout Slider (0 = Off, 10m .. 8h) ----
    ui.label(
        egui::RichText::new("Inactivity Auto-Lock Timeout")
            .strong()
            .color(app.theme.text_primary_color()),
    );
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Automatically locks AZTerm after inactivity (0 = Off, or 10 minutes up to 8 hours).",
            )
            .small()
            .color(app.theme.text_muted_color()),
        )
        .wrap(),
    );
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = 260.0;
        let mut slider_val = app.settings.app_lock_timeout_minutes;
        let resp = ui.add(
            egui::Slider::new(&mut slider_val, 0..=480)
                .step_by(10.0)
                .show_value(false),
        );
        if resp.changed() {
            app.settings.app_lock_timeout_minutes = ((slider_val + 5) / 10) * 10;
            app.last_activity = std::time::Instant::now();
            *changed = true;
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(format_timeout_label(app.settings.app_lock_timeout_minutes))
                .strong()
                .color(app.theme.accent_color()),
        );
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Presets:")
                .small()
                .color(app.theme.text_muted_color()),
        );
        for (label, mins) in [
            ("Off", 0u32),
            ("10m", 10),
            ("30m", 30),
            ("1h", 60),
            ("4h", 240),
            ("8h", 480),
        ] {
            if crate::modern::button_small(ui, &app.theme, label).clicked() {
                app.settings.app_lock_timeout_minutes = mins;
                app.last_activity = std::time::Instant::now();
                *changed = true;
            }
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);

    *changed |= setting_row_toggle(
        ui,
        "Close Cached SSH Multiplex Sockets on Lock",
        "Closes idle ControlMaster sockets in ~/.config/azterm/sockets/ when AZTerm locks so cached SSH connections cannot be reused outside AZTerm.",
        &mut app.settings.lock_clear_control_sockets,
        &app.theme,
    );
}