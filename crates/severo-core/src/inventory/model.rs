//! Reagents.

use crate::format::or_unnamed;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antibody: Option<Antibody>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntibodyRole {
    #[default]
    Primary,
    Secondary,
}

/// Western blot details of a reagent. In a secondary, `target` is the species it recognises.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Antibody {
    pub role: AntibodyRole,
    pub target: String,
    pub host: String,
    pub conjugate: String,
    /// Working dilution as the denominator: 1000 means 1:1000.
    pub dilution: f64,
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
            antibody: None,
        }
    }
}

impl Reagent {
    /// How far ahead an expiry date is warned about.
    pub const EXPIRY_WARNING_DAYS: i64 = 30;

    pub fn display_name(&self) -> &str {
        or_unnamed(&self.name, "New reagent")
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

    /// Within the warning window, expired ones included.
    pub fn expires_soon(&self) -> bool {
        self.days_to_expiry()
            .is_some_and(|d| d <= Self::EXPIRY_WARNING_DAYS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_is_warned_about_thirty_days_ahead() {
        for (days, expired, soon) in [
            (Some(-1), true, true),
            (Some(0), false, true),
            (Some(30), false, true),
            (Some(31), false, false),
            (None, false, false),
        ] {
            let reagent = Reagent {
                expiry: days.map(|d| today() + chrono::Duration::days(d)),
                ..Reagent::default()
            };
            assert_eq!(
                (reagent.is_expired(), reagent.expires_soon()),
                (expired, soon),
                "{days:?}"
            );
        }
    }
}
