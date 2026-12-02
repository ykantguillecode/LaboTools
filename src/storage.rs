//! One JSON file per lab, written atomically.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::Lab;

pub fn data_path() -> PathBuf {
    if let Some(path) = std::env::var_os("LABTOOLS_DATA") {
        return PathBuf::from(path);
    }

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

    base.join("labtools").join("lab.json")
}

pub fn load(path: &Path) -> Result<Lab, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|err| {
            format!(
                "Could not read {}: {err}. The file was left untouched.",
                path.display()
            )
        }),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Lab::default()),
        Err(err) => Err(format!("Could not open {}: {err}", path.display())),
    }
}

pub fn save(lab: &Lab, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Could not create {}: {err}", parent.display()))?;
    }

    let text = serde_json::to_string_pretty(lab)
        .map_err(|err| format!("Could not encode the lab file: {err}"))?;

    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|err| format!("Could not write {}: {err}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|err| format!("Could not replace {}: {err}", path.display()))
}

pub fn export(lab: &Lab, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(lab)
        .map_err(|err| format!("Could not encode the backup: {err}"))?;
    fs::write(path, text).map_err(|err| format!("Could not write {}: {err}", path.display()))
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
