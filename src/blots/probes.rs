//! Probes: the target, its antibodies and how much of each to use.

use egui::{RichText, Ui};

use super::State;
use super::calc::{self, AntibodyUse};
use super::form::{field, number, tag};
use super::model::{Blot, Probe};
use crate::inventory::model::{AntibodyRole, Reagent};
use crate::theme::{self, SP_SM, SP_XS};
use crate::widgets;

/// True when "Add probe" was clicked: the caller owns the id counter.
pub(super) fn show(
    ui: &mut Ui,
    blot: &mut Blot,
    reagents: &[Reagent],
    st: &mut State,
    dirty: &mut bool,
) -> bool {
    widgets::section(ui, "Probes");
    if blot.probes.is_empty() {
        widgets::caption(
            ui,
            "A probe is one target on the membrane. Add one for your protein and one for the loading control.",
        );
    }
    let summaries = calc::probe_summaries(blot, reagents);
    for (i, summary) in summaries.iter().enumerate() {
        let n = i + 1;
        let probe = &mut blot.probes[i];
        widgets::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let tag_id = tag(ui, &format!("Probe {n} target"));
                *dirty |= ui
                    .add(
                        egui::TextEdit::singleline(&mut probe.target)
                            .desired_width(140.0)
                            .hint_text("Target"),
                    )
                    .labelled_by(tag_id)
                    .changed();
                let tag_id = tag(ui, &format!("Probe {n} size"));
                *dirty |= ui
                    .add(
                        egui::DragValue::new(&mut probe.kda)
                            .range(0.0..=1000.0)
                            .speed(0.5)
                            .max_decimals(1)
                            .suffix(" kDa"),
                    )
                    .labelled_by(tag_id)
                    .changed();
                *dirty |= ui
                    .checkbox(&mut probe.loading_control, "Loading control")
                    .changed();
                if ui.button("Remove probe").clicked() {
                    st.confirm_probe = Some(probe.id);
                }
            });
            ui.add_space(SP_XS);
            *dirty |= antibody(ui, n, "primary", AntibodyRole::Primary, probe, reagents);
            if let Some(a) = &summary.primary {
                usage(ui, a, probe.volume_ml);
            }
            *dirty |= antibody(ui, n, "secondary", AntibodyRole::Secondary, probe, reagents);
            if let Some(a) = &summary.secondary {
                usage(ui, a, probe.volume_ml);
            }
            ui.add_space(SP_XS);
            *dirty |= number(
                ui,
                "Incubation volume",
                &mut probe.volume_ml,
                0.0..=200.0,
                " mL",
            );
        });
        ui.add_space(SP_SM);
    }
    ui.button("Add probe").clicked()
}

/// The reagent picker and dilution of one antibody of the probe.
fn antibody(
    ui: &mut Ui,
    n: usize,
    which: &str,
    role: AntibodyRole,
    probe: &mut Probe,
    reagents: &[Reagent],
) -> bool {
    let (slot, dilution) = match role {
        AntibodyRole::Primary => (&mut probe.primary, &mut probe.primary_dilution),
        AntibodyRole::Secondary => (&mut probe.secondary, &mut probe.secondary_dilution),
    };
    let options: Vec<&Reagent> = reagents
        .iter()
        .filter(|r| r.antibody.as_ref().is_some_and(|a| a.role == role))
        .collect();
    let mut changed = false;
    let title = if role == AntibodyRole::Primary {
        "Primary antibody"
    } else {
        "Secondary antibody"
    };
    let before = *slot;
    changed |= field(ui, title, |ui| {
        let current = slot
            .and_then(|id| reagents.iter().find(|r| r.id == id))
            .map_or("Choose antibody", |r| r.display_name());
        let combo = egui::ComboBox::from_id_salt(("probe-antibody", probe.id, n, which))
            .selected_text(current)
            .width(ui.available_width().max(160.0))
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(slot, None, "None");
                for r in &options {
                    let label = antibody_label(r);
                    ui.selectable_value(slot, Some(r.id), label);
                }
            });
        combo.response
    });
    if *slot != before {
        changed = true;
        // Start from the dilution recommended on the reagent.
        if let Some(a) = slot
            .and_then(|id| reagents.iter().find(|r| r.id == id))
            .and_then(|r| r.antibody.as_ref())
            && a.dilution > 0.0
        {
            *dilution = a.dilution;
        }
    }
    let tag_id = tag(ui, &format!("Probe {n} {which} dilution"));
    ui.horizontal(|ui| {
        widgets::caption(ui, "Dilution 1 :");
        changed |= ui
            .add(
                egui::DragValue::new(dilution)
                    .range(0.0..=1_000_000.0)
                    .speed(10.0)
                    .max_decimals(0),
            )
            .labelled_by(tag_id)
            .changed();
    });
    changed
}

fn antibody_label(r: &Reagent) -> String {
    let target = r.antibody.as_ref().map_or("", |a| a.target.as_str());
    match (target.is_empty(), r.lot.is_empty()) {
        (true, true) => r.display_name().to_owned(),
        (false, true) => format!("{} · {target}", r.display_name()),
        (true, false) => format!("{} · lot {}", r.display_name(), r.lot),
        (false, false) => format!("{} · {target} · lot {}", r.display_name(), r.lot),
    }
}

fn usage(ui: &mut Ui, a: &AntibodyUse, volume_ml: f64) {
    let p = theme::palette(ui);
    let name = a.name.as_deref().unwrap_or("Removed reagent");
    let lot = a
        .lot
        .as_deref()
        .filter(|l| !l.is_empty())
        .map(|l| format!(" (lot {l})"))
        .unwrap_or_default();
    match &a.ul {
        Ok(ul) => widgets::caption(ui, &format!("{name}{lot}: {ul:.1} µL in {volume_ml} mL")),
        Err(e) => {
            ui.label(RichText::new(format!("{name}: {e}")).color(p.bad));
        }
    }
}
