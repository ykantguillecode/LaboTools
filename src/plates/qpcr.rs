//! The qPCR panel under a qPCR plate's map: design, Ct paste, results, mix.

use egui::{CollapsingHeader, DragValue, Grid, RichText, Ui};
use severo_core::qpcr::{
    self, DesignSpec, EFFICIENCY_MAX, EFFICIENCY_MIN, R2_MIN, Rejected, StandardsSpec,
    TECHNICAL_SD_MAX,
};

use super::model::{Plate, TargetEfficiency, Well, well_name};
use crate::format::count;
use crate::lab::Id;
use crate::theme::{self, SP_SM, SP_XS, T_BODY};
use crate::{chart, widgets};

/// What the last paste did. Never saved.
struct Pasted {
    applied: usize,
    unassigned: Vec<String>,
    rejected: Vec<Rejected>,
}

/// Inputs of the panel. Never saved.
pub struct QpcrUi {
    plate: Option<Id>,
    samples: String,
    targets: String,
    replicates: usize,
    ntc: bool,
    standards: bool,
    top: f64,
    factor: f64,
    levels: usize,
    /// A layout waiting for the user to agree to overwrite wells.
    pending: Option<Vec<Well>>,
    paste: String,
    pasted: Option<Pasted>,
    references: String,
}

impl Default for QpcrUi {
    fn default() -> Self {
        Self {
            plate: None,
            samples: String::new(),
            targets: String::new(),
            replicates: 3,
            ntc: true,
            standards: false,
            top: 100.0,
            factor: 10.0,
            levels: 5,
            pending: None,
            paste: String::new(),
            pasted: None,
            references: String::new(),
        }
    }
}

impl QpcrUi {
    pub fn modal_open(&self) -> bool {
        self.pending.is_some()
    }
}

fn split(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A text box tied to its caption, so it can be found by that label.
fn edit(ui: &mut Ui, label: &str, hint: &str, value: &mut String) -> bool {
    let caption = widgets::small(ui, label, theme::palette(ui).muted);
    let changed = ui
        .add(
            egui::TextEdit::singleline(value)
                .desired_width(f32::INFINITY)
                .hint_text(hint),
        )
        .labelled_by(caption.id)
        .changed();
    ui.add_space(SP_XS);
    changed
}

fn section(ui: &mut Ui, plate: Id, title: &str, open: bool, add: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(RichText::new(title).font(theme::display(T_BODY)))
        .id_salt(("qpcr", plate, title))
        .default_open(open)
        .show(ui, add);
}

pub(super) fn show(ui: &mut Ui, plate: &mut Plate, qs: &mut QpcrUi, dirty: &mut bool) {
    let Some(q) = &plate.qpcr else { return };
    if qs.plate != Some(plate.id) {
        *qs = QpcrUi {
            plate: Some(plate.id),
            references: q.references.join(", "),
            ..QpcrUi::default()
        };
    }
    ui.spacing_mut().interact_size.y = 28.0;
    widgets::section(ui, "qPCR");
    let id = plate.id;
    section(ui, id, "Design layout", true, |ui| {
        design(ui, plate, qs, dirty);
    });
    section(ui, id, "Paste Ct values", true, |ui| {
        paste(ui, plate, qs, dirty);
    });
    section(ui, id, "Results", true, |ui| results(ui, plate, qs, dirty));
    section(ui, id, "Master mix", false, |ui| mix(ui, plate, dirty));
    section(ui, id, "Wells and Ct", false, |ui| wells(ui, plate, dirty));
    overwrite(ui, plate, qs, dirty);
}

// --------------------------------------------------------------- design

fn design(ui: &mut Ui, plate: &mut Plate, qs: &mut QpcrUi, dirty: &mut bool) {
    let p = theme::palette(ui);
    edit(ui, "Samples", "Ctrl, Treated", &mut qs.samples);
    edit(ui, "Targets", "GAPDH, MYC", &mut qs.targets);
    ui.horizontal_wrapped(|ui| {
        ui.label("Replicates");
        ui.add(DragValue::new(&mut qs.replicates).range(1..=12));
        ui.checkbox(&mut qs.ntc, "No-template control per target");
        ui.checkbox(&mut qs.standards, "Standard curve per target");
    });
    if qs.standards {
        ui.horizontal_wrapped(|ui| {
            ui.label("Top quantity");
            ui.add(DragValue::new(&mut qs.top).range(1e-6..=1e12).speed(1.0));
            ui.label("Dilution factor");
            ui.add(
                DragValue::new(&mut qs.factor)
                    .range(1.01..=1000.0)
                    .speed(0.1),
            );
            ui.label("Levels");
            ui.add(DragValue::new(&mut qs.levels).range(1..=12));
        });
    }
    let spec = DesignSpec {
        samples: split(&qs.samples),
        targets: split(&qs.targets),
        replicates: qs.replicates,
        ntc: qs.ntc,
        standards: qs.standards.then_some(StandardsSpec {
            top_quantity: qs.top,
            dilution_factor: qs.factor,
            levels: qs.levels,
        }),
    };
    let plan = qpcr::design_layout(&spec, plate.format);
    ui.add_space(SP_SM);
    match &plan {
        Ok(wells) => widgets::caption(
            ui,
            &format!(
                "{} in {} groups of {}.",
                count(wells.len(), "well"),
                wells.len() / qs.replicates.max(1),
                qs.replicates
            ),
        ),
        Err(e) if qs.samples.trim().is_empty() && qs.targets.trim().is_empty() => {
            widgets::caption(ui, e);
        }
        Err(e) => {
            widgets::small(ui, e, p.bad);
        }
    }
    let go = ui
        .add_enabled_ui(plan.is_ok(), |ui| {
            widgets::primary_button(ui, "Apply layout").clicked()
        })
        .inner;
    if let (true, Ok(wells)) = (go, plan) {
        let overlap = wells
            .iter()
            .filter(|w| plate.well(w.pos()).is_some())
            .count();
        if overlap > 0 {
            qs.pending = Some(wells);
        } else {
            place(plate, wells, &spec.samples, dirty);
        }
    }
}

fn place(plate: &mut Plate, wells: Vec<Well>, samples: &[String], dirty: &mut bool) {
    qpcr::apply_layout(plate, wells);
    if let Some(q) = &mut plate.qpcr
        && q.control.trim().is_empty()
        && let Some(first) = samples.first()
    {
        q.control.clone_from(first);
    }
    *dirty = true;
}

fn overwrite(ui: &mut Ui, plate: &mut Plate, qs: &mut QpcrUi, dirty: &mut bool) {
    let Some(wells) = &qs.pending else { return };
    let n = wells
        .iter()
        .filter(|w| plate.well(w.pos()).is_some())
        .count();
    let Some(confirmed) = widgets::confirm(
        ui.ctx(),
        "qpcr-overwrite",
        &format!("Overwrite {}?", count(n, "assigned well")),
        "The layout replaces their labels and Ct values. Other wells are kept.",
        "Overwrite wells",
    ) else {
        return;
    };
    if confirmed && let Some(wells) = qs.pending.take() {
        place(plate, wells, &split(&qs.samples), dirty);
    }
    qs.pending = None;
}

// ---------------------------------------------------------------- paste

fn paste(ui: &mut Ui, plate: &mut Plate, qs: &mut QpcrUi, dirty: &mut bool) {
    let p = theme::palette(ui);
    widgets::caption(
        ui,
        "Two columns: well and Ct, from the instrument. A header row is optional.",
    );
    let caption = widgets::small(ui, "Ct table", p.muted);
    ui.add(
        egui::TextEdit::multiline(&mut qs.paste)
            .desired_width(f32::INFINITY)
            .desired_rows(4)
            .hint_text("A1\t18.2"),
    )
    .labelled_by(caption.id);
    ui.add_space(SP_XS);
    let go = ui
        .add_enabled_ui(!qs.paste.trim().is_empty(), |ui| {
            widgets::primary_button(ui, "Apply Ct values").clicked()
        })
        .inner;
    if go {
        let parsed = qpcr::parse_ct_table(&qs.paste, plate.format);
        let (applied, unassigned) = qpcr::apply_ct(plate, &parsed);
        qs.pasted = Some(Pasted {
            applied,
            unassigned: unassigned.into_iter().map(well_name).collect(),
            rejected: parsed.rejected,
        });
        qs.paste.clear();
        *dirty = true;
    }
    let Some(done) = &qs.pasted else { return };
    ui.add_space(SP_XS);
    ui.label(format!("Applied {}.", count(done.applied, "Ct value")));
    if !done.unassigned.is_empty() {
        widgets::small(
            ui,
            format!("No sample in {}: not applied.", done.unassigned.join(", ")),
            p.warn,
        );
    }
    if !done.rejected.is_empty() {
        widgets::small(
            ui,
            format!("{} not read:", count(done.rejected.len(), "line")),
            p.bad,
        );
        for r in &done.rejected {
            widgets::small(ui, format!("Line {}: {}", r.line, r.reason), p.bad)
                .on_hover_text(&r.text);
        }
    }
}

// -------------------------------------------------------------- results

/// Distinct targets on the plate, in first-appearance order.
fn targets(plate: &Plate) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in &plate.wells {
        if !w.target.trim().is_empty() && !out.contains(&w.target) {
            out.push(w.target.clone());
        }
    }
    out
}

fn results(ui: &mut Ui, plate: &mut Plate, qs: &mut QpcrUi, dirty: &mut bool) {
    let p = theme::palette(ui);
    let Some(q) = &mut plate.qpcr else { return };
    if edit(ui, "Reference genes", "GAPDH", &mut qs.references) {
        q.references = split(&qs.references);
        *dirty = true;
    }
    *dirty |= edit(ui, "Control sample", "Ctrl", &mut q.control);

    let on_plate = targets(plate);
    section(ui, plate.id, "Efficiencies", false, |ui| {
        efficiencies(ui, plate, &on_plate, dirty);
    });
    ui.add_space(SP_SM);

    for t in &on_plate {
        if !plate
            .wells
            .iter()
            .any(|w| w.target == *t && w.task == super::model::WellTask::Standard)
        {
            continue;
        }
        match qpcr::standard_curve(plate, t) {
            Ok(c) => {
                ui.label(format!(
                    "{t}: slope {:.2}, R² {:.3}, efficiency {:.0}% ({} levels)",
                    c.slope,
                    c.r2,
                    c.efficiency * 100.0,
                    c.levels
                ));
            }
            Err(e) => {
                widgets::small(ui, e, p.muted);
            }
        }
    }

    let warnings = match qpcr::analyse(plate) {
        Ok(a) => {
            expression(ui, &a.results);
            a.warnings
        }
        Err(e) => {
            widgets::small(ui, e, p.muted);
            qpcr::check(plate)
        }
    };
    ui.add_space(SP_SM);
    if warnings.is_empty() {
        widgets::small(ui, "No warnings.", p.ok);
    }
    for w in &warnings {
        widgets::small(ui, &w.message, p.warn);
    }
    widgets::caption(
        ui,
        &format!(
            "Checked against: efficiency {:.0}-{:.0}%, curve R² at least {R2_MIN}, \
             technical SD at most {TECHNICAL_SD_MAX} cycles, no-template controls without a Ct.",
            EFFICIENCY_MIN * 100.0,
            EFFICIENCY_MAX * 100.0
        ),
    );
}

fn expression(ui: &mut Ui, results: &[qpcr::Expression]) {
    let mut targets: Vec<&str> = Vec::new();
    for r in results {
        if !targets.contains(&r.target.as_str()) {
            targets.push(&r.target);
        }
    }
    for target in targets {
        let rows: Vec<_> = results.iter().filter(|r| r.target == target).collect();
        ui.add_space(SP_SM);
        ui.label(RichText::new(format!("{target}: relative expression")).strong());
        let series: Vec<_> = rows
            .iter()
            // The SD is of log2(RQ); this is its first-order size on the RQ axis.
            .map(|r| {
                (
                    r.group.clone(),
                    r.rq,
                    r.sd_log2.map(|s| r.rq * std::f64::consts::LN_2 * s),
                )
            })
            .collect();
        chart::bars(ui, ("rq", target), &series, 140.0);
        Grid::new(("rq-table", target))
            .striped(true)
            .show(ui, |ui| {
                for head in ["Group", "RQ", "log2 RQ", "SD (log2)", "n"] {
                    widgets::caption(ui, head);
                }
                ui.end_row();
                for r in rows {
                    ui.label(&r.group);
                    ui.label(format!("{:.2}", r.rq));
                    ui.label(format!("{:.2}", r.log2_rq));
                    ui.label(r.sd_log2.map_or("n = 1".to_owned(), |s| format!("{s:.2}")));
                    ui.label(r.n.to_string());
                    ui.end_row();
                }
            });
    }
}

fn efficiencies(ui: &mut Ui, plate: &mut Plate, on_plate: &[String], dirty: &mut bool) {
    widgets::caption(
        ui,
        "Unset targets count as 100%. 'From curve' reads the standard curve.",
    );
    if on_plate.is_empty() {
        return;
    }
    let curves: Vec<Option<f64>> = on_plate
        .iter()
        .map(|t| qpcr::standard_curve(plate, t).ok().map(|c| c.efficiency))
        .collect();
    let Some(q) = &mut plate.qpcr else { return };
    for (t, curve) in on_plate.iter().zip(curves) {
        let current = q
            .efficiencies
            .iter()
            .find(|e| e.target == *t && e.efficiency > 0.0)
            .map_or(1.0, |e| e.efficiency);
        let mut pct = current * 100.0;
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.label(t);
            if ui
                .add(
                    DragValue::new(&mut pct)
                        .range(50.0..=120.0)
                        .suffix("%")
                        .speed(0.5),
                )
                .changed()
            {
                chosen = Some(pct / 100.0);
            }
            if let Some(c) = curve
                && ui.button("From curve").clicked()
            {
                chosen = Some(c);
            }
        });
        if let Some(e) = chosen {
            match q.efficiencies.iter_mut().find(|x| x.target == *t) {
                Some(x) => x.efficiency = e,
                None => q.efficiencies.push(TargetEfficiency {
                    target: t.clone(),
                    efficiency: e,
                }),
            }
            *dirty = true;
        }
    }
}

// ------------------------------------------------------------------ mix

fn mix(ui: &mut Ui, plate: &mut Plate, dirty: &mut bool) {
    let p = theme::palette(ui);
    if let Some(q) = &mut plate.qpcr {
        let m = &mut q.mix;
        Grid::new("qpcr-mix-inputs").show(ui, |ui| {
            let rows: [(&str, &mut f64, &str); 6] = [
                ("Reaction volume", &mut m.reaction_ul, " µL"),
                ("Master mix concentration", &mut m.master_x, "×"),
                ("Primer stock", &mut m.primer_stock_um, " µM"),
                ("Primer final", &mut m.primer_final_nm, " nM"),
                ("Template per well", &mut m.template_ul, " µL"),
                ("Overage", &mut m.overage_percent, "%"),
            ];
            for (label, value, suffix) in rows {
                ui.label(label);
                *dirty |= ui
                    .add(
                        DragValue::new(value)
                            .range(0.0..=1e6)
                            .suffix(suffix)
                            .speed(0.1),
                    )
                    .changed();
                ui.end_row();
            }
        });
    }
    ui.add_space(SP_SM);
    match qpcr::master_mixes(plate) {
        Err(e) => {
            widgets::small(ui, e, p.bad);
        }
        Ok(mixes) if mixes.is_empty() => {
            widgets::caption(ui, "Give wells a target to see the mix.")
        }
        Ok(mixes) => {
            for m in mixes {
                ui.label(
                    RichText::new(format!("{}: {}", m.target, count(m.wells, "well"))).strong(),
                );
                Grid::new(("qpcr-mix", &m.target))
                    .striped(true)
                    .show(ui, |ui| {
                        for c in &m.components {
                            ui.label(&c.name);
                            ui.label(format!("{:.1} µL", c.ul));
                            ui.end_row();
                        }
                        ui.label("Total mix");
                        ui.label(format!("{:.1} µL", m.total_ul));
                        ui.end_row();
                    });
                widgets::caption(
                    ui,
                    &format!(
                        "Dispense {:.1} µL of mix per well, then add {:.1} µL template to each well.",
                        m.per_well_ul, m.template_ul
                    ),
                );
            }
        }
    }
}

// ---------------------------------------------------------------- wells

fn wells(ui: &mut Ui, plate: &mut Plate, dirty: &mut bool) {
    widgets::caption(ui, "Untick a well to leave it out of every calculation.");
    Grid::new("qpcr-wells").striped(true).show(ui, |ui| {
        for w in plate.wells.iter_mut().filter(|w| w.ct.is_some()) {
            let mut used = !w.excluded;
            if ui.checkbox(&mut used, well_name(w.pos())).changed() {
                w.excluded = !used;
                *dirty = true;
            }
            ui.label(format!("{} / {}", w.sample, w.target));
            ui.label(format!("Ct {:.2}", w.ct.unwrap_or_default()));
            ui.end_row();
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::lab::Lab;
    use crate::test_window::{H, click, exists, open_sized, scratch};
    use crate::ui_state::View;
    use egui::accesskit::Role;
    use egui::vec2;
    use egui_kittest::kittest::{NodeT, Queryable};
    use severo_core::qpcr::analyse;

    fn open(tag: &str) -> H<'static> {
        let mut h = open_sized(scratch(tag), vec2(1400.0, 2400.0));
        h.state_mut().session.lab = Lab::default();
        h.state_mut().state.view = View::Plates;
        h.run_steps(4);
        h
    }

    fn type_in(h: &mut H<'_>, label: &str, text: &str) {
        let input = h.get_by_role_and_label(Role::TextInput, label);
        input.focus();
        input.type_text(text);
        h.run_steps(3);
    }

    fn designed(tag: &str) -> H<'static> {
        let mut h = open(tag);
        click(&mut h, "New qPCR plate", 0);
        type_in(&mut h, "Samples", "Ctrl, Treated");
        type_in(&mut h, "Targets", "GAPDH, MYC");
        click(&mut h, "Apply layout", 0);
        h
    }

    /// GAPDH Ctrl A1-3, Treated A4-6, NTC A7-9; MYC Ctrl A10-12, Treated B1-3, NTC B4-6.
    const CTS: &str = "A1\t18\nA2\t18\nA3\t18\nA4\t18.5\nA5\t18.5\nA6\t18.5\nA7\tUndetermined\n\
                       A10\t26\nA11\t26\nA12\t26\nB1\t24\nB2\t24\nB3\t24\nB4\tUndetermined\n";

    #[test]
    fn design_then_paste_gives_the_expression() {
        let mut h = designed("qpcr-flow");
        assert_eq!(h.state().session.lab.plates[0].wells.len(), 18);
        h.state_mut().state.plates.qpcr.paste = CTS.to_owned();
        h.run_steps(2);
        click(&mut h, "Apply Ct values", 0);
        assert!(exists(&h, "Applied 14 Ct values."));
        type_in(&mut h, "Reference genes", "GAPDH");
        let plate = &h.state().session.lab.plates[0];
        assert_eq!(plate.qpcr.as_ref().unwrap().control, "Ctrl");
        // ddCt = (24 - 18.5) - (26 - 18) = -2.5, so RQ = 2^2.5.
        let rq = analyse(plate).unwrap().results;
        let treated = rq.iter().find(|r| r.group == "Treated").unwrap();
        assert!((treated.rq - 2f64.powf(2.5)).abs() < 1e-9);
        assert!(exists(&h, "5.66"));
        assert!(exists(&h, "n = 1"));
    }

    #[test]
    fn rejected_rows_are_listed_and_other_data_is_kept() {
        let mut h = designed("qpcr-reject");
        h.state_mut().session.lab.plates[0].wells[0].ct = Some(20.0);
        h.state_mut().state.plates.qpcr.paste = "A2\t19\nZZ9\t20\nA3\tabc\nH12\t30\n".to_owned();
        h.run_steps(2);
        click(&mut h, "Apply Ct values", 0);
        assert!(exists(&h, "Applied 1 Ct value."));
        assert!(exists(&h, "Line 2: 'ZZ9' is not a well of a 96-well plate"));
        assert!(exists(&h, "Line 3: 'abc' is not a number"));
        assert!(exists(&h, "No sample in H12: not applied."));
        let plate = &h.state().session.lab.plates[0];
        assert_eq!(
            (plate.wells[0].ct, plate.wells[1].ct),
            (Some(20.0), Some(19.0))
        );
    }

    #[test]
    fn a_layout_over_assigned_wells_asks_first() {
        let mut h = designed("qpcr-overwrite");
        h.state_mut().session.lab.plates[0].wells[0].ct = Some(20.0);
        click(&mut h, "Apply layout", 0);
        assert!(exists(&h, "Overwrite 18 assigned wells?"));
        click(&mut h, "Cancel", 0);
        assert_eq!(h.state().session.lab.plates[0].wells[0].ct, Some(20.0));
        click(&mut h, "Apply layout", 0);
        click(&mut h, "Overwrite wells", 0);
        assert_eq!(h.state().session.lab.plates[0].wells[0].ct, None);
    }

    #[test]
    fn a_design_that_does_not_fit_says_so() {
        let mut h = open("qpcr-full");
        click(&mut h, "New qPCR plate", 0);
        let samples: Vec<String> = (1..=40).map(|n| format!("s{n}")).collect();
        type_in(&mut h, "Samples", &samples.join(","));
        type_in(&mut h, "Targets", "A, B, C");
        assert!(
            h.query_all_by_label_contains("a 96-well plate holds")
                .next()
                .is_some(),
            "the error should be on screen"
        );
        assert!(
            h.get_by_label("Apply layout")
                .accesskit_node()
                .is_disabled()
        );
    }

    #[test]
    fn a_plain_plate_has_no_qpcr_panel() {
        let mut h = open("qpcr-plain");
        click(&mut h, "New", 0);
        assert!(h.state().session.lab.plates[0].qpcr.is_none());
        assert!(!exists(&h, "Design layout"));
        assert!(exists(&h, "Apply to 0 wells"));
    }

    #[test]
    fn the_demo_plate_shows_results_and_warnings() {
        let mut h = crate::test_window::demo_window();
        h.state_mut().state.view = View::Plates;
        h.run_steps(4);
        click(&mut h, "MYC expression qPCR", 0);
        assert!(exists(&h, "MYC: relative expression"));
        assert!(exists(&h, "Results"));
    }
}
