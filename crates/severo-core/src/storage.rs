//! One JSON file per lab, written atomically.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::lab::{Lab, SCHEMA};

pub fn data_path() -> PathBuf {
    env_data().unwrap_or_else(|| default_data("severo"))
}

/// Where LabTools, the former name, kept the lab. `None` when the file was
/// chosen by hand, so there is nothing to migrate.
pub fn legacy_data_path() -> Option<PathBuf> {
    env_data().is_none().then(|| default_data("labtools"))
}

fn env_data() -> Option<PathBuf> {
    std::env::var_os("SEVERO_DATA")
        .or_else(|| std::env::var_os("LABTOOLS_DATA"))
        .map(PathBuf::from)
}

fn default_data(app: &str) -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }
    .unwrap_or_else(|| PathBuf::from("."));

    base.join(app).join("lab.json")
}

/// Copies the lab at `old`, and its backups, to `new` unless `new` is already
/// there. The originals are only read. `lab.json` goes last, so an interrupted
/// copy is taken up again on the next start.
pub fn migrate(old: &Path, new: &Path) -> Result<(), String> {
    let fail = |err: &dyn std::fmt::Display| {
        format!(
            "Could not copy your LabTools data from {} to {}: {err}. The originals were left untouched.",
            old.display(),
            new.display()
        )
    };
    match new.symlink_metadata() {
        Ok(_) => return Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(fail(&err)),
    }
    if load(old).map_err(|err| fail(&err))?.is_none() {
        // A link to a drive that is not there is data, not an empty lab.
        return match old.symlink_metadata() {
            Ok(_) => Err(fail(&"the file it links to is missing")),
            Err(_) => Ok(()),
        };
    }
    copy_backups(&backups_dir(old), &backups_dir(new))
        .and_then(|()| copy_atomically(old, new))
        .map_err(|err| fail(&err))
}

fn copy_backups(from: &Path, to: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    fs::create_dir_all(to)?;
    for entry in entries {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.path().is_file() && !dest.try_exists()? {
            copy_atomically(&entry.path(), &dest)?;
        }
    }
    Ok(())
}

fn copy_atomically(from: &Path, to: &Path) -> io::Result<()> {
    let tmp = to.with_extension("json.tmp");
    let _ = fs::remove_file(&tmp);
    fs::copy(from, &tmp)?;
    fs::File::open(&tmp)?.sync_all()?;
    fs::rename(&tmp, to)
}

/// Held for the whole session: two windows saving one file would silently erase
/// each other's work. `Err` means another one has it.
pub fn lock(data: &Path) -> Result<Option<fs::File>, String> {
    if let Some(parent) = data.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let path = data.with_extension("json.lock");
    let Ok(file) = fs::File::options().append(true).create(true).open(path) else {
        // Saving fails too in this case, and says why.
        return Ok(None);
    };
    match file.try_lock() {
        Err(fs::TryLockError::WouldBlock) => {
            Err("Another Severo window has this lab open.".to_owned())
        }
        // shortcut: a filesystem without locks runs unprotected.
        _ => Ok(Some(file)),
    }
}

/// `None` when there is no file.
pub fn load(path: &Path) -> Result<Option<Lab>, String> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text).map(Some).map_err(|err| {
            format!(
                "Could not read {}: {err}. The file was left untouched.",
                path.display()
            )
        }),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("Could not open {}: {err}", path.display())),
    }
}

// Read the version on its own: a newer file may not parse as a `Lab` at all.
#[derive(serde::Deserialize)]
struct Version {
    schema: Option<u32>,
}

fn parse(text: &str) -> Result<Lab, String> {
    let version: Version = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if let Some(schema) = version.schema.filter(|schema| *schema > SCHEMA) {
        return Err(format!(
            "it uses schema {schema}, newer than the {SCHEMA} this version supports"
        ));
    }
    let mut lab: Lab = serde_json::from_str(text).map_err(|err| err.to_string())?;
    // An older file is rewritten as the current schema, never as its old one.
    lab.schema = SCHEMA;
    Ok(lab)
}

pub fn save(lab: &Lab, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Could not create {}: {err}", parent.display()))?;
    }

    let text = serde_json::to_string_pretty(lab)
        .map_err(|err| format!("Could not encode the lab file: {err}"))?;

    keep_old_schema(path)?;

    let tmp = path.with_extension("json.tmp");
    fs::File::create(&tmp)
        .and_then(|file| write_synced(file, &text))
        .map_err(|err| format!("Could not write {}: {err}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|err| format!("Could not replace {}: {err}", path.display()))
}

fn write_synced(mut file: fs::File, text: &str) -> io::Result<()> {
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

pub fn backups_dir(data: &Path) -> PathBuf {
    data.parent()
        .unwrap_or_else(|| Path::new("."))
        .join("backups")
}

/// Copies a file from an older schema into the backups before it is rewritten.
fn keep_old_schema(path: &Path) -> Result<(), String> {
    let Ok(old) = fs::read_to_string(path) else {
        return Ok(());
    };
    match serde_json::from_str::<Version>(&old) {
        Ok(version) if version.schema.is_none_or(|schema| schema < SCHEMA) => {
            write_backup(&old, path).map(drop)
        }
        _ => Ok(()),
    }
}

/// Writes a timestamped copy of `lab` next to the data file, never over an
/// existing one.
pub fn backup(lab: &Lab, data: &Path) -> Result<PathBuf, String> {
    let text = serde_json::to_string_pretty(lab)
        .map_err(|err| format!("Could not encode the backup: {err}"))?;
    write_backup(&text, data)
}

fn write_backup(text: &str, data: &Path) -> Result<PathBuf, String> {
    let dir = backups_dir(data);
    let fail = |err: io::Error| format!("Could not write a backup in {}: {err}", dir.display());
    fs::create_dir_all(&dir).map_err(fail)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n:03}")
        };
        let path = dir.join(format!("severo-{stamp}{suffix}.json"));
        match fs::File::create_new(&path) {
            Ok(file) => return write_synced(file, text).map(|()| path).map_err(fail),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(err) => return Err(fail(err)),
        }
    }
}

/// Backup files, newest first.
pub fn backups(data: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(backups_dir(data))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    // Migrated `labtools-` backups sort as older than every `severo-` one.
    // By stem, so `…-002` sorts after the first backup of the same second.
    found.sort_by_key(|path| std::cmp::Reverse(path.file_stem().map(|s| s.to_owned())));
    found
}

pub fn short_path(path: &Path) -> String {
    let full = path.display().to_string();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    full
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_v1_file_loads_and_is_upgraded() {
        let lab = parse(r#"{"schema": 1, "name": "old", "reagents": [{"name": "Tris"}]}"#).unwrap();
        assert_eq!(lab.schema, SCHEMA);
        assert!(lab.plates.is_empty() && lab.freezes.is_empty());
        assert_eq!(lab.reagents[0].name, "Tris");
        let saved = serde_json::to_value(&lab).unwrap();
        assert_eq!(saved["schema"], 3);
    }

    #[test]
    fn an_old_schema_file_is_copied_before_the_first_save() {
        let dir = std::env::temp_dir().join("severo-storage-migrate");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lab.json");
        let original = r#"{"schema": 1, "name": "old"}"#;
        fs::write(&path, original).unwrap();
        let lab = load(&path).unwrap().unwrap();
        save(&lab, &path).unwrap();
        save(&lab, &path).unwrap();
        let kept = backups(&path);
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(&kept[0]).unwrap(), original);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("lab.json")
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/testdata")
            .join(name)
    }

    /// Line by line; timestamps are written in the local offset, so compare the instants.
    fn assert_same_lines(before: &str, after: &str) {
        assert_eq!(after.lines().count(), before.lines().count(), "{after}");
        let instant = |line: &str| {
            let value = line.trim().split_once(": ")?.1.trim_end_matches(',');
            chrono::DateTime::parse_from_rfc3339(value.trim_matches('"')).ok()
        };
        for (old, new) in before.lines().zip(after.lines()) {
            match (instant(old), instant(new)) {
                (Some(a), Some(b)) => assert_eq!(a, b, "{old} / {new}"),
                _ => assert_eq!(new, old),
            }
        }
    }

    /// Every field of every record, so that a change to the file format shows up.
    #[test]
    fn the_lab_file_format_does_not_change() {
        let fixture = fixture("lab-schema3.json");
        let path = scratch("severo-storage-format");
        save(&load(&fixture).unwrap().unwrap(), &path).unwrap();
        let before = fs::read_to_string(&fixture).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert_same_lines(&before, &after);
    }

    #[test]
    fn a_v3_file_round_trips_without_loss() {
        let lab = load(&fixture("lab-schema3.json")).unwrap().unwrap();
        assert!(!lab.blots.is_empty() && lab.plates.iter().any(|p| p.qpcr.is_some()));
        let again = parse(&serde_json::to_string(&lab).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(&lab).unwrap(),
            serde_json::to_value(&again).unwrap()
        );
    }

    #[test]
    fn a_v2_file_loads_whole_and_is_saved_as_v3_after_a_copy() {
        let v2 = fixture("lab-schema2.json");
        let path = scratch("severo-storage-v2-to-v3");
        fs::copy(&v2, &path).unwrap();
        let lab = load(&path).unwrap().unwrap();
        assert_eq!(lab.schema, SCHEMA);
        assert!(lab.blots.is_empty());
        assert!(lab.plates.iter().all(|p| p.qpcr.is_none()));
        save(&lab, &path).unwrap();
        let before = fs::read_to_string(&v2).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        // Nothing of the old file is lost: it differs only in the schema number.
        assert_same_lines(&before.replace("\"schema\": 2", "\"schema\": 3"), &after);
        let kept = backups(&path);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            fs::read_to_string(&kept[0]).unwrap(),
            fs::read_to_string(&v2).unwrap()
        );
        save(&lab, &path).unwrap();
        assert_eq!(backups(&path).len(), 1, "a v3 file is not copied again");
    }

    #[test]
    fn missing_fields_load_with_their_defaults() {
        let lab = parse(
            r#"{"timers":[{}],"cultures":[{}],"reagents":[{}],"stocks":[{}],"protocols":[{"run":{}}],"plates":[{}],"freezes":[{"thaws":[{}]}],"notebook":[{}]}"#,
        )
        .unwrap();
        assert_eq!((lab.name.as_str(), lab.next_id), ("My lab", 1));
        let timer = &lab.timers[0];
        assert_eq!((timer.duration_secs, timer.paused_secs), (300, 300));
        let culture = &lab.cultures[0];
        assert_eq!(culture.status.label(), "Growing");
        assert_eq!(lab.reagents[0].unit, "mL");
        assert_eq!(lab.stocks[0].kind.label(), "Plasmid");
        assert_eq!(lab.protocols[0].run.as_ref().unwrap().step, 0);
        assert_eq!(lab.plates[0].format.label(), "96-well");
        assert_eq!(lab.freezes[0].thaws[0].vials, 1);
        assert_eq!(lab.notebook[0].status.label(), "Completed");
        assert_eq!(lab.settings.theme.label(), "Follow system");
    }
}
