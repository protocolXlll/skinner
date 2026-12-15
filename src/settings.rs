use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use log::warn;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    disabled: BTreeSet<String>,
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
                warn!("{} is broken, every skin is on: {error}", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let partial = path.with_extension("partial");
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(&partial, text)
            .with_context(|| format!("cannot write {}", partial.display()))?;
        std::fs::rename(&partial, path)
            .with_context(|| format!("cannot replace {}", path.display()))
    }

    pub fn is_enabled(&self, folder: &str) -> bool {
        !self.disabled.contains(folder)
    }

    pub fn with_enabled(&self, folder: &str, enabled: bool) -> Self {
        let mut disabled = self.disabled.clone();
        if enabled {
            disabled.remove(folder);
        } else {
            disabled.insert(folder.to_string());
        }
        Self { disabled }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_is_on_without_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings::load(&dir.path().join("settings.json"));
        assert!(settings.is_enabled("Halo"));
    }

    #[test]
    fn switching_returns_a_new_copy() {
        let on = Settings::default();
        let off = on.with_enabled("Halo", false);
        assert!(on.is_enabled("Halo"));
        assert!(!off.is_enabled("Halo"));
        assert!(off.with_enabled("Halo", true).is_enabled("Halo"));
    }

    #[test]
    fn survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        Settings::default()
            .with_enabled("Halo", false)
            .save(&path)
            .unwrap();
        assert!(!Settings::load(&path).is_enabled("Halo"));
        assert!(!dir.path().join("settings.partial").exists());
    }

    #[test]
    fn a_broken_file_turns_every_skin_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(Settings::load(&path).is_enabled("Halo"));
    }
}
