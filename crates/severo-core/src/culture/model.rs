//! Cell lines and frozen vials.

use crate::format::or_unnamed;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::format::today;
use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Culture {
    pub id: Id,
    pub line: String,
    pub origin: String,
    pub medium: String,
    pub supplement: String,
    pub passage: u32,
    pub confluency: u8,
    pub vessel: String,
    pub incubator: String,
    pub last_split: NaiveDate,
    pub last_feed: NaiveDate,
    pub mycoplasma: Option<NaiveDate>,
    pub status: CultureStatus,
    pub notes: String,
}

impl Default for Culture {
    fn default() -> Self {
        Self {
            id: 0,
            line: String::new(),
            origin: String::new(),
            medium: String::new(),
            supplement: String::new(),
            passage: 0,
            confluency: 0,
            vessel: String::new(),
            incubator: String::new(),
            last_split: today(),
            last_feed: today(),
            mycoplasma: None,
            status: CultureStatus::Growing,
            notes: String::new(),
        }
    }
}

impl Culture {
    /// Confluency, in percent, from which a passage is due.
    pub const PASSAGE_FROM: u8 = 85;

    pub fn display_name(&self) -> &str {
        or_unnamed(&self.line, "New cell line")
    }

    pub fn needs_passage(&self) -> bool {
        if matches!(
            self.status,
            CultureStatus::Frozen | CultureStatus::Contaminated
        ) {
            return false;
        }
        self.status == CultureStatus::ReadyToSplit || self.confluency >= Self::PASSAGE_FROM
    }

    pub fn feed_age_days(&self) -> i64 {
        (today() - self.last_feed).num_days()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultureStatus {
    #[default]
    Growing,
    ReadyToSplit,
    Starved,
    Frozen,
    Contaminated,
}

impl CultureStatus {
    pub const ALL: [Self; 5] = [
        Self::Growing,
        Self::ReadyToSplit,
        Self::Starved,
        Self::Frozen,
        Self::Contaminated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Growing => "Growing",
            Self::ReadyToSplit => "Ready to split",
            Self::Starved => "Starved",
            Self::Frozen => "Frozen",
            Self::Contaminated => "Contaminated",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FreezeBatch {
    pub id: Id,
    pub line: String,
    pub culture_id: Option<Id>,
    pub passage: u32,
    pub frozen: NaiveDate,
    pub vials: u32,
    pub location: String,
    /// Percent, or `None` when not measured.
    pub viability: Option<f32>,
    pub notes: String,
    pub thaws: Vec<Thaw>,
}

impl Default for FreezeBatch {
    fn default() -> Self {
        Self {
            id: 0,
            line: String::new(),
            culture_id: None,
            passage: 0,
            frozen: today(),
            vials: 0,
            location: String::new(),
            viability: None,
            notes: String::new(),
            thaws: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Thaw {
    pub date: NaiveDate,
    pub vials: u32,
    pub viability: Option<f32>,
    pub note: String,
}

impl Default for Thaw {
    fn default() -> Self {
        Self {
            date: today(),
            vials: 1,
            viability: None,
            note: String::new(),
        }
    }
}

impl FreezeBatch {
    pub fn display_name(&self) -> &str {
        or_unnamed(&self.line, "Unnamed line")
    }

    pub fn thawed(&self) -> u32 {
        self.thaws
            .iter()
            .fold(0, |sum, t| sum.saturating_add(t.vials))
    }

    pub fn remaining(&self) -> u32 {
        self.vials.saturating_sub(self.thawed())
    }

    /// Refuses a thaw of nothing or of more vials than are left.
    pub fn thaw(&mut self, thaw: Thaw) -> bool {
        let ok = thaw.vials > 0 && thaw.vials <= self.remaining();
        if ok {
            self.thaws.push(thaw);
        }
        ok
    }

    /// The total cannot drop below what has already been thawed.
    pub fn set_vials(&mut self, vials: u32) {
        self.vials = vials.max(self.thawed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vials_cannot_be_overdrawn() {
        let mut batch = FreezeBatch {
            vials: 3,
            ..FreezeBatch::default()
        };
        let take = |vials| Thaw {
            vials,
            ..Thaw::default()
        };
        assert!(batch.thaw(take(2)));
        assert!(!batch.thaw(take(2)));
        assert!(!batch.thaw(take(0)));
        assert_eq!(batch.remaining(), 1);
        batch.set_vials(1);
        assert_eq!((batch.vials, batch.remaining()), (2, 0));
    }
}
