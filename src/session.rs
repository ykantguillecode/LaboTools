//! The open lab: its file, lock, access and save state.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};

use crate::demo;
use crate::lab::Lab;
use crate::storage;

pub use crate::storage::data_path;

enum Access {
    Writable,
    /// The example lab, which has no file.
    Example,
    /// Why the data file could not be loaded. While so, nothing is written to it.
    Refused(String),
}

/// What the title bar says about saving.
pub enum SaveStatus<'a> {
    Failed(&'a str),
    Off,
    Example,
    Unsaved,
    Saved(DateTime<Local>),
    NotSaved,
}

pub struct Session {
    pub lab: Lab,
    pub dirty: bool,
    path: PathBuf,
    access: Access,
    last_saved: Option<DateTime<Local>>,
    last_attempt: Option<Instant>,
    error: Option<String>,
    /// Lock on the data file, released when the app is dropped.
    _lock: Option<std::fs::File>,
}

impl Session {
    /// Loads the lab at `path`, or the example lab when `demo` is set. A file
    /// that cannot be loaded leaves the app unable to write to it.
    pub fn open(path: PathBuf, demo: bool) -> Self {
        // Taken before loading, so the file read is the file we own.
        let (lock, locked) = match (!demo).then(|| storage::lock(&path)) {
            Some(Ok(lock)) => (lock, None),
            Some(Err(err)) => (None, Some(err)),
            None => (None, None),
        };
        let (lab, load_error) = if demo {
            (demo::lab(), None)
        } else {
            match storage::load(&path) {
                Ok(lab) => (lab.unwrap_or_default(), None),
                Err(err) => (Lab::default(), Some(err)),
            }
        };
        let access = match load_error.or(locked) {
            Some(err) => Access::Refused(err),
            None if demo => Access::Example,
            None => Access::Writable,
        };
        Self {
            lab,
            dirty: false,
            path,
            access,
            last_saved: None,
            last_attempt: None,
            error: None,
            _lock: lock,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn writable(&self) -> bool {
        matches!(self.access, Access::Writable)
    }

    pub fn load_error(&self) -> Option<&str> {
        match &self.access {
            Access::Refused(err) => Some(err),
            _ => None,
        }
    }

    /// Why the last save failed.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn status(&self) -> SaveStatus<'_> {
        if let Some(err) = &self.error {
            return SaveStatus::Failed(err);
        }
        match self.access {
            Access::Refused(_) => SaveStatus::Off,
            Access::Example => SaveStatus::Example,
            Access::Writable if self.dirty => SaveStatus::Unsaved,
            Access::Writable => self
                .last_saved
                .map_or(SaveStatus::NotSaved, SaveStatus::Saved),
        }
    }

    fn not_written(&self) -> &'static str {
        if self.load_error().is_some() {
            "Not saved: saving is off, see the message at the top"
        } else {
            "Example lab is not written to disk"
        }
    }

    pub fn persist(&mut self) {
        if !self.writable() {
            return;
        }
        match storage::save(&self.lab, &self.path) {
            Ok(()) => {
                self.dirty = false;
                self.last_saved = Some(Local::now());
                self.error = None;
            }
            Err(err) => {
                self.error = Some(err);
                self.dirty = true;
            }
        }
        self.last_attempt = Some(Instant::now());
    }

    /// Saves on request and says how it went.
    pub fn save_now(&mut self) -> String {
        self.persist();
        if !self.writable() {
            self.not_written().to_owned()
        } else if let Some(err) = &self.error {
            err.clone()
        } else {
            "Saved".to_owned()
        }
    }

    /// Writes pending changes, spacing the attempts out. `Some` is how long to
    /// wait before asking again.
    pub fn autosave(&mut self) -> Option<Duration> {
        if !self.dirty || !self.writable() {
            return None;
        }
        let due = self
            .last_attempt
            .is_none_or(|at| at.elapsed().as_millis() > 900);
        if due {
            self.persist();
            None
        } else {
            Some(Duration::from_millis(900))
        }
    }

    /// Backs up the current lab before it is replaced. An error means the
    /// replacement must not happen. A read-only lab has nothing on disk to lose.
    fn back_up_before_replacing(&self) -> Result<(), String> {
        if !self.writable() {
            return Ok(());
        }
        storage::backup(&self.lab, &self.path)
            .map(drop)
            .map_err(|err| format!("Nothing was changed. {err}"))
    }

    fn replace(&mut self, lab: Lab) {
        self.lab = lab;
        if self.writable() {
            self.dirty = true;
        }
    }

    pub fn load_example(&mut self) -> Result<&'static str, String> {
        self.back_up_before_replacing()?;
        let mut lab = demo::lab();
        lab.settings.theme = self.lab.settings.theme;
        if !self.lab.name.trim().is_empty() {
            lab.name = self.lab.name.clone();
        }
        self.replace(lab);
        Ok("Example lab loaded")
    }

    pub fn clear(&mut self) -> Result<&'static str, String> {
        self.back_up_before_replacing()?;
        let lab = Lab {
            name: self.lab.name.clone(),
            settings: self.lab.settings.clone(),
            ..Lab::default()
        };
        self.replace(lab);
        Ok("Lab data cleared")
    }

    pub fn restore(&mut self, backup: &Path) -> Result<&'static str, String> {
        if !self.writable() {
            return Err(self.not_written().to_owned());
        }
        let lab = storage::load(backup)?
            .ok_or_else(|| format!("{} no longer exists", backup.display()))?;
        self.back_up_before_replacing()?;
        self.replace(lab);
        self.persist();
        Ok("Backup restored")
    }

    pub fn export_backup(&self) -> String {
        if !self.writable() {
            return self.not_written().to_owned();
        }
        match storage::backup(&self.lab, &self.path) {
            Ok(path) => format!("Backup written to {}", storage::short_path(&path)),
            Err(err) => err,
        }
    }
}
