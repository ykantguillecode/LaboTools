//! Densitometry: band signals typed in by hand, normalised and compared with the control.

use egui::Ui;

use super::calc;
use super::form::{notices, tag};
use super::model::Blot;
use crate::theme::{self, SP_SM};
use crate::widgets;
use severo_ui::chart;

pub(super) fn show(ui: &mut Ui, blot: &mut Blot, dirty: &mut bool) {
    widgets::section(ui, "Quantification");
    let has_lanes = blot.lanes.iter().any(|l| !l.ladder);
    if blot.probes.is_empty() || !has_lanes {
        widgets::caption(
            ui,
            "Add sample lanes and probes, then enter the band intensities measured in your image software.",
        );
        return;
    }
    signals(ui, blot, dirty);
    ui.add_space(SP_SM);
    results(ui, blot);
}

fn signals(ui: &mut Ui, blot: &mut Blot, dirty: &mut bool) {
    widgets::caption(
        ui,
        "Band signal per lane (arbitrary units; 0 means not measured)",
    );
    let probes: Vec<_> = blot
        .probes
        .iter()
        .map(|p| (p.id, p.target.clone()))
        .collect();
    egui::Grid::new(("signals", blot.id))
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label("");
            for (i, (_, target)) in probes.iter().enumerate() {
                ui.label(if target.is_empty() {
                    format!("Probe {}", i + 1)
                } else {
                    target.clone()
                });
            }
            ui.end_row();
            for (i, lane) in blot.lanes.iter_mut().enumerate().filter(|(_, l)| !l.ladder) {
                let n = i + 1;
                let name = format!("{} {}", lane.sample, lane.condition);
                ui.label(if name.trim().is_empty() {
                    format!("Lane {n}")
                } else {
                    name.trim().to_owned()
                });
                for (m, (probe_id, _)) in probes.iter().enumerate() {
                    let mut value = lane.signals.get(probe_id).copied().unwrap_or(0.0);
                    let tag_id = tag(ui, &format!("Signal lane {n} probe {}", m + 1));
                    let changed = ui
                        .add(
                            egui::DragValue::new(&mut value)
                                .range(0.0..=1e12)
                                .speed(10.0)
                                .max_decimals(1),
                        )
                        .labelled_by(tag_id)
                        .changed();
                    if changed {
                        // shortcut: 0 clears the entry, so a measured zero cannot be told from none.
                        if value > 0.0 {
                            lane.signals.insert(*probe_id, value);
                        } else {
                            lane.signals.remove(probe_id);
                        }
                        *dirty = true;
                    }
                }
                ui.end_row();
            }
        });
}

fn results(ui: &mut Ui, blot: &Blot) {
    let analysis = calc::analyze(blot);
    let p = theme::palette(ui);
    notices(ui, &analysis.warnings);
    for result in &analysis.probes {
        let folds = result.lanes.iter().any(|l| l.fold.is_some());
        let series: Vec<(String, f64, Option<f64>)> = result
            .lanes
            .iter()
            .filter_map(|l| {
                let value = if folds { l.fold } else { l.normalized }?;
                let lane = &blot.lanes[l.lane];
                let label = if lane.condition.trim().is_empty() {
                    lane.sample.clone()
                } else {
                    format!("{} {}", lane.sample, lane.condition)
                };
                Some((label, value, None))
            })
            .collect();
        ui.add_space(SP_SM);
        ui.label(egui::RichText::new(&result.target).color(p.text).strong());
        widgets::caption(
            ui,
            if folds {
                "Fold change over the control, after normalising to the loading control"
            } else {
                "Signal over the loading control"
            },
        );
        if series.is_empty() {
            widgets::caption(
                ui,
                "Enter this probe's signals and the loading control's to see results.",
            );
        } else {
            chart::bars(ui, ("blot-chart", blot.id, result.probe_id), &series, 160.0);
        }
    }
}
