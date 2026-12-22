//! Ligation set-up.

use egui::{Ui, vec2};

use super::parts::{
    TOO_SMALL, fmt, input_group, layout, non_negative, number, positive, result_card, snap,
    too_small,
};
use crate::theme::{SP_LG, SP_MD, SP_SM};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Ligation {
    pub vector_ng: f64,
    pub vector_bp: f64,
    pub insert_bp: f64,
    /// Insert molecules per vector molecule.
    pub ratio: f64,
    pub total_ul: f64,
    pub vector_stock: f64,
    pub insert_stock: f64,
    pub ligase_ul: f64,
}

impl Default for Ligation {
    fn default() -> Self {
        Self {
            vector_ng: 50.0,
            vector_bp: 5000.0,
            insert_bp: 1000.0,
            ratio: 3.0,
            total_ul: 20.0,
            vector_stock: 50.0,
            insert_stock: 30.0,
            ligase_ul: 1.0,
        }
    }
}

/// Picomoles of `ng` nanograms of double-stranded DNA of `bp` base pairs.
fn dsdna_pmol(ng: f64, bp: f64) -> f64 {
    ng * 1000.0 / (bp * 617.96 + 36.04)
}

impl Ligation {
    fn error(&self) -> Option<&'static str> {
        let valid = positive(&[
            self.vector_ng,
            self.vector_bp,
            self.insert_bp,
            self.ratio,
            self.total_ul,
            self.vector_stock,
            self.insert_stock,
        ]) && non_negative(&[self.ligase_ul]);
        (!valid).then_some(
            "Masses, lengths, ratio, stocks and volume must be above zero; ligase cannot be negative.",
        )
    }

    /// `value`, or NaN while the inputs cannot be used.
    fn checked(&self, value: f64) -> f64 {
        if self.error().is_some() {
            f64::NAN
        } else {
            value
        }
    }

    fn insert_ng(&self, ratio: f64) -> f64 {
        self.checked(self.vector_ng * self.insert_bp / self.vector_bp * ratio)
    }

    fn insert_ul(&self, ratio: f64) -> f64 {
        self.insert_ng(ratio) / self.insert_stock
    }

    fn vector_ul(&self) -> f64 {
        self.checked(self.vector_ng / self.vector_stock)
    }

    /// 10x ligase buffer.
    fn buffer_ul(&self) -> f64 {
        self.checked(self.total_ul / 10.0)
    }

    fn ligase(&self) -> f64 {
        self.checked(self.ligase_ul)
    }

    /// Negative when the components do not fit in the reaction.
    fn water_ul(&self) -> f64 {
        snap(
            self.total_ul
                - self.vector_ul()
                - self.insert_ul(self.ratio)
                - self.buffer_ul()
                - self.ligase(),
        )
    }

    fn vector_pmol(&self) -> f64 {
        self.checked(dsdna_pmol(self.vector_ng, self.vector_bp))
    }

    fn insert_pmol(&self) -> f64 {
        dsdna_pmol(self.insert_ng(self.ratio), self.insert_bp)
    }

    fn warning(&self) -> Option<String> {
        let water = self.water_ul();
        if water < 0.0 {
            Some(format!(
                "Components exceed the reaction by {} µL.",
                fmt(-water, 2)
            ))
        } else if too_small(self.vector_ul()) || too_small(self.insert_ul(self.ratio)) {
            Some(TOO_SMALL.to_owned())
        } else {
            None
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Ligation) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "DNA", |ui| {
                number(ui, "Vector mass", &mut state.vector_ng, 1.0, " ng");
                number(ui, "Vector length", &mut state.vector_bp, 50.0, " bp");
                number(ui, "Insert length", &mut state.insert_bp, 50.0, " bp");
                number(ui, "Insert : vector (molar)", &mut state.ratio, 0.1, " : 1");
                number(ui, "Vector stock", &mut state.vector_stock, 1.0, " ng/µL");
                number(ui, "Insert stock", &mut state.insert_stock, 1.0, " ng/µL");
                number(ui, "Reaction volume", &mut state.total_ul, 1.0, " µL");
                number(ui, "Ligase", &mut state.ligase_ul, 0.1, " µL");
            });
        },
        |ui, state| {
            let error = state.error().map(str::to_owned).or_else(|| state.warning());
            let ul = |v: f64| format!("{} µL", fmt(v, 2));
            let water = state.water_ul();
            let water_shown = if water < 0.0 { f64::NAN } else { water };
            result_card(
                ui,
                "Insert to add",
                fmt(state.insert_ng(state.ratio), 1),
                "ng",
                &[
                    ("Insert volume".to_owned(), ul(state.insert_ul(state.ratio))),
                    ("Vector volume".to_owned(), ul(state.vector_ul())),
                    ("10x buffer".to_owned(), ul(state.buffer_ul())),
                    ("Ligase".to_owned(), ul(state.ligase())),
                    ("Water".to_owned(), ul(water_shown)),
                    (
                        "Vector amount".to_owned(),
                        format!("{} pmol", fmt(state.vector_pmol(), 5)),
                    ),
                    (
                        "Insert amount".to_owned(),
                        format!("{} pmol", fmt(state.insert_pmol(), 5)),
                    ),
                ],
                "Keep a vector-only tube as the background control.",
                error.as_deref(),
            );
            ui.add_space(SP_MD);
            egui::Grid::new("ligation-ratios")
                .num_columns(3)
                .spacing(vec2(SP_LG, SP_SM))
                .show(ui, |ui| {
                    for head in ["Insert : vector", "Insert mass", "Insert volume"] {
                        widgets::caption(ui, head);
                    }
                    ui.end_row();
                    for ratio in [1.0, 3.0, 5.0] {
                        ui.monospace(format!("{ratio}:1"));
                        ui.monospace(format!("{} ng", fmt(state.insert_ng(ratio), 1)));
                        ui.monospace(ul(state.insert_ul(ratio)));
                        ui.end_row();
                    }
                });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};
    use egui_kittest::kittest::Queryable;

    #[test]
    fn ligation_ratios_read_insert_to_vector() {
        let h = draw(Ligation::default(), show);
        for label in ["1:1", "3:1", "5:1"] {
            assert_eq!(h.query_all_by_label(label).count(), 1, "{label}");
        }
    }

    #[test]
    fn ligation_matches_the_reference_table() {
        let l = Ligation::default();
        assert_eq!((l.insert_ng(3.0), l.insert_ng(1.0)), (30.0, 10.0));
        assert!((dsdna_pmol(50.0, 5000.0) - 0.01618).abs() < 5e-6);
        assert!((dsdna_pmol(30.0, 1000.0) - 0.04854).abs() < 5e-6);
        assert_eq!(
            (l.vector_ul(), l.buffer_ul(), l.ligase_ul, l.water_ul()),
            (1.0, 2.0, 1.0, 15.0)
        );
    }

    #[test]
    fn a_ligation_that_cannot_fit_or_be_computed_says_so() {
        let full = Ligation {
            total_ul: 3.0,
            ..Ligation::default()
        };
        let h = draw(full, show);
        assert_eq!(count(&h, "exceed the reaction by 0.30 µL"), 1);
        let zero = Ligation {
            insert_stock: 0.0,
            ..Ligation::default()
        };
        let h = draw(zero, show);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "NaN") + count(&h, "inf "), 0);
    }
}
