use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use indexmap::IndexMap;
use log::warn;
use serde::Deserialize;

use crate::windows::WindowKind;

pub const SKIN_FILE: &str = "skin.json";

#[derive(Debug, Clone)]
pub struct Skin {
    pub name: String,
    pub dir: PathBuf,
    pub windows: IndexMap<WindowKind, Vec<String>>,
    pub gamescope_blur: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SkinFile {
    name: String,
    windows: IndexMap<WindowKind, Vec<String>>,
    #[serde(default)]
    gamescope_blur: bool,
}

impl Skin {
    pub fn folder(&self) -> String {
        self.dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

pub fn load_all(dir: &Path) -> Vec<Skin> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        warn!("no skins folder at {}", dir.display());
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(SKIN_FILE).is_file())
        .collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|dir| {
            load_skin(dir)
                .inspect_err(|error| warn!("skin {} skipped: {error:#}", dir.display()))
                .ok()
        })
        .collect()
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
        gamescope_blur: file.gamescope_blur,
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
        assert!(!skin.gamescope_blur);
    }

    #[test]
    fn a_skin_can_ask_for_the_gamescope_blur() {
        let dir = skin_dir(r#"{"name": "X", "windows": {}, "gamescope-blur": true}"#);
        assert!(load_skin(dir.path()).unwrap().gamescope_blur);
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
