//! Primer melting temperature, GC content and reverse complement.

use egui::{RichText, Ui};

use super::parts::{fmt, input_group, layout, number, positive, result_card};
use crate::theme::SP_SM;
use crate::widgets;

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

/// Everything read off the sequence; NaN where it cannot be worked out.
struct Analysis {
    /// Only A, C, G and T.
    exact: bool,
    reverse: Option<String>,
    length: f64,
    gc_percent: f64,
    wallace: f64,
    gc_formula: f64,
    /// Within the lengths the nearest-neighbour Tm is shown for.
    in_range: bool,
    tm: f64,
    note: &'static str,
    error: Option<String>,
}

impl Primer {
    fn analyse(&self) -> Analysis {
        let seq: String = self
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
        let salt_ok = positive(&[self.na_mm, self.oligo_nm]);
        let in_range = (8.0..=60.0).contains(&length);
        let tm = if exact && salt_ok && in_range {
            nn_tm(&seq, self.na_mm / 1000.0, self.oligo_nm * 1e-9)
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
        let error = error
            .or((!salt_ok)
                .then(|| "Sodium and strand concentration must be above zero.".to_owned()));
        Analysis {
            exact,
            reverse,
            length,
            gc_percent,
            wallace,
            gc_formula,
            in_range,
            tm,
            note,
            error,
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut Primer) {
    layout(
        ui,
        state,
        |ui, state| {
            input_group(ui, "Sequence", |ui| {
                widgets::field(ui, "5' to 3'", |ui| {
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
                widgets::caption(
                    ui,
                    "Nearest-neighbour, monovalent salt only. Mg2+ and additives are not included, so other calculators can differ by a few degrees.",
                );
            });
        },
        |ui, state| {
            let a = state.analyse();
            result_card(
                ui,
                "Melting temperature, nearest-neighbour",
                fmt(a.tm, 1),
                "°C",
                &[
                    (
                        "GC formula".to_owned(),
                        format!("{} °C", fmt(a.gc_formula, 1)),
                    ),
                    (
                        "Wallace rule".to_owned(),
                        format!("{} °C", fmt(a.wallace, 1)),
                    ),
                    ("Length".to_owned(), format!("{} nt", fmt(a.length, 0))),
                    (
                        "GC content".to_owned(),
                        format!("{}%", fmt(a.gc_percent, 1)),
                    ),
                ],
                a.note,
                a.error.as_deref(),
            );
            if a.exact && !a.in_range {
                widgets::caption(ui, "Nearest-neighbour Tm is shown for 8 to 60 nt.");
            }
            if let Some(reverse) = a.reverse {
                ui.add_space(SP_SM);
                widgets::caption(ui, "Reverse complement, 5' to 3'");
                ui.add(egui::Label::new(RichText::new(&reverse).monospace()).wrap());
                if ui.button("Copy reverse complement").clicked() {
                    ui.ctx().copy_text(reverse);
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calculators::testing::{count, draw};

    #[test]
    fn primer_tm_needs_a_long_enough_dna_sequence() {
        let short = Primer {
            sequence: "ATAT".into(),
            ..Primer::default()
        };
        let h = draw(short, show);
        assert_eq!(count(&h, "-103"), 0);
        assert_eq!(count(&h, "more than 13 nt"), 1);

        let rna = Primer {
            sequence: "AUGCAUGCAUGCAUGC".into(),
            ..Primer::default()
        };
        let h = draw(rna, show);
        assert_eq!(count(&h, "only A, C, G and T"), 1);
        assert_eq!(count(&h, "— nt"), 1);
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
    fn the_primer_names_the_first_bad_base() {
        let bad = Primer {
            sequence: "ACGTXACGTQ".into(),
            ..Primer::default()
        };
        assert_eq!(count(&draw(bad, show), "“X” is not a DNA base"), 1);
    }
}
