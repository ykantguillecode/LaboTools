//! What is open, selected and asked for. Never saved.

use std::path::PathBuf;
use std::time::Instant;

use crate::calculators::CalcState;
use crate::lab::Id;
use crate::{culture, inventory, notebook, plates, protocols, stocks, timers};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Notebook,
    Protocols,
    Plates,
    Culture,
    Stocks,
    Inventory,
    Timers,
    Calculators,
    Settings,
}

impl View {
    /// Sidebar order, which Ctrl+1…9 follows.
    pub const ALL: [Self; 10] = [
        Self::Overview,
        Self::Notebook,
        Self::Protocols,
        Self::Plates,
        Self::Culture,
        Self::Stocks,
        Self::Inventory,
        Self::Timers,
        Self::Calculators,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Notebook => "Notebook",
            Self::Protocols => "Protocols",
            Self::Plates => "Plates",
            Self::Culture => "Cell culture",
            Self::Inventory => "Inventory",
            Self::Stocks => "Strains & stocks",
            Self::Timers => "Timers",
            Self::Calculators => "Calculators",
            Self::Settings => "Settings",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| {
            view.label().eq_ignore_ascii_case(key)
                || matches!(
                    (key, view),
                    ("dashboard", Self::Overview)
                        | ("notes", Self::Notebook)
                        | ("protocols", Self::Protocols)
                        | ("plates", Self::Plates)
                        | ("culture", Self::Culture)
                        | ("inventory", Self::Inventory)
                        | ("stocks", Self::Stocks)
                        | ("timers", Self::Timers)
                        | ("calculators", Self::Calculators)
                        | ("settings", Self::Settings)
                )
        })
    }
}

/// The dialogs that belong to the whole app; features keep their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppDialog {
    Shortcuts,
    About,
    LoadExample,
    ClearData,
    Restore(PathBuf),
}

#[derive(Default)]
pub struct UiState {
    pub view: View,
    pub search: String,
    pub focus_title: Option<Id>,
    pub toast: Option<(String, Instant)>,
    pub sidebar_hidden: bool,
    pub dialog: Option<AppDialog>,
    pub notebook: notebook::State,
    pub protocols: protocols::State,
    pub culture: culture::State,
    pub plates: plates::State,
    pub stocks: stocks::State,
    pub inventory: inventory::State,
    pub timers: timers::State,
    pub calc: CalcState,
    pub force_save: bool,
    pub export_backup: bool,
    pub clear_data: bool,
}

impl UiState {
    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((
            text.into(),
            Instant::now() + std::time::Duration::from_secs(4),
        ));
    }

    /// A new record shows whole, ready to be named.
    pub fn created(&mut self, id: Id) {
        self.search.clear();
        self.focus_title = Some(id);
    }

    /// Whether `id`'s title should take focus now; asks only once.
    pub fn take_focus(&mut self, id: Id) -> bool {
        let wanted = self.focus_title == Some(id);
        if wanted {
            self.focus_title = None;
        }
        wanted
    }

    pub fn modal_open(&self) -> bool {
        self.dialog.is_some()
            || self.notebook.modal_open()
            || self.protocols.modal_open()
            || self.culture.modal_open()
            || self.plates.modal_open()
            || self.stocks.modal_open()
            || self.inventory.modal_open()
            || self.timers.modal_open()
    }

    pub fn clear_selection(&mut self) {
        self.notebook.clear_selection();
        self.protocols.clear_selection();
        self.culture.clear_selection();
        self.plates.clear_selection();
        self.stocks.clear_selection();
        self.inventory.clear_selection();
    }
}
