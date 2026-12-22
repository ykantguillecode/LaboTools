//! Plate maps: what is in each well, grouped by colour and exportable as a table.

mod colours;
mod editor;
pub mod model;

use egui::{Layout, Margin, Ui};

use crate::actions;
use crate::app::{UiState, View};
use crate::format::short_date;
use crate::lab::Lab;
use crate::theme::{self, SP_LG, SP_MD, SP_SM, SP_XS, T_TITLE};
use crate::widgets;
pub use editor::PlateUi;
use editor::{HEADER, count, grid, inspector, legend};
use model::{Plate, PlateFormat};

const INSPECTOR_WIDTH: f32 = 220.0;
pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_plate
        .is_none_or(|id| lab.plates.iter().all(|p| p.id != id))
    {
        st.selected_plate = lab
            .plates
            .iter()
            .max_by_key(|p| (p.date, p.id))
            .map(|p| p.id);
    }

    list(ui, lab, st, dirty);

    let Some(index) = st
        .selected_plate
        .and_then(|id| lab.plates.iter().position(|p| p.id == id))
    else {
        egui::Frame::NONE
            .inner_margin(Margin::same(SP_LG as i8))
            .show(ui, |ui| {
                if widgets::empty_state(
                    ui,
                    "No plates yet",
                    "Lay out samples and conditions well by well, then copy the map as a table.",
                    "New plate",
                ) {
                    actions::new_plate(lab, st);
                    *dirty = true;
                }
            });
        return;
    };

    let id = lab.plates[index].id;
    if st.plate.plate != Some(id) {
        st.plate.reset(id);
    }

    egui::Frame::NONE
        .fill(theme::palette(ui).bg)
        .inner_margin(Margin::symmetric(SP_LG as i8, SP_MD as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| detail(ui, lab, index, st, dirty));
        });

    confirmations(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    widgets::list_panel(ui, "plate-list").show(ui, |ui| {
        let p = theme::palette(ui);
        new_clicked = widgets::list_header(ui, "Plates", false);
        widgets::search(ui, &mut st.search, "Search plates, samples");
        ui.add_space(SP_SM);

        let needle = st.search.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&needle);
        let mut plates: Vec<&Plate> = lab
            .plates
            .iter()
            .filter(|plate| {
                needle.is_empty()
                    || has(&plate.name)
                    || plate
                        .wells
                        .iter()
                        .any(|w| has(&w.sample) || has(&w.condition))
            })
            .collect();
        plates.sort_by_key(|p| std::cmp::Reverse((p.date, p.id)));

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if plates.is_empty() && !lab.plates.is_empty() {
                    widgets::caption(ui, "No plate matches this search.");
                }
                for plate in plates {
                    let meta = format!("{} · {}", plate.format.label(), short_date(plate.date));
                    let used = plate.wells.len().to_string();
                    if widgets::list_item(
                        ui,
                        ("plate", plate.id),
                        plate.display_name(),
                        &meta,
                        Some((&used, p.muted)),
                        st.selected_plate == Some(plate.id),
                    )
                    .clicked()
                    {
                        st.selected_plate = Some(plate.id);
                    }
                }
            });
    });
    if new_clicked {
        actions::new_plate(lab, st);
        *dirty = true;
    }
}

fn detail(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    header(ui, lab, index, st, dirty);
    properties(ui, lab, index, st, dirty);
    ui.separator();
    ui.add_space(SP_SM);

    let (_, cols) = lab.plates[index].format.size();
    let side = ui.available_width() >= HEADER + f32::from(cols) * 32.0 + SP_LG + INSPECTOR_WIDTH;
    if side {
        ui.horizontal_top(|ui| {
            // SP_SM keeps the floating scroll bar off the inspector.
            let width = ui.available_width() - INSPECTOR_WIDTH - SP_LG - SP_SM;
            ui.vertical(|ui| {
                ui.set_width(width);
                map(ui, lab, index, st, dirty);
            });
            ui.add_space(SP_LG - ui.spacing().item_spacing.x);
            ui.vertical(|ui| {
                ui.set_width(INSPECTOR_WIDTH);
                inspector(ui, &mut lab.plates[index], st, dirty);
            });
        });
    } else {
        map(ui, lab, index, st, dirty);
        ui.add_space(SP_LG);
        ui.set_max_width(ui.available_width().min(360.0));
        inspector(ui, &mut lab.plates[index], st, dirty);
    }
}

fn header(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let id = lab.plates[index].id;
    let mut duplicate = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("More", |ui| {
                if ui.button("Delete plate").clicked() {
                    st.confirm_plate = Some(id);
                    ui.close();
                }
            });
            duplicate = ui.button("Duplicate").clicked();
            ui.menu_button("Copy", |ui| {
                let plate = &lab.plates[index];
                let wells = plate.format.positions().count();
                for (label, kind) in [("Copy as TSV", "TSV"), ("Copy as CSV", "CSV")] {
                    if ui.button(label).clicked() {
                        ui.ctx().copy_text(if kind == "TSV" {
                            plate.to_tsv()
                        } else {
                            plate.to_csv()
                        });
                        st.notify(format!("{wells} wells copied as {kind}"));
                        ui.close();
                    }
                }
            });
            let title = ui.add(
                egui::TextEdit::singleline(&mut lab.plates[index].name)
                    .font(theme::display(T_TITLE))
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width())
                    .hint_text("Plate name"),
            );
            if title.changed() {
                *dirty = true;
            }
            if st.focus_title == Some(id) {
                title.request_focus();
                st.focus_title = None;
            }
        });
    });
    if duplicate {
        let new_id = lab.new_id();
        let copy = lab.plates[index].duplicate(new_id);
        lab.plates.push(copy);
        st.selected_plate = Some(new_id);
        st.search.clear();
        *dirty = true;
    }
    ui.add_space(SP_XS);
}

fn properties(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let notes: Vec<(u64, String)> = {
        let mut notes: Vec<_> = lab.notebook.iter().collect();
        notes.sort_by_key(|n| std::cmp::Reverse((n.date, n.created)));
        notes
            .iter()
            .map(|n| (n.id, n.display_title().to_owned()))
            .collect()
    };
    let plate = &mut lab.plates[index];
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(96.0);
            widgets::field(ui, "Format", |ui| {
                let mut chosen = plate.format;
                egui::ComboBox::from_id_salt(("plate-format", plate.id))
                    .selected_text(plate.format.label())
                    .width(96.0)
                    .show_ui(ui, |ui| {
                        for format in PlateFormat::ALL {
                            let choice =
                                egui::Button::selectable(format == plate.format, format.label());
                            if ui
                                .add_enabled(plate.fits(format), choice)
                                .on_disabled_hover_text("Clear wells outside the new format first")
                                .clicked()
                            {
                                chosen = format;
                            }
                        }
                    });
                if chosen != plate.format {
                    plate.format = chosen;
                    st.plate.reset(plate.id);
                    *dirty = true;
                }
            });
        });
        ui.vertical(|ui| {
            ui.set_width(180.0);
            if widgets::date_required(ui, ("plate-date", plate.id), "Date", &mut plate.date) {
                *dirty = true;
            }
        });
        ui.vertical(|ui| {
            let width = ui.available_width().min(260.0);
            ui.set_width(width);
            widgets::field(ui, "Notebook entry", |ui| {
                let current = plate
                    .note_id
                    .and_then(|id| notes.iter().find(|n| n.0 == id))
                    .map_or("None", |n| n.1.as_str());
                let before = plate.note_id;
                egui::ComboBox::from_id_salt(("plate-note", plate.id))
                    .selected_text(current)
                    .width(width)
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut plate.note_id, None, "None");
                        for (id, title) in &notes {
                            ui.selectable_value(&mut plate.note_id, Some(*id), title);
                        }
                    });
                if before != plate.note_id {
                    *dirty = true;
                }
                if plate.note_id.is_some() && ui.link("Open entry").clicked() {
                    st.view = View::Notebook;
                    st.selected_note = plate.note_id;
                    st.search.clear();
                    st.note_status = None;
                }
            });
        });
    });
}

/// The well grid and, under it, the legend and the plate's notes.
fn map(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let plate = &mut lab.plates[index];
    grid(ui, plate, st, dirty);
    legend(ui, plate, &mut st.plate);
    ui.add_space(SP_MD);
    if widgets::multiline(ui, "Plate notes", &mut plate.notes, 2) {
        *dirty = true;
    }
}

fn confirmations(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(id) = st.confirm_plate
        && let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "delete-plate",
            "Delete this plate?",
            "The plate map and its notes will be removed. This cannot be undone.",
            "Delete plate",
        )
    {
        if confirmed {
            lab.plates.retain(|p| p.id != id);
            st.selected_plate = None;
            *dirty = true;
        }
        st.confirm_plate = None;
    }
    if st.plate.confirm_clear {
        let wells = st.plate.selected.len();
        if let Some(confirmed) = widgets::confirm(
            ui.ctx(),
            "clear-wells",
            "Clear these wells?",
            &format!(
                "The labels in {} will be removed. This cannot be undone.",
                count(wells, "selected well")
            ),
            "Clear wells",
        ) {
            if confirmed
                && let Some(plate) = lab
                    .plates
                    .iter_mut()
                    .find(|p| Some(p.id) == st.selected_plate)
            {
                plate.clear(&st.plate.selected);
                st.plate.refill();
                *dirty = true;
            }
            st.plate.confirm_clear = false;
        }
    }
}
