//! Bench timers.

use crate::format::or_unnamed;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::lab::Id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BenchTimer {
    pub id: Id,
    pub label: String,
    pub duration_secs: u32,
    pub ends_at: Option<DateTime<Local>>,
    pub paused_secs: u32,
    pub done: bool,
    pub acknowledged: bool,
}

impl Default for BenchTimer {
    fn default() -> Self {
        Self {
            id: 0,
            label: String::new(),
            duration_secs: 300,
            ends_at: None,
            paused_secs: 300,
            done: false,
            acknowledged: false,
        }
    }
}

impl BenchTimer {
    pub fn display_label(&self) -> &str {
        or_unnamed(&self.label, "Timer")
    }

    /// Finished and not yet dismissed.
    pub fn unseen(&self) -> bool {
        self.done && !self.acknowledged
    }

    pub fn is_running(&self) -> bool {
        self.ends_at.is_some()
    }

    pub fn remaining_secs(&self, now: DateTime<Local>) -> i64 {
        if self.done {
            return 0;
        }
        if let Some(end) = self.ends_at {
            (end - now).num_seconds().max(0)
        } else {
            self.paused_secs as i64
        }
    }

    pub fn start(&mut self, now: DateTime<Local>) {
        if self.done {
            self.reset();
        }
        let remaining = if self.paused_secs == 0 {
            self.duration_secs
        } else {
            self.paused_secs
        };
        self.paused_secs = remaining;
        self.ends_at = Some(now + chrono::Duration::seconds(remaining as i64));
        self.acknowledged = false;
    }

    pub fn pause(&mut self, now: DateTime<Local>) {
        if let Some(end) = self.ends_at.take() {
            self.paused_secs = (end - now).num_seconds().max(0) as u32;
        }
    }

    pub fn reset(&mut self) {
        self.ends_at = None;
        self.paused_secs = self.duration_secs;
        self.done = false;
        self.acknowledged = false;
    }

    pub fn tick(&mut self, now: DateTime<Local>) -> bool {
        if let Some(end) = self.ends_at
            && now >= end
        {
            self.ends_at = None;
            self.paused_secs = 0;
            self.done = true;
            return true;
        }
        false
    }

    /// Extends the countdown, capped at 24 h in total.
    pub fn add_seconds(&mut self, secs: u32) {
        let longest = self.duration_secs.saturating_add(secs).min(24 * 3600);
        let added = longest.saturating_sub(self.duration_secs);
        self.duration_secs += added;
        if let Some(end) = self.ends_at {
            self.ends_at = Some(end + chrono::Duration::seconds(added.into()));
        } else if !self.done {
            self.paused_secs = self.paused_secs.saturating_add(added);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paused_timer() -> BenchTimer {
        BenchTimer {
            duration_secs: 300,
            paused_secs: 120,
            ..BenchTimer::default()
        }
    }

    #[test]
    fn extending_a_paused_timer_adds_the_minute_once() {
        let mut timer = paused_timer();
        timer.add_seconds(60);
        assert_eq!((timer.paused_secs, timer.duration_secs), (180, 360));
    }

    #[test]
    fn extending_a_running_timer_moves_its_end() {
        let mut timer = paused_timer();
        let now = Local::now();
        timer.start(now);
        let end = timer.ends_at.unwrap();
        timer.add_seconds(60);
        assert_eq!((timer.ends_at.unwrap() - end).num_seconds(), 60);
    }

    #[test]
    fn a_timer_stops_extending_at_24_hours() {
        let mut timer = paused_timer();
        timer.duration_secs = 24 * 3600 - 10;
        timer.add_seconds(60);
        assert_eq!((timer.paused_secs, timer.duration_secs), (130, 24 * 3600));
    }
}
