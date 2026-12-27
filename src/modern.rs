// src/modern.rs
//
// Modern UI primitives: alpha-safe color mixing, smooth hover/press
// animations, crisp vector icons, subtle glows, and sleek flat/pill
// desktop buttons.

use crate::theme::ThemeConfig;
use eframe::egui;

#[inline]
fn unmul(v: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    ((v as u32 * 255 + alpha as u32 / 2) / alpha as u32).min(255) as u8
}

pub fn with_alpha(c: egui::Color32, new_alpha: u8) -> egui::Color32 {
    let a = c.a();
    if a == 0 || new_alpha == 0 {
        return egui::Color32::TRANSPARENT;
    }
    egui::Color32::from_rgba_unmultiplied(unmul(c.r(), a), unmul(c.g(), a), unmul(c.b(), a), new_alpha)
}

pub fn mix_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let aa = a.a();
    let ba = b.a();
    let ar = if aa == 0 { unmul(b.r(), ba) } else { unmul(a.r(), aa) };
    let ag = if aa == 0 { unmul(b.g(), ba) } else { unmul(a.g(), aa) };
    let ab = if aa == 0 { unmul(b.b(), ba) } else { unmul(a.b(), aa) };
    let br = if ba == 0 { ar } else { unmul(b.r(), ba) };
    let bg = if ba == 0 { ag } else { unmul(b.g(), ba) };
    let bb = if ba == 0 { ab } else { unmul(b.b(), ba) };

    let lerp_u8 = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    egui::Color32::from_rgba_unmultiplied(
        lerp_u8(ar, br),
        lerp_u8(ag, bg),
        lerp_u8(ab, bb),
        lerp_u8(aa, ba),
    )
}

pub fn lighten(c: egui::Color32, a: u8) -> egui::Color32 {
    let alpha = c.a();
    if alpha == 0 {
        return c;
    }
    egui::Color32::from_rgba_unmultiplied(
        unmul(c.r(), alpha).saturating_add(a),
        unmul(c.g(), alpha).saturating_add(a),
        unmul(c.b(), alpha).saturating_add(a),
        alpha,
    )
}

pub fn darken(c: egui::Color32, a: u8) -> egui::Color32 {
    let alpha = c.a();
    if alpha == 0 {
        return c;
    }
    egui::Color32::from_rgba_unmultiplied(
        unmul(c.r(), alpha).saturating_sub(a),
        unmul(c.g(), alpha).saturating_sub(a),
        unmul(c.b(), alpha).saturating_sub(a),
        alpha,
    )
}

pub fn is_dark(c: egui::Color32) -> bool {
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    lum < 140.0
}

pub fn on_accent_text(accent: egui::Color32) -> egui::Color32 {
    let dark = egui::Color32::from_rgb(15, 23, 42);
    let light = egui::Color32::WHITE;
    if wcag_contrast(accent, dark) >= wcag_contrast(accent, light) {
        dark
    } else {
        light
    }
}

fn srgb_to_linear(v: u8) -> f32 {
    let s = v as f32 / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(c: egui::Color32) -> f32 {
    0.2126 * srgb_to_linear(c.r())
        + 0.7152 * srgb_to_linear(c.g())
        + 0.0722 * srgb_to_linear(c.b())
}

fn wcag_contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn gradient_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: egui::Color32,
    bottom: egui::Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

/// Subtle modern focus ring (clean soft ambient edge instead of heavy neon halo).
pub fn accent_glow(
    painter: &egui::Painter,
    rect: egui::Rect,
    accent: egui::Color32,
    corner_radius: f32,
    intensity: f32,
    spread: f32,
) {
    let layers = 3;
    let k = intensity.clamp(0.0, 1.5);
    let s = spread.clamp(0.15, 2.0);
    for i in 0..layers {
        let t = i as f32 / layers as f32;
        let grow = (1.0 + i as f32 * 1.5) * s;
        let alpha = ((1.0 - t).powi(2) * 34.0 * k) as u8;
        if alpha == 0 {
            continue;
        }
        painter.rect_stroke(
            rect.expand(grow),
            egui::Rounding::same(corner_radius + grow),
            egui::Stroke::new(
                1.2_f32,
                egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
            ),
        );
    }
}

#[allow(dead_code)]
pub fn soft_shadow(
    painter: &egui::Painter,
    rect: egui::Rect,
    corner_radius: f32,
    offset_y: f32,
    strength: u8,
) {
    let layers = 4;
    for i in (0..layers).rev() {
        let t = i as f32 / layers as f32;
        let grow = 1.0 + i as f32 * 2.0;
        let alpha = ((1.0 - t) * (strength as f32) * 0.22) as u8;
        if alpha == 0 {
            continue;
        }
        painter.rect_filled(
            rect.translate(egui::vec2(0.0, offset_y)).expand(grow),
            egui::Rounding::same(corner_radius + grow * 0.5),
            egui::Color32::from_black_alpha(alpha),
        );
    }
}

// ---------------------------------------------------------------------------
// Crisp vector icon painter (font-independent)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ModernIcon {
    Terminal,
    Server,
    Folder,
    File,
    ArrowUp,
    ArrowLeft,
    ArrowRight,
    Home,
    Refresh,
    Plus,
    Close,
    Maximize,
    Restore,
    Minimize,
    SplitH,
    SplitV,
    Key,
    Trash,
    PanelRight,
}

pub fn paint_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: ModernIcon,
    color: egui::Color32,
) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let stroke = egui::Stroke::new(1.4_f32, color);

    match icon {
        ModernIcon::Terminal => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(s * 2.1, s * 1.7));
            painter.rect_stroke(box_r, egui::Rounding::same(2.5), stroke);
            let p1 = egui::pos2(c.x - s * 0.55, c.y - s * 0.35);
            let p2 = egui::pos2(c.x - s * 0.15, c.y);
            let p3 = egui::pos2(c.x - s * 0.55, c.y + s * 0.35);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x + s * 0.05, c.y + s * 0.32),
                    egui::pos2(c.x + s * 0.6, c.y + s * 0.32),
                ],
                stroke,
            );
        }
        ModernIcon::Server => {
            let top = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y - s * 0.45),
                egui::vec2(s * 2.0, s * 0.7),
            );
            let bot = egui::Rect::from_center_size(
                egui::pos2(c.x, c.y + s * 0.45),
                egui::vec2(s * 2.0, s * 0.7),
            );
            painter.rect_stroke(top, egui::Rounding::same(1.8), stroke);
            painter.rect_stroke(bot, egui::Rounding::same(1.8), stroke);
            painter.circle_filled(egui::pos2(top.left() + 3.2, top.center().y), 1.1, color);
            painter.circle_filled(egui::pos2(bot.left() + 3.2, bot.center().y), 1.1, color);
        }
        ModernIcon::Folder => {
            let body = egui::Rect::from_min_max(
                egui::pos2(c.x - s, c.y - s * 0.45),
                egui::pos2(c.x + s, c.y + s * 0.8),
            );
            let tab = egui::Rect::from_min_max(
                egui::pos2(c.x - s, c.y - s * 0.8),
                egui::pos2(c.x - s * 0.1, c.y - s * 0.4),
            );
            painter.rect_filled(tab, egui::Rounding::same(1.2), with_alpha(color, 180));
            painter.rect_filled(body, egui::Rounding::same(2.0), with_alpha(color, 45));
            painter.rect_stroke(body, egui::Rounding::same(2.0), stroke);
        }
        ModernIcon::File => {
            let box_r = egui::Rect::from_min_max(
                egui::pos2(c.x - s * 0.75, c.y - s * 0.95),
                egui::pos2(c.x + s * 0.75, c.y + s * 0.95),
            );
            painter.rect_stroke(box_r, egui::Rounding::same(1.8), stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.38, c.y - s * 0.2),
                    egui::pos2(c.x + s * 0.38, c.y - s * 0.2),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.38, c.y + s * 0.32),
                    egui::pos2(c.x + s * 0.22, c.y + s * 0.32),
                ],
                stroke,
            );
        }
        ModernIcon::ArrowUp => {
            let top = egui::pos2(c.x, c.y - s * 0.8);
            let bot = egui::pos2(c.x, c.y + s * 0.8);
            painter.line_segment([top, bot], stroke);
            painter.line_segment([top, egui::pos2(c.x - s * 0.55, c.y - s * 0.2)], stroke);
            painter.line_segment([top, egui::pos2(c.x + s * 0.55, c.y - s * 0.2)], stroke);
        }
        ModernIcon::ArrowLeft => {
            let left = egui::pos2(c.x - s * 0.85, c.y);
            let right = egui::pos2(c.x + s * 0.85, c.y);
            painter.line_segment([left, right], stroke);
            painter.line_segment([left, egui::pos2(c.x - s * 0.2, c.y - s * 0.55)], stroke);
            painter.line_segment([left, egui::pos2(c.x - s * 0.2, c.y + s * 0.55)], stroke);
        }
        ModernIcon::ArrowRight => {
            let left = egui::pos2(c.x - s * 0.85, c.y);
            let right = egui::pos2(c.x + s * 0.85, c.y);
            painter.line_segment([left, right], stroke);
            painter.line_segment([right, egui::pos2(c.x + s * 0.2, c.y - s * 0.55)], stroke);
            painter.line_segment([right, egui::pos2(c.x + s * 0.2, c.y + s * 0.55)], stroke);
        }
        ModernIcon::Home => {
            let roof_top = egui::pos2(c.x, c.y - s * 0.85);
            let roof_l = egui::pos2(c.x - s * 0.9, c.y - s * 0.05);
            let roof_r = egui::pos2(c.x + s * 0.9, c.y - s * 0.05);
            painter.line_segment([roof_l, roof_top], stroke);
            painter.line_segment([roof_top, roof_r], stroke);
            let base = egui::Rect::from_min_max(
                egui::pos2(c.x - s * 0.65, c.y - s * 0.1),
                egui::pos2(c.x + s * 0.65, c.y + s * 0.8),
            );
            painter.rect_stroke(base, egui::Rounding::same(1.0), stroke);
        }
        ModernIcon::Refresh => {
            let r = s * 0.78;
            let pts: Vec<egui::Pos2> = (0..10)
                .map(|i| {
                    let ang = -0.3 + (i as f32 / 9.0) * 5.0;
                    egui::pos2(c.x + r * ang.cos(), c.y + r * ang.sin())
                })
                .collect();
            for pair in pts.windows(2) {
                painter.line_segment([pair[0], pair[1]], stroke);
            }
            if let Some(&end) = pts.last() {
                painter.line_segment([end, egui::pos2(end.x - s * 0.45, end.y - s * 0.1)], stroke);
                painter.line_segment([end, egui::pos2(end.x + s * 0.05, end.y - s * 0.45)], stroke);
            }
        }
        ModernIcon::Plus => {
            painter.line_segment([egui::pos2(c.x - s * 0.75, c.y), egui::pos2(c.x + s * 0.75, c.y)], stroke);
            painter.line_segment([egui::pos2(c.x, c.y - s * 0.75), egui::pos2(c.x, c.y + s * 0.75)], stroke);
        }
        ModernIcon::Close => {
            let d = s * 0.68;
            painter.line_segment([egui::pos2(c.x - d, c.y - d), egui::pos2(c.x + d, c.y + d)], stroke);
            painter.line_segment([egui::pos2(c.x + d, c.y - d), egui::pos2(c.x - d, c.y + d)], stroke);
        }
        ModernIcon::Maximize => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(s * 1.45, s * 1.45));
            painter.rect_stroke(box_r, egui::Rounding::same(1.5), stroke);
        }
        ModernIcon::Restore => {
            let back = egui::Rect::from_center_size(
                egui::pos2(c.x + s * 0.2, c.y - s * 0.2),
                egui::vec2(s * 1.15, s * 1.15),
            );
            let front = egui::Rect::from_center_size(
                egui::pos2(c.x - s * 0.2, c.y + s * 0.2),
                egui::vec2(s * 1.15, s * 1.15),
            );
            painter.rect_stroke(back, egui::Rounding::same(1.2), stroke);
            painter.rect_stroke(front, egui::Rounding::same(1.2), stroke);
        }
        ModernIcon::Minimize => {
            painter.line_segment(
                [egui::pos2(c.x - s * 0.75, c.y), egui::pos2(c.x + s * 0.75, c.y)],
                stroke,
            );
        }
        ModernIcon::SplitH => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(s * 1.85, s * 1.55));
            painter.rect_stroke(box_r, egui::Rounding::same(2.0), stroke);
            painter.line_segment(
                [egui::pos2(c.x, box_r.top()), egui::pos2(c.x, box_r.bottom())],
                stroke,
            );
        }
        ModernIcon::SplitV => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(s * 1.85, s * 1.55));
            painter.rect_stroke(box_r, egui::Rounding::same(2.0), stroke);
            painter.line_segment(
                [egui::pos2(box_r.left(), c.y), egui::pos2(box_r.right(), c.y)],
                stroke,
            );
        }
        ModernIcon::Key => {
            let ring = egui::pos2(c.x - s * 0.45, c.y);
            painter.circle_stroke(ring, s * 0.42, stroke);
            painter.line_segment(
                [egui::pos2(c.x - s * 0.03, c.y), egui::pos2(c.x + s * 0.9, c.y)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x + s * 0.55, c.y), egui::pos2(c.x + s * 0.55, c.y + s * 0.42)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x + s * 0.88, c.y), egui::pos2(c.x + s * 0.88, c.y + s * 0.42)],
                stroke,
            );
        }
        ModernIcon::Trash => {
            painter.line_segment(
                [egui::pos2(c.x - s * 0.8, c.y - s * 0.55), egui::pos2(c.x + s * 0.8, c.y - s * 0.55)],
                stroke,
            );
            let bin = egui::Rect::from_min_max(
                egui::pos2(c.x - s * 0.55, c.y - s * 0.55),
                egui::pos2(c.x + s * 0.55, c.y + s * 0.8),
            );
            painter.rect_stroke(bin, egui::Rounding::same(1.5), stroke);
        }
        ModernIcon::PanelRight => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(s * 1.9, s * 1.55));
            painter.rect_stroke(box_r, egui::Rounding::same(2.0), stroke);
            let split_x = box_r.right() - box_r.width() * 0.36;
            painter.line_segment(
                [egui::pos2(split_x, box_r.top()), egui::pos2(split_x, box_r.bottom())],
                stroke,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Sleek Modern Button (keeps Button3D API for drop-in compatibility)
// ---------------------------------------------------------------------------

pub struct Button3D {
    text: String,
    icon: Option<ModernIcon>,
    min_size: egui::Vec2,
    fill: Option<egui::Color32>,
    edge: Option<egui::Color32>,
    fg: Option<egui::Color32>,
    border: Option<egui::Color32>,
    rounding: f32,
    font_size: f32,
    padding: egui::Vec2,
    dot_color: Option<egui::Color32>,
    ghost: bool,
}

impl Button3D {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            icon: None,
            min_size: egui::vec2(0.0, 0.0),
            fill: None,
            edge: None,
            fg: None,
            border: None,
            rounding: 7.0,
            font_size: 13.0,
            padding: egui::vec2(14.0, 7.0),
            dot_color: None,
            ghost: false,
        }
    }

    pub fn small(mut self) -> Self {
        self.rounding = 6.0;
        self.font_size = 12.0;
        self.padding = egui::vec2(10.0, 4.5);
        self
    }

    pub fn compact(mut self) -> Self {
        self.rounding = 5.0;
        self.font_size = 11.0;
        self.padding = egui::vec2(7.0, 3.0);
        self
    }

    pub fn icon(mut self, icon: ModernIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn ghost(mut self) -> Self {
        self.ghost = true;
        self
    }

    pub fn rounding(mut self, r: f32) -> Self {
        self.rounding = r;
        self
    }

    pub fn min_size(mut self, size: egui::Vec2) -> Self {
        self.min_size = size;
        self
    }
    pub fn fill(mut self, c: egui::Color32) -> Self {
        self.fill = Some(c);
        self
    }
    pub fn edge(mut self, c: egui::Color32) -> Self {
        self.edge = Some(c);
        self
    }
    pub fn text_color(mut self, c: egui::Color32) -> Self {
        self.fg = Some(c);
        self
    }
    pub fn border(mut self, c: egui::Color32) -> Self {
        self.border = Some(c);
        self
    }
    pub fn no_lift(self) -> Self {
        self
    }

    pub fn dot_color(mut self, c: egui::Color32) -> Self {
        self.dot_color = Some(c);
        self
    }

    pub fn show(self, ui: &mut egui::Ui, theme: &ThemeConfig) -> egui::Response {
        let font_id = egui::FontId::proportional(self.font_size);
        let light_theme = theme.is_light();

        let base_fill = if self.ghost {
            self.fill.unwrap_or(egui::Color32::TRANSPARENT)
        } else {
            self.fill.unwrap_or_else(|| theme.bg_card_color())
        };

        let text_color = self.fg.unwrap_or_else(|| {
            if self.ghost {
                theme.text_primary_color()
            } else if is_dark(base_fill) {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(15, 23, 42)
            }
        });

        let has_text = !self.text.is_empty();
        let icon_w = if self.icon.is_some() {
            self.font_size + 1.0
        } else {
            0.0
        };
        let icon_gap = if self.icon.is_some() && has_text { 6.0 } else { 0.0 };

        let galley = ui
            .painter()
            .layout_no_wrap(self.text.clone(), font_id, text_color);
        let text_size = galley.size();
        let content_w = icon_w + icon_gap + text_size.x;
        let content_h = text_size.y.max(icon_w);

        let body_size = egui::vec2(
            (content_w + self.padding.x * 2.0).max(self.min_size.x),
            (content_h + self.padding.y * 2.0).max(self.min_size.y),
        );

        let (rect, response) = ui.allocate_exact_size(body_size, egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let enabled = ui.is_enabled();
        let hovered = response.hovered() && enabled;
        let pressed = response.is_pointer_button_down_on() && enabled;

        let hov_t = ui.ctx().animate_bool(response.id.with("btn_hov"), hovered);
        let prs_t = ui.ctx().animate_bool(response.id.with("btn_prs"), pressed);

        let hover_fill = if self.ghost {
            with_alpha(theme.bg_card_color(), if light_theme { 200 } else { 190 })
        } else if light_theme {
            darken(base_fill, 12)
        } else {
            lighten(base_fill, 18)
        };
        let press_fill = if self.ghost {
            with_alpha(theme.bg_card_color(), 240)
        } else {
            darken(base_fill, 14)
        };

        let mut fill = mix_color(base_fill, hover_fill, hov_t);
        fill = mix_color(fill, press_fill, prs_t);
        if !enabled {
            fill = with_alpha(theme.bg_card_color(), 110);
        }

        let rest_border = if let Some(b) = self.border {
            b
        } else if self.ghost {
            egui::Color32::TRANSPARENT
        } else {
            with_alpha(theme.border_color(), 180)
        };
        let hover_border = if self.border.is_some() {
            mix_color(rest_border, theme.accent_color(), 0.45)
        } else if self.ghost {
            with_alpha(theme.border_color(), 140)
        } else {
            mix_color(rest_border, theme.accent_color(), 0.35)
        };
        let border_col = mix_color(rest_border, hover_border, hov_t);

        if fill != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::Rounding::same(self.rounding), fill);
        }

        // Crisp 1px top inner highlight on filled dark buttons for subtle glass depth.
        if !self.ghost && enabled && !light_theme && base_fill.a() > 0 {
            let sheen = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + 2.0, rect.min.y + 0.8),
                egui::vec2((rect.width() - 4.0).max(0.0), 1.0),
            );
            ui.painter().rect_filled(
                sheen,
                0.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            );
        }

        if border_col != egui::Color32::TRANSPARENT {
            ui.painter().rect_stroke(
                rect,
                egui::Rounding::same(self.rounding),
                egui::Stroke::new(1.0_f32, border_col),
            );
        }

        let draw_fg = if enabled {
            text_color
        } else {
            theme.text_muted_color()
        };

        let start_x = rect.center().x - content_w * 0.5;
        if let Some(icon) = self.icon {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(start_x + icon_w * 0.5, rect.center().y),
                egui::vec2(icon_w, icon_w),
            );
            paint_icon(ui.painter(), icon_rect, icon, draw_fg);
        }

        if has_text {
            let text_pos = egui::pos2(
                start_x + icon_w + icon_gap,
                rect.center().y - text_size.y * 0.5,
            );
            ui.painter().galley(text_pos, galley, draw_fg);
        }

        if let Some(dot) = self.dot_color {
            let dot_center = egui::pos2(rect.right() - 5.5, rect.top() + 5.5);
            ui.painter()
                .circle_filled(dot_center, 4.5, theme.bg_panel_color());
            ui.painter().circle_filled(dot_center, 3.0, dot);
        }

        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        response
    }
}

/// Primary neutral surface button.
pub fn button(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    Button3D::new(text)
        .fill(theme.bg_card_color())
        .border(with_alpha(theme.border_color(), 200))
        .text_color(theme.text_primary_color())
        .show(ui, theme)
}

pub fn button_small(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    Button3D::new(text)
        .small()
        .fill(theme.bg_card_color())
        .border(with_alpha(theme.border_color(), 200))
        .text_color(theme.text_primary_color())
        .show(ui, theme)
}

/// Primary Call-To-Action button (solid accent).
pub fn button_accent(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    let fill = theme.accent_color();
    Button3D::new(text)
        .fill(fill)
        .border(lighten(fill, 25))
        .text_color(theme.on_accent_color())
        .show(ui, theme)
}

#[allow(dead_code)]
pub fn button_outline(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    let accent = theme.accent_color();
    Button3D::new(text)
        .fill(mix_color(theme.bg_card_color(), accent, 0.22))
        .border(mix_color(theme.bg_card_color(), accent, 0.65))
        .text_color(theme.text_primary_color())
        .show(ui, theme)
}

pub fn button_danger(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    let danger = theme.danger_color();
    Button3D::new(text)
        .fill(mix_color(theme.bg_card_color(), danger, 0.22))
        .border(mix_color(theme.bg_card_color(), danger, 0.65))
        .text_color(mix_color(theme.text_primary_color(), danger, 0.65))
        .show(ui, theme)
}

// ---------------------------------------------------------------------------
// Transitions
// ---------------------------------------------------------------------------

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_out_quad(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(2)
}

pub fn transition_overlay(
    painter: &egui::Painter,
    rect: egui::Rect,
    bg: egui::Color32,
    accent: egui::Color32,
    progress: f32,
) {
    let p = progress.clamp(0.0, 1.0);

    let fade_t = ease_out_cubic(p);
    let alpha = ((1.0 - fade_t) * 140.0) as u8;
    if alpha > 3 {
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha),
        );
    }

    let sweep_t = ease_out_quad((p / 0.65).min(1.0));
    let sweep_w = rect.width() * sweep_t;
    if sweep_w > 1.0 {
        let line_h = 2.0;
        let a_body = ((1.0 - p) * 70.0) as u8;
        if a_body > 3 {
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(sweep_w, line_h)),
                0.0,
                egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), a_body),
            );
        }

        let head_w = 60.0_f32.min(sweep_w);
        let a_head = ((1.0 - p) * 200.0) as u8;
        if a_head > 3 {
            let head_rect = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + sweep_w - head_w, rect.min.y),
                egui::vec2(head_w, line_h),
            );
            painter.rect_filled(
                head_rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), a_head),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Modern Toolbar / Secondary Controls (quiet surfaces, clean hierarchy)
// ---------------------------------------------------------------------------

pub fn toolbar_button(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    Button3D::new(text)
        .small()
        .fill(theme.bg_card_color())
        .border(with_alpha(theme.border_color(), 180))
        .text_color(theme.text_primary_color())
        .show(ui, theme)
}

pub fn toolbar_button_with_dot(
    ui: &mut egui::Ui,
    theme: &ThemeConfig,
    text: &str,
    dot: Option<egui::Color32>,
) -> egui::Response {
    let mut btn = Button3D::new(text)
        .small()
        .fill(theme.bg_card_color())
        .border(with_alpha(theme.border_color(), 180))
        .text_color(theme.text_primary_color());
    if let Some(d) = dot {
        btn = btn.dot_color(d);
    }
    btn.show(ui, theme)
}

pub fn toolbar_button_tiny(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    Button3D::new(text)
        .compact()
        .fill(theme.bg_card_color())
        .border(with_alpha(theme.border_color(), 160))
        .text_color(theme.text_primary_color())
        .show(ui, theme)
}

pub fn accent_button_small(ui: &mut egui::Ui, theme: &ThemeConfig, text: &str) -> egui::Response {
    let accent = theme.accent_color();
    Button3D::new(text)
        .small()
        .fill(accent)
        .border(lighten(accent, 20))
        .text_color(theme.on_accent_color())
        .show(ui, theme)
}

pub fn accent_icon_button_small(
    ui: &mut egui::Ui,
    theme: &ThemeConfig,
    icon: ModernIcon,
    text: &str,
) -> egui::Response {
    let accent = theme.accent_color();
    Button3D::new(text)
        .small()
        .icon(icon)
        .fill(accent)
        .border(lighten(accent, 20))
        .text_color(theme.on_accent_color())
        .show(ui, theme)
}