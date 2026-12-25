//! Small charts drawn with the painter: bars or points, each with an optional
//! error bar. A series is `(label, value, sd)` per group. Bars grow in when
//! their value changes; nothing loops.

use std::hash::Hash;

use egui::{Align2, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, vec2};

use crate::motion;
use crate::theme::{T_LABEL, palette};

pub type Series<'a> = &'a [(String, f64, Option<f64>)];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bars,
    Points,
}

/// Bars from zero, with ±sd whiskers.
pub fn bars(
    ui: &mut Ui,
    salt: impl Hash + std::fmt::Debug,
    series: Series<'_>,
    height: f32,
) -> Response {
    draw(ui, ui.scope_id().with(salt), series, height, Kind::Bars)
}

/// One dot per group, with ±sd whiskers.
pub fn points(
    ui: &mut Ui,
    salt: impl Hash + std::fmt::Debug,
    series: Series<'_>,
    height: f32,
) -> Response {
    draw(ui, ui.scope_id().with(salt), series, height, Kind::Points)
}

/// The axis that holds `lo..=hi` (zero included): its ends and the tick step.
fn axis(lo: f64, hi: f64) -> (f64, f64, f64) {
    let (lo, hi) = (lo.min(0.0), hi.max(0.0));
    let span = (hi - lo).max(f64::EPSILON);
    let rough = span / 4.0;
    let magnitude = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|s| *s >= rough)
        .unwrap_or(10.0 * magnitude);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

fn tick_label(v: f64) -> String {
    if v.abs() >= 1000.0 || (v != 0.0 && v.abs() < 0.01) {
        format!("{v:.1e}")
    } else {
        format!("{}", (v * 1000.0).round() / 1000.0)
    }
}

fn draw(ui: &mut Ui, id: egui::Id, series: Series<'_>, height: f32, kind: Kind) -> Response {
    let p = palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if series.is_empty() || !ui.is_rect_visible(rect) {
        return response;
    }
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let top = series
        .iter()
        .map(|(_, v, sd)| finite(*v) + sd.map_or(0.0, finite).abs())
        .fold(0.0, f64::max);
    let bottom = series
        .iter()
        .map(|(_, v, sd)| finite(*v) - sd.map_or(0.0, finite).abs())
        .fold(0.0, f64::min);
    let (lo, hi, step) = axis(bottom, top);

    let font = FontId::proportional(T_LABEL);
    let label_h = 18.0;
    let ticks: Vec<f64> = (0..=((hi - lo) / step).round() as usize)
        .map(|i| lo + i as f64 * step)
        .collect();
    let gutter = ticks
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap(tick_label(*t), font.clone(), p.muted)
                .size()
                .x
        })
        .fold(0.0, f32::max)
        + 8.0;
    let plot = Rect::from_min_max(rect.min + vec2(gutter, 6.0), rect.max - vec2(0.0, label_h));
    let y_of = |v: f64| plot.bottom() - ((v - lo) / (hi - lo)) as f32 * plot.height();

    let painter = ui.painter();
    for t in &ticks {
        let y = y_of(*t);
        let zero = t.abs() < step * 1e-6;
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, if zero { p.muted } else { p.line }),
        );
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            tick_label(*t),
            font.clone(),
            p.muted,
        );
    }

    let slot = plot.width() / series.len() as f32;
    let bar_w = (slot * 0.6).clamp(4.0, 56.0);
    let whisker = Stroke::new(1.5, p.text);
    for (i, (label, value, sd)) in series.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        // Animate the value, not the pixels, so whiskers follow the bar.
        let shown = motion::value(ui.ctx(), id.with(i), finite(*value) as f32) as f64;
        let y = y_of(shown);
        match kind {
            Kind::Bars => {
                let bar = Rect::from_two_pos(
                    Pos2::new(cx - bar_w / 2.0, y_of(0.0)),
                    Pos2::new(cx + bar_w / 2.0, y),
                );
                painter.rect_filled(bar, egui::CornerRadius::same(2), p.accent);
            }
            Kind::Points => {
                painter.circle(Pos2::new(cx, y), 5.0, p.accent, Stroke::new(1.5, p.surface));
            }
        }
        if let Some(sd) = sd.map(|s| finite(s).abs()).filter(|s| *s > 0.0) {
            let (a, b) = (y_of(shown - sd), y_of(shown + sd));
            painter.line_segment([Pos2::new(cx, a), Pos2::new(cx, b)], whisker);
            for y in [a, b] {
                painter.line_segment([Pos2::new(cx - 4.0, y), Pos2::new(cx + 4.0, y)], whisker);
            }
        }
        let name = crate::widgets::elide(ui, label, &font, slot - 4.0);
        ui.painter().text(
            Pos2::new(cx, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            name,
            font.clone(),
            p.muted,
        );
        let hit = Rect::from_x_y_ranges((cx - slot / 2.0)..=(cx + slot / 2.0), plot.y_range());
        let text = match sd {
            Some(sd) => format!("{label}: {} ± {}", tick_label(*value), tick_label(*sd)),
            None => format!("{label}: {}", tick_label(*value)),
        };
        ui.interact(hit, id.with(("hit", i)), Sense::hover())
            .on_hover_text(text);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::axis;

    #[test]
    fn axis_covers_the_data_with_round_ticks() {
        assert_eq!(axis(0.0, 8.3), (0.0, 10.0, 2.5));
        assert_eq!(axis(-1.2, 3.0), (-2.0, 4.0, 2.0));
        let (lo, hi, step) = axis(0.0, 0.0);
        assert!(lo <= 0.0 && hi >= 0.0 && step > 0.0);
    }
}
