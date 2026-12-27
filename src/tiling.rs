// src/tiling.rs
use crate::settings::AppSettings;
use crate::terminal::TerminalSession;
use crate::theme::ThemeConfig;
use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TileNode {
    Leaf(usize),
    Split {
        id: usize,
        dir: SplitDirection,
        ratio: f32,
        first: Box<TileNode>,
        second: Box<TileNode>,
    },
}

impl TileNode {
    pub fn leaves(&self) -> Vec<usize> {
        let mut list = Vec::new();
        self.collect_leaves(&mut list);
        list
    }

    fn collect_leaves(&self, list: &mut Vec<usize>) {
        match self {
            TileNode::Leaf(id) => list.push(*id),
            TileNode::Split { first, second, .. } => {
                first.collect_leaves(list);
                second.collect_leaves(list);
            }
        }
    }

    pub fn contains(&self, session_id: usize) -> bool {
        match self {
            TileNode::Leaf(id) => *id == session_id,
            TileNode::Split { first, second, .. } => {
                first.contains(session_id) || second.contains(session_id)
            }
        }
    }

    pub fn is_single_leaf(&self) -> bool {
        matches!(self, TileNode::Leaf(_))
    }

    pub fn first_leaf(&self) -> usize {
        match self {
            TileNode::Leaf(id) => *id,
            TileNode::Split { first, .. } => first.first_leaf(),
        }
    }

    pub fn split_leaf_with_node(
        &mut self,
        target_id: usize,
        incoming: TileNode,
        dir: SplitDirection,
        insert_after: bool,
        split_id: usize,
    ) -> bool {
        match self {
            TileNode::Leaf(id) if *id == target_id => {
                let (first, second) = if insert_after {
                    (TileNode::Leaf(target_id), incoming)
                } else {
                    (incoming, TileNode::Leaf(target_id))
                };
                *self = TileNode::Split {
                    id: split_id,
                    dir,
                    ratio: 0.5,
                    first: Box::new(first),
                    second: Box::new(second),
                };
                true
            }
            TileNode::Split { first, second, .. } => {
                if first.split_leaf_with_node(target_id, incoming.clone(), dir, insert_after, split_id) {
                    true
                } else {
                    second.split_leaf_with_node(target_id, incoming, dir, insert_after, split_id)
                }
            }
            _ => false,
        }
    }

    pub fn split_leaf(
        &mut self,
        target_id: usize,
        new_session_id: usize,
        dir: SplitDirection,
        insert_after: bool,
        split_id: usize,
    ) -> bool {
        self.split_leaf_with_node(target_id, TileNode::Leaf(new_session_id), dir, insert_after, split_id)
    }

    /// Does any leaf in this subtree refer to a live session?
    pub fn contains_live(&self, live: &std::collections::HashSet<usize>) -> bool {
        match self {
            TileNode::Leaf(id) => live.contains(id),
            TileNode::Split { first, second, .. } => {
                first.contains_live(live) || second.contains_live(live)
            }
        }
    }

    /// Remove leaves that don't refer to a live session, collapsing
    /// single-child splits left behind. If the whole subtree is dead
    /// it is left intact — the caller detects that via contains_live
    /// and drops the workspace.
    pub fn prune(&mut self, live: &std::collections::HashSet<usize>) {
        if let TileNode::Split { first, second, .. } = self {
            first.prune(live);
            second.prune(live);
            let fd = !first.contains_live(live);
            let sd = !second.contains_live(live);
            if fd && sd {
                // Both dead. Leave as-is; workspace filter drops us.
            } else if fd {
                *self = *second.clone();
            } else if sd {
                *self = *first.clone();
            }
        }
    }

    pub fn remove_leaf(&mut self, target_id: usize) -> bool {
        match self {
            TileNode::Leaf(_) => false,
            TileNode::Split { first, second, .. } => {
                if let TileNode::Leaf(id) = **first {
                    if id == target_id {
                        *self = *second.clone();
                        return true;
                    }
                }
                if let TileNode::Leaf(id) = **second {
                    if id == target_id {
                        *self = *first.clone();
                        return true;
                    }
                }
                if first.remove_leaf(target_id) {
                    true
                } else {
                    second.remove_leaf(target_id)
                }
            }
        }
    }
}

pub fn build_balanced_tree(leaves: &[usize], next_split_id: &mut usize, dir: SplitDirection) -> TileNode {
    match leaves.len() {
        0 => TileNode::Leaf(1),
        1 => TileNode::Leaf(leaves[0]),
        2 => {
            let id = *next_split_id;
            *next_split_id += 1;
            TileNode::Split {
                id,
                dir,
                ratio: 0.5,
                first: Box::new(TileNode::Leaf(leaves[0])),
                second: Box::new(TileNode::Leaf(leaves[1])),
            }
        }
        n => {
            let mid = n / 2;
            let first_slice = &leaves[..mid];
            let second_slice = &leaves[mid..];
            let id = *next_split_id;
            *next_split_id += 1;
            let next_dir = match dir {
                SplitDirection::Horizontal => SplitDirection::Vertical,
                SplitDirection::Vertical => SplitDirection::Horizontal,
            };
            TileNode::Split {
                id,
                dir,
                ratio: 0.5,
                first: Box::new(build_balanced_tree(first_slice, next_split_id, next_dir)),
                second: Box::new(build_balanced_tree(second_slice, next_split_id, next_dir)),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceTab {
    pub id: usize,
    pub title: String,
    pub root: TileNode,
    pub maximized_session: Option<usize>,
}

impl WorkspaceTab {
    pub fn new(id: usize, session_id: usize, title: String) -> Self {
        Self {
            id,
            title,
            root: TileNode::Leaf(session_id),
            maximized_session: None,
        }
    }

    pub fn is_single_pane(&self) -> bool {
        self.root.is_single_leaf()
    }

    pub fn leaves(&self) -> Vec<usize> {
        self.root.leaves()
    }

    pub fn contains(&self, session_id: usize) -> bool {
        self.root.contains(session_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockZone {
    Left,
    Right,
    Top,
    Bottom,
}

pub fn detect_dock_zone(rect: egui::Rect, pos: egui::Pos2) -> Option<DockZone> {
    if !rect.contains(pos) || rect.width() < 60.0 || rect.height() < 40.0 {
        return None;
    }
    let rel_x = (pos.x - rect.min.x) / rect.width();
    let rel_y = (pos.y - rect.min.y) / rect.height();

    let thresh = 0.28;
    if rel_x < thresh {
        Some(DockZone::Left)
    } else if rel_x > 1.0 - thresh {
        Some(DockZone::Right)
    } else if rel_y < thresh {
        Some(DockZone::Top)
    } else if rel_y > 1.0 - thresh {
        Some(DockZone::Bottom)
    } else {
        None
    }
}

pub fn dock_zone_preview_rect(pane_rect: egui::Rect, zone: DockZone) -> egui::Rect {
    match zone {
        DockZone::Left => egui::Rect::from_min_max(
            pane_rect.min,
            egui::pos2(pane_rect.center().x, pane_rect.max.y),
        ),
        DockZone::Right => egui::Rect::from_min_max(
            egui::pos2(pane_rect.center().x, pane_rect.min.y),
            pane_rect.max,
        ),
        DockZone::Top => egui::Rect::from_min_max(
            pane_rect.min,
            egui::pos2(pane_rect.max.x, pane_rect.center().y),
        ),
        DockZone::Bottom => egui::Rect::from_min_max(
            egui::pos2(pane_rect.min.x, pane_rect.center().y),
            pane_rect.max,
        ),
    }
}

#[allow(dead_code)]
pub enum PaneAction {
    Split(usize, SplitDirection),
    ToggleMaximize(usize),
    PopToTab(usize),
    Close(usize),
    Focus(usize),
    StartDrag(usize),
    /// Emitted once when a divider drag finishes, so the caller can
    /// persist the new ratio to the DB.
    LayoutChanged,
    /// User asked to revive a dead session (typed a key into it, or
    /// clicked the Reconnect overlay button). The app layer tears down
    /// the old PTY and respawns a fresh one under the same session id.
    Reconnect(usize),
}

pub fn render_tile_tree(
    ui: &mut egui::Ui,
    node: &mut TileNode,
    total_rect: egui::Rect,
    theme: &ThemeConfig,
    settings: &AppSettings,
    sessions: &mut [TerminalSession],
    active_session_id: &mut usize,
    maximized_session: Option<usize>,
    toast: &mut Option<(String, std::time::Instant)>,
    actions: &mut Vec<PaneAction>,
    pane_rects: &mut Vec<(usize, egui::Rect)>,
    is_multi_pane: bool,
) {
    if let Some(max_id) = maximized_session {
        if node.contains(max_id) {
            pane_rects.push((max_id, total_rect));
            if let Some(session) = sessions.iter_mut().find(|s| s.id == max_id) {
                render_single_pane(
                    ui,
                    session,
                    total_rect,
                    theme,
                    settings,
                    active_session_id,
                    true,
                    true,
                    toast,
                    actions,
                );
            }
            return;
        }
    }

    match node {
        TileNode::Leaf(session_id) => {
            pane_rects.push((*session_id, total_rect));
            if let Some(session) = sessions.iter_mut().find(|s| s.id == *session_id) {
                render_single_pane(
                    ui,
                    session,
                    total_rect,
                    theme,
                    settings,
                    active_session_id,
                    is_multi_pane,
                    false,
                    toast,
                    actions,
                );
            }
        }
        TileNode::Split { id, dir, ratio, first, second } => {
            let divider_thick = 2.0_f32;
            let safe_ratio = if ratio.is_nan() || *ratio <= 0.0 || *ratio >= 1.0 { 0.5 } else { *ratio };
            match dir {
                SplitDirection::Horizontal => {
                    let avail_w = (total_rect.width() - divider_thick).max(1.0);
                    let min_pane_w = 40.0_f32;
                    let max_pane_w = (avail_w - min_pane_w).max(min_pane_w);
                    let w1 = if avail_w <= min_pane_w * 2.0 {
                        (avail_w * 0.5).max(1.0)
                    } else {
                        (avail_w * safe_ratio).clamp(min_pane_w, max_pane_w)
                    };
                    let w2 = (avail_w - w1).max(1.0);

                    let r1 = egui::Rect::from_min_size(total_rect.min, egui::vec2(w1, total_rect.height()));
                    let div_rect = egui::Rect::from_min_size(egui::pos2(total_rect.min.x + w1, total_rect.min.y), egui::vec2(divider_thick, total_rect.height()));
                    let r2 = egui::Rect::from_min_size(egui::pos2(total_rect.min.x + w1 + divider_thick, total_rect.min.y), egui::vec2(w2, total_rect.height()));

                    let div_id = ui.id().with("split_div_h").with(*id);
                    let div_resp = ui.interact(div_rect, div_id, egui::Sense::click_and_drag());
                    if div_resp.hovered() || div_resp.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if div_resp.dragged() && avail_w > 10.0 {
                        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                            let new_r = ((pos.x - total_rect.min.x) / avail_w).clamp(0.08, 0.92);
                            if !new_r.is_nan() {
                                *ratio = new_r;
                            }
                        }
                    }
                    // Persist the new ratio when the drag ends.
                    {
                        let drag_key = div_id.with("was_dragging");
                        let was_dragging: bool =
                            ui.memory(|m| m.data.get_temp(drag_key).unwrap_or(false));
                        if div_resp.dragged() {
                            ui.memory_mut(|m| m.data.insert_temp(drag_key, true));
                        } else if was_dragging {
                            ui.memory_mut(|m| m.data.insert_temp(drag_key, false));
                            actions.push(PaneAction::LayoutChanged);
                        }
                    }
                    let div_color = if div_resp.dragged() {
                        theme.accent_color()
                    } else if div_resp.hovered() {
                        theme.accent_hover_color()
                    } else {
                        theme.border_color()
                    };
                    ui.painter().rect_filled(div_rect, 0.0, div_color);

                    render_tile_tree(ui, first, r1, theme, settings, sessions, active_session_id, maximized_session, toast, actions, pane_rects, true);
                    render_tile_tree(ui, second, r2, theme, settings, sessions, active_session_id, maximized_session, toast, actions, pane_rects, true);
                }
                SplitDirection::Vertical => {
                    let avail_h = (total_rect.height() - divider_thick).max(1.0);
                    let min_pane_h = 30.0_f32;
                    let max_pane_h = (avail_h - min_pane_h).max(min_pane_h);
                    let h1 = if avail_h <= min_pane_h * 2.0 {
                        (avail_h * 0.5).max(1.0)
                    } else {
                        (avail_h * safe_ratio).clamp(min_pane_h, max_pane_h)
                    };
                    let h2 = (avail_h - h1).max(1.0);

                    let r1 = egui::Rect::from_min_size(total_rect.min, egui::vec2(total_rect.width(), h1));
                    let div_rect = egui::Rect::from_min_size(egui::pos2(total_rect.min.x, total_rect.min.y + h1), egui::vec2(total_rect.width(), divider_thick));
                    let r2 = egui::Rect::from_min_size(egui::pos2(total_rect.min.x, total_rect.min.y + h1 + divider_thick), egui::vec2(total_rect.width(), h2));

                    let div_id = ui.id().with("split_div_v").with(*id);
                    let div_resp = ui.interact(div_rect, div_id, egui::Sense::click_and_drag());
                    if div_resp.hovered() || div_resp.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    }
                    if div_resp.dragged() && avail_h > 10.0 {
                        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                            let new_r = ((pos.y - total_rect.min.y) / avail_h).clamp(0.08, 0.92);
                            if !new_r.is_nan() {
                                *ratio = new_r;
                            }
                        }
                    }
                    // Persist the new ratio when the drag ends.
                    {
                        let drag_key = div_id.with("was_dragging");
                        let was_dragging: bool =
                            ui.memory(|m| m.data.get_temp(drag_key).unwrap_or(false));
                        if div_resp.dragged() {
                            ui.memory_mut(|m| m.data.insert_temp(drag_key, true));
                        } else if was_dragging {
                            ui.memory_mut(|m| m.data.insert_temp(drag_key, false));
                            actions.push(PaneAction::LayoutChanged);
                        }
                    }
                    let div_color = if div_resp.dragged() {
                        theme.accent_color()
                    } else if div_resp.hovered() {
                        theme.accent_hover_color()
                    } else {
                        theme.border_color()
                    };
                    ui.painter().rect_filled(div_rect, 0.0, div_color);

                    render_tile_tree(ui, first, r1, theme, settings, sessions, active_session_id, maximized_session, toast, actions, pane_rects, true);
                    render_tile_tree(ui, second, r2, theme, settings, sessions, active_session_id, maximized_session, toast, actions, pane_rects, true);
                }
            }
        }
    }
}

pub fn render_single_pane(
    ui: &mut egui::Ui,
    session: &mut TerminalSession,
    rect: egui::Rect,
    theme: &ThemeConfig,
    settings: &AppSettings,
    active_session_id: &mut usize,
    show_header: bool,
    is_maximized: bool,
    toast: &mut Option<(String, std::time::Instant)>,
    actions: &mut Vec<PaneAction>,
) {
    if rect.width() < 10.0 || rect.height() < 10.0 {
        if *active_session_id == session.id {
            ui.ctx()
                .memory_mut(|m| m.surrender_focus(TerminalSession::widget_id(session.id)));
        }
        return;
    }
   let is_focused = *active_session_id == session.id;
    let border_color = if is_focused {
        crate::modern::with_alpha(theme.accent_color(), 210)
    } else {
        crate::modern::with_alpha(theme.border_color(), 140)
    };

    let pane_rounding = 10.0_f32;
    // Only show the header when there is enough room left for a >= 22px body.
    let header_height = if show_header && rect.height() >= 48.0 { 26.0_f32 } else { 0.0_f32 };
    let body_rect = if header_height > 0.0 {
        if rect.height() >= 64.0 && rect.width() >= 36.0 {
            egui::Rect::from_min_max(
                egui::pos2(rect.min.x + 8.0, rect.min.y + header_height + 4.0),
                egui::pos2((rect.max.x - 8.0).max(rect.min.x + 8.0), rect.max.y - 6.0),
            )
        } else {
            egui::Rect::from_min_max(
                egui::pos2(rect.min.x + 2.0, rect.min.y + header_height),
                egui::pos2((rect.max.x - 2.0).max(rect.min.x + 2.0), rect.max.y),
            )
        }
    } else if rect.width() >= 36.0 && rect.height() >= 28.0 {
        rect.shrink2(egui::vec2(8.0, 6.0))
    } else {
        rect
    };

    ui.painter()
        .rect_filled(rect, pane_rounding, theme.bg_main_color());

    if is_focused {
        crate::modern::accent_glow(
            ui.painter(),
            rect,
            theme.accent_color(),
            pane_rounding,
            0.7,
            0.45,
        );
    }
    ui.painter().rect_stroke(
        rect,
        pane_rounding,
        egui::Stroke::new(if is_focused { 1.4_f32 } else { 1.0_f32 }, border_color),
    );

    if header_height > 0.0 {
        let header_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), header_height));
        let header_bg = if is_focused {
            theme.bg_card_color()
        } else {
            theme.bg_panel_color()
        };
        ui.painter().rect_filled(
            header_rect,
            egui::Rounding { nw: 7.0, ne: 7.0, sw: 0.0, se: 0.0 },
            header_bg,
        );
        ui.painter().line_segment(
            [
                egui::pos2(header_rect.left() + 1.0, header_rect.bottom()),
                egui::pos2(header_rect.right() - 1.0, header_rect.bottom()),
            ],
            egui::Stroke::new(1.0_f32, crate::modern::with_alpha(theme.border_color(), 120)),
        );

        let drag_area_w = (header_rect.width() - 150.0).max(10.0);
        let drag_area_rect = egui::Rect::from_min_size(header_rect.min, egui::vec2(drag_area_w, header_height));
        let drag_resp = ui.interact(
            drag_area_rect,
            ui.id().with("pane_hdr_drag").with(session.id),
            egui::Sense::click_and_drag(),
        );

        if drag_resp.clicked() {
            *active_session_id = session.id;
        }
        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
            actions.push(PaneAction::StartDrag(session.id));
        }

        let prev_clip_hdr = ui.clip_rect();
        ui.set_clip_rect(header_rect.intersect(prev_clip_hdr));
        ui.push_id(("pane_hdr", session.id), |ui| {
        ui.allocate_ui_at_rect(header_rect, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.add_space(8.0);
                let dot_col = if is_focused {
                    theme.accent_color()
                } else {
                    theme.text_muted_color()
                };
                let (dot_r, _) = ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 3.0, dot_col);

                let title_color = if is_focused {
                    theme.text_primary_color()
                } else {
                    theme.text_muted_color()
                };
                let max_title_chars = ((drag_area_w - 22.0) / 7.2).max(1.0) as usize;
                let title_disp = if session.title.len() > max_title_chars {
                    format!("{}...", &session.title[..max_title_chars.saturating_sub(3)])
                } else {
                    session.title.clone()
                };
                ui.label(egui::RichText::new(title_disp).strong().small().color(title_color));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    if crate::modern::Button3D::new("")
                        .compact()
                        .icon(crate::modern::ModernIcon::Close)
                        .fill(theme.danger_color())
                        .border(crate::modern::lighten(theme.danger_color(), 20))
                        .text_color(egui::Color32::WHITE)
                        .show(ui, theme)
                        .on_hover_text("Close Pane (Ctrl+Shift+W)")
                        .clicked()
                    {
                        actions.push(PaneAction::Close(session.id));
                    }
                    if rect.width() >= 130.0 {
                        if crate::modern::Button3D::new("Pop")
                            .compact()
                            .fill(theme.bg_panel_color())
                            .border(crate::modern::with_alpha(theme.border_color(), 180))
                            .text_color(theme.text_primary_color())
                            .show(ui, theme)
                            .on_hover_text("Pop out to a separate tab")
                            .clicked()
                        {
                            actions.push(PaneAction::PopToTab(session.id));
                        }
                    }
                    if rect.width() >= 160.0 {
                        let max_text = if is_maximized { "Restore" } else { "Max" };
                        if crate::modern::Button3D::new(max_text)
                            .compact()
                            .fill(theme.bg_panel_color())
                            .border(crate::modern::with_alpha(theme.border_color(), 180))
                            .text_color(theme.text_primary_color())
                            .show(ui, theme)
                            .on_hover_text("Maximize / Restore Pane (Ctrl+Shift+M)")
                            .clicked()
                        {
                            actions.push(PaneAction::ToggleMaximize(session.id));
                        }
                    }
                    if rect.width() >= 90.0 {
                        if crate::modern::Button3D::new("Split V")
                            .compact()
                            .fill(theme.bg_panel_color())
                            .border(crate::modern::with_alpha(theme.border_color(), 180))
                            .text_color(theme.text_primary_color())
                            .show(ui, theme)
                            .on_hover_text("Split Down (Ctrl+Shift+E)")
                            .clicked()
                        {
                            actions.push(PaneAction::Split(session.id, SplitDirection::Vertical));
                        }
                        if crate::modern::Button3D::new("Split H")
                            .compact()
                            .fill(theme.bg_panel_color())
                            .border(crate::modern::with_alpha(theme.border_color(), 180))
                            .text_color(theme.text_primary_color())
                            .show(ui, theme)
                            .on_hover_text("Split Right (Ctrl+Shift+D)")
                            .clicked()
                        {
                            actions.push(PaneAction::Split(session.id, SplitDirection::Horizontal));
                        }
                    }
                });
            });
        });
        });
        ui.set_clip_rect(prev_clip_hdr);
    }
    if body_rect.width() >= 10.0 && body_rect.height() >= 10.0 {
        let mut pane_clicked = false;

        // The terminal widget has a hard minimum grid size (>= 20 cols),
        // so a very narrow pane would otherwise paint its terminal grid
        // out past the pane boundary and over the neighbouring panes.
        // Clipping the body UI to body_rect prevents that entirely.
        let prev_clip_body = ui.clip_rect();
        ui.set_clip_rect(body_rect.intersect(prev_clip_body));

        ui.push_id(session.id, |ui| {
            ui.allocate_ui_at_rect(body_rect, |ui| {
                pane_clicked = session.render(ui, settings, theme, is_focused, toast);
            });
        });

        ui.set_clip_rect(prev_clip_body);

        // Dead-session reconnect: if the render path (keyboard shortcut
        // or overlay button) requested a reconnect, forward it to the
        // app layer. Reset the flag so we only fire once per request.
        if session.reconnect_requested {
            session.reconnect_requested = false;
            actions.push(PaneAction::Reconnect(session.id));
        }

        if let Some((ref msg, (r, g, b))) = session.recovery_note {
            let col = egui::Color32::from_rgb(r, g, b);
            let font = egui::FontId::proportional(11.5);
            let tw = ui.painter().layout_no_wrap(msg.clone(), font.clone(), col).size().x;
            let chip = egui::Rect::from_min_size(
                body_rect.min + egui::vec2(6.0, 6.0),
                egui::vec2((tw + 18.0).min((body_rect.width() - 12.0).max(60.0)), 20.0),
            );
            ui.painter().rect_filled(chip, egui::Rounding::same(4.0), egui::Color32::from_black_alpha(200));
            ui.painter().rect_stroke(chip, egui::Rounding::same(4.0), egui::Stroke::new(1.0_f32, col));
            ui.painter().text(chip.left_center() + egui::vec2(9.0, 0.0),
                egui::Align2::LEFT_CENTER, msg, font, col);
        }

        if pane_clicked {
            *active_session_id = session.id;
            ui.ctx().request_repaint();
        }
    } else if is_focused {
        ui.ctx()
            .memory_mut(|m| m.surrender_focus(TerminalSession::widget_id(session.id)));
    }
}
