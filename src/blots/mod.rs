//! Western blots. The screen is a placeholder until the feature lands.

use crate::lab::Lab;
use crate::ui_state::UiState;
use crate::widgets;

/// Never saved.
#[derive(Default)]
pub struct State;

impl State {
    pub fn modal_open(&self) -> bool {
        false
    }

    pub fn clear_selection(&mut self) {}
}

pub fn show(ui: &mut egui::Ui, _lab: &mut Lab, _st: &mut UiState, _dirty: &mut bool) {
    widgets::page(ui, 560.0, |ui| {
        widgets::page_header(
            ui,
            "Western blot",
            "Lanes, antibodies and band quantification.",
            |_ui| {},
        );
        widgets::caption(
            ui,
            "Nothing here yet. Blots will be planned and quantified on this screen.",
        );
    });
}
