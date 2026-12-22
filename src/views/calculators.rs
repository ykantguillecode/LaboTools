//! Bench calculations. Inputs are kept in memory, results are computed live.

use egui::{RichText, vec2};

use crate::app::UiState;
use crate::model::Lab;
use crate::theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalcTab {
    #[default]
    Molarity,
    Dilution,
    Nucleic,
    Primer,
    Pcr,
    Seeding,
    Centrifuge,
    Serial,
}

impl CalcTab {
    pub const ALL: [(Self, &'static str); 8] = [
        (Self::Molarity, "Molarity"),
        (Self::Dilution, "Dilution"),
        (Self::Nucleic, "Nucleic acid"),
        (Self::Primer, "Primer Tm"),
        (Self::Pcr, "PCR mix"),
        (Self::Seeding, "Seeding"),
        (Self::Centrifuge, "Centrifuge"),
        (Self::Serial, "Serial dilution"),
    ];
}

#[derive(Clone, Debug)]
pub struct CalcState {
    pub tab: CalcTab,
    pub molarity: Molarity,
    pub dilution: Dilution,
    pub nucleic: Nucleic,
    pub primer: Primer,
    pub pcr: Pcr,
    pub seeding: Seeding,
    pub centrifuge: Centrifuge,
    pub serial: Serial,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            tab: CalcTab::Molarity,
            molarity: Molarity::default(),
            dilution: Dilution::default(),
            nucleic: Nucleic::default(),
            primer: Primer::default(),
            pcr: Pcr::default(),
            seeding: Seeding::default(),
            centrifuge: Centrifuge::default(),
            serial: Serial::default(),
        }
    }
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NucleicKind {
    #[default]
    DsDna,
    SsDna,
    Rna,
}

impl NucleicKind {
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

#[derive(Clone, Debug)]
pub struct Primer {
    pub sequence: String,
}

impl Default for Primer {
    fn default() -> Self {
        Self {
            sequence: "AGCGGTACCGT".to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pcr {
    pub reactions: u32,
    pub total_volume: f64,
    pub overage_percent: f64,
    pub buffer: f64,
    pub dntp: f64,
    pub forward: f64,
    pub reverse: f64,
    pub template: f64,
    pub polymerase: f64,
}

impl Default for Pcr {
    fn default() -> Self {
        Self {
            reactions: 10,
            total_volume: 20.0,
            overage_percent: 10.0,
            buffer: 2.0,
            dntp: 0.4,
            forward: 0.5,
            reverse: 0.5,
            template: 1.0,
            polymerase: 0.2,
        }
    }
}

impl Pcr {
    fn water(&self) -> f64 {
        self.total_volume
            - (self.buffer
                + self.dntp
                + self.forward
                + self.reverse
                + self.template
                + self.polymerase)
    }
}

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

pub fn show(ui: &mut egui::Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let _ = (lab, dirty);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(26, 20))
                .show(ui, |ui| {
                    theme::cap_content(ui, 1040.0);
                    theme::page_header(
                        ui,
                        "Calculators",
                        "Bench arithmetic with units already in the answer.",
                        |ui| {
                            ui.label(
                                RichText::new("Inputs are not written to the lab file")
                                    .size(10.5)
                                    .color(theme::palette(ui).muted),
                            );
                        },
                    );

                    theme::tabs(ui, &mut st.calc.tab, &CalcTab::ALL);
                    ui.add_space(18.0);

                    match st.calc.tab {
                        CalcTab::Molarity => molarity(ui, &mut st.calc.molarity),
                        CalcTab::Dilution => dilution(ui, &mut st.calc.dilution),
                        CalcTab::Nucleic => nucleic(ui, &mut st.calc.nucleic),
                        CalcTab::Primer => primer(ui, &mut st.calc.primer),
                        CalcTab::Pcr => pcr(ui, &mut st.calc.pcr),
                        CalcTab::Seeding => seeding(ui, &mut st.calc.seeding),
                        CalcTab::Centrifuge => centrifuge(ui, &mut st.calc.centrifuge),
                        CalcTab::Serial => serial(ui, &mut st.calc.serial),
                    }

                    ui.add_space(18.0);
                    theme::caption(
                        ui,
                        "Double-check unit conventions and stock concentrations before you weigh or pipette.",
                    );
                });
        });
}

fn layout(
    ui: &mut egui::Ui,
    inputs: impl FnOnce(&mut egui::Ui),
    results: impl FnOnce(&mut egui::Ui),
) {
    if ui.available_width() < 660.0 {
        inputs(ui);
        ui.add_space(12.0);
        results(ui);
    } else {
        ui.columns(2, |cols| {
            inputs(&mut cols[0]);
            results(&mut cols[1]);
        });
    }
}

fn input_card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(13.0).color(p.text));
        ui.add_space(8.0);
        add(ui);
    });
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut f64, speed: f64, suffix: &str) -> bool {
    let mut changed = false;
    theme::field(ui, label, |ui| {
        changed = ui
            .add(
                egui::DragValue::new(value)
                    .speed(speed)
                    .max_decimals(4)
                    .suffix(suffix),
            )
            .changed();
    });
    changed
}

fn result_card(
    ui: &mut egui::Ui,
    title: &str,
    value: String,
    unit: &str,
    rows: &[(String, String)],
    note: Option<&str>,
) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(11.0).color(p.muted));
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let copyable = format!("{value} {unit}");
            let number = ui.add(
                egui::Label::new(RichText::new(&value).size(27.0).monospace().color(p.text))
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
            ui.label(RichText::new(unit).size(12.0).color(p.muted));
        });
        ui.add_space(8.0);
        for (key, val) in rows {
            ui.horizontal(|ui| {
                ui.label(RichText::new(key).size(11.5).color(p.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(val).size(11.5).monospace().color(p.text));
                });
            });
        }
        if let Some(note) = note {
            ui.add_space(6.0);
            ui.label(RichText::new(note).size(10.5).color(p.muted));
        }
    });
}

fn fmt(value: f64, decimals: usize) -> String {
    if value.is_finite() {
        format!("{:.*}", decimals, value)
    } else {
        "—".to_owned()
    }
}

fn molarity(ui: &mut egui::Ui, state: &mut Molarity) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Solution", |ui| {
                number(ui, "Target concentration", &mut state.molarity, 0.01, " M");
                number(ui, "Final volume", &mut state.volume_ml, 1.0, " mL");
                number(ui, "Molecular weight", &mut state.mw, 0.01, " g/mol");
                theme::caption(ui, "Mass = molarity × volume (L) × molecular weight.");
            });
        },
        move |ui| {
            let state = &snapshot;
            let mass_mg = state.molarity * (state.volume_ml / 1000.0) * state.mw * 1000.0;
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
                            fmt(state.volume_ml, 1),
                            fmt(state.molarity, 4)
                        ),
                    ),
                ],
                Some("Dissolve in about 80% of the final volume, then top up to the mark."),
            );
        },
    );
}

fn dilution(ui: &mut egui::Ui, state: &mut Dilution) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Dilution", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 1.0, "");
                number(ui, "Working concentration", &mut state.working, 0.1, "");
                number(ui, "Final volume", &mut state.final_volume_ml, 1.0, " mL");
                theme::caption(ui, "C₁V₁ = C₂V₂. Concentrations can be any matching unit.");
            });
        },
        move |ui| {
            let state = &snapshot;
            let v1 = if state.stock > 0.0 {
                state.working * state.final_volume_ml / state.stock
            } else {
                f64::NAN
            };
            let diluent = state.final_volume_ml - v1;
            let factor = if state.working > 0.0 {
                state.stock / state.working
            } else {
                f64::NAN
            };
            let valid = v1.is_finite() && v1 <= state.final_volume_ml + 1e-9;
            result_card(
                ui,
                "Stock to add",
                if valid {
                    fmt(v1 * 1000.0, 1)
                } else {
                    "—".to_owned()
                },
                "µL",
                &[
                    (
                        "Diluent".to_owned(),
                        format!("{} mL", fmt(diluent.max(0.0), 2)),
                    ),
                    ("Dilution factor".to_owned(), format!("{}×", fmt(factor, 2))),
                ],
                if valid {
                    Some("Add the stock to part of the diluent, then bring to the final volume.")
                } else {
                    Some("The working concentration must be below the stock concentration.")
                },
            );
        },
    );
}

fn nucleic(ui: &mut egui::Ui, state: &mut Nucleic) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Absorbance", |ui| {
                theme::combo(
                    ui,
                    "Sample type",
                    "nucleic-kind",
                    &mut state.kind,
                    &[
                        (NucleicKind::DsDna, NucleicKind::DsDna.label()),
                        (NucleicKind::SsDna, NucleicKind::SsDna.label()),
                        (NucleicKind::Rna, NucleicKind::Rna.label()),
                    ],
                );
                number(ui, "A260", &mut state.a260, 0.01, "");
                number(ui, "A280", &mut state.a280, 0.01, "");
                number(ui, "Dilution factor", &mut state.dilution, 1.0, "×");
                number(ui, "Sample volume", &mut state.volume_ul, 1.0, " µL");
            });
        },
        move |ui| {
            let state = &snapshot;
            let concentration = state.a260 * state.kind.factor() * state.dilution;
            let yield_ug = concentration * state.volume_ul / 1000.0;
            let ratio = if state.a280 > 0.0 {
                state.a260 / state.a280
            } else {
                f64::NAN
            };
            let ratio_note = if !ratio.is_finite() {
                "Enter an A280 value for the purity ratio."
            } else if ratio < 1.7 {
                "Ratio below 1.7: protein or phenol carry-over is likely."
            } else if ratio > 2.1 {
                "Ratio above 2.1: check for RNA carry-over in DNA preps."
            } else {
                "Ratio is in the expected range."
            };
            result_card(
                ui,
                "Concentration",
                fmt(concentration, 1),
                "ng/µL",
                &[
                    ("Total yield".to_owned(), format!("{} µg", fmt(yield_ug, 2))),
                    ("A260/A280".to_owned(), fmt(ratio, 2)),
                    ("Factor used".to_owned(), fmt(state.kind.factor(), 0)),
                ],
                Some(ratio_note),
            );
        },
    );
}

fn primer(ui: &mut egui::Ui, state: &mut Primer) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Sequence", |ui| {
                theme::field(ui, "5' to 3'", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.sequence)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("ACGT…"),
                    );
                });
                theme::caption(
                    ui,
                    "Wallace rule and the GC formula are estimates; confirm with your polymerase's calculator.",
                );
            });
        },
        move |ui| {
            let state = &snapshot;
            let seq = state
                .sequence
                .trim()
                .to_uppercase()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>();
            let invalid = seq
                .chars()
                .any(|c| !matches!(c, 'A' | 'C' | 'G' | 'T' | 'U' | 'N'));
            let length = seq.len();
            let gc = seq.chars().filter(|c| matches!(c, 'G' | 'C')).count();
            let at = seq.chars().filter(|c| matches!(c, 'A' | 'T' | 'U')).count();
            let wallace = 2.0 * at as f64 + 4.0 * gc as f64;
            let gc_formula = if length > 0 {
                64.9 + 41.0 * (gc as f64 - 16.4) / length as f64
            } else {
                f64::NAN
            };
            let gc_percent = if length > 0 {
                gc as f64 / length as f64 * 100.0
            } else {
                f64::NAN
            };
            let note = if invalid {
                "Sequence contains characters other than A, C, G, T, U or N."
            } else if length < 18 {
                "Short primers anneal less specifically; check the intended target."
            } else if gc_percent > 65.0 {
                "High GC content: secondary structure or hairpins are more likely."
            } else {
                "Estimates assume 50 mM salt. Verify experimentally."
            };
            result_card(
                ui,
                "Melting temperature",
                fmt(gc_formula, 1),
                "°C",
                &[
                    ("Wallace rule".to_owned(), format!("{} °C", fmt(wallace, 1))),
                    ("Length".to_owned(), format!("{length} nt")),
                    ("GC content".to_owned(), format!("{}%", fmt(gc_percent, 1))),
                ],
                Some(note),
            );
        },
    );
}

fn pcr(ui: &mut egui::Ui, state: &mut Pcr) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Reaction", |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        ui.label(
                            RichText::new("Reactions")
                                .size(11.0)
                                .color(theme::palette(ui).muted),
                        );
                        ui.add(egui::DragValue::new(&mut state.reactions).range(1..=384));
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        number(ui, "Volume each", &mut state.total_volume, 0.5, " µL");
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(110.0);
                        number(ui, "Overage", &mut state.overage_percent, 1.0, " %");
                    });
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Per reaction")
                        .size(11.0)
                        .color(theme::palette(ui).muted),
                );
                number(ui, "Buffer", &mut state.buffer, 0.1, " µL");
                number(ui, "dNTP mix", &mut state.dntp, 0.05, " µL");
                number(ui, "Forward primer", &mut state.forward, 0.05, " µL");
                number(ui, "Reverse primer", &mut state.reverse, 0.05, " µL");
                number(ui, "Template", &mut state.template, 0.1, " µL");
                number(ui, "Polymerase", &mut state.polymerase, 0.05, " µL");
                let water = state.water();
                theme::caption(
                    ui,
                    &format!(
                        "Water fills the remainder: {} µL per reaction.",
                        fmt(water, 2)
                    ),
                );
            });
        },
        move |ui| {
            let state = &snapshot;
            let p = theme::palette(ui);
            let reactions = state.reactions as f64;
            let scale = reactions * (1.0 + state.overage_percent / 100.0);
            let water = state.water();
            let total = state.total_volume;

            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Master mix").size(11.0).color(p.muted));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(fmt(total * scale, 1))
                            .size(27.0)
                            .monospace()
                            .color(p.text),
                    );
                    ui.label(RichText::new("µL total").size(12.0).color(p.muted));
                });
                ui.add_space(8.0);

                let rows = [
                    ("Buffer", state.buffer),
                    ("dNTP mix", state.dntp),
                    ("Forward primer", state.forward),
                    ("Reverse primer", state.reverse),
                    ("Template", state.template),
                    ("Polymerase", state.polymerase),
                    ("Water", water),
                ];
                egui::Grid::new("pcr-table")
                    .num_columns(3)
                    .spacing(vec2(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Component").size(10.5).color(p.muted));
                        ui.label(RichText::new("Per rxn").size(10.5).color(p.muted));
                        ui.label(RichText::new("Master mix").size(10.5).color(p.muted));
                        ui.end_row();
                        for (name, volume) in rows {
                            ui.label(RichText::new(name).size(11.5).color(p.text));
                            ui.label(
                                RichText::new(format!("{} µL", fmt(volume, 2)))
                                    .size(11.0)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!("{} µL", fmt(volume * scale, 1)))
                                    .size(11.0)
                                    .monospace()
                                    .color(p.text),
                            );
                            ui.end_row();
                        }
                    });

                ui.add_space(6.0);
                if water < 0.0 {
                    ui.label(
                        RichText::new(
                            "Components exceed the reaction volume. Lower a volume or raise the total.",
                        )
                        .size(10.5)
                        .color(p.bad),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            "Template is included above. Add it separately if you pool the master mix without it.",
                        )
                        .size(10.5)
                        .color(p.muted),
                    );
                }
            });
        },
    );
}

fn seeding(ui: &mut egui::Ui, state: &mut Seeding) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Seeding", |ui| {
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
                theme::field(ui, "Wells", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut state.wells)
                            .range(1..=384)
                            .speed(1.0),
                    );
                });
                number(ui, "Medium per well", &mut state.well_volume_ml, 0.1, " mL");
            });
        },
        move |ui| {
            let state = &snapshot;
            let total_cells = state.cells_per_well * state.wells as f64;
            let suspension_per_well = if state.cells_per_ml > 0.0 {
                state.cells_per_well / state.cells_per_ml * 1000.0
            } else {
                f64::NAN
            };
            let medium_per_well = state.well_volume_ml - suspension_per_well / 1000.0;
            let total_suspension = if state.cells_per_ml > 0.0 {
                total_cells / state.cells_per_ml
            } else {
                f64::NAN
            };
            result_card(
                ui,
                "Cell suspension per well",
                if suspension_per_well.is_finite() {
                    fmt(suspension_per_well, 1)
                } else {
                    "—".to_owned()
                },
                "µL",
                &[
                    (
                        "Medium per well".to_owned(),
                        format!("{} mL", fmt(medium_per_well.max(0.0), 2)),
                    ),
                    ("Total cells".to_owned(), format!("{}", fmt(total_cells, 0))),
                    (
                        "Total suspension".to_owned(),
                        format!("{} mL", fmt(total_suspension, 2)),
                    ),
                    (
                        "Total medium".to_owned(),
                        format!(
                            "{} mL",
                            fmt((medium_per_well.max(0.0)) * state.wells as f64, 2)
                        ),
                    ),
                ],
                if medium_per_well < 0.0 {
                    Some(
                        "The suspension alone exceeds the well volume. Concentrate the cells first.",
                    )
                } else {
                    Some("Pipette the suspension into the medium and mix by gentle rocking.")
                },
            );
        },
    );
}

fn centrifuge(ui: &mut egui::Ui, state: &mut Centrifuge) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Rotor", |ui| {
                theme::tabs(ui, &mut state.mode, &CentrifugeMode::ALL);
                ui.add_space(10.0);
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
                theme::caption(
                    ui,
                    "Measure the radius from the spindle centre to the bottom of the tube.",
                );
            });
        },
        move |ui| {
            let state = &snapshot;
            let k = 1.118e-5;
            let (rcf, rpm) = match state.mode {
                CentrifugeMode::RpmToRcf => {
                    let rcf = k * state.radius_cm * state.rpm * state.rpm;
                    (rcf, state.rpm)
                }
                CentrifugeMode::RcfToRpm => {
                    let rpm = if state.radius_cm > 0.0 {
                        (state.rcf / (k * state.radius_cm)).sqrt()
                    } else {
                        f64::NAN
                    };
                    (state.rcf, rpm)
                }
            };
            let note = if rpm > 15_000.0 {
                "Above 15,000 rpm: check the rotor and tube ratings."
            } else {
                "RCF = 11.18 × radius (cm) × (rpm in thousands)²."
            };
            result_card(
                ui,
                "Relative centrifugal force",
                fmt(rcf, 0),
                "× g",
                &[
                    ("Speed".to_owned(), format!("{} rpm", fmt(rpm, 0))),
                    (
                        "Radius".to_owned(),
                        format!("{} cm", fmt(state.radius_cm, 1)),
                    ),
                ],
                Some(note),
            );
        },
    );
}

fn serial(ui: &mut egui::Ui, state: &mut Serial) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_card(ui, "Series", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 10.0, "");
                number(ui, "Dilution factor", &mut state.factor, 1.0, "×");
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(110.0);
                        ui.label(
                            RichText::new("Steps")
                                .size(11.0)
                                .color(theme::palette(ui).muted),
                        );
                        ui.add(egui::DragValue::new(&mut state.steps).range(1..=12));
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        number(ui, "Volume each", &mut state.volume_ml, 0.1, " mL");
                    });
                });
                theme::field(ui, "Concentration unit", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.unit)
                            .desired_width(f32::INFINITY)
                            .hint_text("µg/mL"),
                    );
                });
            });
        },
        move |ui| {
            let state = &snapshot;
            let p = theme::palette(ui);
            let factor = state.factor.max(1.0);
            let transfer = state.volume_ml / factor;
            let diluent = (state.volume_ml - transfer).max(0.0);

            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Dilution series").size(11.0).color(p.muted));
                ui.label(
                    RichText::new(format!(
                        "Transfer {} mL into {} mL diluent, {} times.",
                        fmt(transfer, 2),
                        fmt(diluent, 2),
                        state.steps
                    ))
                    .size(11.5)
                    .color(p.text),
                );
                ui.add_space(8.0);
                egui::Grid::new("serial-table")
                    .num_columns(3)
                    .spacing(vec2(14.0, 5.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Tube").size(10.5).color(p.muted));
                        ui.label(RichText::new("Transfer").size(10.5).color(p.muted));
                        ui.label(RichText::new("Concentration").size(10.5).color(p.muted));
                        ui.end_row();
                        for step in 1..=state.steps {
                            let concentration = state.stock / factor.powi(step as i32);
                            ui.label(RichText::new(format!("{step}")).size(11.0).color(p.muted));
                            ui.label(
                                RichText::new(format!("{} µL", fmt(transfer * 1000.0, 0)))
                                    .size(11.0)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!("{} {}", fmt(concentration, 2), state.unit))
                                    .size(11.0)
                                    .monospace()
                                    .color(p.text),
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Tube 0 is the stock. Change tips between transfers.")
                        .size(10.5)
                        .color(p.muted),
                );
            });
        },
    );
}
