//! Nucleic acid quantification from absorbance.

use egui::Ui;

use super::parts::{fmt, input_group, layout, non_negative, number, positive, result_card};
use crate::widgets;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NucleicKind {
    #[default]
    DsDna,
    SsDna,
    Rna,
}

impl NucleicKind {
    const ALL: [Self; 3] = [Self::DsDna, Self::SsDna, Self::Rna];

    fn factor(self) -> f64 {
        match self {
            Self::DsDna => 50.0,
            Self::SsDna => 33.0,
            Self::Rna => 40.0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::DsDna => "Double-stranded DNA (50)",
            Self::SsDna => "Single-stranded DNA (33)",
            Self::Rna => "RNA (40)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Nucleic {
    pub kind: NucleicKind,
    pub a260: f64,
    pub a280: f64,
    pub dilution: f64,
    pub volume_ul: f64,
}

impl Default for Nucleic {
    fn default() -> Self {
        Self {
            kind: NucleicKind::DsDna,
            a260: 1.0,
            a280: 0.55,
            dilution: 1.0,
            volume_ul: 50.0,
        }
    }
}

impl Nucleic {
    fn error(&self) -> Option<&'static str> {
        let valid =
            non_negative(&[self.a260, self.a280]) && positive(&[self.dilution, self.volume_ul]);
        (!valid).then_some(
            "Absorbances cannot be negative; dilution factor and volume must be above zero.",
        )
    }

    fn factor(&self) -> f64 {
        if self.error().is_some() {
            return f64::NAN;
        }
        self.kind.factor()
    }

    /// ng/µL.
    fn concentration(&self) -> f64 {
        self.a260 * self.factor() * self.dilution
    }

    fn yield_ug(&self) -> f64 {
        self.concentration() * self.volume_ul / 1000.0
    }

    /// A260/A280.
    fn ratio(&self) -> f64 {
        if self.error().is_none() && self.a280 > 0.0 {
            self.a260 / self.a280
        } else {
            f64::NAN
        }
    }

    fn ratio_note(&self) -> &'static str {
        let ratio = self.ratio();
        if !ratio.is_finite() {
            "Enter an A280 value for the purity ratio."
        } else if ratio < 1.7 {
            "Ratio below 1.7: protein or phenol carry-over is likely."
        } else if ratio > 2.1 {
            "Ratio above 2.1: check for RNA carry-over in DNA preps."
        } else {
            "Ratio is in the expected range."
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Nucleic) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Absorbance", |ui| {
                widgets::combo(
                    ui,
                    "Sample type",
                    "nucleic-kind",
                    &mut state.kind,
                    &NucleicKind::ALL.map(|kind| (kind, kind.label())),
                );
                number(ui, "A260", &mut state.a260, 0.01, "");
                number(ui, "A280", &mut state.a280, 0.01, "");
                number(ui, "Dilution factor", &mut state.dilution, 1.0, "×");
                number(ui, "Sample volume", &mut state.volume_ul, 1.0, " µL");
            });
        },
        |ui, state| {
            result_card(
                ui,
                "Concentration",
                fmt(state.concentration(), 1),
                "ng/µL",
                &[
                    (
                        "Total yield".to_owned(),
                        format!("{} µg", fmt(state.yield_ug(), 2)),
                    ),
                    ("A260/A280".to_owned(), fmt(state.ratio(), 2)),
                    ("Factor used".to_owned(), fmt(state.factor(), 0)),
                ],
                state.ratio_note(),
                state.error(),
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn negative_absorbance_is_rejected() {
        let state = Nucleic {
            a260: -0.1,
            ..Nucleic::default()
        };
        let h = draw(state, show);
        assert_eq!(count(&h, "cannot be negative"), 1);
        assert_eq!(count(&h, "— µg"), 1);
    }
}
