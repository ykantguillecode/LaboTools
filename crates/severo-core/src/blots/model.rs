//! Western blots.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::format::{or_unnamed, today};
use crate::lab::Id;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lane {
    pub sample: String,
    pub condition: String,
    pub ug_per_ul: f64,
    pub ladder: bool,
    /// Band signal per probe, keyed by `Probe::id`.
    pub signals: BTreeMap<Id, f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Probe {
    pub id: Id,
    pub target: String,
    pub kda: f64,
    pub loading_control: bool,
    /// Reagent with an `Antibody`.
    pub primary: Option<Id>,
    pub primary_dilution: f64,
    pub secondary: Option<Id>,
    pub secondary_dilution: f64,
    pub volume_ml: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Blot {
    pub id: Id,
    pub name: String,
    pub date: NaiveDate,
    pub note_id: Option<Id>,
    pub gel_percent: f64,
    pub load_ug: f64,
    pub well_ul: f64,
    pub buffer_x: f64,
    /// Name of the control sample the signals are compared with.
    pub control: String,
    pub lanes: Vec<Lane>,
    pub probes: Vec<Probe>,
    pub notes: String,
}

impl Default for Blot {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            date: today(),
            note_id: None,
            gel_percent: 10.0,
            load_ug: 20.0,
            well_ul: 20.0,
            buffer_x: 4.0,
            control: String::new(),
            lanes: Vec::new(),
            probes: Vec::new(),
            notes: String::new(),
        }
    }
}

impl Blot {
    pub fn display_name(&self) -> &str {
        or_unnamed(&self.name, "Untitled blot")
    }

    /// Removes a probe and its signals in every lane.
    pub fn delete_probe(&mut self, id: Id) {
        self.probes.retain(|p| p.id != id);
        for lane in &mut self.lanes {
            lane.signals.remove(&id);
        }
    }
}
