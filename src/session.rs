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
    /// No data file existed, nothing came over from LabTools and it is not the
    /// example: the setup assistant is due. Not persisted; once the file is
    /// written the next start finds data.
    pub first_run: bool,
    path: PathBuf,
    access: Access,
    last_saved: Option<DateTime<Local>>,
    last_attempt: Option<Instant>,
    error: Option<String>,
    /// Lock on the data file, released when the app is dropped.
    _lock: Option<std::fs::File>,
}

impl Session {
    /// Loads the lab at `path`, or the example lab when `demo` is set, first
    /// copying it from `legacy` if `path` has none. A file that cannot be copied
    /// or loaded leaves the app unable to write to it.
    pub fn open(path: PathBuf, legacy: Option<&Path>, demo: bool) -> Self {
        // Taken before loading, so the file read is the file we own.
        let (lock, locked) = match (!demo).then(|| storage::lock(&path)) {
            Some(Ok(lock)) => (lock, None),
            Some(Err(err)) => (None, Some(err)),
            None => (None, None),
        };
        let mut first_run = false;
        let (lab, load_error) = if demo {
            (demo::lab(), None)
        } else {
            // Without the lock, the window that has it does the copying.
            let migrated = match legacy {
                Some(old) if locked.is_none() => storage::migrate(old, &path),
                _ => Ok(()),
            };
            match migrated.and_then(|()| storage::load(&path)) {
                Ok(lab) => {
                    first_run = lab.is_none() && locked.is_none();
                    (lab.unwrap_or_default(), None)
                }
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
            first_run,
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

    /// The example's content under this lab's name and look.
    fn example_lab(&self) -> Lab {
        let mut lab = demo::lab();
        lab.settings = self.lab.settings.clone();
        if !self.lab.name.trim().is_empty() {
            lab.name = self.lab.name.clone();
        }
        lab
    }

    pub fn load_example(&mut self) -> Result<&'static str, String> {
        self.back_up_before_replacing()?;
        self.replace(self.example_lab());
        Ok("Example lab loaded")
    }

    /// Ends the setup assistant and writes the lab, so it is not asked again.
    /// There is nothing to back up: the lab is new.
    pub fn finish_setup(&mut self, example: bool) {
        if example {
            self.replace(self.example_lab());
        }
        self.first_run = false;
        self.dirty = true;
        self.persist();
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

#[cfg(test)]
mod tests {
    use crate::demo;
    use crate::lab::Lab;
    use crate::session::Session;
    use crate::storage;
    use crate::test_window::{H, app_at, click, demo_window, exists, keys, open, scratch, settle};
    use egui::Key;
    use egui_kittest::kittest::Queryable;
    use std::path::{Path, PathBuf};

    /// Opens `text` as the lab file, edits, autosaves and presses Ctrl+S.
    fn assert_left_untouched(tag: &str, text: &str) -> String {
        let path = scratch(tag);
        std::fs::write(&path, text).unwrap();
        let mut h = open(path.clone());
        keys(&mut h, Key::N);
        assert_eq!(h.state().session.lab.notebook.len(), 1);
        settle(&mut h);
        keys(&mut h, Key::S);
        assert_eq!(std::fs::read(&path).unwrap(), text.as_bytes());
        let error = h
            .state()
            .session
            .load_error()
            .expect("load error is kept")
            .to_owned();
        assert!(exists(&h, &error), "the error should stay on screen");
        error
    }

    fn content(lab: &Lab) -> serde_json::Value {
        serde_json::to_value(lab).unwrap()
    }

    fn request_close(h: &mut H<'_>) -> bool {
        let root = egui::ViewportId::ROOT;
        let viewport = h.input_mut().viewports.entry(root).or_default();
        viewport.events.push(egui::ViewportEvent::Close);
        h.step();
        let cancelled = h.output().viewport_output[&root]
            .commands
            .contains(&egui::ViewportCommand::CancelClose);
        let viewport = h.input_mut().viewports.entry(root).or_default();
        viewport.events.clear();
        h.run_steps(2);
        cancelled
    }

    #[test]
    fn a_second_window_cannot_write_over_the_first() {
        let path = scratch("two-windows");
        let mut first = open(path.clone());
        let mut second = open(path.clone());
        keys(&mut first, Key::N);
        keys(&mut first, Key::S);
        let written = std::fs::read(&path).unwrap();
        keys(&mut second, Key::N);
        keys(&mut second, Key::N);
        keys(&mut second, Key::S);
        assert_eq!(std::fs::read(&path).unwrap(), written);
        drop(first);
        drop(second);

        // With both closed, the next window can write again.
        let mut third = open(path.clone());
        keys(&mut third, Key::N);
        keys(&mut third, Key::S);
        assert_eq!(app_at(&path).session.lab.notebook.len(), 2);
    }

    #[test]
    fn a_read_only_lab_writes_no_backup() {
        let mut h = demo_window();
        keys(&mut h, Key::Comma);
        click(&mut h, "Export backup", 0);
        assert!(exists(&h, "Example lab is not written to disk"));
    }

    #[test]
    fn a_corrupt_file_is_never_overwritten() {
        assert_left_untouched("corrupt", "{ \"name\": \"half a fi");
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let error = assert_left_untouched("schema", r#"{"schema": 4, "name": "future"}"#);
        assert!(error.contains("schema 4"), "{error}");
    }

    #[test]
    fn empty_and_older_files_still_load() {
        for (tag, text, reagents) in [
            ("empty-object", "{}", 0),
            ("old-fields", r#"{"reagents": [{"name": "Tris"}]}"#, 1),
        ] {
            let path = scratch(tag);
            std::fs::write(&path, text).unwrap();
            let mut h = open(path.clone());
            keys(&mut h, Key::Num7);
            assert_eq!(h.query_all_by_label("Tris").next().is_some(), reagents == 1);
            keys(&mut h, Key::N);
            keys(&mut h, Key::S);
            drop(h);
            let saved = app_at(&path).session.lab;
            assert_eq!((saved.notebook.len(), saved.reagents.len()), (1, reagents));
        }
    }

    #[test]
    fn a_backup_restores_the_same_content() {
        let path = scratch("restore");
        let mut session = Session::open(path.clone(), None, false);
        session.lab = demo::lab();
        let before = content(&session.lab);

        session.clear().unwrap();
        session.clear().unwrap();
        let backups = storage::backups(&path);
        assert_eq!(backups.len(), 2, "same-second backups must not collide");

        let original = backups.last().unwrap().clone();
        session.restore(&original).unwrap();
        assert_eq!(content(&session.lab), before);
        assert_eq!(content(&storage::load(&path).unwrap().unwrap()), before);
        assert_eq!(storage::backups(&path).len(), 3);

        assert!(
            session
                .restore(&path.with_file_name("missing.json"))
                .is_err()
        );
        assert_eq!(content(&session.lab), before);
    }

    #[test]
    fn nothing_is_destroyed_when_the_backup_fails() {
        let path = scratch("backup-fails");
        std::fs::write(storage::backups_dir(&path), "in the way").unwrap();
        let mut session = Session::open(path.clone(), None, false);
        session.lab = demo::lab();
        let before = content(&session.lab);
        assert!(session.clear().is_err());
        assert!(session.load_example().is_err());
        assert_eq!(content(&session.lab), before);
    }

    /// An old LabTools folder with a lab and a backup, and the new, absent path.
    fn legacy(tag: &str, text: &str) -> (PathBuf, PathBuf) {
        let root = scratch(tag).with_file_name("migration");
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join("labtools/lab.json");
        std::fs::create_dir_all(storage::backups_dir(&old)).unwrap();
        std::fs::write(&old, text).unwrap();
        std::fs::write(storage::backups_dir(&old).join("labtools-1.json"), "kept").unwrap();
        (old, root.join("severo/lab.json"))
    }

    fn assert_originals(old: &Path, text: &str) {
        assert_eq!(std::fs::read(old).unwrap(), text.as_bytes());
        let backup = storage::backups_dir(old).join("labtools-1.json");
        assert_eq!(std::fs::read(backup).unwrap(), b"kept");
    }

    const OLD: &str = r#"{"schema": 2, "name": "old lab"}"#;

    #[test]
    fn a_labtools_lab_is_copied_on_first_run() {
        let (old, new) = legacy("migrates", OLD);
        let session = Session::open(new.clone(), Some(&old), false);
        assert!(session.writable());
        assert_eq!(session.lab.name, "old lab");
        assert_eq!(std::fs::read(&new).unwrap(), OLD.as_bytes());
        let backup = storage::backups_dir(&new).join("labtools-1.json");
        assert_eq!(std::fs::read(backup).unwrap(), b"kept");
        assert_originals(&old, OLD);
    }

    #[test]
    fn existing_severo_data_is_not_overwritten() {
        let (old, new) = legacy("existing", OLD);
        let current = r#"{"schema": 2, "name": "new lab"}"#;
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&new, current).unwrap();
        let session = Session::open(new.clone(), Some(&old), false);
        assert_eq!(session.lab.name, "new lab");
        assert_eq!(std::fs::read(&new).unwrap(), current.as_bytes());
        assert_originals(&old, OLD);
    }

    #[test]
    fn a_failed_migration_is_read_only() {
        for (tag, text, block) in [("copy-fails", OLD, true), ("old-corrupt", "{ half", false)] {
            let (old, new) = legacy(tag, text);
            if block {
                std::fs::create_dir_all(new.parent().unwrap()).unwrap();
                std::fs::write(storage::backups_dir(&new), "in the way").unwrap();
            }
            let mut session = Session::open(new.clone(), Some(&old), false);
            assert!(
                !session.writable() && session.load_error().is_some(),
                "{tag}"
            );
            session.persist();
            assert!(!new.exists(), "{tag}");
            assert_originals(&old, text);
        }
    }

    #[test]
    fn closing_after_a_failed_save_is_stopped() {
        let path = scratch("close");
        let mut h = open(path.clone());
        let blocker = path.with_extension("json.tmp");
        std::fs::create_dir(&blocker).unwrap();
        keys(&mut h, Key::N);

        assert!(request_close(&mut h), "the close should be cancelled");
        assert!(exists(&h, "Quit without saving"));

        std::fs::remove_dir(&blocker).unwrap();
        click(&mut h, "Try again", 0);
        assert_eq!(app_at(&path).session.lab.notebook.len(), 1);
        assert!(!request_close(&mut h));
    }
}
