use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Snapshot(Vec<(PathBuf, SystemTime, u64)>);

impl Snapshot {
    pub fn of(dir: &Path) -> Self {
        let mut files = Vec::new();
        collect(dir, &mut files);
        files.sort();
        Self(files)
    }
}

fn collect(dir: &Path, files: &mut Vec<(PathBuf, SystemTime, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect(&path, files);
        } else if let Ok(modified) = meta.modified() {
            files.push((path, modified, meta.len()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn notices_new_changed_and_removed_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Halo")).unwrap();
        let css = dir.path().join("Halo/shared.css");
        fs::write(&css, "a{}").unwrap();
        let first = Snapshot::of(dir.path());
        assert_eq!(first, Snapshot::of(dir.path()));

        fs::write(&css, "a{color:red}").unwrap();
        let changed = Snapshot::of(dir.path());
        assert_ne!(first, changed);

        fs::remove_file(&css).unwrap();
        assert_ne!(changed, Snapshot::of(dir.path()));
    }

    #[test]
    fn missing_folder_is_an_empty_snapshot() {
        assert_eq!(
            Snapshot::of(Path::new("/no/such/folder")),
            Snapshot::default()
        );
    }
}
