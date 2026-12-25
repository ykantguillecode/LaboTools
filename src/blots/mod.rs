//! Western blots: gel and loading, lanes, antibodies per probe, and densitometry.

mod analysis;
mod form;
mod probes;
#[cfg(test)]
mod tests;

pub use severo_core::blots::{calc, model};

use egui::Ui;

use crate::format::{count, short_date};
use crate::lab::{Id, Lab};
use crate::notebook;
use crate::theme::{self, SP_SM, Tone};
use crate::ui_state::{UiState, View};
use crate::widgets::{self, Needle, RowAction};
use model::Blot;

/// Never saved.
pub struct State {
    selected: Option<Id>,
    confirm_delete: Option<Id>,
    /// A probe waiting for confirmation: removing it also drops its signals.
    confirm_probe: Option<Id>,
    resolving_ml: f64,
    stacking_ml: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            selected: None,
            confirm_delete: None,
            confirm_probe: None,
            resolving_ml: 10.0,
            stacking_ml: 4.0,
        }
    }
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some() || self.confirm_probe.is_some()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.confirm_delete = None;
        self.confirm_probe = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Blots;
    st.blots.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.blots.push(Blot {
        id,
        ..Blot::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.blots.selected,
        |id| lab.blots.iter().any(|b| b.id == id),
        || {
            lab.blots
                .iter()
                .max_by_key(|b| (b.date, b.id))
                .map(|b| b.id)
        },
    );

    list(ui, lab, st, dirty);

    let Some(index) = st
        .blots
        .selected
        .and_then(|id| lab.blots.iter().position(|b| b.id == id))
    else {
        widgets::detail(ui, |ui| {
            if widgets::empty_state(
                ui,
                "No blots yet",
                "Plan the gel, the loading and the antibodies, then enter band signals to compare conditions.",
                "New blot",
            ) {
                create(lab, st, dirty);
            }
        });
        return;
    };

    widgets::pane(ui, |ui| {
        ui.set_max_width(ui.available_width().min(760.0));
        ui.spacing_mut().interact_size.y = 28.0;
        detail(ui, lab, index, st, dirty);
    });
    confirmations(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    widgets::list_panel(ui, "blot-list").show(ui, |ui| {
        new_clicked = widgets::list_header(ui, "Blots", true);
        widgets::search(ui, &mut st.search, "Search blots, targets");
        ui.add_space(SP_SM);

        let needle = Needle::new(&st.search);
        let mut blots: Vec<&Blot> = lab
            .blots
            .iter()
            .filter(|b| {
                needle.matches(&[&b.name])
                    || b.probes.iter().any(|p| needle.matches(&[&p.target]))
                    || b.lanes.iter().any(|l| needle.matches(&[&l.sample]))
            })
            .collect();
        blots.sort_by_key(|b| std::cmp::Reverse((b.date, b.id)));

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if blots.is_empty() {
                    if lab.blots.is_empty() {
                        if widgets::empty_state(
                            ui,
                            "No blots yet",
                            "Plan a Western blot from gel to quantification.",
                            "New blot",
                        ) {
                            new_clicked = true;
                        }
                    } else {
                        widgets::caption(ui, "No blot matches this search.");
                    }
                    return;
                }
                let p = theme::palette(ui);
                for blot in blots {
                    let meta = format!(
                        "{} · {}",
                        short_date(blot.date),
                        count(blot.lanes.len(), "lane")
                    );
                    let probes = blot.probes.len().to_string();
                    let response = widgets::list_item(
                        ui,
                        ("blot", blot.id),
                        blot.display_name(),
                        &meta,
                        Some((&probes, p.muted)),
                        st.blots.selected == Some(blot.id),
                    );
                    let mut action = response.clicked().then_some(RowAction::Open);
                    response.context_menu(|ui| {
                        ui.set_min_width(180.0);
                        action = widgets::record_menu(
                            ui,
                            "Open blot",
                            "Copy name",
                            blot.display_name(),
                            "Delete blot",
                        )
                        .or(action);
                    });
                    match action {
                        Some(RowAction::Open) => st.blots.selected = Some(blot.id),
                        Some(RowAction::Delete) => st.blots.confirm_delete = Some(blot.id),
                        None => {}
                    }
                }
            });
    });
    if new_clicked {
        create(lab, st, dirty);
    }
}

fn detail(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let notes: Vec<(Id, String)> = lab
        .notes_newest_first()
        .into_iter()
        .map(|n| (n.id, n.display_title().to_owned()))
        .collect();
    let reagents = &lab.reagents;
    let blot = &mut lab.blots[index];
    let id = blot.id;
    let focus = st.take_focus(id);

    *dirty |= widgets::record_header(ui, &mut blot.name, "Blot name", focus, |ui| {
        if widgets::more_menu(ui, "Delete blot") {
            st.blots.confirm_delete = Some(id);
        }
    });
    widgets::meta(
        ui,
        &[
            (short_date(blot.date), Tone::Neutral),
            (count(blot.lanes.len(), "lane"), Tone::Neutral),
            (count(blot.probes.len(), "probe"), Tone::Neutral),
        ],
    );

    let warnings = calc::warnings(blot, reagents);
    if !warnings.is_empty() {
        ui.add_space(SP_SM);
        form::notices(ui, &warnings);
    }

    form::links(ui, blot, &notes, st, dirty);
    form::parameters(ui, blot, &mut st.blots, dirty);
    form::lanes(ui, blot, dirty);
    let add_probe = probes::show(ui, blot, reagents, &mut st.blots, dirty);
    analysis::show(ui, blot, dirty);

    widgets::section(ui, "Notes");
    *dirty |= widgets::multiline(ui, "Blot notes", &mut blot.notes, 3);

    if add_probe {
        let probe_id = lab.new_id();
        lab.blots[index].probes.push(model::Probe {
            id: probe_id,
            volume_ml: 10.0,
            ..model::Probe::default()
        });
        *dirty = true;
    }
}

fn confirmations(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(id) = st.blots.confirm_delete
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-blot",
            "Delete this blot?",
            "Its lanes, probes and signals will be removed. This cannot be undone.",
            "Delete blot",
        )
    {
        if confirmed {
            lab.blots.retain(|b| b.id != id);
            st.blots.selected = None;
            *dirty = true;
        }
        st.blots.confirm_delete = None;
    }
    if let Some(probe) = st.blots.confirm_probe
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-probe",
            "Remove this probe?",
            "Its band signals in every lane will be removed too.",
            "Remove probe",
        )
    {
        if confirmed
            && let Some(blot) = st
                .blots
                .selected
                .and_then(|id| lab.blots.iter_mut().find(|b| b.id == id))
        {
            blot.delete_probe(probe);
            *dirty = true;
        }
        st.blots.confirm_probe = None;
    }
}

/// Opens the linked notebook entry, if any.
pub(super) fn open_note(st: &mut UiState, note: Id) {
    notebook::open_unfiltered(st, note);
}
