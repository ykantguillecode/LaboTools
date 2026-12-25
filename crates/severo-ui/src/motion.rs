//! Transitions. All of them run on egui's animations and take their length from
//! `style.animation_time`, which the theme sets to zero for "reduce motion".
//! Nothing loops: egui repaints only while a value is between its ends.

use std::hash::Hash;

use egui::{Color32, Context, Id};

/// How long a transition takes.
pub fn duration(ctx: &Context) -> f32 {
    ctx.global_style().animation_time
}

/// 0 to 1 and back as `on` flips, eased. A new `id` starts at its target.
pub fn strength(ctx: &Context, id: Id, on: bool) -> f32 {
    ctx.animate_bool_responsive(id, on)
}

/// `off` fading into `on`, for text and strokes. For fills that appear over
/// something else, scale the colour by [`strength`] instead.
pub fn blend(ctx: &Context, id: Id, on: bool, off: Color32, on_color: Color32) -> Color32 {
    off.lerp_to_gamma(on_color, strength(ctx, id, on))
}

/// `target`, reached smoothly. The first call returns it at once.
pub fn value(ctx: &Context, id: Id, target: f32) -> f32 {
    ctx.animate_value_with_time(id, target, duration(ctx))
}

/// Opacity of a view that was just opened: 0.6 up to 1, with no movement.
/// Pass a key that changes when the view does; the same key stays at 1.
pub fn fade_in(ctx: &Context, key: impl Hash + std::fmt::Debug) -> f32 {
    const START: f32 = 0.6;
    if duration(ctx) == 0.0 {
        return 1.0;
    }
    let id = Id::unique(("severo/fade", key));
    // egui starts a new animation at its target, so the first frame states the
    // start (and asks for one more frame) and the next one heads for the end.
    let started = ctx.data_mut(|d| d.get_temp::<bool>(id).is_some());
    if !started {
        ctx.data_mut(|d| d.insert_temp(id, true));
        ctx.request_repaint();
    }
    START + (1.0 - START) * strength(ctx, id, started)
}
