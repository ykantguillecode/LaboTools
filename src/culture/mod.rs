//! Cell culture: passage, confluency, feeding and the frozen vial log.

mod frozen;
mod growing;
pub mod model;

use chrono::NaiveDate;
use egui::Ui;

use crate::lab::{Id, Lab};
use crate::theme::SP_SM;
use crate::ui_state::{UiState, View};
use crate::widgets;
use frozen::{batch, batch_rows, thaw_modal};
use growing::{culture, culture_rows, passage_modal};
use model::{Culture, FreezeBatch};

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
    pub date: NaiveDate,
    pub vials: u32,
    pub viability: Option<f32>,
    pub note: String,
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
