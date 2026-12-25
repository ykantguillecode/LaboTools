//! One day of the diary, computed from the lab. Nothing here is stored.

use chrono::{DateTime, Local, NaiveDate};

use crate::blots::model::Blot;
use crate::culture::model::FreezeBatch;
use crate::format::{count, format_duration};
use crate::lab::{Id, Lab};
use crate::notebook::model::{Note, NoteStatus};
use crate::plates::model::Plate;

/// What the lab holds for one date.
pub struct Day<'a> {
    pub date: NaiveDate,
    /// Oldest first, in the order they were written.
    pub notes: Vec<&'a Note>,
    /// Plates dated this day that no entry links to.
    pub loose_plates: Vec<&'a Plate>,
    pub loose_blots: Vec<&'a Blot>,
    pub frozen: Vec<&'a FreezeBatch>,
    /// Batches with a thaw this day, with the vials thawed.
    pub thawed: Vec<(&'a FreezeBatch, u32)>,
}

impl Day<'_> {
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
            && self.loose_plates.is_empty()
            && self.loose_blots.is_empty()
            && self.frozen.is_empty()
            && self.thawed.is_empty()
    }
}

impl Lab {
    pub fn day(&self, date: NaiveDate) -> Day<'_> {
        let mut notes: Vec<&Note> = self.notebook.iter().filter(|n| n.date == date).collect();
        notes.sort_by_key(|n| n.created);
        Day {
            date,
            notes,
            loose_plates: self
                .plates
                .iter()
                .filter(|p| p.date == date && p.note_id.is_none())
                .collect(),
            loose_blots: self
                .blots
                .iter()
                .filter(|b| b.date == date && b.note_id.is_none())
                .collect(),
            frozen: self.freezes.iter().filter(|f| f.frozen == date).collect(),
            thawed: self
                .freezes
                .iter()
                .filter_map(|f| {
                    let vials: u32 = f
                        .thaws
                        .iter()
                        .filter(|t| t.date == date)
                        .map(|t| t.vials)
                        .sum();
                    f.thaws.iter().any(|t| t.date == date).then_some((f, vials))
                })
                .collect(),
        }
    }

    /// Whether anything is recorded on `date`; for the week strip's dots.
    pub fn has_activity(&self, date: NaiveDate) -> bool {
        !self.day(date).is_empty()
    }

    /// Files the entry for a completed protocol run, linked to the protocol.
    /// The caller has already seen the run through to its last step.
    pub fn record_protocol_run(
        &mut self,
        protocol_id: Id,
        started: DateTime<Local>,
        finished: DateTime<Local>,
    ) -> Option<Id> {
        let protocol = self.protocols.iter().find(|p| p.id == protocol_id)?;
        let secs = (finished - started).num_seconds();
        let mut body = format!(
            "Ran {} ({}) in {}.\n\nSteps:",
            protocol.display_name(),
            count(protocol.steps.len(), "step"),
            format_duration(secs)
        );
        for (i, step) in protocol.steps.iter().enumerate() {
            body.push_str(&format!("\n{}. {}", i + 1, step.title.trim()));
            if step.minutes > 0 {
                body.push_str(&format!(" ({} min)", step.minutes));
            }
            if !step.detail.trim().is_empty() {
                body.push_str(&format!(" — {}", step.detail.trim()));
            }
        }
        let note = Note {
            id: 0,
            created: finished,
            date: finished.date_naive(),
            title: format!("Ran {}", protocol.display_name()),
            body,
            tags: protocol.category.clone(),
            status: NoteStatus::Completed,
            protocol_id: Some(protocol_id),
            ..Note::default()
        };
        let id = self.new_id();
        self.notebook.push(Note { id, ..note });
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Local};

    use crate::format::today;
    use crate::lab::Lab;
    use crate::notebook::model::Note;
    use crate::plates::model::Plate;
    use crate::protocols::model::{Protocol, ProtocolStep};

    #[test]
    fn a_day_gathers_its_notes_and_unlinked_records_only() {
        let mut lab = Lab::default();
        let d = today() - Duration::days(3);
        let note = lab.new_id();
        lab.notebook.push(Note {
            id: note,
            date: d,
            ..Note::default()
        });
        lab.notebook.push(Note {
            id: lab.next_id,
            ..Note::default()
        });
        let linked = lab.new_id();
        let loose = lab.new_id();
        lab.plates.push(Plate {
            id: linked,
            date: d,
            note_id: Some(note),
            ..Plate::default()
        });
        lab.plates.push(Plate {
            id: loose,
            date: d,
            ..Plate::default()
        });
        let day = lab.day(d);
        assert_eq!(day.notes.len(), 1);
        assert_eq!(day.loose_plates.len(), 1);
        assert_eq!(day.loose_plates[0].id, loose);
        assert!(lab.has_activity(d));
        assert!(!lab.has_activity(d - Duration::days(1)));
    }

    #[test]
    fn the_demo_lab_has_a_busy_day() {
        let lab = crate::demo::lab();
        assert!(
            (0..30).any(|i| !lab.day(today() - Duration::days(i)).is_empty()),
            "the example lab should have something to show"
        );
    }

    #[test]
    fn a_protocol_run_becomes_a_linked_entry() {
        let mut lab = Lab::default();
        let id = lab.new_id();
        lab.protocols.push(Protocol {
            id,
            name: "Western".into(),
            steps: vec![ProtocolStep {
                title: "Block".into(),
                minutes: 60,
                ..ProtocolStep::default()
            }],
            ..Protocol::default()
        });
        let now = Local::now();
        let note = lab
            .record_protocol_run(id, now - Duration::minutes(75), now)
            .unwrap();
        let note = lab.notebook.iter().find(|n| n.id == note).unwrap();
        assert_eq!(note.protocol_id, Some(id));
        assert!(note.body.contains("1:15:00") && note.body.contains("1. Block (60 min)"));
        assert_eq!(note.date, now.date_naive());
    }
}
