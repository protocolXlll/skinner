use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::Deserialize;

use crate::windows::WindowKind;

pub const SKIN_FILE: &str = "skin.json";

#[derive(Debug)]
pub struct Skin {
    pub name: String,
    pub dir: PathBuf,
    pub windows: IndexMap<WindowKind, Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkinFile {
    name: String,
    windows: IndexMap<WindowKind, Vec<String>>,
}

pub fn load_skin(dir: &Path) -> Result<Skin> {
    let path = dir.join(SKIN_FILE);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let file: SkinFile = serde_json::from_str(&text)
        .with_context(|| format!("{} is not a valid skin file", path.display()))?;
    Ok(Skin {
        name: file.name,
        dir: dir.to_path_buf(),
        windows: file.windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn skin_dir(json: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(SKIN_FILE), json).unwrap();
        dir
    }

    #[test]
    fn reads_files_per_window_in_order() {
        let dir = skin_dir(
            r#"{
                "name": "Halo",
                "windows": {
                    "main": ["shared.css", "sp.css"],
                    "toasts": ["shared.css", "toasts.css"]
                }
            }"#,
        );
        let skin = load_skin(dir.path()).unwrap();
        assert_eq!(skin.name, "Halo");
        assert_eq!(skin.windows[&WindowKind::Main], ["shared.css", "sp.css"]);
        assert_eq!(
            skin.windows[&WindowKind::Toasts],
            ["shared.css", "toasts.css"]
        );
        assert!(!skin.windows.contains_key(&WindowKind::MainMenu));
    }

    #[test]
    fn rejects_unknown_windows_and_fields() {
        let window = skin_dir(r#"{"name": "X", "windows": {"SP": ["a.css"]}}"#);
        assert!(load_skin(window.path()).is_err());
        let field = skin_dir(r#"{"name": "X", "windows": {}, "inject": {}}"#);
        assert!(load_skin(field.path()).is_err());
    }

    #[test]
    fn missing_skin_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_skin(dir.path()).is_err());
    }
}
