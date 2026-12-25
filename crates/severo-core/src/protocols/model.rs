//! Procedures and their timed runs.

use crate::format::or_unnamed;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Protocol {
    pub id: Id,
    pub name: String,
    pub category: String,
    pub description: String,
    pub updated: DateTime<Local>,
    pub steps: Vec<ProtocolStep>,
    pub run: Option<Run>,
}

impl Default for Protocol {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            category: String::new(),
            description: String::new(),
            updated: Local::now(),
            steps: Vec::new(),
            run: None,
        }
    }
}

impl Protocol {
    pub fn display_name(&self) -> &str {
        or_unnamed(&self.name, "Untitled protocol")
    }

    pub fn total_minutes(&self) -> u32 {
        self.steps.iter().map(|s| s.minutes).sum()
    }

    pub fn current_step(&self) -> Option<&ProtocolStep> {
        let run = self.run.as_ref()?;
        self.steps.get(run.step)
    }

    pub fn start_run(&mut self, now: DateTime<Local>) {
        self.run = Some(Run {
            step: 0,
            started: now,
            step_started: now,
            done: vec![false; self.steps.len()],
            finished: now,
        });
    }

    pub fn advance_run(&mut self, now: DateTime<Local>) {
        if let Some(run) = &mut self.run {
            if let Some(done) = run.done.get_mut(run.step) {
                *done = true;
            }
            run.step = run.step.saturating_add(1);
            run.step_started = now;
            run.finished = now;
            if run.step >= self.steps.len() {
                self.run = None;
            }
        }
    }

    pub fn add_step(&mut self, step: ProtocolStep) {
        self.steps.push(step);
        if let Some(run) = &mut self.run {
            run.done.resize(self.steps.len(), false);
        }
    }

    /// Keeps a run in progress pointing at the same step, or at the one that
    /// took the removed step's place.
    pub fn remove_step(&mut self, index: usize) {
        if index >= self.steps.len() {
            return;
        }
        self.steps.remove(index);
        let Some(run) = &mut self.run else { return };
        run.done.resize(self.steps.len() + 1, false);
        run.done.remove(index);
        if index < run.step {
            run.step -= 1;
        }
        if run.step >= self.steps.len() {
            self.run = None;
        }
    }

    pub fn elapsed_secs(&self, now: DateTime<Local>) -> i64 {
        self.run
            .as_ref()
            .map(|r| (now - r.started).num_seconds().max(0))
            .unwrap_or(0)
    }

    pub fn step_elapsed_secs(&self, now: DateTime<Local>) -> i64 {
        self.run
            .as_ref()
            .map(|r| (now - r.step_started).num_seconds().max(0))
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtocolStep {
    pub id: Id,
    pub title: String,
    pub detail: String,
    pub minutes: u32,
}

impl ProtocolStep {
    pub fn display_title(&self) -> &str {
        or_unnamed(&self.title, "Untitled step")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub step: usize,
    pub started: DateTime<Local>,
    pub step_started: DateTime<Local>,
    pub done: Vec<bool>,
    pub finished: DateTime<Local>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            step: 0,
            started: Local::now(),
            step_started: Local::now(),
            done: Vec::new(),
            finished: Local::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three steps (ids 1, 2, 3), running on the second.
    fn running() -> Protocol {
        let mut protocol = Protocol::default();
        for id in 1..=3 {
            protocol.add_step(ProtocolStep {
                id,
                ..ProtocolStep::default()
            });
        }
        protocol.start_run(Local::now());
        protocol.advance_run(Local::now());
        protocol
    }

    fn state(protocol: &Protocol) -> (u64, Vec<bool>) {
        let done = protocol.run.as_ref().unwrap().done.clone();
        (protocol.current_step().unwrap().id, done)
    }

    #[test]
    fn removing_a_step_keeps_the_run_aligned() {
        for (index, current, done) in [
            (0, 2, vec![false, false]),
            (1, 3, vec![true, false]),
            (2, 2, vec![true, false]),
        ] {
            let mut protocol = running();
            protocol.remove_step(index);
            assert_eq!(state(&protocol), (current, done), "removed {index}");
        }
    }

    #[test]
    fn removing_the_last_remaining_step_ends_the_run() {
        let mut protocol = running();
        protocol.advance_run(Local::now());
        protocol.remove_step(2);
        assert!(protocol.run.is_none());
    }

    #[test]
    fn a_step_added_mid_run_is_completed_like_the_others() {
        let mut protocol = running();
        protocol.add_step(ProtocolStep {
            id: 4,
            ..ProtocolStep::default()
        });
        assert_eq!(state(&protocol), (2, vec![true, false, false, false]));
        protocol.advance_run(Local::now());
        protocol.advance_run(Local::now());
        assert_eq!(state(&protocol), (4, vec![true, true, true, false]));
        protocol.advance_run(Local::now());
        assert!(protocol.run.is_none());
    }
}
