//! What is open, selected and asked for. Never saved.

use std::path::PathBuf;
use std::time::Instant;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::calculators::CalcState;
use crate::lab::{Area, Id};
use crate::{blots, culture, inventory, notebook, plates, protocols, stocks, timers};

/// The name of egui's `COMMAND` modifier on this platform.
pub const MOD: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// A key pressed with [`MOD`].
#[derive(Clone, Copy)]
pub struct Shortcut {
    key: Key,
    text: &'static str,
}

impl Shortcut {
    pub const NEW_ENTRY: Self = Self {
        key: Key::N,
        text: "N",
    };
    pub const SAVE: Self = Self {
        key: Key::S,
        text: "S",
    };
    pub const SIDEBAR: Self = Self {
        key: Key::B,
        text: "B",
    };
    pub const PREFERENCES: Self = Self {
        key: Key::Comma,
        text: ",",
    };

    /// Consumes the key press, so that no widget sees it too.
    pub fn pressed(self, ui: &egui::Ui) -> bool {
        let shortcut = KeyboardShortcut::new(Modifiers::COMMAND, self.key);
        ui.input_mut(|i| i.consume_shortcut(&shortcut))
    }

    pub fn hint(self) -> String {
        format!("{MOD}+{}", self.text)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Notebook,
    Protocols,
    Plates,
    Blots,
    Culture,
    Stocks,
    Inventory,
    Timers,
    Calculators,
    Settings,
}

impl View {
    /// The sidebar's groups, in order. Settings sits apart, at the bottom.
    pub const SECTIONS: [(&str, &[Self]); 3] = [
        (
            "Records",
            &[
                Self::Overview,
                Self::Notebook,
                Self::Protocols,
                Self::Plates,
                Self::Blots,
            ],
        ),
        (
            "Cells and materials",
            &[Self::Culture, Self::Stocks, Self::Inventory],
        ),
        ("Bench", &[Self::Timers, Self::Calculators]),
    ];

    /// Every screen, in sidebar order.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::SECTIONS
            .into_iter()
            .flat_map(|(_, views)| views.iter().copied())
            .chain([Self::Settings])
    }

    /// Ctrl+1…9 are taken; screens past them go without a shortcut.
    pub fn shortcut(self) -> Option<Shortcut> {
        let (key, text) = match self {
            Self::Overview => (Key::Num1, "1"),
            Self::Notebook => (Key::Num2, "2"),
            Self::Protocols => (Key::Num3, "3"),
            Self::Plates => (Key::Num4, "4"),
            Self::Culture => (Key::Num5, "5"),
            Self::Stocks => (Key::Num6, "6"),
            Self::Inventory => (Key::Num7, "7"),
            Self::Timers => (Key::Num8, "8"),
            Self::Calculators => (Key::Num9, "9"),
            Self::Settings => return Some(Shortcut::PREFERENCES),
            Self::Blots => return None,
        };
        Some(Shortcut { key, text })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Today",
            Self::Notebook => "Notebook",
            Self::Protocols => "Protocols",
            Self::Plates => "Plates",
            Self::Blots => "Western blot",
            Self::Culture => "Cell culture",
            Self::Inventory => "Inventory",
            Self::Stocks => "Strains & stocks",
            Self::Timers => "Timers",
            Self::Calculators => "Calculators",
            Self::Settings => "Settings",
        }
    }

    /// The line of work that can hide this screen from the sidebar, if any.
    pub fn area(self) -> Option<Area> {
        match self {
            Self::Culture => Some(Area::Cells),
            Self::Plates | Self::Stocks => Some(Area::Molecular),
            Self::Blots => Some(Area::Proteins),
            _ => None,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::all().find(|view| {
            view.label().eq_ignore_ascii_case(key)
                || matches!(
                    (key, view),
                    ("dashboard" | "overview", Self::Overview)
                        | ("blots" | "wb", Self::Blots)
                        | ("notes", Self::Notebook)
                        | ("culture", Self::Culture)
                        | ("stocks", Self::Stocks)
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
    /// Counts view changes, so each arrival fades in once.
    pub view_epoch: u32,
    last_view: Option<View>,
    pub search: String,
    pub focus_title: Option<Id>,
    pub toast: Option<(String, Instant)>,
    pub sidebar_hidden: bool,
    pub dialog: Option<AppDialog>,
    /// The first-run assistant, while it is up.
    pub wizard: Option<crate::wizard::State>,
    pub today: crate::dashboard::State,
    pub notebook: notebook::State,
    pub protocols: protocols::State,
    pub culture: culture::State,
    pub plates: plates::State,
    pub blots: blots::State,
    pub stocks: stocks::State,
    pub inventory: inventory::State,
    pub timers: timers::State,
    pub calc: CalcState,
}

impl UiState {
    /// Call once a frame: notes that the view changed since the last one.
    pub fn track_view(&mut self) {
        // The first view is not an arrival, so it does not fade.
        if self.last_view.is_some_and(|last| last != self.view) {
            self.view_epoch = self.view_epoch.wrapping_add(1);
        }
        self.last_view = Some(self.view);
    }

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
            || self.blots.modal_open()
            || self.stocks.modal_open()
            || self.inventory.modal_open()
            || self.timers.modal_open()
    }

    pub fn clear_selection(&mut self) {
        self.notebook.clear_selection();
        self.protocols.clear_selection();
        self.culture.clear_selection();
        self.plates.clear_selection();
        self.blots.clear_selection();
        self.stocks.clear_selection();
        self.inventory.clear_selection();
        self.timers.clear_selection();
    }
}
