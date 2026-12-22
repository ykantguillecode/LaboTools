//! Mass to weigh for a solution.

use egui::Ui;

use super::parts::{fmt, input_group, layout, number, positive, result_card};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Molarity {
    pub molarity: f64,
    pub volume_ml: f64,
    pub mw: f64,
}

impl Default for Molarity {
    fn default() -> Self {
        Self {
            molarity: 0.1,
            volume_ml: 100.0,
            mw: 58.44,
        }
    }
}

impl Molarity {
    fn error(&self) -> Option<&'static str> {
        (!positive(&[self.molarity, self.volume_ml, self.mw]))
            .then_some("Concentration, volume and molecular weight must be above zero.")
    }

    fn mass_mg(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.molarity * (self.volume_ml / 1000.0) * self.mw * 1000.0
    }
}

pub fn show(ui: &mut Ui, state: &mut Molarity) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Solution", |ui| {
                number(ui, "Target concentration", &mut state.molarity, 0.01, " M");
                number(ui, "Final volume", &mut state.volume_ml, 1.0, " mL");
                number(ui, "Molecular weight", &mut state.mw, 0.01, " g/mol");
                widgets::caption(ui, "Mass = molarity × volume (L) × molecular weight.");
            });
        },
        |ui, state| {
            let error = state.error();
            let shown = |v: f64| if error.is_some() { f64::NAN } else { v };
            let mass_mg = state.mass_mg();
            result_card(
                ui,
                "Mass to weigh",
                fmt(mass_mg, 2),
                "mg",
                &[
                    (
                        "In grams".to_owned(),
                        format!("{} g", fmt(mass_mg / 1000.0, 4)),
                    ),
                    (
                        "Solution".to_owned(),
                        format!(
                            "{} mL at {} M",
                            fmt(shown(state.volume_ml), 1),
                            fmt(shown(state.molarity), 4)
                        ),
                    ),
                ],
                "Dissolve in about 80% of the final volume, then top up to the mark.",
                error,
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn a_tiny_molarity_stays_in_its_input() {
        let state = Molarity {
            molarity: 0.00001,
            ..Molarity::default()
        };
        let h = draw(state, show);
        assert_eq!(h.state().molarity, 0.00001);
        assert!(count(&h, "1.00e-5 M") > 0);
    }

    #[test]
    fn molarity_rejects_impossible_inputs() {
        for bad in [-1.0, 0.0, f64::NAN, f64::INFINITY] {
            let state = Molarity {
                volume_ml: bad,
                ..Molarity::default()
            };
            let h = draw(state, show);
            assert_eq!(count(&h, "must be above zero"), 1, "{bad}");
            assert_eq!(count(&h, "— g"), 1, "{bad}");
        }
    }
}
