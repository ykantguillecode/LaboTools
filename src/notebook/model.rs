//! Notebook entries.

use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::format::today;
use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: Id,
    pub created: DateTime<Local>,
    pub date: NaiveDate,
    pub title: String,
    pub body: String,
    pub tags: String,
    pub status: NoteStatus,
    pub experiment: String,
    pub protocol_id: Option<Id>,
}

impl Default for Note {
    fn default() -> Self {
        Self {
            id: 0,
            created: Local::now(),
            date: today(),
            title: String::new(),
            body: String::new(),
            tags: String::new(),
            status: NoteStatus::Completed,
            experiment: String::new(),
            protocol_id: None,
        }
    }
}

impl Note {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            "Untitled entry"
        } else {
            &self.title
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteStatus {
    Planned,
    Running,
    #[default]
    Completed,
    Abandoned,
}

impl NoteStatus {
    pub const ALL: [Self; 4] = [
        Self::Planned,
        Self::Running,
        Self::Completed,
        Self::Abandoned,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Planned => "Planned",
            Self::Running => "Running",
            Self::Completed => "Completed",
            Self::Abandoned => "Abandoned",
        }
    }
}
