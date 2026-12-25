//! Plate maps: what is in each well, grouped by colour and exportable as a table.

mod colours;
mod editor;
mod qpcr;
pub use severo_core::plates::model;

use crate::widgets::Needle;
use egui::{Layout, Margin, Ui};

use crate::format::{count, short_date};
use crate::lab::{Id, Lab};
use crate::notebook;
use crate::theme::{self, SP_LG, SP_MD, SP_SM, SP_XS, T_TITLE};
use crate::ui_state::{UiState, View};
use crate::widgets;
use editor::{HEADER, PlateUi, grid, inspector, legend};
use model::{Plate, PlateFormat};

const INSPECTOR_WIDTH: f32 = 220.0;
/// Never saved.
#[derive(Default)]
pub struct State {
    selected: Option<Id>,
    editor: PlateUi,
    qpcr: qpcr::QpcrUi,
    confirm_delete: Option<Id>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.confirm_delete.is_some() || self.editor.confirm_clear || self.qpcr.modal_open()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.editor = PlateUi::default();
        self.qpcr = qpcr::QpcrUi::default();
        self.confirm_delete = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Plates;
    st.plates.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    add(lab, st, dirty, None);
}

pub(crate) fn add(lab: &mut Lab, st: &mut UiState, dirty: &mut bool, qpcr: Option<model::Qpcr>) {
    let id = lab.new_id();
    lab.plates.push(Plate {
        id,
        qpcr,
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
    let mut new_qpcr = false;
    widgets::list_panel(ui, "plate-list").show(ui, |ui| {
        let p = theme::palette(ui);
        new_clicked = widgets::list_header(ui, "Plates", false);
        widgets::search(ui, &mut st.search, "Search plates, samples");
        ui.add_space(SP_SM);
        new_qpcr = ui.button("New qPCR plate").clicked();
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
                    let kind = if plate.qpcr.is_some() { "qPCR · " } else { "" };
                    let meta = format!(
                        "{kind}{} · {}",
                        plate.format.label(),
                        short_date(plate.date)
                    );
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
    } else if new_qpcr {
        add(lab, st, dirty, Some(model::Qpcr::default()));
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
    if lab.plates[index].qpcr.is_some() {
        ui.add_space(SP_LG);
        // A child Ui: a form and a chart read badly stretched across a wide window.
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width().min(640.0));
            qpcr::show(ui, &mut lab.plates[index], &mut st.plates.qpcr, dirty);
        });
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
                type Export = fn(&Plate) -> String;
                let kinds: [(&str, Export); 2] = [("TSV", Plate::to_tsv), ("CSV", Plate::to_csv)];
                for (kind, export) in kinds {
                    if ui.button(format!("Copy as {kind}")).clicked() {
                        ui.ctx().copy_text(export(plate));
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
                if let Some(note) = plate.note_id
                    && ui.link("Open entry").clicked()
                {
                    notebook::open_unfiltered(st, note);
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

#[cfg(test)]
mod tests {
    use super::create;
    use crate::lab::Lab;
    use crate::test_window::{H, click, exists, keys_plain, open_sized, scratch};
    use crate::ui_state::UiState;
    use crate::ui_state::View;
    use crate::window::{MIN_HEIGHT, MIN_WIDTH};
    use egui::Key;
    use egui::Modifiers;
    use egui::accesskit::Role;
    use egui::vec2;
    use egui_kittest::kittest::{By, NodeT, Queryable};

    fn open_plates(tag: &str, size: egui::Vec2) -> H<'static> {
        let mut h = open_sized(scratch(tag), size);
        h.state_mut().session.lab = Lab::default();
        create(
            &mut h.state_mut().session.lab,
            &mut UiState::default(),
            &mut false,
        );
        h.state_mut().state.view = View::Plates;
        h.run_steps(4);
        h
    }

    /// The count in the inspector's heading, such as "4 wells: A1 to B2".
    fn selected_wells(h: &H<'_>) -> usize {
        h.query_all(By::new().predicate(|_| true))
            .find_map(|node| {
                let node = node.accesskit_node();
                let label = node.label().or_else(|| node.value())?;
                let (count, rest) = label.split_once(' ')?;
                rest.starts_with("well").then(|| count.parse().ok())?
            })
            .expect("the inspector heading")
    }

    #[test]
    fn a_well_is_clicked_extended_with_the_keyboard_and_labelled() {
        let mut h = open_plates("plate-map", vec2(1400.0, 1000.0));
        click(&mut h, "Well A1, empty", 0);
        assert_eq!(selected_wells(&h), 1);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowDown);
        h.run_steps(2);
        assert_eq!(selected_wells(&h), 4);

        // Enter goes to Sample, a second Enter applies and returns to the grid.
        keys_plain(&mut h, Key::Enter);
        h.get_by_role_and_label(Role::TextInput, "Sample")
            .type_text("siCtrl");
        h.run_steps(2);
        keys_plain(&mut h, Key::Enter);
        let plate = &h.state().session.lab.plates[0];
        assert_eq!(plate.wells.len(), 4);
        assert_eq!(plate.well((1, 1)).unwrap().sample, "siCtrl");

        keys_plain(&mut h, Key::ArrowRight);
        assert_eq!(selected_wells(&h), 1, "focus should be back on the grid");
        keys_plain(&mut h, Key::Escape);
        assert_eq!(selected_wells(&h), 0);
    }

    #[test]
    fn apply_button_labels_the_selection_and_clearing_many_asks_first() {
        let mut h = open_plates("plate-apply", vec2(1400.0, 1000.0));
        click(&mut h, "Row A", 0);
        assert_eq!(selected_wells(&h), 12);
        let condition = h.get_by_role_and_label(Role::TextInput, "Condition");
        condition.focus();
        condition.type_text("24 h");
        h.run_steps(3);
        click(&mut h, "Apply to 12 wells", 0);
        assert_eq!(h.state().session.lab.plates[0].wells.len(), 12);
        click(&mut h, "24 h (12)", 0);
        assert_eq!(selected_wells(&h), 12);
        click(&mut h, "Clear wells", 0);
        assert!(exists(&h, "Clear these wells?"));
        click(&mut h, "Clear wells", 1);
        assert!(h.state().session.lab.plates[0].wells.is_empty());
    }

    #[test]
    fn unapplied_labels_survive_a_new_selection_with_a_warning() {
        let mut h = open_plates("plate-carry", vec2(1400.0, 1000.0));
        click(&mut h, "Well A1, empty", 0);
        let sample = h.get_by_role_and_label(Role::TextInput, "Sample");
        sample.focus();
        sample.type_text("siCtrl");
        h.run_steps(3);
        click(&mut h, "Well B2, empty", 0);
        assert!(exists(&h, "Typed labels are not applied yet."));
        assert!(h.state().session.lab.plates[0].wells.is_empty());
        click(&mut h, "Apply to 1 well", 0);
        assert_eq!(
            h.state().session.lab.plates[0].well((1, 1)).unwrap().sample,
            "siCtrl"
        );
        assert!(!exists(&h, "Typed labels are not applied yet."));
    }

    #[test]
    fn dragging_selects_a_rectangle() {
        let mut h = open_plates("plate-drag", vec2(1400.0, 1000.0));
        let from = h.get_by_label("Well B2, empty").rect().center();
        let to = h.get_by_label("Well D4, empty").rect().center();
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        h.hover_at(to);
        h.run_steps(2);
        h.drop_at(to);
        h.run_steps(2);
        assert_eq!(selected_wells(&h), 9);
    }

    #[test]
    fn all_96_wells_fit_across_the_smallest_window() {
        let h = open_plates("plate-small", vec2(MIN_WIDTH, MIN_HEIGHT));
        let first = h.get_by_label("Well A1, empty").rect();
        let last = h.get_by_label("Well H12, empty").rect();
        assert!(first.left() > 0.0 && last.right() <= MIN_WIDTH, "{last:?}");
        assert!(last.bottom() <= MIN_HEIGHT, "{last:?}");
    }

    #[test]
    fn typing_then_erasing_a_mixed_field_changes_nothing() {
        let mut h = open_plates("plate-mixed", vec2(1400.0, 1000.0));
        for (well, sample) in [("Well A1, empty", "siCtrl"), ("Well A2, empty", "siGAPDH")] {
            click(&mut h, well, 0);
            let input = h.get_by_role_and_label(Role::TextInput, "Sample");
            input.focus();
            input.type_text(sample);
            h.run_steps(3);
            click(&mut h, "Apply to 1 well", 0);
        }
        click(&mut h, "Well A1, siCtrl", 0);
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        h.run_steps(2);
        assert_eq!(selected_wells(&h), 2);

        let sample = h.get_by_role_and_label(Role::TextInput, "Sample");
        sample.focus();
        sample.type_text("x");
        h.run_steps(2);
        keys_plain(&mut h, Key::Backspace);
        assert!(
            h.get_by_label("Apply to 2 wells")
                .accesskit_node()
                .is_disabled()
        );
        let plate = &h.state().session.lab.plates[0];
        let samples = [(0, 0), (0, 1)].map(|pos| plate.well(pos).unwrap().sample.as_str());
        assert_eq!(samples, ["siCtrl", "siGAPDH"]);
    }
}
