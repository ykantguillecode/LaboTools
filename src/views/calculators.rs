//! Bench calculations. Inputs are kept in memory, results are computed live.

use egui::{RichText, Ui, vec2};

use crate::app::UiState;
use crate::model::Lab;
use crate::theme::{self, SP_LG, SP_MD, SP_SM, SP_XL, T_LABEL, T_READOUT, T_SECTION};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalcTab {
    #[default]
    Molarity,
    Dilution,
    Serial,
    Nucleic,
    Primer,
    Pcr,
    Ligation,
    Seeding,
    Centrifuge,
}

impl CalcTab {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::Molarity, "Molarity"),
        (Self::Dilution, "Dilution"),
        (Self::Serial, "Serial dilution"),
        (Self::Nucleic, "Quantification"),
        (Self::Primer, "Primer Tm"),
        (Self::Pcr, "PCR mix"),
        (Self::Ligation, "Ligation"),
        (Self::Seeding, "Seeding"),
        (Self::Centrifuge, "Centrifuge"),
    ];

    /// `ALL` cut into the headings of the list.
    const GROUPS: [(&'static str, std::ops::Range<usize>); 4] = [
        ("Solutions", 0..3),
        ("Nucleic acids", 3..7),
        ("Cells", 7..8),
        ("Equipment", 8..9),
    ];
}

#[derive(Clone, Debug, Default)]
pub struct CalcState {
    pub tab: CalcTab,
    pub molarity: Molarity,
    pub dilution: Dilution,
    pub nucleic: Nucleic,
    pub primer: Primer,
    pub pcr: Pcr,
    pub ligation: Ligation,
    pub seeding: Seeding,
    pub centrifuge: Centrifuge,
    pub serial: Serial,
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
    pub na_mm: f64,
    /// Total strand concentration.
    pub oligo_nm: f64,
}

impl Default for Primer {
    fn default() -> Self {
        Self {
            sequence: "AGCGGTACCGTAGCTTGACA".to_owned(),
            na_mm: 50.0,
            oligo_nm: 250.0,
        }
    }
}

fn is_acgt(c: char) -> bool {
    matches!(c, 'A' | 'C' | 'G' | 'T')
}

/// IUPAC complement; `None` for anything that is not a DNA code.
fn complement(c: char) -> Option<char> {
    Some(match c {
        'A' => 'T',
        'T' => 'A',
        'C' => 'G',
        'G' => 'C',
        'R' => 'Y',
        'Y' => 'R',
        'K' => 'M',
        'M' => 'K',
        'B' => 'V',
        'V' => 'B',
        'D' => 'H',
        'H' => 'D',
        'S' | 'W' | 'N' => c,
        _ => return None,
    })
}

fn reverse_complement(seq: &str) -> Option<String> {
    seq.chars().rev().map(complement).collect()
}

/// Nearest-neighbour enthalpy (kcal/mol) and entropy (cal/mol/K) at 1 M NaCl,
/// SantaLucia 1998, terminal and symmetry terms included. `seq` is ACGT only.
fn thermodynamics(seq: &str) -> (f64, f64) {
    let (mut dh, mut ds) = (0.0, 0.0);
    for pair in seq.as_bytes().windows(2) {
        let (h, s) = match pair {
            b"AA" | b"TT" => (-7.9, -22.2),
            b"AT" => (-7.2, -20.4),
            b"TA" => (-7.2, -21.3),
            b"CA" | b"TG" => (-8.5, -22.7),
            b"GT" | b"AC" => (-8.4, -22.4),
            b"CT" | b"AG" => (-7.8, -21.0),
            b"GA" | b"TC" => (-8.2, -22.2),
            b"CG" => (-10.6, -27.2),
            b"GC" => (-9.8, -24.4),
            b"GG" | b"CC" => (-8.0, -19.9),
            _ => (f64::NAN, f64::NAN),
        };
        dh += h;
        ds += s;
    }
    for end in [seq.chars().next(), seq.chars().last()]
        .into_iter()
        .flatten()
    {
        let (h, s) = if matches!(end, 'G' | 'C') {
            (0.1, -2.8)
        } else {
            (2.3, 4.1)
        };
        dh += h;
        ds += s;
    }
    if self_complementary(seq) {
        ds -= 1.4;
    }
    (dh, ds)
}

fn self_complementary(seq: &str) -> bool {
    reverse_complement(seq).is_some_and(|rc| rc == seq)
}

/// Melting temperature in °C with a monovalent salt correction.
fn nn_tm(seq: &str, na_molar: f64, strand_molar: f64) -> f64 {
    let (dh, ds) = thermodynamics(seq);
    let ds = ds + 0.368 * (seq.len() as f64 - 1.0) * na_molar.ln();
    let x = if self_complementary(seq) { 1.0 } else { 4.0 };
    1000.0 * dh / (ds + 1.987 * (strand_molar / x).ln()) - 273.15
}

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
    fn valid(&self) -> bool {
        positive(&[
            self.vector_ng,
            self.vector_bp,
            self.insert_bp,
            self.ratio,
            self.total_ul,
            self.vector_stock,
            self.insert_stock,
        ]) && non_negative(&[self.ligase_ul])
    }

    fn insert_ng(&self, ratio: f64) -> f64 {
        self.vector_ng * self.insert_bp / self.vector_bp * ratio
    }

    fn vector_ul(&self) -> f64 {
        self.vector_ng / self.vector_stock
    }

    /// 10x ligase buffer.
    fn buffer_ul(&self) -> f64 {
        self.total_ul / 10.0
    }

    /// Negative when the components do not fit in the reaction.
    fn water_ul(&self) -> f64 {
        snap(
            self.total_ul
                - self.vector_ul()
                - self.insert_ng(self.ratio) / self.insert_stock
                - self.buffer_ul()
                - self.ligase_ul,
        )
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
    fn components(&self) -> [f64; 6] {
        [
            self.buffer,
            self.dntp,
            self.forward,
            self.reverse,
            self.template,
            self.polymerase,
        ]
    }

    fn valid(&self) -> bool {
        positive(&[self.total_volume])
            && non_negative(&[self.overage_percent])
            && non_negative(&self.components())
    }

    fn water(&self) -> f64 {
        snap(self.total_volume - self.components().iter().sum::<f64>())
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

pub fn show(ui: &mut Ui, _lab: &mut Lab, st: &mut UiState, _dirty: &mut bool) {
    let narrow = ui.available_width() < 640.0;
    if !narrow {
        egui::Panel::left("calculator-list")
            .resizable(false)
            .exact_size(170.0)
            .frame(theme::list_frame(ui))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| list(ui, &mut st.calc.tab));
            });
    }

    theme::page(ui, 760.0, |ui| {
        let title = CalcTab::ALL
            .iter()
            .find(|(tab, _)| *tab == st.calc.tab)
            .map_or("Calculators", |(_, label)| label);
        theme::page_header(ui, title, "Inputs are not written to the lab file.", |_| {});

        if narrow {
            egui::ComboBox::from_id_salt("calculator-pick")
                .selected_text(title)
                .show_ui(ui, |ui| list(ui, &mut st.calc.tab));
            ui.add_space(SP_MD);
        }

        match st.calc.tab {
            CalcTab::Molarity => molarity(ui, &mut st.calc.molarity),
            CalcTab::Dilution => dilution(ui, &mut st.calc.dilution),
            CalcTab::Serial => serial(ui, &mut st.calc.serial),
            CalcTab::Nucleic => nucleic(ui, &mut st.calc.nucleic),
            CalcTab::Primer => primer(ui, &mut st.calc.primer),
            CalcTab::Pcr => pcr(ui, &mut st.calc.pcr),
            CalcTab::Ligation => ligation(ui, &mut st.calc.ligation),
            CalcTab::Seeding => seeding(ui, &mut st.calc.seeding),
            CalcTab::Centrifuge => centrifuge(ui, &mut st.calc.centrifuge),
        }

        ui.add_space(SP_LG);
        theme::caption(
            ui,
            "Double-check unit conventions and stock concentrations before you weigh or pipette.",
        );
    });
}

/// The calculators under their headings.
fn list(ui: &mut Ui, current: &mut CalcTab) {
    for (heading, range) in CalcTab::GROUPS {
        theme::caption(ui, heading);
        for &(tab, label) in &CalcTab::ALL[range] {
            ui.selectable_value(current, tab, label);
        }
        ui.add_space(SP_SM);
    }
}

const INPUT_WIDTH: f32 = 320.0;

/// Inputs beside the result while both fit, otherwise above it.
fn layout(ui: &mut Ui, inputs: impl FnOnce(&mut Ui), results: impl FnOnce(&mut Ui)) {
    if ui.available_width() < INPUT_WIDTH + SP_XL + 240.0 {
        ui.set_max_width(ui.available_width().min(INPUT_WIDTH + 80.0));
        inputs(ui);
        ui.add_space(SP_MD);
        results(ui);
    } else {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(INPUT_WIDTH);
                inputs(ui);
            });
            ui.add_space(SP_XL - ui.spacing().item_spacing.x);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().min(400.0));
                results(ui);
            });
        });
    }
}

/// A headed run of inputs. No frame: the result is the only card.
fn input_group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(title).font(theme::display(T_SECTION)));
    ui.add_space(SP_SM);
    add(ui);
}

/// A short numeric input.
fn short(ui: &mut Ui, drag: egui::DragValue<'_>) -> egui::Response {
    // A minimum width, not a fixed one: `add_sized` centres an overflowing value,
    // which pushes its left edge out of line.
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.x = theme::NUMBER_WIDTH;
        ui.add(drag)
    })
    .inner
}

fn number(ui: &mut Ui, label: &str, value: &mut f64, speed: f64, suffix: &str) -> bool {
    let mut changed = false;
    theme::field(ui, label, |ui| {
        let drag = egui::DragValue::new(value)
            .speed(speed)
            .max_decimals(9)
            .suffix(suffix);
        changed = short(ui, drag).changed();
    });
    changed
}

fn result_card(
    ui: &mut Ui,
    title: &str,
    value: String,
    unit: &str,
    rows: &[(String, String)],
    note: &str,
    error: Option<&str>,
) {
    let p = theme::palette(ui);
    theme::card(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::caption(ui, title);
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
            theme::caption(ui, unit);
        });
        ui.add_space(SP_SM);
        for (key, val) in rows {
            ui.horizontal(|ui| {
                theme::caption(ui, key);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(val).size(T_LABEL).monospace().color(p.text));
                });
            });
        }
        ui.add_space(SP_SM);
        let (text, color) = match error {
            Some(error) => (error, p.bad),
            None => (note, p.muted),
        };
        ui.label(RichText::new(text).size(T_LABEL).color(color));
    });
}

/// At least `decimals` places, and enough of them that a non-zero value never
/// reads as zero.
fn fmt(value: f64, decimals: usize) -> String {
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
fn volume(ml: f64) -> String {
    if !ml.is_finite() {
        "—".to_owned()
    } else if ml != 0.0 && ml.abs() < 1.0 {
        format!("{} µL", fmt(ml * 1000.0, 1))
    } else {
        format!("{} mL", fmt(ml, 2))
    }
}

/// Drops the floating-point residue of a subtraction, including `-0.0`.
fn snap(value: f64) -> f64 {
    if value.abs() < 1e-9 { 0.0 } else { value }
}

fn positive(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v > 0.0)
}

fn non_negative(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v >= 0.0)
}

const TOO_SMALL: &str = "Below 0.5 µL is not pipettable: dilute the stock first.";

fn too_small(ul: f64) -> bool {
    ul > 0.0 && ul < 0.5
}

fn molarity(ui: &mut Ui, state: &mut Molarity) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Solution", |ui| {
                number(ui, "Target concentration", &mut state.molarity, 0.01, " M");
                number(ui, "Final volume", &mut state.volume_ml, 1.0, " mL");
                number(ui, "Molecular weight", &mut state.mw, 0.01, " g/mol");
                theme::caption(ui, "Mass = molarity × volume (L) × molecular weight.");
            });
        },
        move |ui| {
            let mut state = snapshot;
            let valid = positive(&[state.molarity, state.volume_ml, state.mw]);
            if !valid {
                state.molarity = f64::NAN;
                state.volume_ml = f64::NAN;
                state.mw = f64::NAN;
            }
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
                "Dissolve in about 80% of the final volume, then top up to the mark.",
                (!valid)
                    .then_some("Concentration, volume and molecular weight must be above zero."),
            );
        },
    );
}

fn dilution(ui: &mut Ui, state: &mut Dilution) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Dilution", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 1.0, "");
                number(ui, "Working concentration", &mut state.working, 0.1, "");
                number(ui, "Final volume", &mut state.final_volume_ml, 1.0, " mL");
                theme::caption(ui, "C₁V₁ = C₂V₂. Concentrations can be any matching unit.");
            });
        },
        move |ui| {
            let state = &snapshot;
            let error = if !positive(&[state.stock, state.working, state.final_volume_ml]) {
                Some("Concentrations and volume must be above zero.")
            } else if state.working > state.stock {
                Some("The working concentration must be below the stock concentration.")
            } else {
                None
            };
            let (v1, diluent, factor) = if error.is_none() {
                let v1 = state.working * state.final_volume_ml / state.stock;
                (
                    v1,
                    snap(state.final_volume_ml - v1),
                    state.stock / state.working,
                )
            } else {
                (f64::NAN, f64::NAN, f64::NAN)
            };
            let small = too_small(v1 * 1000.0) || too_small(diluent * 1000.0);
            result_card(
                ui,
                "Stock to add",
                fmt(v1 * 1000.0, 1),
                "µL",
                &[
                    ("Diluent".to_owned(), volume(diluent)),
                    ("Dilution factor".to_owned(), format!("{}×", fmt(factor, 2))),
                ],
                "Add the stock to part of the diluent, then bring to the final volume.",
                error.or(small.then_some(TOO_SMALL)),
            );
        },
    );
}

fn nucleic(ui: &mut Ui, state: &mut Nucleic) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Absorbance", |ui| {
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
            let mut state = snapshot;
            let valid = non_negative(&[state.a260, state.a280])
                && positive(&[state.dilution, state.volume_ul]);
            let mut factor = state.kind.factor();
            if !valid {
                state.a260 = f64::NAN;
                state.a280 = f64::NAN;
                factor = f64::NAN;
            }
            let concentration = state.a260 * factor * state.dilution;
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
                    ("Factor used".to_owned(), fmt(factor, 0)),
                ],
                ratio_note,
                (!valid).then_some(
                    "Absorbances cannot be negative; dilution factor and volume must be above zero.",
                ),
            );
        },
    );
}

fn primer(ui: &mut Ui, state: &mut Primer) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Sequence", |ui| {
                theme::field(ui, "5' to 3'", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.sequence)
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("ACGT…"),
                    );
                });
                number(ui, "Sodium", &mut state.na_mm, 1.0, " mM");
                number(ui, "Total strand", &mut state.oligo_nm, 10.0, " nM");
                theme::caption(
                    ui,
                    "Nearest-neighbour, monovalent salt only. Mg2+ and additives are not included, so other calculators can differ by a few degrees.",
                );
            });
        },
        move |ui| {
            let state = &snapshot;
            let seq: String = state
                .sequence
                .to_uppercase()
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            let reverse = reverse_complement(&seq).filter(|r| !r.is_empty());
            let exact = !seq.is_empty() && seq.chars().all(is_acgt);
            let error = if exact {
                None
            } else if seq.is_empty() {
                Some("Enter a sequence using only A, C, G and T.".to_owned())
            } else if let Some(bad) = seq.chars().find(|c| complement(*c).is_none()) {
                Some(format!(
                    "“{bad}” is not a DNA base. Enter a sequence using only A, C, G and T."
                ))
            } else {
                Some("GC content and Tm need only A, C, G and T.".to_owned())
            };
            let length = if reverse.is_some() {
                seq.len() as f64
            } else {
                f64::NAN
            };
            let gc = if exact {
                seq.chars().filter(|c| matches!(c, 'G' | 'C')).count() as f64
            } else {
                f64::NAN
            };
            let gc_percent = gc / length * 100.0;
            let wallace = 2.0 * (length - gc) + 4.0 * gc;
            // The GC formula goes wildly wrong (even negative) on short oligos.
            let gc_formula = if length > 13.0 {
                64.9 + 41.0 * (gc - 16.4) / length
            } else {
                f64::NAN
            };
            let salt_ok = positive(&[state.na_mm, state.oligo_nm]);
            let in_range = (8.0..=60.0).contains(&length);
            let tm = if exact && salt_ok && in_range {
                nn_tm(&seq, state.na_mm / 1000.0, state.oligo_nm * 1e-9)
            } else {
                f64::NAN
            };
            let note = if length <= 13.0 {
                "The GC formula needs more than 13 nt; use the Wallace rule."
            } else if length < 18.0 {
                "Short primers anneal less specifically; check the intended target."
            } else if gc_percent > 65.0 {
                "High GC content: secondary structure or hairpins are more likely."
            } else {
                "Estimates, not measurements. Verify experimentally."
            };
            let error = error.or((!salt_ok)
                .then(|| "Sodium and strand concentration must be above zero.".to_owned()));
            result_card(
                ui,
                "Melting temperature, nearest-neighbour",
                fmt(tm, 1),
                "°C",
                &[
                    (
                        "GC formula".to_owned(),
                        format!("{} °C", fmt(gc_formula, 1)),
                    ),
                    ("Wallace rule".to_owned(), format!("{} °C", fmt(wallace, 1))),
                    ("Length".to_owned(), format!("{} nt", fmt(length, 0))),
                    ("GC content".to_owned(), format!("{}%", fmt(gc_percent, 1))),
                ],
                note,
                error.as_deref(),
            );
            if exact && !in_range {
                theme::caption(ui, "Nearest-neighbour Tm is shown for 8 to 60 nt.");
            }
            if let Some(reverse) = reverse {
                ui.add_space(SP_SM);
                theme::caption(ui, "Reverse complement, 5' to 3'");
                ui.add(egui::Label::new(RichText::new(&reverse).monospace()).wrap());
                if ui.button("Copy reverse complement").clicked() {
                    ui.ctx().copy_text(reverse);
                }
            }
        },
    );
}

fn pcr(ui: &mut Ui, state: &mut Pcr) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Reaction", |ui| {
                theme::field(ui, "Reactions", |ui| {
                    short(
                        ui,
                        egui::DragValue::new(&mut state.reactions).range(1..=384),
                    );
                });
                number(ui, "Volume each", &mut state.total_volume, 0.5, " µL");
                number(ui, "Overage", &mut state.overage_percent, 1.0, " %");
                ui.add_space(SP_SM);
                theme::caption(ui, "Per reaction");
                number(ui, "Buffer", &mut state.buffer, 0.1, " µL");
                number(ui, "dNTP mix", &mut state.dntp, 0.05, " µL");
                number(ui, "Forward primer", &mut state.forward, 0.05, " µL");
                number(ui, "Reverse primer", &mut state.reverse, 0.05, " µL");
                number(ui, "Template", &mut state.template, 0.1, " µL");
                number(ui, "Polymerase", &mut state.polymerase, 0.05, " µL");
                let water = if state.valid() {
                    state.water()
                } else {
                    f64::NAN
                };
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
            let mut state = snapshot;
            let p = theme::palette(ui);
            let valid = state.valid();
            if !valid {
                for v in [
                    &mut state.total_volume,
                    &mut state.buffer,
                    &mut state.dntp,
                    &mut state.forward,
                    &mut state.reverse,
                    &mut state.template,
                    &mut state.polymerase,
                ] {
                    *v = f64::NAN;
                }
            }
            let reactions = state.reactions as f64;
            let scale = reactions * (1.0 + state.overage_percent / 100.0);
            let water = state.water();
            let total = state.total_volume;

            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::caption(ui, "Master mix");
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(fmt(total * scale, 1))
                            .size(T_READOUT)
                            .monospace()
                            .color(p.text),
                    );
                    theme::caption(ui, "µL total");
                });
                ui.add_space(SP_SM);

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
                    .spacing(vec2(SP_LG, SP_SM))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Component").size(T_LABEL).color(p.muted));
                        ui.label(RichText::new("Per rxn").size(T_LABEL).color(p.muted));
                        ui.label(RichText::new("Master mix").size(T_LABEL).color(p.muted));
                        ui.end_row();
                        for (name, volume) in rows {
                            ui.label(RichText::new(name).size(T_LABEL).color(p.text));
                            ui.label(
                                RichText::new(format!("{} µL", fmt(volume, 2)))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!("{} µL", fmt(volume * scale, 1)))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.text),
                            );
                            ui.end_row();
                        }
                    });

                ui.add_space(SP_SM);
                let error = if !valid {
                    Some(
                        "Volumes and overage cannot be negative; the reaction volume must be above zero.",
                    )
                } else if water < 0.0 {
                    Some(
                        "Components exceed the reaction volume. Lower a volume or raise the total.",
                    )
                } else if rows.iter().any(|(_, v)| too_small(v * scale)) {
                    Some(TOO_SMALL)
                } else {
                    None
                };
                if let Some(error) = error {
                    ui.label(RichText::new(error).size(T_LABEL).color(p.bad));
                } else {
                    ui.label(
                        RichText::new(
                            "Template is included above. Add it separately if you pool the master mix without it.",
                        )
                        .size(T_LABEL)
                        .color(p.muted),
                    );
                }
            });
        },
    );
}

fn seeding(ui: &mut Ui, state: &mut Seeding) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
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
                theme::field(ui, "Wells", |ui| {
                    let drag = egui::DragValue::new(&mut state.wells)
                        .range(1..=384)
                        .speed(1.0);
                    short(ui, drag);
                });
                number(ui, "Medium per well", &mut state.well_volume_ml, 0.1, " mL");
            });
        },
        move |ui| {
            let mut state = snapshot;
            let valid = positive(&[state.cells_per_ml, state.well_volume_ml])
                && non_negative(&[state.cells_per_well]);
            let mut wells = state.wells as f64;
            if !valid {
                state.cells_per_ml = f64::NAN;
                state.cells_per_well = f64::NAN;
                wells = f64::NAN;
            }
            let total_cells = state.cells_per_well * wells;
            let suspension_per_well = state.cells_per_well / state.cells_per_ml * 1000.0;
            let spare = snap(state.well_volume_ml - suspension_per_well / 1000.0);
            let overflow = spare < 0.0;
            let medium_per_well = if valid && !overflow { spare } else { f64::NAN };
            let error = if !valid {
                Some("Concentration and well volume must be above zero; cells cannot be negative.")
            } else if overflow {
                Some("The suspension alone exceeds the well volume. Concentrate the cells first.")
            } else {
                too_small(suspension_per_well)
                    .then_some("Below 0.5 µL is not pipettable: dilute the cells first.")
            };
            result_card(
                ui,
                "Cell suspension per well",
                fmt(suspension_per_well, 1),
                "µL",
                &[
                    ("Medium per well".to_owned(), volume(medium_per_well)),
                    ("Total cells".to_owned(), fmt(total_cells, 0)),
                    (
                        "Total suspension".to_owned(),
                        volume(total_cells / state.cells_per_ml),
                    ),
                    ("Total medium".to_owned(), volume(medium_per_well * wells)),
                ],
                "Pipette the suspension into the medium and mix by gentle rocking.",
                error,
            );
        },
    );
}

fn centrifuge(ui: &mut Ui, state: &mut Centrifuge) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Rotor", |ui| {
                theme::tabs(ui, &mut state.mode, &CentrifugeMode::ALL);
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
                theme::caption(
                    ui,
                    "Measure the radius from the spindle centre to the bottom of the tube.",
                );
            });
        },
        move |ui| {
            let mut state = snapshot;
            let k = 1.118e-5;
            let input = match state.mode {
                CentrifugeMode::RpmToRcf => state.rpm,
                CentrifugeMode::RcfToRpm => state.rcf,
            };
            let valid = positive(&[state.radius_cm, input]);
            if !valid {
                state.radius_cm = f64::NAN;
                state.rpm = f64::NAN;
                state.rcf = f64::NAN;
            }
            let (rcf, rpm) = match state.mode {
                CentrifugeMode::RpmToRcf => {
                    (k * state.radius_cm * state.rpm * state.rpm, state.rpm)
                }
                CentrifugeMode::RcfToRpm => (state.rcf, (state.rcf / (k * state.radius_cm)).sqrt()),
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
                    (
                        "Radius".to_owned(),
                        format!("{} cm", fmt(state.radius_cm, 1)),
                    ),
                ],
                note,
                (!valid).then_some("Radius and speed or force must be above zero."),
            );
        },
    );
}

fn serial(ui: &mut Ui, state: &mut Serial) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
            input_group(ui, "Series", |ui| {
                number(ui, "Stock concentration", &mut state.stock, 10.0, "");
                number(ui, "Dilution factor", &mut state.factor, 1.0, "×");
                theme::field(ui, "Steps", |ui| {
                    short(ui, egui::DragValue::new(&mut state.steps).range(1..=12));
                });
                number(ui, "Volume each", &mut state.volume_ml, 0.1, " mL");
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
            let valid = positive(&[state.stock, state.volume_ml])
                && state.factor.is_finite()
                && state.factor > 1.0;
            let factor = if valid { state.factor } else { f64::NAN };
            let transfer = state.volume_ml / factor;
            let diluent = state.volume_ml - transfer;

            theme::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Dilution series")
                        .size(T_LABEL)
                        .color(p.muted),
                );
                ui.label(
                    RichText::new(format!(
                        "Transfer {} into {} diluent, {} times.",
                        volume(transfer),
                        volume(diluent),
                        state.steps
                    ))
                    .size(T_LABEL)
                    .color(p.text),
                );
                ui.add_space(SP_SM);
                egui::Grid::new("serial-table")
                    .num_columns(3)
                    .spacing(vec2(SP_LG, SP_SM))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Tube").size(T_LABEL).color(p.muted));
                        ui.label(RichText::new("Transfer").size(T_LABEL).color(p.muted));
                        ui.label(RichText::new("Concentration").size(T_LABEL).color(p.muted));
                        ui.end_row();
                        for step in 1..=state.steps {
                            let concentration = state.stock / factor.powi(step as i32);
                            ui.label(
                                RichText::new(format!("{step}"))
                                    .size(T_LABEL)
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(volume(transfer))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new(format!("{} {}", fmt(concentration, 2), state.unit))
                                    .size(T_LABEL)
                                    .monospace()
                                    .color(p.text),
                            );
                            ui.end_row();
                        }
                    });
                ui.add_space(SP_SM);
                let (text, color) = if !valid {
                    (
                        "Stock and volume must be above zero, and the factor above 1.",
                        p.bad,
                    )
                } else if too_small(transfer * 1000.0) || too_small(diluent * 1000.0) {
                    (
                        "Below 0.5 µL is not pipettable: raise the volume or lower the factor.",
                        p.bad,
                    )
                } else {
                    (
                        "Tube 0 is the stock. Change tips between transfers.",
                        p.muted,
                    )
                };
                ui.label(RichText::new(text).size(T_LABEL).color(color));
            });
        },
    );
}

fn ligation(ui: &mut Ui, state: &mut Ligation) {
    let snapshot = state.clone();
    layout(
        ui,
        |ui| {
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
        move |ui| {
            let state = &snapshot;
            let valid = state.valid();
            let nan = |v: f64| if valid { v } else { f64::NAN };
            let insert = nan(state.insert_ng(state.ratio));
            let insert_ul = insert / state.insert_stock;
            let water = nan(state.water_ul());
            let error = if !valid {
                Some(
                    "Masses, lengths, ratio, stocks and volume must be above zero; ligase cannot be negative."
                        .to_owned(),
                )
            } else if water < 0.0 {
                Some(format!(
                    "Components exceed the reaction by {} µL.",
                    fmt(-water, 2)
                ))
            } else if too_small(state.vector_ul()) || too_small(insert_ul) {
                Some(TOO_SMALL.to_owned())
            } else {
                None
            };
            let ul = |v: f64| format!("{} µL", fmt(v, 2));
            let water_shown = if water < 0.0 { f64::NAN } else { water };
            result_card(
                ui,
                "Insert to add",
                fmt(insert, 1),
                "ng",
                &[
                    ("Insert volume".to_owned(), ul(insert_ul)),
                    ("Vector volume".to_owned(), ul(nan(state.vector_ul()))),
                    ("10x buffer".to_owned(), ul(nan(state.buffer_ul()))),
                    ("Ligase".to_owned(), ul(nan(state.ligase_ul))),
                    ("Water".to_owned(), ul(water_shown)),
                    (
                        "Vector amount".to_owned(),
                        format!(
                            "{} pmol",
                            fmt(nan(dsdna_pmol(state.vector_ng, state.vector_bp)), 5)
                        ),
                    ),
                    (
                        "Insert amount".to_owned(),
                        format!("{} pmol", fmt(dsdna_pmol(insert, state.insert_bp), 5)),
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
                        theme::caption(ui, head);
                    }
                    ui.end_row();
                    for ratio in [1.0, 3.0, 5.0] {
                        let ng = nan(state.insert_ng(ratio));
                        ui.monospace(format!("{ratio}:1"));
                        ui.monospace(format!("{} ng", fmt(ng, 1)));
                        ui.monospace(ul(ng / state.insert_stock));
                        ui.end_row();
                    }
                });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The texts on screen after drawing one calculator.
    fn draw<T: 'static>(state: T, show: fn(&mut egui::Ui, &mut T)) -> Harness<'static, T> {
        let mut themed = false;
        let mut h = Harness::builder()
            .with_size(vec2(1000.0, 900.0))
            // The number inputs have no accessible name yet.
            .with_accessibility_check(false)
            .build_ui_state(
                move |ui, state| {
                    // The app fonts hold the arrows the calculators use; they
                    // are only available from the frame after `apply`.
                    if themed {
                        show(ui, state);
                    } else {
                        theme::apply(ui.ctx(), crate::model::ThemeChoice::Light);
                        themed = true;
                    }
                },
                state,
            );
        h.run_steps(4);
        h
    }

    fn count<T>(h: &Harness<'_, T>, text: &str) -> usize {
        h.query_all_by_label_contains(text).count()
    }

    #[test]
    fn small_values_never_read_as_zero() {
        assert_eq!(fmt(0.018, 2), "0.018");
        assert_eq!(fmt(0.00001, 4), "1.00e-5");
        assert_eq!(fmt(45.0, 1), "45.0");
        assert_eq!(volume(0.018), "18.0 µL");
        assert_eq!(volume(snap(-1e-15)), "0.00 mL");
    }

    #[test]
    fn a_tiny_molarity_stays_in_its_input() {
        let state = Molarity {
            molarity: 0.00001,
            ..Molarity::default()
        };
        let h = draw(state, molarity);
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
            let h = draw(state, molarity);
            assert_eq!(count(&h, "must be above zero"), 1, "{bad}");
            assert_eq!(count(&h, "— g"), 1, "{bad}");
        }
    }

    #[test]
    fn dilution_above_the_stock_gives_no_diluent() {
        let state = Dilution {
            stock: 1.0,
            working: 2.0,
            final_volume_ml: 1.0,
        };
        let h = draw(state, dilution);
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
        assert_eq!(count(&draw(state, dilution), TOO_SMALL), 1);
    }

    #[test]
    fn negative_absorbance_is_rejected() {
        let state = Nucleic {
            a260: -0.1,
            ..Nucleic::default()
        };
        let h = draw(state, nucleic);
        assert_eq!(count(&h, "cannot be negative"), 1);
        assert_eq!(count(&h, "— µg"), 1);
    }

    #[test]
    fn primer_tm_needs_a_long_enough_dna_sequence() {
        let short = Primer {
            sequence: "ATAT".into(),
            ..Primer::default()
        };
        let h = draw(short, primer);
        assert_eq!(count(&h, "-103"), 0);
        assert_eq!(count(&h, "more than 13 nt"), 1);

        let rna = Primer {
            sequence: "AUGCAUGCAUGCAUGC".into(),
            ..Primer::default()
        };
        let h = draw(rna, primer);
        assert_eq!(count(&h, "only A, C, G and T"), 1);
        assert_eq!(count(&h, "— nt"), 1);
    }

    #[test]
    fn a_full_pcr_reaction_has_zero_water() {
        let state = Pcr {
            total_volume: 4.6,
            ..Pcr::default()
        };
        assert_eq!(state.water().to_string(), "0");
        let h = draw(state, pcr);
        assert_eq!(count(&h, "exceed"), 0);
        assert_eq!(count(&h, "-0.00"), 0);
    }

    #[test]
    fn pcr_rejects_negative_volumes() {
        let state = Pcr {
            overage_percent: -5.0,
            ..Pcr::default()
        };
        let h = draw(state, pcr);
        assert_eq!(count(&h, "cannot be negative"), 1);
        assert_eq!(count(&h, "— µL total"), 0);
        assert!(count(&h, "— µL") >= 14);
    }

    #[test]
    fn seeding_rejects_a_missing_concentration() {
        let state = Seeding {
            cells_per_ml: 0.0,
            ..Seeding::default()
        };
        let h = draw(state, seeding);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "0.00 mL"), 0);
    }

    #[test]
    fn rcf_to_rpm_reads_out_the_speed() {
        let state = Centrifuge {
            mode: CentrifugeMode::RcfToRpm,
            radius_cm: 10.0,
            rcf: 1118.0,
            ..Centrifuge::default()
        };
        let h = draw(state, centrifuge);
        assert_eq!(count(&h, "3162"), 1);
        assert_eq!(count(&h, "1118 × g"), 1);
        assert_eq!(count(&h, "3162 rpm"), 0);
    }

    #[test]
    fn the_serial_table_matches_its_sentence() {
        let state = Serial {
            volume_ml: 0.003,
            factor: 10.0,
            steps: 3,
            ..Serial::default()
        };
        assert_eq!(count(&draw(state, serial), "0.30 µL"), 4);
    }

    #[test]
    fn ligation_ratios_read_insert_to_vector() {
        let h = draw(Ligation::default(), ligation);
        for label in ["1:1", "3:1", "5:1"] {
            assert_eq!(h.query_all_by_label(label).count(), 1, "{label}");
        }
    }

    #[test]
    fn long_seeding_inputs_stay_aligned() {
        let state = Seeding {
            cells_per_ml: 1_000_000_000_000.0,
            ..Seeding::default()
        };
        let h = draw(state, seeding);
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

    #[test]
    fn centrifuge_rejects_a_negative_radius() {
        let state = Centrifuge {
            radius_cm: -1.0,
            ..Centrifuge::default()
        };
        let h = draw(state, centrifuge);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "— rpm"), 1);
    }

    #[test]
    fn a_serial_factor_of_one_is_rejected() {
        let state = Serial {
            factor: 1.0,
            ..Serial::default()
        };
        let h = draw(state, serial);
        assert_eq!(count(&h, "factor above 1"), 1);
        assert_eq!(count(&h, "Transfer — into — diluent"), 1);
    }

    #[test]
    fn nearest_neighbour_matches_the_reference_table() {
        for (seq, gc, dh, ds, tm, tm_1m) in [
            ("GTAAAACGACGGCCAGT", 52.94, -133.6, -360.7, 51.67, 66.23),
            ("CAGGAAACAGCTATGAC", 47.06, -129.9, -356.3, 46.09, 60.56),
            ("TAATACGACTCACTATAGGG", 40.00, -148.8, -411.2, 46.78, 61.86),
            ("GAATTCGAATTC", 33.33, -89.2, -252.6, 29.29, 42.26),
        ] {
            let (h, s) = thermodynamics(seq);
            assert!(
                (h - dh).abs() < 0.05 && (s - ds).abs() < 0.05,
                "{seq} {h} {s}"
            );
            let got = nn_tm(seq, 0.05, 250e-9);
            assert!((got - tm).abs() < 0.05, "{seq} {got}");
            let got = nn_tm(seq, 1.0, 250e-9);
            assert!((got - tm_1m).abs() < 0.05, "{seq} {got}");
            let count = seq.chars().filter(|c| matches!(c, 'G' | 'C')).count();
            assert!((count as f64 / seq.len() as f64 * 100.0 - gc).abs() < 0.01);
        }
        let (h, s) = thermodynamics("CGTTGA");
        assert!(
            (h + 41.2).abs() < 0.05 && (s + 115.4).abs() < 0.05,
            "{h} {s}"
        );
        assert_eq!(
            reverse_complement("GTAAAACGACGGCCAGT").as_deref(),
            Some("ACTGGCCGTCGTTTTAC")
        );
        assert_eq!(reverse_complement("RKBDSWN").as_deref(), Some("NWSHVMY"));
        assert_eq!(reverse_complement("ACGU"), None);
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
        let h = draw(full, ligation);
        assert_eq!(count(&h, "exceed the reaction by 0.30 µL"), 1);
        let zero = Ligation {
            insert_stock: 0.0,
            ..Ligation::default()
        };
        let h = draw(zero, ligation);
        assert_eq!(count(&h, "must be above zero"), 1);
        assert_eq!(count(&h, "NaN") + count(&h, "inf "), 0);
    }

    #[test]
    fn the_primer_names_the_first_bad_base() {
        let bad = Primer {
            sequence: "ACGTXACGTQ".into(),
            ..Primer::default()
        };
        assert_eq!(count(&draw(bad, primer), "“X” is not a DNA base"), 1);
    }
}
