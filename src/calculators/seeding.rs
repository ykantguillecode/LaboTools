//! Cells and medium per well.

use egui::Ui;

use super::parts::{
    CELLS_TOO_SMALL, fmt, input_group, layout, non_negative, number, positive, result_card, short,
    snap, too_small, volume,
};
use crate::widgets;

#[derive(Clone, Debug)]
pub struct Seeding {
    pub cells_per_ml: f64,
    pub cells_per_well: f64,
    pub wells: u32,
    pub well_volume_ml: f64,
}

impl Default for Seeding {
    fn default() -> Self {
        Self {
            cells_per_ml: 1_000_000.0,
            cells_per_well: 100_000.0,
            wells: 6,
            well_volume_ml: 2.0,
        }
    }
}

impl Seeding {
    fn error(&self) -> Option<&'static str> {
        let valid = positive(&[self.cells_per_ml, self.well_volume_ml])
            && non_negative(&[self.cells_per_well]);
        (!valid).then_some(
            "Concentration and well volume must be above zero; cells cannot be negative.",
        )
    }

    fn wells_shown(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.wells as f64
    }

    fn total_cells(&self) -> f64 {
        self.cells_per_well * self.wells_shown()
    }

    /// µL of cell suspension in each well.
    fn suspension_ul(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.cells_per_well / self.cells_per_ml * 1000.0
    }

    fn total_suspension_ml(&self) -> f64 {
        self.total_cells() / self.cells_per_ml
    }

    /// Well volume left for medium; negative when the suspension does not fit.
    fn spare_ml(&self) -> f64 {
        snap(self.well_volume_ml - self.suspension_ul() / 1000.0)
    }

    fn medium_ml(&self) -> f64 {
        let spare = self.spare_ml();
        if spare < 0.0 { f64::NAN } else { spare }
    }

    fn total_medium_ml(&self) -> f64 {
        self.medium_ml() * self.wells_shown()
    }

    fn warning(&self) -> Option<&'static str> {
        if self.spare_ml() < 0.0 {
            Some("The suspension alone exceeds the well volume. Concentrate the cells first.")
        } else {
            too_small(self.suspension_ul()).then_some(CELLS_TOO_SMALL)
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Seeding) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Seeding", |ui| {
                number(
                    ui,
                    "Cell concentration",
                    &mut state.cells_per_ml,
                    10_000.0,
                    " cells/mL",
                );
                number(
                    ui,
                    "Cells per well",
                    &mut state.cells_per_well,
                    1_000.0,
                    " cells",
                );
                widgets::field(ui, "Wells", |ui| {
                    let drag = egui::DragValue::new(&mut state.wells)
                        .range(1..=384)
                        .speed(1.0);
                    short(ui, drag);
                });
                number(ui, "Medium per well", &mut state.well_volume_ml, 0.1, " mL");
            });
        },
        |ui, state| {
            result_card(
                ui,
                "Cell suspension per well",
                fmt(state.suspension_ul(), 1),
                "µL",
                &[
                    ("Medium per well".to_owned(), volume(state.medium_ml())),
                    ("Total cells".to_owned(), fmt(state.total_cells(), 0)),
                    (
                        "Total suspension".to_owned(),
                        volume(state.total_suspension_ml()),
                    ),
                    ("Total medium".to_owned(), volume(state.total_medium_ml())),
                ],
                "Pipette the suspension into the medium and mix by gentle rocking.",
                state.error().or_else(|| state.warning()),
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};
    use egui_kittest::kittest::Queryable;

    #[test]
    fn seeding_rejects_a_missing_concentration() {
        let state = Seeding {
            cells_per_ml: 0.0,
            ..Seeding::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "0.00 mL"), 0);
    }

    #[test]
    fn long_seeding_inputs_stay_aligned() {
        let state = Seeding {
            cells_per_ml: 1_000_000_000_000.0,
            ..Seeding::default()
        };
        let h = draw(state, show);
        let lefts: Vec<f32> = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .map(|node| node.rect().left())
            .collect();
        assert_eq!(lefts.len(), 4);
        assert!(
            lefts.iter().all(|x| (x - lefts[0]).abs() < 0.5),
            "{lefts:?}"
        );
    }
}
