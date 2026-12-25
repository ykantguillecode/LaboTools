//! The lab: everything that is persisted as JSON in one file.

use crate::format::or_unnamed;
use serde::{Deserialize, Serialize};

use crate::blots::model::Blot;
use crate::culture::model::{Culture, FreezeBatch};
use crate::inventory::model::Reagent;
use crate::notebook::model::Note;
use crate::plates::model::Plate;
use crate::protocols::model::Protocol;
use crate::stocks::model::Stock;
use crate::timers::model::BenchTimer;

pub type Id = u64;

/// Highest lab file schema this build can read and write.
/// 2 added plates and freeze batches. 3 added blots, antibodies, qPCR plates and
/// note attachments. Newer files are refused; the released 0.1.0-alpha has no
/// such check and drops both on its next save.
pub const SCHEMA: u32 = 3;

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

/// The interface accent. The colours live in the UI crate, which checks that
/// each one reads well on both themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Teal,
    Blue,
    Violet,
    Rose,
    Amber,
    Graphite,
}

impl Accent {
    pub const ALL: [Self; 6] = [
        Self::Teal,
        Self::Blue,
        Self::Violet,
        Self::Rose,
        Self::Amber,
        Self::Graphite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Blue => "Blue",
            Self::Violet => "Violet",
            Self::Rose => "Rose",
            Self::Amber => "Amber",
            Self::Graphite => "Graphite",
        }
    }
}

/// A line of work. Turning one off only hides its sidebar entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Cells,
    Molecular,
    Proteins,
}

impl Area {
    pub const ALL: [Self; 3] = [Self::Cells, Self::Molecular, Self::Proteins];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cells => "Cells",
            Self::Molecular => "Molecular",
            Self::Proteins => "Proteins",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Areas {
    pub cells: bool,
    pub molecular: bool,
    pub proteins: bool,
}

impl Default for Areas {
    fn default() -> Self {
        Self {
            cells: true,
            molecular: true,
            proteins: true,
        }
    }
}

impl Areas {
    pub fn get(&self, area: Area) -> bool {
        match area {
            Area::Cells => self.cells,
            Area::Molecular => self.molecular,
            Area::Proteins => self.proteins,
        }
    }

    pub fn get_mut(&mut self, area: Area) -> &mut bool {
        match area {
            Area::Cells => &mut self.cells,
            Area::Molecular => &mut self.molecular,
            Area::Proteins => &mut self.proteins,
        }
    }
}

/// Interface scale limits; a hand-edited file cannot leave them.
pub const SCALE_RANGE: (f32, f32) = (0.8, 1.5);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    // Defaults are not written, so a file nobody customized stays as it was.
    #[serde(skip_serializing_if = "is_default")]
    pub accent: Accent,
    /// Interface scale; read it through [`Settings::scale`].
    #[serde(skip_serializing_if = "is_one")]
    pub scale: f32,
    #[serde(skip_serializing_if = "is_default")]
    pub areas: Areas,
    /// No transitions at all.
    #[serde(skip_serializing_if = "is_default")]
    pub reduce_motion: bool,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn is_one(scale: &f32) -> bool {
    *scale == 1.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            accent: Accent::default(),
            scale: 1.0,
            areas: Areas::default(),
            reduce_motion: false,
        }
    }
}

impl Settings {
    pub fn scale(&self) -> f32 {
        if self.scale.is_finite() {
            self.scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1)
        } else {
            1.0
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blots: Vec<Blot>,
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
            blots: Vec::new(),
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
        or_unnamed(&self.name, "My lab")
    }

    pub fn is_empty(&self) -> bool {
        self.notebook.is_empty()
            && self.protocols.is_empty()
            && self.cultures.is_empty()
            && self.reagents.is_empty()
            && self.stocks.is_empty()
            && self.plates.is_empty()
            && self.freezes.is_empty()
            && self.blots.is_empty()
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
        for blot in &mut self.blots {
            if blot.note_id == Some(id) {
                blot.note_id = None;
            }
        }
    }

    /// Removes a protocol and unlinks the notebook entries that used it.
    pub fn delete_protocol(&mut self, id: Id) {
        self.protocols.retain(|p| p.id != id);
        for note in &mut self.notebook {
            if note.protocol_id == Some(id) {
                note.protocol_id = None;
            }
        }
    }

    /// Removes a reagent and the blot probes' antibody links to it.
    pub fn delete_reagent(&mut self, id: Id) {
        self.reagents.retain(|r| r.id != id);
        for probe in self.blots.iter_mut().flat_map(|b| &mut b.probes) {
            if probe.primary == Some(id) {
                probe.primary = None;
            }
            if probe.secondary == Some(id) {
                probe.secondary = None;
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
}

#[cfg(test)]
mod tests {
    use crate::lab::{Lab, Settings};

    #[test]
    fn old_settings_load_with_defaults_and_scale_stays_in_range() {
        let s: Settings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(
            (s.scale(), s.areas.proteins, s.reduce_motion),
            (1.0, true, false)
        );
        let wild = Settings {
            scale: 40.0,
            ..Settings::default()
        };
        assert_eq!(wild.scale(), 1.5);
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

    #[test]
    fn deleting_a_note_unlinks_blots_too() {
        let mut lab = crate::demo::lab();
        let note = lab.blots[0].note_id.unwrap();
        lab.delete_note(note);
        assert_eq!(lab.blots[0].note_id, None);
    }

    #[test]
    fn deleting_a_protocol_unlinks_notes() {
        let mut lab = crate::demo::lab();
        let protocol = lab.notebook.iter().find_map(|n| n.protocol_id).unwrap();
        lab.delete_protocol(protocol);
        assert!(lab.notebook.iter().all(|n| n.protocol_id != Some(protocol)));
        assert!(lab.protocols.iter().all(|p| p.id != protocol));
    }

    #[test]
    fn deleting_a_reagent_unlinks_probes() {
        let mut lab = crate::demo::lab();
        let probe = &lab.blots[0].probes[0];
        let (primary, secondary) = (probe.primary.unwrap(), probe.secondary.unwrap());
        lab.delete_reagent(primary);
        let probe = &lab.blots[0].probes[0];
        assert_eq!((probe.primary, probe.secondary), (None, Some(secondary)));
        lab.delete_reagent(secondary);
        assert_eq!(lab.blots[0].probes[0].secondary, None);
        assert!(
            lab.reagents
                .iter()
                .all(|r| r.id != primary && r.id != secondary)
        );
    }

    #[test]
    fn deleting_a_probe_purges_its_signals() {
        let mut lab: Lab = crate::demo::lab();
        let blot = &mut lab.blots[0];
        let gone = blot.probes[0].id;
        let kept = blot.probes[1].id;
        blot.delete_probe(gone);
        assert_eq!(blot.probes.len(), 1);
        assert!(blot.lanes.iter().all(|l| !l.signals.contains_key(&gone)));
        assert!(blot.lanes.iter().all(|l| l.signals.contains_key(&kept)));
    }
}
