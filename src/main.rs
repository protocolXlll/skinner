mod cdp;
mod class_table;
mod inject;
mod service;
mod skin;
mod translate;
mod windows;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use log::{info, warn};

use crate::service::Service;
use crate::skin::{SKIN_FILE, Skin, load_skin};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let home = home_dir()?;
    let classes = class_table::load(&home.join("css_translations.json")).await?;
    let skins = load_skins(&home.join("skins"))?;
    let names: Vec<&str> = skins.iter().map(|s| s.name.as_str()).collect();
    info!("skins: {names:?}");
    let service = Service {
        styles: inject::prepare(&skins, &classes)?,
        nav_patch: !skins.is_empty(),
    };
    service.run().await
}

fn home_dir() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("SKINNER_HOME") {
        return Ok(PathBuf::from(home));
    }
    let user_home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(user_home).join(".local/share/skinner"))
}

fn load_skins(dir: &Path) -> Result<Vec<Skin>> {
    let entries =
        std::fs::read_dir(dir).with_context(|| format!("no skins folder at {}", dir.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(SKIN_FILE).is_file())
        .collect();
    dirs.sort();
    Ok(dirs
        .iter()
        .filter_map(|dir| {
            load_skin(dir)
                .inspect_err(|error| warn!("skin {} skipped: {error:#}", dir.display()))
                .ok()
        })
        .collect())
}
