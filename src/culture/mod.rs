//! Cell culture: passage, confluency, feeding and the frozen vial log.

mod frozen;
mod growing;
pub use severo_core::culture::model;

use chrono::Local;
use egui::Ui;

use crate::format::today;
use crate::lab::{Id, Lab};
use crate::notebook::model::{Note, NoteStatus};
use crate::theme::SP_SM;
use crate::ui_state::{UiState, View};
use crate::widgets;
use frozen::{batch, batch_rows, thaw_modal};
use growing::{culture, culture_rows, passage_modal};
use model::{Culture, CultureStatus, FreezeBatch, Thaw};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CultureTab {
    #[default]
    Growing,
    Frozen,
}

#[derive(Clone, Debug)]
pub struct PassageDraft {
    pub culture: u64,
    pub ratio: u32,
    pub vessel: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct ThawDraft {
    pub batch: u64,
    pub thaw: Thaw,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    Passage(PassageDraft),
    Thaw(ThawDraft),
    DeleteLine(Id),
    DeleteBatch(Id),
    /// Batch and position of the thaw in it.
    RemoveThaw(Id, usize),
}

/// Never saved.
#[derive(Default)]
pub struct State {
    tab: CultureTab,
    selected: Option<Id>,
    selected_batch: Option<Id>,
    dialog: Option<Dialog>,
}

impl State {
    pub fn modal_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.selected_batch = None;
        self.dialog = None;
    }
}

pub fn open(st: &mut UiState, id: Id) {
    st.view = View::Culture;
    st.culture.tab = CultureTab::Growing;
    st.culture.selected = Some(id);
}

pub fn create(lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let id = lab.new_id();
    lab.cultures.push(Culture {
        id,
        ..Culture::default()
    });
    open(st, id);
    st.created(id);
    *dirty = true;
}

/// A frozen batch, prefilled from `culture` when vials of it are being frozen.
pub fn create_batch(lab: &mut Lab, st: &mut UiState, dirty: &mut bool, culture: Option<Id>) {
    let id = lab.new_id();
    let source = lab.cultures.iter().find(|c| Some(c.id) == culture);
    let batch = FreezeBatch {
        id,
        line: source.map(|c| c.line.clone()).unwrap_or_default(),
        culture_id: source.map(|c| c.id),
        passage: source.map_or(0, |c| c.passage),
        vials: 1,
        ..FreezeBatch::default()
    };
    lab.freezes.push(batch);
    st.view = View::Culture;
    st.culture.tab = CultureTab::Frozen;
    st.culture.selected_batch = Some(id);
    st.created(id);
    *dirty = true;
}

/// Moves the line to its next passage and files the notebook entry for it.
/// Returns the new passage number.
pub fn record_passage(lab: &mut Lab, draft: &PassageDraft) -> u32 {
    let note_id = lab.new_id();
    let passage_protocol = lab
        .protocols
        .iter()
        .find(|p| p.name.to_lowercase().contains("passage"))
        .map(|p| p.id);
    let mut line_name = String::new();
    let mut new_passage = 0;

    if let Some(culture) = lab.cultures.iter_mut().find(|c| c.id == draft.culture) {
        culture.passage = culture.passage.saturating_add(1);
        culture.last_split = today();
        culture.confluency = 25;
        culture.status = CultureStatus::Growing;
        if !draft.vessel.trim().is_empty() {
            culture.vessel = draft.vessel.trim().to_owned();
        }
        line_name = culture.line.clone();
        new_passage = culture.passage;
    }

    let body = format!(
        "Split 1:{} into {}.{}",
        draft.ratio,
        if draft.vessel.trim().is_empty() {
            "the same vessel"
        } else {
            draft.vessel.as_str()
        },
        if draft.note.trim().is_empty() {
            String::new()
        } else {
            format!("\n\n{}", draft.note.trim())
        }
    );
    lab.notebook.push(Note {
        id: note_id,
        created: Local::now(),
        date: today(),
        title: format!("Passaged {} — P{}", line_name, new_passage),
        body,
        tags: "cell culture".to_owned(),
        status: NoteStatus::Completed,
        experiment: String::new(),
        protocol_id: passage_protocol,
        attachments: Vec::new(),
    });

    new_passage
}

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    widgets::ensure_selected(
        &mut st.culture.selected,
        |id| lab.cultures.iter().any(|c| c.id == id),
        || lab.cultures.first().map(|c| c.id),
    );
    widgets::ensure_selected(
        &mut st.culture.selected_batch,
        |id| lab.freezes.iter().any(|b| b.id == id),
        || lab.freezes.iter().max_by_key(|b| b.frozen).map(|b| b.id),
    );

    list(ui, lab, st, dirty);
    match st.culture.tab {
        CultureTab::Growing => culture(ui, lab, st, dirty),
        CultureTab::Frozen => batch(ui, lab, st, dirty),
    }
    dialogs(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    widgets::list_panel(ui, "culture-list").show(ui, |ui| {
        new_clicked = widgets::list_header(ui, "Cell culture", false);
        widgets::tabs(
            ui,
            &mut st.culture.tab,
            &[
                (CultureTab::Growing, "In culture"),
                (CultureTab::Frozen, "Frozen vials"),
            ],
        );
        ui.add_space(SP_SM);
        widgets::search(
            ui,
            &mut st.search,
            match st.culture.tab {
                CultureTab::Growing => "Search lines, media",
                CultureTab::Frozen => "Search lines, locations",
            },
        );
        ui.add_space(SP_SM);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match st.culture.tab {
                CultureTab::Growing => new_clicked |= culture_rows(ui, lab, st),
                CultureTab::Frozen => batch_rows(ui, lab, st),
            });
    });
    if new_clicked {
        match st.culture.tab {
            CultureTab::Growing => create(lab, st, dirty),
            CultureTab::Frozen => create_batch(lab, st, dirty, None),
        }
    }
}

fn dialogs(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let Some(dialog) = st.culture.dialog.clone() else {
        return;
    };
    match dialog {
        Dialog::Passage(draft) => passage_modal(ui, lab, st, dirty, draft),
        Dialog::Thaw(draft) => thaw_modal(ui, lab, st, dirty, draft),
        Dialog::DeleteLine(culture_id) => {
            if let Some(confirmed) = widgets::confirm(
                ui.ctx(),
                "delete-culture",
                "Remove this cell line?",
                "Its passage history and frozen vials stay, but the culture record is removed.",
                "Remove line",
            ) {
                if confirmed {
                    lab.delete_culture(culture_id);
                    st.culture.selected = None;
                    *dirty = true;
                }
                st.culture.dialog = None;
            }
        }
        Dialog::RemoveThaw(batch_id, index) => {
            if let Some(confirmed) = widgets::confirm(
                ui.ctx(),
                "remove-thaw",
                "Remove this thaw?",
                "Its date, viability and note are deleted and the vials count as frozen again.",
                "Remove",
            ) {
                if confirmed
                    && let Some(batch) = lab.freezes.iter_mut().find(|b| b.id == batch_id)
                    && index < batch.thaws.len()
                {
                    batch.thaws.remove(index);
                    *dirty = true;
                }
                st.culture.dialog = None;
            }
        }
        Dialog::DeleteBatch(batch_id) => {
            if let Some(confirmed) = widgets::confirm(
                ui.ctx(),
                "delete-freeze",
                "Delete this batch?",
                "Its vial count and thaw history will be removed. This cannot be undone.",
                "Delete batch",
            ) {
                if confirmed {
                    lab.freezes.retain(|b| b.id != batch_id);
                    st.culture.selected_batch = None;
                    *dirty = true;
                }
                st.culture.dialog = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocols::model::Protocol;

    #[test]
    fn a_passage_advances_the_line_and_files_a_linked_note() {
        let mut lab = Lab::default();
        lab.protocols.push(Protocol {
            id: 7,
            name: "Passage adherent cells".to_owned(),
            ..Protocol::default()
        });
        lab.cultures.push(Culture {
            id: 8,
            line: "HeLa".to_owned(),
            passage: 4,
            confluency: 90,
            status: CultureStatus::ReadyToSplit,
            vessel: "T75".to_owned(),
            ..Culture::default()
        });
        let draft = PassageDraft {
            culture: 8,
            ratio: 5,
            vessel: " T175 ".to_owned(),
            note: "healthy".to_owned(),
        };
        assert_eq!(record_passage(&mut lab, &draft), 5);
        let culture = &lab.cultures[0];
        assert_eq!((culture.passage, culture.confluency), (5, 25));
        assert_eq!(culture.status, CultureStatus::Growing);
        assert_eq!(culture.vessel, "T175");
        let note = &lab.notebook[0];
        assert_eq!(note.title, "Passaged HeLa — P5");
        assert_eq!(note.body, "Split 1:5 into  T175 .\n\nhealthy");
        assert_eq!(note.protocol_id, Some(7));
    }
}

#[cfg(test)]
mod window_tests {
    use crate::test_window::{
        click, exists, headless, inputs, is_editable, keys, open, scratch, type_into,
    };
    use egui::Key;
    use egui_kittest::kittest::{By, Queryable};

    #[test]
    fn vials_are_frozen_from_a_culture_and_then_thawed() {
        let mut h = open(scratch("freeze"));
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        type_into(&mut h, 1, "HeLa");
        click(&mut h, "Freeze vials", 0);
        let batch = &h.state().session.lab.freezes[0];
        assert_eq!((batch.line.as_str(), batch.remaining()), ("HeLa", 1));
        assert_eq!(batch.culture_id, Some(h.state().session.lab.cultures[0].id));

        click(&mut h, "Thaw", 0);
        let today = crate::format::iso_date(crate::format::today());
        {
            // The batch's own "Frozen on" is today too; the dialog's comes last.
            let dates: Vec<_> = h
                .get_all(By::new().predicate(is_editable).value(&today))
                .collect();
            let date = dates.last().unwrap();
            date.focus();
            date.type_text("x");
        }
        h.run_steps(3);
        click(&mut h, "Record thaw", 0);
        assert_eq!(
            h.state().session.lab.freezes[0].remaining(),
            1,
            "invalid date"
        );
        // Index 0 is the sidebar entry, then the batch's own button.
        click(&mut h, "Today", 2);
        click(&mut h, "Record thaw", 0);
        assert_eq!(h.state().session.lab.freezes[0].remaining(), 0);
        click(&mut h, "Remove thaw", 0);
        assert_eq!(
            h.state().session.lab.freezes[0].remaining(),
            0,
            "asks first"
        );
        click(&mut h, "Remove", 0);
        assert_eq!(h.state().session.lab.freezes[0].remaining(), 1);
        click(&mut h, "Thaw", 0);
        click(&mut h, "Record thaw", 0);
        click(&mut h, "Thaw", 0);
        assert!(
            !exists(&h, "Record thaw"),
            "an empty batch cannot be thawed"
        );
    }

    #[test]
    fn what_is_typed_in_the_passage_dialog_is_recorded() {
        let mut h = headless();
        keys(&mut h, Key::Num5);
        click(&mut h, "Add a cell line", 0);
        click(&mut h, "Record passage", 0);
        h.get_by_value("1:4").click();
        h.run_steps(3);
        click(&mut h, "1:10", 0);
        // The dialog's two inputs come after the screen's.
        let count = inputs(&h);
        type_into(&mut h, count - 2, "T175");
        type_into(&mut h, count - 1, "looks healthy");
        click(&mut h, "Record passage", 1);

        let lab = &h.state().session.lab;
        assert!(lab.cultures[0].vessel.contains("T175"));
        let body = &lab.notebook[0].body;
        assert!(body.starts_with("Split 1:10 into "), "{body}");
        assert!(
            body.contains("T175") && body.ends_with("looks healthy"),
            "{body}"
        );
    }
}
