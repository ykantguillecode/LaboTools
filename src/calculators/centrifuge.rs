//! Rotor speed and relative centrifugal force.

use egui::Ui;

use super::parts::{fmt, input_group, layout, number, positive, result_card};
use crate::theme::SP_SM;
use crate::widgets;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CentrifugeMode {
    #[default]
    RpmToRcf,
    RcfToRpm,
}

impl CentrifugeMode {
    const ALL: [(Self, &'static str); 2] =
        [(Self::RpmToRcf, "RPM → RCF"), (Self::RcfToRpm, "RCF → RPM")];
}

#[derive(Clone, Debug)]
pub struct Centrifuge {
    pub mode: CentrifugeMode,
    pub radius_cm: f64,
    pub rpm: f64,
    pub rcf: f64,
}

impl Default for Centrifuge {
    fn default() -> Self {
        Self {
            mode: CentrifugeMode::RpmToRcf,
            radius_cm: 10.0,
            rpm: 3000.0,
            rcf: 1000.0,
        }
    }
}

/// RCF = `K` × radius (cm) × rpm².
const K: f64 = 1.118e-5;

impl Centrifuge {
    fn error(&self) -> Option<&'static str> {
        let input = match self.mode {
            CentrifugeMode::RpmToRcf => self.rpm,
            CentrifugeMode::RcfToRpm => self.rcf,
        };
        (!positive(&[self.radius_cm, input]))
            .then_some("Radius and speed or force must be above zero.")
    }

    /// Relative centrifugal force, typed or worked out.
    fn force(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        match self.mode {
            CentrifugeMode::RpmToRcf => K * self.radius_cm * self.rpm * self.rpm,
            CentrifugeMode::RcfToRpm => self.rcf,
        }
    }

    /// Rpm, typed or worked out.
    fn speed(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        match self.mode {
            CentrifugeMode::RpmToRcf => self.rpm,
            CentrifugeMode::RcfToRpm => (self.rcf / (K * self.radius_cm)).sqrt(),
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Centrifuge) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Rotor", |ui| {
                widgets::tabs(ui, &mut state.mode, &CentrifugeMode::ALL);
                ui.add_space(SP_SM);
                number(ui, "Rotor radius", &mut state.radius_cm, 0.1, " cm");
                match state.mode {
                    CentrifugeMode::RpmToRcf => {
                        number(ui, "Speed", &mut state.rpm, 10.0, " rpm");
                    }
                    CentrifugeMode::RcfToRpm => {
                        number(
                            ui,
                            "Relative centrifugal force",
                            &mut state.rcf,
                            10.0,
                            " × g",
                        );
                    }
                }
                widgets::caption(
                    ui,
                    "Measure the radius from the spindle centre to the bottom of the tube.",
                );
            });
        },
        |ui, state| {
            let error = state.error();
            let (rcf, rpm) = (state.force(), state.speed());
            let radius = if error.is_some() {
                f64::NAN
            } else {
                state.radius_cm
            };
            let note = if rpm > 15_000.0 {
                "Above 15,000 rpm: check the rotor and tube ratings."
            } else {
                "RCF = 11.18 × radius (cm) × (rpm in thousands)²."
            };
            let (title, value, unit, other) = match state.mode {
                CentrifugeMode::RpmToRcf => (
                    "Relative centrifugal force",
                    fmt(rcf, 0),
                    "× g",
                    ("Speed".to_owned(), format!("{} rpm", fmt(rpm, 0))),
                ),
                CentrifugeMode::RcfToRpm => (
                    "Speed",
                    fmt(rpm, 0),
                    "rpm",
                    ("RCF".to_owned(), format!("{} × g", fmt(rcf, 0))),
                ),
            };
            result_card(
                ui,
                title,
                value,
                unit,
                &[
                    other,
                    ("Radius".to_owned(), format!("{} cm", fmt(radius, 1))),
                ],
                note,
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
    fn rcf_to_rpm_reads_out_the_speed() {
        let state = Centrifuge {
            mode: CentrifugeMode::RcfToRpm,
            radius_cm: 10.0,
            rcf: 1118.0,
            ..Centrifuge::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "3162"), 1);
        assert_eq!(count(&h, "1118 × g"), 1);
        assert_eq!(count(&h, "3162 rpm"), 0);
    }

    #[test]
    fn centrifuge_rejects_a_negative_radius() {
        let state = Centrifuge {
            radius_cm: -1.0,
            ..Centrifuge::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "— rpm"), 1);
    }
}
