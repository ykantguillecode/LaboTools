//! Notebook entries.

use crate::format::or_unnamed;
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
}

/// A file kept with the entry; `file` is a path or name the UI resolves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachment {
    pub file: String,
    pub name: String,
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
            attachments: Vec::new(),
        }
    }
}

impl Note {
    pub fn display_title(&self) -> &str {
        or_unnamed(&self.title, "Untitled entry")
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
