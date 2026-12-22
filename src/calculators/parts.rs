//! What the calculators share: layout, inputs, result card and number formats.

use egui::{RichText, Ui};

use crate::theme::{self, SP_MD, SP_SM, SP_XL, T_LABEL, T_READOUT, T_SECTION};
use crate::widgets;

const INPUT_WIDTH: f32 = 320.0;

/// Inputs beside the result while both fit, otherwise above it.
pub(super) fn layout<T>(
    ui: &mut Ui,
    state: &mut T,
    inputs: impl FnOnce(&mut Ui, &mut T),
    results: impl FnOnce(&mut Ui, &T),
) {
    if ui.available_width() < INPUT_WIDTH + SP_XL + 240.0 {
        ui.set_max_width(ui.available_width().min(INPUT_WIDTH + 80.0));
        inputs(ui, state);
        ui.add_space(SP_MD);
        results(ui, state);
    } else {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(INPUT_WIDTH);
                inputs(ui, state);
            });
            ui.add_space(SP_XL - ui.spacing().item_spacing.x);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().min(400.0));
                results(ui, state);
            });
        });
    }
}

/// A headed run of inputs. No frame: the result is the only card.
pub(super) fn input_group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(title).font(theme::display(T_SECTION)));
    ui.add_space(SP_SM);
    add(ui);
}

/// A short numeric input.
pub(super) fn short(ui: &mut Ui, drag: egui::DragValue<'_>) -> egui::Response {
    // A minimum width, not a fixed one: `add_sized` centres an overflowing value,
    // which pushes its left edge out of line.
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.x = theme::NUMBER_WIDTH;
        ui.add(drag)
    })
    .inner
}

pub(super) fn number(ui: &mut Ui, label: &str, value: &mut f64, speed: f64, suffix: &str) -> bool {
    let mut changed = false;
    widgets::field(ui, label, |ui| {
        let drag = egui::DragValue::new(value)
            .speed(speed)
            .max_decimals(9)
            .suffix(suffix);
        changed = short(ui, drag).changed();
    });
    changed
}

/// The last line of a card: what is wrong, or else what to do next.
pub(super) fn verdict(ui: &mut Ui, note: &str, error: Option<&str>) {
    let p = theme::palette(ui);
    let (text, color) = match error {
        Some(error) => (error, p.bad),
        None => (note, p.muted),
    };
    widgets::small(ui, text, color);
}

pub(super) fn result_card(
    ui: &mut Ui,
    title: &str,
    value: String,
    unit: &str,
    rows: &[(String, String)],
    note: &str,
    error: Option<&str>,
) {
    let p = theme::palette(ui);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        widgets::caption(ui, title);
        ui.horizontal(|ui| {
            let copyable = format!("{value} {unit}");
            let number = ui.add(
                egui::Label::new(
                    RichText::new(&value)
                        .size(T_READOUT)
                        .monospace()
                        .color(p.text),
                )
                .sense(egui::Sense::click()),
            );
            if number.clicked() {
                ui.ctx().copy_text(copyable.clone());
            }
            number.on_hover_text("Click to copy").context_menu(|ui| {
                ui.set_min_width(150.0);
                if ui.button("Copy value").clicked() {
                    ui.ctx().copy_text(copyable.clone());
                    ui.close();
                }
            });
            widgets::caption(ui, unit);
        });
        ui.add_space(SP_SM);
        for (key, val) in rows {
            ui.horizontal(|ui| {
                widgets::caption(ui, key);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(val).size(T_LABEL).monospace().color(p.text));
                });
            });
        }
        ui.add_space(SP_SM);
        verdict(ui, note, error);
    });
}

/// At least `decimals` places, and enough of them that a non-zero value never
/// reads as zero.
pub(super) fn fmt(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let magnitude = value.abs();
    if magnitude == 0.0 {
        return format!("{:.*}", decimals, 0.0);
    }
    if magnitude < 1e-4 {
        return format!("{value:.2e}");
    }
    let significant = (1 - magnitude.log10().floor() as i32).max(0) as usize;
    format!("{:.*}", decimals.max(significant), value)
}

/// A volume in mL, shown in µL below 1 mL.
pub(super) fn volume(ml: f64) -> String {
    if !ml.is_finite() {
        "—".to_owned()
    } else if ml != 0.0 && ml.abs() < 1.0 {
        format!("{} µL", fmt(ml * 1000.0, 1))
    } else {
        format!("{} mL", fmt(ml, 2))
    }
}

/// Drops the floating-point residue of a subtraction, including `-0.0`.
pub(super) fn snap(value: f64) -> f64 {
    if value.abs() < 1e-9 { 0.0 } else { value }
}

pub(super) fn positive(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v > 0.0)
}

pub(super) fn non_negative(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v >= 0.0)
}

/// The smallest volume worth pipetting is 0.5 µL; each text says what to do
/// about one below it.
pub(super) const TOO_SMALL: &str = "Below 0.5 µL is not pipettable: dilute the stock first.";
pub(super) const CELLS_TOO_SMALL: &str = "Below 0.5 µL is not pipettable: dilute the cells first.";
pub(super) const SERIES_TOO_SMALL: &str =
    "Below 0.5 µL is not pipettable: raise the volume or lower the factor.";

pub(super) fn too_small(ul: f64) -> bool {
    ul > 0.0 && ul < 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_values_never_read_as_zero() {
        assert_eq!(fmt(0.018, 2), "0.018");
        assert_eq!(fmt(0.00001, 4), "1.00e-5");
        assert_eq!(fmt(45.0, 1), "45.0");
        assert_eq!(volume(0.018), "18.0 µL");
        assert_eq!(volume(snap(-1e-15)), "0.00 mL");
    }
}
