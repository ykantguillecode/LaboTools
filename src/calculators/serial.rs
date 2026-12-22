//! Serial dilution series.

use egui::{RichText, Ui, vec2};

use super::parts::{
    SERIES_TOO_SMALL, fmt, input_group, layout, number, positive, short, too_small, verdict, volume,
};
use crate::theme::{self, SP_LG, SP_SM, T_LABEL};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Serial {
    pub stock: f64,
    pub factor: f64,
    pub steps: u32,
    pub volume_ml: f64,
    pub unit: String,
}

impl Default for Serial {
    fn default() -> Self {
        Self {
            stock: 1000.0,
            factor: 10.0,
            steps: 5,
            volume_ml: 1.0,
            unit: "µg/mL".to_owned(),
        }
    }
}

impl Serial {
    fn error(&self) -> Option<&'static str> {
        let valid =
            positive(&[self.stock, self.volume_ml]) && self.factor.is_finite() && self.factor > 1.0;
        (!valid).then_some("Stock and volume must be above zero, and the factor above 1.")
    }

    fn factor_used(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.factor
    }

    fn transfer_ml(&self) -> f64 {
        self.volume_ml / self.factor_used()
    }

    fn diluent_ml(&self) -> f64 {
        self.volume_ml - self.transfer_ml()
    }

    fn concentration(&self, step: u32) -> f64 {
        self.stock / self.factor_used().powi(step as i32)
    }

    fn warning(&self) -> Option<&'static str> {
        (too_small(self.transfer_ml() * 1000.0) || too_small(self.diluent_ml() * 1000.0))
            .then_some(SERIES_TOO_SMALL)
    }
}

pub fn show(ui: &mut Ui, state: &mut Serial) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Series", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 10.0, "");
                number(ui, "Dilution factor", &mut state.factor, 1.0, "×");
                widgets::field(ui, "Steps", |ui| {
                    short(ui, egui::DragValue::new(&mut state.steps).range(1..=12));
                });
                number(ui, "Volume each", &mut state.volume_ml, 0.1, " mL");
                widgets::field(ui, "Concentration unit", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.unit)
                            .desired_width(f32::INFINITY)
                            .hint_text("µg/mL"),
                    );
                });
            });
        },
        |ui, state| {
            let p = theme::palette(ui);
            let transfer = state.transfer_ml();

            widgets::card(ui, |ui| {
                ui.set_width(ui.available_width());
                widgets::small(ui, "Dilution series", p.muted);
                widgets::small(
                    ui,
                    format!(
                        "Transfer {} into {} diluent, {} times.",
                        volume(transfer),
                        volume(state.diluent_ml()),
                        state.steps
                    ),
                    p.text,
                );
                ui.add_space(SP_SM);
                egui::Grid::new("serial-table")
                    .num_columns(3)
                    .spacing(vec2(SP_LG, SP_SM))
                    .show(ui, |ui| {
                        widgets::small(ui, "Tube", p.muted);
                        widgets::small(ui, "Transfer", p.muted);
                        widgets::small(ui, "Concentration", p.muted);
                        ui.end_row();
                        for step in 1..=state.steps {
                            widgets::small(ui, format!("{step}"), p.muted);
                            ui.label(
                                RichText::new(volume(transfer))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    fmt(state.concentration(step), 2),
                                    state.unit
                                ))
                                .size(T_LABEL)
                                .monospace()
                                .color(p.text),
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(SP_SM);
                verdict(
                    ui,
                    "Tube 0 is the stock. Change tips between transfers.",
                    state.error().or_else(|| state.warning()),
                );
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn the_serial_table_matches_its_sentence() {
        let state = Serial {
            volume_ml: 0.003,
            factor: 10.0,
            steps: 3,
            ..Serial::default()
        };
        assert_eq!(count(&draw(state, show), "0.30 µL"), 4);
    }

    #[test]
    fn a_serial_factor_of_one_is_rejected() {
        let state = Serial {
            factor: 1.0,
            ..Serial::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "factor above 1"), 1);
        assert_eq!(count(&h, "Transfer — into — diluent"), 1);
    }
}
