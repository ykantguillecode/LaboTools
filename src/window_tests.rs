use crate::test_window::{keys, open, open_sized, scratch};
use crate::window::{MIN_HEIGHT, MIN_WIDTH};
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
