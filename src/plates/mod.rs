//! Plate maps: what is in each well, grouped by colour and exportable as a table.

mod colours;
mod editor;
pub mod model;

use crate::widgets::Needle;
use egui::{Layout, Margin, Ui};

use crate::format::short_date;
use crate::lab::{Id, Lab};
use crate::notebook;
use crate::theme::{self, SP_LG, SP_MD, SP_SM, SP_XS, T_TITLE};
use crate::ui_state::{UiState, View};
use crate::widgets;
use editor::{HEADER, PlateUi, count, grid, inspector, legend};
use model::{Plate, PlateFormat};

const INSPECTOR_WIDTH: f32 = 220.0;
/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    pub editor: PlateUi,
    confirm_delete: Option<Id>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some() || self.editor.confirm_clear
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.editor = PlateUi::default();
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Plates;
    st.plates.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.plates.push(Plate {
        id,
        ..Plate::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.plates.selected,
        |id| lab.plates.iter().any(|p| p.id == id),
        || {
            lab.plates
                .iter()
                .max_by_key(|p| (p.date, p.id))
                .map(|p| p.id)
        },
    );

    list(ui, lab, st, dirty);

    let Some(index) = st
        .plates
        .selected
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
                    create(lab, st, dirty);
                }
            });
        return;
    };

    let id = lab.plates[index].id;
    if st.plates.editor.plate != Some(id) {
        st.plates.editor.reset(id);
    }

    widgets::pane(ui, |ui| detail(ui, lab, index, st, dirty));

    confirmations(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    widgets::list_panel(ui, "plate-list").show(ui, |ui| {
        let p = theme::palette(ui);
        new_clicked = widgets::list_header(ui, "Plates", false);
        widgets::search(ui, &mut st.search, "Search plates, samples");
        ui.add_space(SP_SM);

        let needle = Needle::new(&st.search);
        let mut plates: Vec<&Plate> = lab
            .plates
            .iter()
            .filter(|plate| {
                needle.matches(&[&plate.name])
                    || plate
                        .wells
                        .iter()
                        .any(|w| needle.matches(&[&w.sample, &w.condition]))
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
                        st.plates.selected == Some(plate.id),
                    )
                    .clicked()
                    {
                        st.plates.selected = Some(plate.id);
                    }
                }
            });
    });
    if new_clicked {
        create(lab, st, dirty);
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
            if widgets::more_menu(ui, "Delete plate") {
                st.plates.confirm_delete = Some(id);
            }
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
            if st.take_focus(id) {
                title.request_focus();
            }
        });
    });
    if duplicate {
        let new_id = lab.new_id();
        let copy = lab.plates[index].duplicate(new_id);
        lab.plates.push(copy);
        st.plates.selected = Some(new_id);
        st.search.clear();
        *dirty = true;
    }
    ui.add_space(SP_XS);
}

fn properties(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let notes: Vec<(u64, String)> = lab
        .notes_newest_first()
        .into_iter()
        .map(|n| (n.id, n.display_title().to_owned()))
        .collect();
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
                    st.plates.editor.reset(plate.id);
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
                    if let Some(note) = plate.note_id {
                        notebook::open(st, note);
                    }
                    st.search.clear();
                    st.notebook.status = None;
                }
            });
        });
    });
}

/// The well grid and, under it, the legend and the plate's notes.
fn map(ui: &mut Ui, lab: &mut Lab, index: usize, st: &mut UiState, dirty: &mut bool) {
    let plate = &mut lab.plates[index];
    grid(ui, plate, st, dirty);
    legend(ui, plate, &mut st.plates.editor);
    ui.add_space(SP_MD);
    if widgets::multiline(ui, "Plate notes", &mut plate.notes, 2) {
        *dirty = true;
    }
}

fn confirmations(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(id) = st.plates.confirm_delete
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
            st.plates.selected = None;
            *dirty = true;
        }
        st.plates.confirm_delete = None;
    }
    if st.plates.editor.confirm_clear {
        let wells = st.plates.editor.selected.len();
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
                    .find(|p| Some(p.id) == st.plates.selected)
            {
                plate.clear(&st.plates.editor.selected);
                st.plates.editor.refill();
                *dirty = true;
            }
            st.plates.editor.confirm_clear = false;
        }
    }
}
