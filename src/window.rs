//! The chrome of an undecorated window: title-bar drag, buttons, resize bands
//! and border.

use egui::{pos2, vec2};

use crate::theme;

pub const MIN_WIDTH: f32 = 900.0;
pub const MIN_HEIGHT: f32 = 620.0;
const EDGE_BAND: f32 = 6.0;

const DRAG_THRESHOLD: f32 = 2.0;

/// A resizable side, or the corner where both meet.
#[derive(Clone, Copy)]
struct Edge {
    right: bool,
    bottom: bool,
}

/// The edges the app can drive: only those whose opposite side stays anchored.
/// Pulling the top or left edge means moving the window origin, and the pointer
/// position egui sees is window-relative — the window moving under the cursor
/// cancels the drag out — so those edges get no band.
const EDGES: [Edge; 3] = [
    Edge {
        right: true,
        bottom: false,
    },
    Edge {
        right: false,
        bottom: true,
    },
    Edge {
        right: true,
        bottom: true,
    },
];

impl Edge {
    fn band(self, rect: egui::Rect) -> egui::Rect {
        let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
        let band = EDGE_BAND;
        let (left, right) = if self.right {
            (r - band, r)
        } else {
            (l + band, r - band)
        };
        let (top, bottom) = if self.bottom {
            (b - band, b)
        } else {
            (t + band, b - band)
        };
        egui::Rect::from_min_max(pos2(left, top), pos2(right, bottom))
    }

    fn cursor(self) -> egui::CursorIcon {
        match (self.right, self.bottom) {
            (true, true) => egui::CursorIcon::ResizeSouthEast,
            (true, false) => egui::CursorIcon::ResizeEast,
            (false, _) => egui::CursorIcon::ResizeSouth,
        }
    }
}

/// An undecorated window has nothing showing where it ends, and the resize bands
/// are invisible. The border doubles as their affordance: it turns accent on the
/// edge under the pointer.
fn paint_border(ui: &egui::Ui, hot: Option<Edge>) {
    let p = theme::palette(ui);
    let ctx = ui.ctx();
    let rect = ctx.content_rect().shrink(0.5);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("window-border"),
    ));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        // Between a separator and the muted text: a frame has to read as one.
        egui::Stroke::new(1.0, p.muted.gamma_multiply(0.55)),
        egui::StrokeKind::Inside,
    );
    let Some(edge) = hot else { return };
    let rect = rect.shrink(1.0);
    let stroke = egui::Stroke::new(2.0, p.accent);
    if edge.bottom {
        painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
    }
    if edge.right {
        painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    }
}

#[derive(Clone, Copy)]
pub struct ResizeDrag {
    edge: Edge,
    pointer: egui::Pos2,
    size: egui::Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

impl Button {
    fn label(self) -> &'static str {
        match self {
            Self::Minimize => "Minimize window",
            Self::Maximize => "Maximize window",
            Self::Close => "Close window",
        }
    }
}

fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn toggle_maximized(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized(ctx)));
}

/// Makes the title bar move the window when dragged and maximize it when
/// double-clicked. Call before adding the bar's widgets, so they stay on top.
pub fn drag_bar(ui: &mut egui::Ui) {
    let bar = ui.max_rect();
    let drag = ui.interact(
        bar,
        egui::Id::unique("titlebar-drag"),
        egui::Sense::click_and_drag(),
    );
    if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if drag.double_clicked_by(egui::PointerButton::Primary) {
        toggle_maximized(ui.ctx());
    }
}

/// Close, maximize and minimize, for a right-to-left layout.
pub fn buttons(ui: &mut egui::Ui) {
    if button(ui, Button::Close) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    if button(ui, Button::Maximize) {
        toggle_maximized(ui.ctx());
    }
    if button(ui, Button::Minimize) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

/// The window is undecorated, so these bands are its only resize handles. See
/// [`EDGES`] for why only the right and bottom edges have one. True when the
/// left edge was pressed, which has nothing to do.
pub fn resize_edges(ui: &mut egui::Ui, resize: &mut Option<ResizeDrag>) -> bool {
    let ctx = ui.ctx().clone();
    if is_maximized(&ctx) {
        *resize = None;
        return false;
    }
    let pointer = ctx.input(|i| i.pointer.interact_pos());

    if let Some(drag) = *resize {
        let cancelled = !ctx.input(|i| i.pointer.primary_down())
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || ctx.input(|i| i.viewport().focused == Some(false));
        if cancelled {
            *resize = None;
            return false;
        }
        let Some(now) = pointer else { return false };
        ctx.set_cursor_icon(drag.edge.cursor());
        ctx.request_repaint();
        paint_border(ui, Some(drag.edge));

        // The drag is absolute against the press point, so a frame the window
        // layer drops cannot make the edge drift away from the pointer.
        let delta = now - drag.pointer;
        if delta.length() < DRAG_THRESHOLD {
            return false;
        }
        let mut size = drag.size;
        if drag.edge.right {
            size.x = (drag.size.x + delta.x).max(MIN_WIDTH);
        }
        if drag.edge.bottom {
            size.y = (drag.size.y + delta.y).max(MIN_HEIGHT);
        }
        if (size - drag.size).length() > 0.25 {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        return false;
    }

    let content = ctx.content_rect();
    let mut hot = None;
    for (index, edge) in EDGES.into_iter().enumerate() {
        let rect = edge.band(content);
        let response = ui.interact(
            rect,
            egui::Id::unique(("resize-edge", index)),
            egui::Sense::drag(),
        );
        if response.hovered() {
            ctx.set_cursor_icon(edge.cursor());
            hot = Some(edge);
        }
        if response.hovered() && ctx.input(|i| i.pointer.primary_pressed()) {
            *resize = Some(ResizeDrag {
                edge,
                pointer: ctx
                    .input(|i| i.pointer.press_origin())
                    .unwrap_or_else(|| rect.center()),
                size: content.size(),
            });
            ctx.request_repaint();
        }
    }

    // The top strip is the title bar, so the left edge is the only one that
    // leaves a press with nothing to do.
    let west = egui::Rect::from_min_max(
        pos2(content.left(), content.top() + EDGE_BAND),
        pos2(content.left() + EDGE_BAND, content.bottom() - EDGE_BAND),
    );
    let dead_press =
        pointer.is_some_and(|pos| west.contains(pos)) && ctx.input(|i| i.pointer.primary_pressed());
    paint_border(ui, hot);
    dead_press
}

fn button(ui: &mut egui::Ui, kind: Button) -> bool {
    let p = theme::palette(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 26.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let maximized = is_maximized(ui.ctx());
    let close = kind == Button::Close;
    let color = if response.hovered() {
        if close { p.bad } else { p.text }
    } else {
        p.muted
    };
    if response.hovered() {
        let fill = if close { p.bad_soft } else { p.hover };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), fill);
    }
    let c = rect.center();
    let stroke = egui::Stroke::new(1.2, color);
    match kind {
        Button::Minimize => {
            ui.painter()
                .line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
        }
        Button::Maximize if maximized => {
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(c + vec2(1.5, 1.5), vec2(7.0, 7.0)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(c - vec2(1.5, 1.5), vec2(7.0, 7.0)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Button::Maximize => {
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(c, vec2(9.0, 9.0)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Button::Close => {
            ui.painter()
                .line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
            ui.painter()
                .line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
        }
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, kind.label()));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_window::{keys, open, open_sized, scratch};
    use egui::Key;
    use egui::vec2;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn dragging_the_window_corner_resizes_it() {
        let mut h = open(scratch("edge"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(before.x - 2.0, before.y - 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start + vec2(140.0, 90.0);
        h.hover_at(to);
        h.run_steps(1);
        h.drop_at(to);
        h.run_steps(2);
        let after = h.ctx.content_rect().size();
        assert!(
            after.x > before.x + 100.0 && after.y > before.y + 60.0,
            "dragging the corner should grow the window: {before:?} -> {after:?}"
        );
    }

    #[test]
    fn content_follows_the_window_width() {
        let path = scratch("width");
        let mut h = open(path.clone());
        keys(&mut h, Key::Num1);
        let wide = h.get_by_label("New entry").rect().right();
        h.set_size(vec2(900.0, 700.0));
        h.run_steps(3);
        let resized = h.get_by_label("New entry").rect().right();

        let mut small = open_sized(path, vec2(900.0, 700.0));
        keys(&mut small, Key::Num1);
        let narrow = small.get_by_label("New entry").rect().right();
        assert!(
            wide - resized > 300.0,
            "content should follow a resize: {wide} -> {resized}"
        );
        assert!(
            (resized - narrow).abs() < 2.0,
            "a resized window and a window opened at that size should match: {resized} vs {narrow}"
        );
    }

    #[test]
    fn a_left_edge_press_explains_that_it_does_nothing() {
        let mut h = open(scratch("west-edge"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(2.0, before.y / 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start - vec2(80.0, 0.0);
        h.hover_at(to);
        h.run_steps(2);
        h.drop_at(to);
        h.run_steps(1);

        let after = h.ctx.content_rect().size();
        assert!(
            (after.x - before.x).abs() < 1.0,
            "the left edge must not resize from the wrong side: {before:?} -> {after:?}"
        );
        assert!(
            h.query_all_by_label_contains("left edge").next().is_some(),
            "the app should explain the missing edge"
        );
    }

    #[test]
    fn a_resize_stops_at_the_minimum_size() {
        let mut h = open(scratch("min-size"));
        let before = h.ctx.content_rect().size();
        let start = egui::pos2(before.x - 2.0, before.y - 2.0);
        h.hover_at(start);
        h.run_steps(1);
        h.drag_at(start);
        h.run_steps(1);
        let to = start - vec2(900.0, 700.0);
        h.hover_at(to);
        h.run_steps(1);
        h.drop_at(to);
        h.run_steps(2);

        let after = h.ctx.content_rect().size();
        assert!(
            after.x >= MIN_WIDTH - 1.0 && after.y >= MIN_HEIGHT - 1.0,
            "a corner drag must not shrink past the minimum: {after:?}"
        );
        assert!(
            after.x < before.x,
            "the drag should still have shrunk the window: {before:?} -> {after:?}"
        );
    }
}
