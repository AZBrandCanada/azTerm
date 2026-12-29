// src/settings.rs
use crate::db::Database;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackspaceSequence {
    Delete127, // ^? (0x7F)
    Backspace8, // ^H (0x08)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLockMode {
    EveryOpen,
    RebootOnly,
}

impl Default for AppLockMode {
    fn default() -> Self {
        Self::EveryOpen
    }
}

fn default_scrollback_lines() -> usize {
    10000
}

fn default_zoom_factor() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WheelScrollAmount {
    Lines1,
    Lines3,
    Lines5,
    Lines10,
    HalfPage,
    FullPage,
}

impl WheelScrollAmount {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Lines1 => "1 line per notch",
            Self::Lines3 => "3 lines per notch (default)",
            Self::Lines5 => "5 lines per notch",
            Self::Lines10 => "10 lines per notch",
            Self::HalfPage => "Half page per notch",
            Self::FullPage => "Full page per notch",
        }
    }

    /// Convert to concrete line count given the current terminal height.
    pub fn lines(&self, rows: u16) -> usize {
        let r = rows.max(1) as usize;
        match self {
            Self::Lines1 => 1,
            Self::Lines3 => 3,
            Self::Lines5 => 5,
            Self::Lines10 => 10,
            Self::HalfPage => (r / 2).max(1),
            Self::FullPage => r.saturating_sub(1).max(1),
        }
    }
}

impl Default for WheelScrollAmount {
    fn default() -> Self {
        Self::Lines3
    }
}

fn default_wheel_scroll() -> WheelScrollAmount {
    WheelScrollAmount::Lines3
}

fn default_debug_log_path() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    format!("{}/.config/azterm/debug.log", home)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_shell: String,
    pub auto_refresh_sftp: bool,
    pub show_hidden_sftp: bool,
    pub support_screen_reader: bool,
    pub open_default_tab: bool,
    pub disable_connection_history: bool,
    pub disable_sftp_history: bool,
    pub check_updates: bool,
    pub last_update_check_date: String,
    pub use_system_titlebar: bool,
    pub confirm_before_exit: bool,
    pub hide_ip: bool,
    pub allow_multi_instance: bool,
    pub disable_developer_tools: bool,
    pub debug_mode: bool,

    pub terminal_log_path: String,
    pub save_terminal_log: bool,
    pub add_timestamp_to_log: bool,
    pub cursor_blink: bool,
    pub right_click_select_word: bool,
    pub paste_on_right_click: bool,
    pub copy_on_select: bool,
    pub must_hold_ctrl_for_links: bool,
    pub sftp_path_sync: bool,
    pub show_sftp_split_view: bool,
    pub show_command_suggestions: bool,
    pub auto_reconnect_terminal: bool,
    pub backspace_sequence: BackspaceSequence,

    #[serde(default = "default_scrollback_lines")]
    pub scrollback_lines: usize,

    #[serde(default = "default_zoom_factor")]
    pub zoom_factor: f32,

    #[serde(default = "default_debug_log_path")]
    pub debug_log_path: String,

    #[serde(default = "default_wheel_scroll")]
    pub mouse_wheel_scroll: WheelScrollAmount,

    #[serde(default)]
    pub pending_update: Option<String>,

    /// Absolute path to the font file used for the whole UI
    /// (buttons, labels, nav, settings — everything except terminal
    /// cells). Empty string = use egui's built-in proportional font.
    #[serde(default)]
    pub ui_font_path: String,

    /// Absolute path to the font file used for terminal sessions.
    /// Empty string = use AZTerm's built-in fallback list.
    #[serde(default)]
    pub terminal_font_path: String,

    /// Point size for terminal text.
    #[serde(default = "default_terminal_font_size")]
    pub terminal_font_size: f32,

    /// When true, PTYs are owned by a background azterm-daemon process
    /// so shells and SSH connections survive window closes. When false,
    /// sessions live entirely in the GUI process (the pre-daemon
    /// behavior). Turning this OFF at runtime stops the daemon and
    /// kills every daemon-backed session; turning it ON takes effect
    /// on the next launch.
    #[serde(default = "default_true")]
    pub use_daemon: bool,

    #[serde(default)]
    pub app_lock_salt_b64: String,
    #[serde(default)]
    pub app_lock_hash_b64: String,
    #[serde(default)]
    pub app_lock_mode: AppLockMode,
    #[serde(default)]
    pub app_lock_timeout_minutes: u32,
    #[serde(default = "default_true")]
    pub lock_clear_control_sockets: bool,
    #[serde(default)]
    pub app_locked_persisted: bool,
    #[serde(default)]
    pub app_last_unlocked_boot_id: String,
}

fn default_true() -> bool {
    true
}

fn default_terminal_font_size() -> f32 {
    13.5
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let default_shell = if cfg!(windows) {
            "powershell.exe".to_string()
        } else {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
        };

        Self {
            default_shell,
            auto_refresh_sftp: false,
            show_hidden_sftp: true,
            support_screen_reader: false,
            open_default_tab: true,
            disable_connection_history: false,
            disable_sftp_history: false,
            check_updates: true,
            last_update_check_date: String::new(),
            use_system_titlebar: false,
            confirm_before_exit: false,
            hide_ip: false,
            allow_multi_instance: true,
            disable_developer_tools: false,
            debug_mode: false,

            terminal_log_path: format!("{}/.config/azterm/session_logs", home),
            save_terminal_log: false,
            add_timestamp_to_log: false,
            cursor_blink: true,
            right_click_select_word: false,
            paste_on_right_click: true,
            copy_on_select: true,
            must_hold_ctrl_for_links: false,
            sftp_path_sync: true,
            show_sftp_split_view: false,
            show_command_suggestions: true,
            auto_reconnect_terminal: false,
            backspace_sequence: BackspaceSequence::Delete127,
            scrollback_lines: 10000,
            zoom_factor: 1.0,
            debug_log_path: default_debug_log_path(),
            mouse_wheel_scroll: WheelScrollAmount::Lines3,
            pending_update: None,
            ui_font_path: String::new(),
            terminal_font_path: String::new(),
            terminal_font_size: 13.5,
            use_daemon: true,
            app_lock_salt_b64: String::new(),
            app_lock_hash_b64: String::new(),
            app_lock_mode: AppLockMode::EveryOpen,
            app_lock_timeout_minutes: 0,
            lock_clear_control_sockets: true,
            app_locked_persisted: false,
            app_last_unlocked_boot_id: String::new(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let mut s = Database::load_settings().unwrap_or_default();

        // Migration: terminal_font_path is no longer user-configurable.
        // User-selectable monospace fonts broke cell alignment, cursor
        // math, and copy/paste geometry — different fonts round glyph
        // advances differently, so the grid the mouse maps against no
        // longer matched the glyphs on screen. Clear any legacy value
        // and persist it, so a user who picked a font on an older
        // build can't load a broken terminal after updating.
        if !s.terminal_font_path.is_empty() {
            s.terminal_font_path.clear();
            s.save();
        }

        s
    }

    pub fn save(&self) {
        Database::save_settings(self);
    }

    pub fn has_app_password(&self) -> bool {
        !self.app_lock_salt_b64.is_empty() && !self.app_lock_hash_b64.is_empty()
    }
}
