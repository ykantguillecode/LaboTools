//! The lab: everything that is persisted as JSON in one file.

use serde::{Deserialize, Serialize};

use crate::culture::model::{Culture, FreezeBatch};
use crate::inventory::model::Reagent;
use crate::notebook::model::Note;
use crate::plates::model::Plate;
use crate::protocols::model::Protocol;
use crate::stocks::model::Stock;
use crate::timers::model::BenchTimer;

pub type Id = u64;

/// Highest lab file schema this build can read and write.
/// 2 added plates and freeze batches. Newer files are refused; the released
/// 0.1.0-alpha has no such check and drops both on its next save.
pub const SCHEMA: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Follow system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Lab {
    pub schema: u32,
    pub name: String,
    pub notebook: Vec<Note>,
    pub protocols: Vec<Protocol>,
    pub cultures: Vec<Culture>,
    pub reagents: Vec<Reagent>,
    pub stocks: Vec<Stock>,
    pub timers: Vec<BenchTimer>,
    pub plates: Vec<Plate>,
    pub freezes: Vec<FreezeBatch>,
    pub next_id: Id,
    pub settings: Settings,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            name: "My lab".to_owned(),
            notebook: Vec::new(),
            protocols: Vec::new(),
            cultures: Vec::new(),
            reagents: Vec::new(),
            stocks: Vec::new(),
            timers: Vec::new(),
            plates: Vec::new(),
            freezes: Vec::new(),
            next_id: 1,
            settings: Settings::default(),
        }
    }
}

impl Lab {
    pub fn new_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "My lab"
        } else {
            &self.name
        }
    }

    pub fn is_empty(&self) -> bool {
        self.notebook.is_empty()
            && self.protocols.is_empty()
            && self.cultures.is_empty()
            && self.reagents.is_empty()
            && self.stocks.is_empty()
            && self.plates.is_empty()
            && self.freezes.is_empty()
    }

    pub fn notes_newest_first(&self) -> Vec<&Note> {
        let mut notes: Vec<&Note> = self.notebook.iter().collect();
        notes.sort_by_key(|n| std::cmp::Reverse((n.date, n.created)));
        notes
    }

    /// Removes a notebook entry and the links that pointed at it.
    pub fn delete_note(&mut self, id: Id) {
        self.notebook.retain(|n| n.id != id);
        for plate in &mut self.plates {
            if plate.note_id == Some(id) {
                plate.note_id = None;
            }
        }
    }

    /// Removes a culture. Its frozen vials are physical, so the batches stay.
    pub fn delete_culture(&mut self, id: Id) {
        self.cultures.retain(|c| c.id != id);
        for batch in &mut self.freezes {
            if batch.culture_id == Some(id) {
                batch.culture_id = None;
            }
        }
    }

    pub fn needs_passage(&self) -> usize {
        self.cultures.iter().filter(|c| c.needs_passage()).count()
    }

    pub fn low_stock(&self) -> usize {
        self.reagents.iter().filter(|r| r.is_low()).count()
    }

    #[cfg(test)]
    pub fn expiring_soon(&self) -> usize {
        self.reagents
            .iter()
            .filter(|r| r.expires_within(30) && !r.is_expired())
            .count()
    }

    #[cfg(test)]
    pub fn expired(&self) -> usize {
        self.reagents.iter().filter(|r| r.is_expired()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::today;

    #[test]
    fn expired_reagents_do_not_count_as_expiring() {
        let mut lab = Lab::default();
        for days in [-1, 5] {
            lab.reagents.push(Reagent {
                expiry: Some(today() + chrono::Duration::days(days)),
                ..Reagent::default()
            });
        }
        assert_eq!((lab.expiring_soon(), lab.expired()), (1, 1));
    }

    #[test]
    fn deleting_records_unlinks_but_keeps_plates_and_batches() {
        let mut lab = crate::demo::lab();
        let note = lab.plates[0].note_id.unwrap();
        let culture = lab.freezes[0].culture_id.unwrap();
        lab.delete_note(note);
        lab.delete_culture(culture);
        assert_eq!(
            (lab.plates[0].note_id, lab.freezes[0].culture_id),
            (None, None)
        );
        assert_eq!(lab.freezes.len(), 2);
    }
}
