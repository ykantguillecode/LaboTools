//! Reagents.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::format::today;
use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Reagent {
    pub id: Id,
    pub name: String,
    pub vendor: String,
    pub catalog: String,
    pub lot: String,
    pub quantity: f32,
    pub unit: String,
    pub min_quantity: f32,
    pub location: String,
    pub expiry: Option<NaiveDate>,
    pub notes: String,
    pub updated: NaiveDate,
}

impl Default for Reagent {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            vendor: String::new(),
            catalog: String::new(),
            lot: String::new(),
            quantity: 0.0,
            unit: "mL".to_owned(),
            min_quantity: 0.0,
            location: String::new(),
            expiry: None,
            notes: String::new(),
            updated: today(),
        }
    }
}

impl Reagent {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "New reagent"
        } else {
            &self.name
        }
    }

    pub fn is_low(&self) -> bool {
        self.min_quantity > 0.0 && self.quantity <= self.min_quantity
    }

    pub fn days_to_expiry(&self) -> Option<i64> {
        self.expiry.map(|d| (d - today()).num_days())
    }

    pub fn is_expired(&self) -> bool {
        self.days_to_expiry().is_some_and(|d| d < 0)
    }

    pub fn expires_within(&self, days: i64) -> bool {
        self.days_to_expiry().is_some_and(|d| d <= days)
    }
}
