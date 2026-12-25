//! Files kept beside the lab, in `attachments/`. Only the reference is ever
//! removed: the file stays, because backups hold the JSON alone.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::notebook::model::Attachment;

/// Where attachments live for the lab file at `data`.
pub fn dir(data: &Path) -> PathBuf {
    data.with_file_name("attachments")
}

/// Copies `src` into `dir` under a name no other file has, and returns the
/// reference to keep in the entry.
pub fn import(dir: &Path, src: &Path) -> Result<Attachment, String> {
    let shown = src
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or("That file has no usable name.")?;
    let bytes = fs::read(src).map_err(|e| format!("Could not read {shown}: {e}"))?;
    fs::create_dir_all(dir).map_err(|e| format!("Could not create the attachments folder: {e}"))?;
    let (stem, ext) = match shown.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (shown, String::new()),
    };
    for n in 1u32.. {
        let name = if n == 1 {
            shown.to_owned()
        } else {
            format!("{stem}-{n}{ext}")
        };
        // create_new refuses an existing file, so nothing is overwritten.
        match fs::File::create_new(dir.join(&name)) {
            Ok(mut file) => {
                file.write_all(&bytes)
                    .and_then(|()| file.sync_all())
                    .map_err(|e| format!("Could not write {name}: {e}"))?;
                return Ok(Attachment {
                    file: name,
                    name: shown.to_owned(),
                });
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Could not write {name}: {e}")),
        }
    }
    unreachable!()
}

/// The stored file, or `None` when the reference is not a plain file name.
pub fn path(dir: &Path, attachment: &Attachment) -> Option<PathBuf> {
    let name = Path::new(&attachment.file);
    (name.file_name() == Some(name.as_os_str())).then(|| dir.join(name))
}

pub fn is_image(attachment: &Attachment) -> bool {
    let name = attachment.file.to_lowercase();
    [".png", ".jpg", ".jpeg"].iter().any(|e| name.ends_with(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_names_never_overwrite() {
        let root = std::env::temp_dir().join("severo-attach-unique");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let src = root.join("gel.png");
        fs::write(&src, b"first").unwrap();
        let store = dir(&root.join("lab.json"));
        let a = import(&store, &src).unwrap();
        fs::write(&src, b"second").unwrap();
        let b = import(&store, &src).unwrap();
        assert_eq!((a.file.as_str(), b.file.as_str()), ("gel.png", "gel-2.png"));
        assert_eq!(b.name, "gel.png");
        assert_eq!(fs::read(path(&store, &a).unwrap()).unwrap(), b"first");
        assert_eq!(fs::read(path(&store, &b).unwrap()).unwrap(), b"second");
    }

    #[test]
    fn a_reference_cannot_leave_the_folder() {
        let bad = Attachment {
            file: "../lab.json".into(),
            name: "x".into(),
        };
        assert!(path(Path::new("/a/attachments"), &bad).is_none());
    }
}
