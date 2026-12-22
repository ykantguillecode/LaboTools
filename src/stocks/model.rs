//! Strains and freezer stocks.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::format::today;
use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stock {
    pub id: Id,
    pub name: String,
    pub kind: StockKind,
    pub genotype: String,
    pub resistance: String,
    pub host: String,
    pub freezer: String,
    pub box_name: String,
    pub position: String,
    pub stored: NaiveDate,
    pub notes: String,
}

impl Default for Stock {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            kind: StockKind::Plasmid,
            genotype: String::new(),
            resistance: String::new(),
            host: String::new(),
            freezer: String::new(),
            box_name: String::new(),
            position: String::new(),
            stored: today(),
            notes: String::new(),
        }
    }
}

impl Stock {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            "New stock"
        } else {
            &self.name
        }
    }

    pub fn location(&self) -> String {
        [
            self.freezer.as_str(),
            self.box_name.as_str(),
            self.position.as_str(),
        ]
        .iter()
        .filter(|s| !s.trim().is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockKind {
    #[default]
    Plasmid,
    Bacteria,
    Yeast,
    CellLine,
    Virus,
}

impl StockKind {
    pub const ALL: [Self; 5] = [
        Self::Plasmid,
        Self::Bacteria,
        Self::Yeast,
        Self::CellLine,
        Self::Virus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Plasmid => "Plasmid",
            Self::Bacteria => "Bacterial strain",
            Self::Yeast => "Yeast strain",
            Self::CellLine => "Cell line",
            Self::Virus => "Virus",
        }
    }
}
