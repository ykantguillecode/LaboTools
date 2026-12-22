//! Cell culture: passage, confluency, feeding and the frozen vial log.

mod frozen;
mod growing;
pub mod model;

use chrono::NaiveDate;
use egui::Ui;

use crate::actions;
use crate::app::{CultureTab, UiState};
use crate::lab::Lab;
use crate::theme::{self, SP_SM};
use frozen::{batch, batch_rows, thaw_modal};
use growing::{culture, culture_rows, passage_modal};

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

pub fn show(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if st
        .selected_culture
        .is_none_or(|id| lab.cultures.iter().all(|c| c.id != id))
    {
        st.selected_culture = lab.cultures.first().map(|c| c.id);
    }
    if st
        .selected_freeze
        .is_none_or(|id| lab.freezes.iter().all(|b| b.id != id))
    {
        st.selected_freeze = lab.freezes.iter().max_by_key(|b| b.frozen).map(|b| b.id);
    }

    list(ui, lab, st, dirty);
    match st.culture_tab {
        CultureTab::Growing => culture(ui, lab, st, dirty),
        CultureTab::Frozen => batch(ui, lab, st, dirty),
    }
    dialogs(ui, lab, st, dirty);
}

fn list(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    let mut new_clicked = false;
    theme::list_panel(ui, "culture-list").show(ui, |ui| {
        new_clicked = theme::list_header(ui, "Cell culture", false);
        theme::tabs(
            ui,
            &mut st.culture_tab,
            &[
                (CultureTab::Growing, "In culture"),
                (CultureTab::Frozen, "Frozen vials"),
            ],
        );
        ui.add_space(SP_SM);
        theme::search(
            ui,
            &mut st.search,
            match st.culture_tab {
                CultureTab::Growing => "Search lines, media",
                CultureTab::Frozen => "Search lines, locations",
            },
        );
        ui.add_space(SP_SM);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match st.culture_tab {
                CultureTab::Growing => new_clicked |= culture_rows(ui, lab, st),
                CultureTab::Frozen => batch_rows(ui, lab, st),
            });
    });
    if new_clicked {
        match st.culture_tab {
            CultureTab::Growing => actions::new_culture(lab, st),
            CultureTab::Frozen => actions::new_freeze(lab, st, None),
        }
        *dirty = true;
    }
}

fn dialogs(ui: &mut Ui, lab: &mut Lab, st: &mut UiState, dirty: &mut bool) {
    if let Some(draft) = st.passage.clone() {
        passage_modal(ui, lab, st, dirty, draft);
    }
    if let Some(draft) = st.thaw.clone() {
        thaw_modal(ui, lab, st, dirty, draft);
    }
    if let Some(culture_id) = st.confirm_culture {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-culture",
            &mut open,
            "Remove this cell line?",
            "Its passage history and frozen vials stay, but the culture record is removed.",
            "Remove line",
        ) {
            lab.delete_culture(culture_id);
            st.selected_culture = None;
            *dirty = true;
        }
        if !open {
            st.confirm_culture = None;
        }
    }
    if let Some((batch_id, index)) = st.confirm_thaw {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "remove-thaw",
            &mut open,
            "Remove this thaw?",
            "Its date, viability and note are deleted and the vials count as frozen again.",
            "Remove",
        ) && let Some(batch) = lab.freezes.iter_mut().find(|b| b.id == batch_id)
            && index < batch.thaws.len()
        {
            batch.thaws.remove(index);
            *dirty = true;
        }
        if !open {
            st.confirm_thaw = None;
        }
    }
    if let Some(batch_id) = st.confirm_freeze {
        let mut open = true;
        if theme::confirm(
            ui.ctx(),
            "delete-freeze",
            &mut open,
            "Delete this batch?",
            "Its vial count and thaw history will be removed. This cannot be undone.",
            "Delete batch",
        ) {
            lab.freezes.retain(|b| b.id != batch_id);
            st.selected_freeze = None;
            *dirty = true;
        }
        if !open {
            st.confirm_freeze = None;
        }
    }
}
