//! Shared "create a record and open it" actions.

use chrono::Local;

use crate::app::{CultureTab, UiState, View};
use crate::culture::model::{Culture, CultureStatus, FreezeBatch};
use crate::format::today;
use crate::inventory::model::Reagent;
use crate::lab::Lab;
use crate::notebook::model::{Note, NoteStatus};
use crate::plates::model::Plate;
use crate::protocols::model::Protocol;
use crate::stocks::model::Stock;

pub fn new_note(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    let now = Local::now();
    lab.notebook.push(Note {
        id,
        created: now,
        date: now.date_naive(),
        status: NoteStatus::Completed,
        ..Note::default()
    });
    st.view = View::Notebook;
    st.selected_note = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

pub fn new_protocol(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    let step_id = lab.new_id();
    let mut protocol = Protocol {
        id,
        updated: Local::now(),
        ..Protocol::default()
    };
    protocol.steps.push(crate::protocols::model::ProtocolStep {
        id: step_id,
        ..Default::default()
    });
    lab.protocols.push(protocol);
    st.view = View::Protocols;
    st.selected_protocol = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
    // A new procedure has nothing to read yet.
    st.editing_steps = Some(id);
}

pub fn new_plate(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    lab.plates.push(Plate {
        id,
        date: today(),
        ..Plate::default()
    });
    st.view = View::Plates;
    st.selected_plate = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

pub fn new_culture(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    lab.cultures.push(Culture {
        id,
        last_split: today(),
        last_feed: today(),
        status: CultureStatus::Growing,
        ..Culture::default()
    });
    st.view = View::Culture;
    st.culture_tab = CultureTab::Growing;
    st.selected_culture = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

/// A frozen batch, prefilled from `culture` when vials of it are being frozen.
pub fn new_freeze(lab: &mut Lab, st: &mut UiState, culture: Option<u64>) {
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
    st.culture_tab = CultureTab::Frozen;
    st.selected_freeze = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

pub fn new_reagent(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    lab.reagents.push(Reagent {
        id,
        updated: today(),
        ..Reagent::default()
    });
    st.view = View::Inventory;
    st.selected_reagent = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

pub fn new_stock(lab: &mut Lab, st: &mut UiState) {
    let id = lab.new_id();
    lab.stocks.push(Stock {
        id,
        stored: today(),
        ..Stock::default()
    });
    st.view = View::Stocks;
    st.selected_stock = Some(id);
    st.search.clear();
    st.focus_title = Some(id);
}

pub fn add_timer(lab: &mut Lab, label: impl Into<String>, secs: u32) -> u64 {
    let id = lab.new_id();
    let label = label.into();
    lab.timers.push(crate::timers::model::BenchTimer {
        id,
        label: if label.trim().is_empty() {
            "Bench timer".to_owned()
        } else {
            label
        },
        duration_secs: secs,
        paused_secs: secs,
        ..Default::default()
    });
    id
}
