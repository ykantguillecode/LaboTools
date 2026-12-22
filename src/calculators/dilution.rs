//! C₁V₁ = C₂V₂.

use egui::Ui;

use super::parts::{
    TOO_SMALL, fmt, input_group, layout, number, positive, result_card, snap, too_small, volume,
};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Dilution {
    pub stock: f64,
    pub working: f64,
    pub final_volume_ml: f64,
}

impl Default for Dilution {
    fn default() -> Self {
        Self {
            stock: 1000.0,
            working: 10.0,
            final_volume_ml: 100.0,
        }
    }
}

impl Dilution {
    fn error(&self) -> Option<&'static str> {
        if !positive(&[self.stock, self.working, self.final_volume_ml]) {
            Some("Concentrations and volume must be above zero.")
        } else if self.working > self.stock {
            Some("The working concentration must be below the stock concentration.")
        } else {
            None
        }
    }

    fn stock_ml(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.working * self.final_volume_ml / self.stock
    }

    fn diluent_ml(&self) -> f64 {
        snap(self.final_volume_ml - self.stock_ml())
    }

    fn factor(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.stock / self.working
    }

    fn warning(&self) -> Option<&'static str> {
        (too_small(self.stock_ml() * 1000.0) || too_small(self.diluent_ml() * 1000.0))
            .then_some(TOO_SMALL)
    }
}

pub fn show(ui: &mut Ui, state: &mut Dilution) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Dilution", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 1.0, "");
                number(ui, "Working concentration", &mut state.working, 0.1, "");
                number(ui, "Final volume", &mut state.final_volume_ml, 1.0, " mL");
                widgets::caption(ui, "C₁V₁ = C₂V₂. Concentrations can be any matching unit.");
            });
        },
        |ui, state| {
            result_card(
                ui,
                "Stock to add",
                fmt(state.stock_ml() * 1000.0, 1),
                "µL",
                &[
                    ("Diluent".to_owned(), volume(state.diluent_ml())),
                    (
                        "Dilution factor".to_owned(),
                        format!("{}×", fmt(state.factor(), 2)),
                    ),
                ],
                "Add the stock to part of the diluent, then bring to the final volume.",
                state.error().or(state.warning()),
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn dilution_above_the_stock_gives_no_diluent() {
        let state = Dilution {
            stock: 1.0,
            working: 2.0,
            final_volume_ml: 1.0,
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "must be below the stock"), 1);
        assert_eq!(count(&h, "0.00"), 0);
    }

    #[test]
    fn dilution_warns_below_half_a_microlitre() {
        let state = Dilution {
            stock: 1000.0,
            working: 0.1,
            final_volume_ml: 1.0,
        };
        assert_eq!(count(&draw(state, show), TOO_SMALL), 1);
    }
}
